"""FocusBreak 第四阶段：通知 + 图标文件传输闭环（最小实现）。

流程：BLE connect -> Zepp OS 认证 -> 服务/能力初始化 -> 发送固定测试通知
-> 等待 ICON_REQUEST -> 文件传输（endpoint 0x000d，v1/v2）上传固定测试图标
-> 每块 DATA_ACK -> 传输完成 -> 通知服务最终 ACK（0x11）-> 保持连接观察 -> 断开。

仅发送这一张固定测试图标（纯色 TGA RGB565），不做通用文件传输。
依据 Gadgetbridge ZeppOsFileTransferService / ZeppOsNotificationService /
BitmapUtil.convertToTgaRGB565。完整日志保存到 logs/notify_icon_<timestamp>.log。
"""

from __future__ import annotations

import asyncio
import logging
import re
import sys
import time
import zlib
from datetime import datetime
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
LOGS_DIR = PROJECT_ROOT / "logs"
ENV_PATH = PROJECT_ROOT / ".env"
sys.path.insert(0, str(Path(__file__).resolve().parent))  # 使 zepp_protocol 可导入

from bleak import BleakError  # noqa: E402

from zepp_protocol.auth import parse_auth_key  # noqa: E402
from zepp_protocol.chunked2021 import ChunkedError  # noqa: E402
from zepp_protocol.file_transfer import (  # noqa: E402
    CHARACTERISTIC_FILE_TRANSFER_V3,
    ENDPOINT_FILE_TRANSFER,
    FileTransferError,
    build_capabilities_request,
    build_data_send,
    build_data_v3_send,
    build_transfer_request,
    parse_capabilities_response,
    parse_data_ack,
    parse_data_v3_ack,
    parse_transfer_response,
)
from zepp_protocol.notification_icon import (  # noqa: E402
    build_test_icon,
    icon_filename,
    icon_url,
)
from zepp_protocol.notify import (  # noqa: E402
    CMD_DISMISS,
    ENDPOINT_NOTIFICATION,
    ENDPOINT_SERVICES,
    NotifyError,
    build_capabilities_request as build_notify_capabilities_request,
    build_icon_ack,
    build_notification,
    build_services_request,
    parse_capabilities_response as parse_notify_capabilities_response,
    parse_icon_request,
    parse_services_response,
)
from zepp_protocol.session import (  # noqa: E402
    ZeppAuthError,
    open_authenticated_session,
)

ADDRESS_RE = re.compile(r"^([0-9a-fA-F]{2}:){5}[0-9a-fA-F]{2}$")
EXCHANGE_TIMEOUT_SECONDS = 10.0
ICON_REQUEST_TIMEOUT_SECONDS = 20.0
HOLD_SECONDS = 20.0
MIN_MTU_FOR_FILE_TRANSFER = 247  # GB ZeppOsNotificationService.sendFile 要求

TITLE = "FocusBreak"
BODY = "Bluetooth notification test"
APP_NAME = "FocusBreak"
DEFAULT_PACKAGE = "com.focusbreak.test"
# Gadgetbridge Huami2021Service endpoints used inline
ENDPOINT_CONNECTION = 0x0015
CONNECTION_CMD_MTU_RESPONSE = 0x02
CONNECTION_CMD_UNKNOWN_3 = 0x03
CONNECTION_CMD_UNKNOWN_4 = 0x04


class ConfigError(Exception):
    pass


def setup_logging() -> Path:
    LOGS_DIR.mkdir(parents=True, exist_ok=True)
    log_path = LOGS_DIR / f"notify_icon_{datetime.now():%Y%m%d_%H%M%S}.log"
    logging.basicConfig(
        level=logging.INFO,
        format="%(asctime)s [%(levelname)s] %(message)s",
        handlers=[
            logging.StreamHandler(sys.stdout),
            logging.FileHandler(log_path, encoding="utf-8"),
        ],
    )
    return log_path


def load_env() -> dict[str, str]:
    env: dict[str, str] = {}
    if not ENV_PATH.exists():
        return env
    for raw in ENV_PATH.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, _, value = line.partition("=")
        env[key.strip()] = value.strip().strip('"').strip("'")
    return env


def load_config() -> tuple[str, bytes, str]:
    env = load_env()
    address = (env.get("TREX2_ADDRESS") or "").strip()
    if not address:
        raise ConfigError("TREX2_ADDRESS 缺失：请先在项目根目录 .env 中配置")
    if not ADDRESS_RE.fullmatch(address):
        raise ConfigError("TREX2_ADDRESS 格式错误（应为 AA:BB:CC:DD:EE:FF）")

    # package 默认固定专属；诊断时可临时换新值（手表不认识的新 package 会
    # 重新请求图标，用于区分"缓存了损坏图标"与"通知链路问题"）
    package = (env.get("TREX2_PACKAGE") or DEFAULT_PACKAGE).strip()
    if not package:
        package = DEFAULT_PACKAGE

    auth_key_text = (env.get("TREX2_AUTH_KEY") or "").strip()
    if not auth_key_text:
        raise ConfigError("TREX2_AUTH_KEY 缺失：请先在项目根目录 .env 中配置")
    try:
        auth_key = parse_auth_key(auth_key_text)
    except ValueError as exc:
        raise ConfigError(f"TREX2_AUTH_KEY 校验失败：{exc}") from None
    return address.upper(), auth_key, package


async def _wait_endpoint(
    auth, endpoint: int, log: logging.Logger, stage: str
) -> bytes:
    """等待指定 endpoint 的载荷；其他 endpoint 视为意外包，记录后继续等。"""
    while True:
        _, type_, payload = await auth.next_payload(EXCHANGE_TIMEOUT_SECONDS)
        log.info("RX %s: endpoint=0x%04x payload=%s", stage, type_, payload.hex())
        if type_ == endpoint:
            return payload
        log.warning(
            "unexpected packet during %s: endpoint=0x%04x payload=%s (ignored)",
            stage, type_, payload.hex(),
        )


async def _wait_icon_request(
    auth, package: str, log: logging.Logger, timeout: float
) -> tuple[str, int, int, int]:
    """等待本项目的 ICON_REQUEST，返回 (package, format, width, height)。"""
    loop = asyncio.get_running_loop()
    deadline = loop.time() + timeout
    while True:
        remaining = deadline - loop.time()
        if remaining <= 0:
            raise asyncio.TimeoutError(f"no ICON_REQUEST within {timeout:.0f}s")
        _, type_, payload = await auth.next_payload(remaining)
        log.info("RX while waiting icon: endpoint=0x%04x payload=%s",
                 type_, payload.hex())
        if type_ == ENDPOINT_CONNECTION:
            await _handle_connection_packet(auth, payload, log)
            continue
        icon = parse_icon_request(payload) if type_ == ENDPOINT_NOTIFICATION else None
        if icon is not None:
            icon_package, icon_format, width, height = icon
            if icon_package == package:
                return icon_package, icon_format, width, height
            log.warning("ICON_REQUEST for other package '%s' (ignored)",
                        icon_package)


async def _handle_connection_packet(auth, payload: bytes, log: logging.Logger) -> None:
    """Gadgetbridge ZeppOsSupport.handle2021Connection()。"""
    if payload[:1] == bytes([CONNECTION_CMD_MTU_RESPONSE]) and len(payload) >= 3:
        mtu = int.from_bytes(payload[1:3], "little") + 3
        log.info("watch announced MTU=%d", mtu)
    elif payload[:1] == bytes([CONNECTION_CMD_UNKNOWN_3]):
        log.info("watch sent connection ping (0x03), replying 0x04")
        await auth.write_chunked(
            ENDPOINT_CONNECTION, bytes([CONNECTION_CMD_UNKNOWN_4]), encrypt=False
        )
    else:
        log.info("unhandled connection payload: %s", payload.hex())


async def main() -> int:
    log_path = setup_logging()
    log = logging.getLogger("notify_icon")

    try:
        address, auth_key, package = load_config()
    except ConfigError as exc:
        log.error("配置错误：%s", exc)
        log.error("请参考 README 在项目根目录创建 .env（TREX2_ADDRESS / TREX2_AUTH_KEY）")
        return 2
    log.info("target address=%s package=%s（auth key 已从 .env 加载，不写入日志）",
             address, package)

    auth = None
    try:
        auth = await open_authenticated_session(address, auth_key, log)
    except ZeppAuthError as exc:
        log.error("authentication result: FAIL (%s)", exc)
        return 1
    log.info("authentication: PASS")

    rc = 0
    try:
        # ---- 服务列表：通知 endpoint 加密标志 + 文件传输 endpoint 标志 ----
        log.info("requesting Zepp OS services list ...")
        await auth.write_chunked(
            ENDPOINT_SERVICES, build_services_request(), encrypt=False
        )
        services = parse_services_response(
            await _wait_endpoint(auth, ENDPOINT_SERVICES, log, "services list")
        )
        notif_encrypted = services.get(ENDPOINT_NOTIFICATION)
        ft_encrypted = services.get(ENDPOINT_FILE_TRANSFER, False)
        if notif_encrypted is None:
            raise NotifyError("notification endpoint 0x001e missing from services list")
        log.info("notification endpoint 0x001e encrypted=%s", notif_encrypted)
        log.info("file transfer endpoint 0x000d encrypted=%s", ft_encrypted)
        log.info("services initialized")

        # ---- 通知 capabilities ----
        await auth.write_chunked(
            ENDPOINT_NOTIFICATION,
            build_notify_capabilities_request(),
            encrypt=notif_encrypted,
        )
        caps = parse_notify_capabilities_response(
            await _wait_endpoint(auth, ENDPOINT_NOTIFICATION, log, "capabilities")
        )
        log.info(
            "notification service: version=%d supports_pictures=%s "
            "supports_notification_key=%s",
            caps.version, caps.supports_pictures, caps.supports_notification_key,
        )

        # ---- 文件传输 capabilities（v1/v2；MTU 门槛与 GB 一致）----
        mtu = max(auth.client.mtu_size, 23)
        if mtu < MIN_MTU_FOR_FILE_TRANSFER:
            raise FileTransferError(
                f"MTU={mtu} < {MIN_MTU_FOR_FILE_TRANSFER}: 图标文件传输需要高 MTU，"
                "按 GB ZeppOsNotificationService.sendFile 要求中止"
            )
        await auth.write_chunked(
            ENDPOINT_FILE_TRANSFER,
            build_capabilities_request(),
            encrypt=ft_encrypted,
        )
        ft_payload = await _wait_endpoint(
            auth, ENDPOINT_FILE_TRANSFER, log, "file transfer capabilities"
        )
        ft_caps = parse_capabilities_response(ft_payload)
        log.info(
            "file transfer capabilities: version=%d chunk_size=%d "
            "compressed_chunk_size=%s",
            ft_caps.version, ft_caps.chunk_size, ft_caps.compressed_chunk_size,
        )
        if ft_caps.version == 3:
            # v3 数据确认走 0x0023 characteristic 的通知（GB capabilities 后 enable）
            v3_queue = await auth.start_extra_notify(
                CHARACTERISTIC_FILE_TRANSFER_V3
            )
        else:
            v3_queue = None

        # ---- 发送固定测试通知 ----
        # 通知实例 ID 每次运行唯一（GB: notificationSpec.getId() 语义），
        # 避免与手表端残留的旧通知（如上次测试未 dismiss 的 ID）冲突
        notification_id = int(time.time()) & 0xFFFFFFFF
        log.info("notification id=%d", notification_id)
        packet = build_notification(
            notification_id, TITLE, BODY, APP_NAME, caps, package=package
        )
        log.info("notification prepared (%d bytes)", len(packet))
        await auth.write_chunked(
            ENDPOINT_NOTIFICATION, packet, encrypt=notif_encrypted
        )
        log.info("notification sent")

        # ---- 等待 ICON_REQUEST ----
        log.info("waiting for ICON_REQUEST ...")
        package, icon_format, width, height = await _wait_icon_request(
            auth, package, log, ICON_REQUEST_TIMEOUT_SECONDS
        )
        log.info(
            "ICON_REQUEST received: package=%s format=0x%02x %dx%d",
            package, icon_format, width, height,
        )

        # ---- 生成固定测试图标（纯色 TGA RGB565，"SOMHP" ID）----
        icon_bytes = build_test_icon(width, height)
        log.info(
            "icon prepared: %dx%d %d bytes (TGA RGB565, id=%s, crc32=0x%08x)",
            width, height, len(icon_bytes), "SOMHP",
            zlib.crc32(icon_bytes) & 0xFFFFFFFF,
        )
        log.info("icon head: %s", icon_bytes[:32].hex())

        # ---- 文件传输：TRANSFER_REQUEST -> 逐块 DATA_SEND -> DATA_ACK ----
        session = 0  # 本脚本只做一次传输
        request = build_transfer_request(
            session, icon_url(package, width, height),
            icon_filename(package), icon_bytes, version=ft_caps.version,
        )
        await auth.write_chunked(
            ENDPOINT_FILE_TRANSFER, request, encrypt=ft_encrypted
        )
        log.info("transfer request sent (url=%s)", icon_url(package, width, height))

        resp = await _wait_endpoint(
            auth, ENDPOINT_FILE_TRANSFER, log, "transfer response"
        )
        resp_session, status, existing_progress = parse_transfer_response(resp)
        if status != 0:
            raise FileTransferError(
                f"transfer request rejected by watch (status=0x{status:02x})"
            )
        if existing_progress != 0:
            raise FileTransferError(
                f"watch requested resume at progress {existing_progress}, "
                "not supported for this test (aborting)"
            )
        log.info("transfer request accepted (session=%d)", resp_session)

        total_chunks = (len(icon_bytes) + ft_caps.chunk_size - 1) // ft_caps.chunk_size
        offset = 0
        index = 0
        while offset < len(icon_bytes):
            chunk = icon_bytes[offset:offset + ft_caps.chunk_size]
            first = offset == 0
            last = offset + len(chunk) >= len(icon_bytes)
            if first:
                log.info("icon transfer started (%d chunks, chunk_size=%d)",
                         total_chunks, ft_caps.chunk_size)
            else:
                log.info("chunk %d/%d sent", index + 1, total_chunks)
            if ft_caps.version == 3:
                # v3: 帧直接写 0x0023，按 MTU-3 分片（GB writeChunkV3 partSize）
                frame = build_data_v3_send(index, chunk, first, last)
                part_size = mtu - 3
                for part_offset in range(0, len(frame), part_size):
                    await auth.client.write_gatt_char(
                        CHARACTERISTIC_FILE_TRANSFER_V3,
                        frame[part_offset:part_offset + part_size],
                        response=False,
                    )
                ack = await asyncio.wait_for(
                    v3_queue.get(), EXCHANGE_TIMEOUT_SECONDS
                )
                log.info("RX v3 data ack: %s", ack.hex())
                ack_data = parse_data_v3_ack(ack)
                if ack_data is None:
                    raise FileTransferError(
                        "expected DATA_V3_ACK, got unexpected payload"
                    )
                ack_status, ack_index, _unk = ack_data
                if ack_status != 0:
                    raise FileTransferError(
                        f"watch rejected data chunk {index} "
                        f"(status=0x{ack_status:02x})"
                    )
                if ack_index != index:
                    raise FileTransferError(
                        f"unexpected v3 ack chunk index {ack_index}, "
                        f"expected {index}"
                    )
            else:
                await auth.write_chunked(
                    ENDPOINT_FILE_TRANSFER,
                    build_data_send(session, index, chunk, first, last),
                    encrypt=ft_encrypted,
                )
                ack = await _wait_endpoint(
                    auth, ENDPOINT_FILE_TRANSFER, log, f"data ack {index}"
                )
                ack_data = parse_data_ack(ack)
                if ack_data is None:
                    raise FileTransferError(
                        "expected DATA_ACK, got unexpected payload"
                    )
                _ack_session, ack_status = ack_data
                if ack_status != 0:
                    raise FileTransferError(
                        f"watch rejected data chunk {index} "
                        f"(status=0x{ack_status:02x})"
                    )
            log.info("chunk %d/%d ACK", index + 1, total_chunks)
            offset += len(chunk)
            index += 1

        log.info("icon transfer completed (%d bytes)", len(icon_bytes))

        # ---- 通知服务最终 ACK（GB: ackNotificationAfterIconSent）----
        await auth.write_chunked(
            ENDPOINT_NOTIFICATION, build_icon_ack(package), encrypt=notif_encrypted
        )
        log.info("final ACK sent")

        # ---- 保持连接观察通知最终状态 ----
        log.info("holding connection %.0fs to observe watch responses ...",
                 HOLD_SECONDS)
        loop = asyncio.get_running_loop()
        deadline = loop.time() + HOLD_SECONDS
        while True:
            remaining = deadline - loop.time()
            if remaining <= 0:
                break
            try:
                _, type_, payload = await auth.next_payload(remaining)
            except asyncio.TimeoutError:
                break
            log.info("RX during hold: endpoint=0x%04x payload=%s",
                     type_, payload.hex())
            if type_ == ENDPOINT_CONNECTION:
                await _handle_connection_packet(auth, payload, log)
                continue
            if type_ == ENDPOINT_NOTIFICATION and payload[:1] == bytes([CMD_DISMISS]):
                log.info("watch reported notification dismiss (0x05, sub=0x%02x)",
                         payload[1] if len(payload) > 1 else -1)

        log.info("notification result: PASS")
        log.info(
            "请在手表上确认是否显示 FocusBreak 通知，并记录通知出现时是否振动"
        )
    except asyncio.TimeoutError:
        log.error("notification result: FAIL (timeout waiting for watch response)")
        rc = 1
    except (FileTransferError, NotifyError, ChunkedError) as exc:
        log.error("notification result: FAIL (protocol error: %s)", exc)
        rc = 1
    except BleakError as exc:
        log.error("notification result: FAIL (BLE error: %s: %s)",
                  type(exc).__name__, exc)
        rc = 1
    except Exception as exc:  # noqa: BLE001 - 兜底，便于排查
        log.error("notification result: FAIL (unexpected error: %s: %s)",
                  type(exc).__name__, exc)
        rc = 1
    finally:
        if auth is not None:
            await auth.close()
            log.info("clean disconnect")

    log.info("full log saved: %s", log_path)
    return rc


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(asyncio.run(main()))
