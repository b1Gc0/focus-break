"""FocusBreak 第三阶段：T-Rex 2 最小测试通知发送。

流程：BLE connect -> Zepp OS 认证 -> 服务列表（确认 0x001e 加密标志）
-> 通知 capabilities -> 发送一条固定测试通知 -> 保持连接观察几秒 -> 断开。

通知内容固定：Title=FocusBreak，Body=Bluetooth notification test。
只发送一次；不修改任何手表设置；不发送振动命令（振动由手表自身决定并记录结果）。
协议依据 Gadgetbridge ZeppOsNotificationService / ZeppOsServicesService。
完整日志保存到 logs/notify_<timestamp>.log。
"""

from __future__ import annotations

import asyncio
import logging
import re
import sys
from datetime import datetime
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
LOGS_DIR = PROJECT_ROOT / "logs"
ENV_PATH = PROJECT_ROOT / ".env"
sys.path.insert(0, str(Path(__file__).resolve().parent))  # 使 zepp_protocol 可导入

from bleak import BleakError  # noqa: E402

from zepp_protocol.auth import parse_auth_key  # noqa: E402
from zepp_protocol.chunked2021 import ChunkedError  # noqa: E402
from zepp_protocol.notify import (  # noqa: E402
    CMD_DISMISS,
    CMD_ICON_REQUEST,
    ENDPOINT_NOTIFICATION,
    ENDPOINT_SERVICES,
    NotifyError,
    build_icon_ack,
    build_capabilities_request,
    build_notification,
    build_services_request,
    parse_icon_request,
    parse_capabilities_response,
    parse_services_response,
)
from zepp_protocol.session import (  # noqa: E402
    ZeppAuthError,
    open_authenticated_session,
)

ADDRESS_RE = re.compile(r"^([0-9a-fA-F]{2}:){5}[0-9a-fA-F]{2}$")
EXCHANGE_TIMEOUT_SECONDS = 10.0
HOLD_SECONDS = 30.0

NOTIFICATION_ID = 1
TITLE = "FocusBreak"
BODY = "Bluetooth notification test"
APP_NAME = "FocusBreak"
PACKAGE = "com.focusbreak.test"


class ConfigError(Exception):
    pass


def setup_logging() -> Path:
    LOGS_DIR.mkdir(parents=True, exist_ok=True)
    log_path = LOGS_DIR / f"notify_{datetime.now():%Y%m%d_%H%M%S}.log"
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


def load_config() -> tuple[str, bytes]:
    env = load_env()
    address = (env.get("TREX2_ADDRESS") or "").strip()
    if not address:
        raise ConfigError("TREX2_ADDRESS 缺失：请先在项目根目录 .env 中配置")
    if not ADDRESS_RE.fullmatch(address):
        raise ConfigError("TREX2_ADDRESS 格式错误（应为 AA:BB:CC:DD:EE:FF）")

    auth_key_text = (env.get("TREX2_AUTH_KEY") or "").strip()
    if not auth_key_text:
        raise ConfigError("TREX2_AUTH_KEY 缺失：请先在项目根目录 .env 中配置")
    try:
        auth_key = parse_auth_key(auth_key_text)
    except ValueError as exc:
        raise ConfigError(f"TREX2_AUTH_KEY 校验失败：{exc}") from None
    return address.upper(), auth_key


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


async def main() -> int:
    log_path = setup_logging()
    log = logging.getLogger("notify")

    try:
        address, auth_key = load_config()
    except ConfigError as exc:
        log.error("配置错误：%s", exc)
        log.error("请参考 README 在项目根目录创建 .env（TREX2_ADDRESS / TREX2_AUTH_KEY）")
        return 2
    log.info("target address=%s（auth key 已从 .env 加载，不写入日志）", address)

    auth = None
    try:
        auth = await open_authenticated_session(address, auth_key, log)
    except ZeppAuthError as exc:
        log.error("authentication result: FAIL (%s)", exc)
        return 1
    log.info("authentication: PASS")

    rc = 0
    try:
        # 1. 服务列表：确认通知 endpoint 的加密标志（手表自行上报）
        log.info("requesting Zepp OS services list ...")
        await auth.write_chunked(
            ENDPOINT_SERVICES, build_services_request(), encrypt=False
        )
        services = parse_services_response(
            await _wait_endpoint(auth, ENDPOINT_SERVICES, log, "services list")
        )
        log.info(
            "services reported by watch: %s",
            ", ".join(
                f"0x{ep:04x}({'encrypted' if enc else 'plaintext'})"
                for ep, enc in sorted(services.items())
            ),
        )
        notif_encrypted = services.get(ENDPOINT_NOTIFICATION)
        if notif_encrypted is None:
            raise NotifyError("notification endpoint 0x001e missing from services list")
        log.info("notification endpoint 0x001e encrypted=%s", notif_encrypted)

        # 2. 通知 capabilities：决定报文尾部字段
        log.info("requesting notification capabilities ...")
        await auth.write_chunked(
            ENDPOINT_NOTIFICATION,
            build_capabilities_request(),
            encrypt=notif_encrypted,
        )
        caps = parse_capabilities_response(
            await _wait_endpoint(auth, ENDPOINT_NOTIFICATION, log, "capabilities")
        )
        log.info(
            "notification service: version=%d supports_pictures=%s "
            "supports_notification_key=%s",
            caps.version, caps.supports_pictures, caps.supports_notification_key,
        )

        # 3. 构造并发送固定测试通知（报文只含固定文本，无敏感数据）
        packet = build_notification(
            NOTIFICATION_ID, TITLE, BODY, APP_NAME, caps, package=PACKAGE
        )
        log.info("notification prepared (%d bytes)", len(packet))
        log.info("TX notification packet: %s", packet.hex())
        await auth.write_chunked(
            ENDPOINT_NOTIFICATION, packet, encrypt=notif_encrypted
        )
        log.info("notification sent")

        # 4. 保持连接观察手表响应；ICON_REQUEST 按协议回 ack（不传图标文件，
        #    实验性：验证手表是否在收到 ack 后显示通知）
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
            icon = (
                parse_icon_request(payload)
                if type_ == ENDPOINT_NOTIFICATION
                else None
            )
            if icon is not None:
                package, icon_format, width, height = icon
                log.info(
                    "watch requested app icon: package=%s format=0x%02x %dx%d",
                    package, icon_format, width, height,
                )
                log.info(
                    "replying icon ack (0x11) WITHOUT icon file "
                    "(file transfer out of scope for this phase)"
                )
                await auth.write_chunked(
                    ENDPOINT_NOTIFICATION,
                    build_icon_ack(package),
                    encrypt=notif_encrypted,
                )
                log.info("icon ack sent")
            elif type_ == ENDPOINT_NOTIFICATION and payload[:1] == bytes([CMD_DISMISS]):
                log.info("watch reported notification dismiss (0x05, sub=0x%02x)",
                         payload[1] if len(payload) > 1 else -1)
            else:
                log.info("unhandled RX during hold (ignored)")

        log.info("notification result: PASS")
    except asyncio.TimeoutError:
        log.error("notification result: FAIL (timeout waiting for watch response)")
        rc = 1
    except (NotifyError, ChunkedError) as exc:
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
