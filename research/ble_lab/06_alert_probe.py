"""FocusBreak 真机提醒通道探测脚本（复用已验证的 Zepp OS 2021 认证会话）。

依次测试 4 条候选通道，确认哪几条能让 T-Rex 2 实际亮屏显示文字并震动：
1. find      : 查找手表震动（endpoint 0x001a，仅震动，验证控制链路）
2. call      : 来电文字弹窗 + 震动（endpoint 0x001e，type=0x03）
3. sms       : 短信文字弹窗 + 震动（endpoint 0x001e，type=0x05）
4. new_alert : 标准 BLE Alert Notification（0x1811 / 0x2a46）

用法：
  python research/ble_lab/06_alert_probe.py
  python research/ble_lab/06_alert_probe.py --probe call
"""

from __future__ import annotations

import argparse
import asyncio
import logging
import sys
import time
from datetime import datetime
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
LOGS_DIR = PROJECT_ROOT / "logs"
ENV_PATH = PROJECT_ROOT / ".env"
sys.path.insert(0, str(Path(__file__).resolve().parent))

from bleak import BleakError, BleakScanner  # noqa: E402

from zepp_protocol.auth import parse_auth_key  # noqa: E402
from zepp_protocol.notify import (  # noqa: E402
    CMD_SEND,
    ENDPOINT_NOTIFICATION,
    ENDPOINT_SERVICES,
    NOTIFICATION_SUBCMD_SHOW,
    NotifyError,
    NotificationCapabilities,
    build_capabilities_request,
    build_services_request,
    parse_capabilities_response,
    parse_icon_request,
    parse_services_response,
)
from zepp_protocol.session import ZeppAuthError, open_authenticated_session  # noqa: E402

SCAN_KEYWORDS = ("t-rex", "amazfit", "zepp")
BATTERY_LEVEL_UUID = "00002a19-0000-1000-8000-00805f9b34fb"
NEW_ALERT_UUID = "00002a46-0000-1000-8000-00805f9b34fb"

ENDPOINT_FIND_DEVICE = 0x001A
FIND_BAND_START = 0x03
FIND_BAND_STOP_FROM_PHONE = 0x06

NOTIFICATION_TYPE_CALL = 0x03
NOTIFICATION_TYPE_SMS = 0x05
CALL_STATE_START = 0x00
CALL_STATE_END = 0x02


def setup_logging() -> Path:
    LOGS_DIR.mkdir(parents=True, exist_ok=True)
    log_path = LOGS_DIR / f"alert_probe_{datetime.now():%Y%m%d_%H%M%S}.log"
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


async def discover_watch_address(fallback_addr: str, log: logging.Logger) -> str:
    log.info("scanning BLE 8s for T-Rex / Amazfit / Zepp ...")
    found = await BleakScanner.discover(timeout=8.0, return_adv=True)
    matches: list[tuple[int, str, str]] = []
    for addr, (dev, adv) in found.items():
        name = (dev.name or adv.local_name or "").strip()
        if any(kw in name.lower() for kw in SCAN_KEYWORDS):
            matches.append((adv.rssi or -999, addr.upper(), name))
    if matches:
        matches.sort(reverse=True)
        rssi, addr, name = matches[0]
        log.info("discovered watch: name=%s address=%s rssi=%s", name, addr, rssi)
        return addr
    if fallback_addr:
        log.info("not seen by name in scan; using TREX2_ADDRESS=%s from .env", fallback_addr)
        return fallback_addr.upper()
    raise RuntimeError("未扫描到手表且 .env 未配置 TREX2_ADDRESS")


async def wait_endpoint(auth, endpoint: int, log: logging.Logger, stage: str) -> bytes:
    while True:
        _, type_, payload = await auth.next_payload(10.0)
        if type_ == 0x0001:
            log.info("RX %s: endpoint=0x0001 payload=<REDACTED_PROXY>(%dB)", stage, len(payload))
        else:
            log.info("RX %s: endpoint=0x%04x payload=%s", stage, type_, payload.hex())
        if type_ == endpoint:
            return payload


async def drain_rx(auth, seconds: float, log: logging.Logger, stage: str) -> None:
    loop = asyncio.get_running_loop()
    deadline = loop.time() + seconds
    while True:
        remaining = deadline - loop.time()
        if remaining <= 0:
            break
        try:
            _, type_, payload = await auth.next_payload(remaining)
        except asyncio.TimeoutError:
            break
        if type_ == 0x0001:
            log.info("RX [%s]: endpoint=0x0001 <REDACTED_PROXY>(%dB)", stage, len(payload))
            continue
        icon_req = parse_icon_request(payload) if type_ == ENDPOINT_NOTIFICATION else None
        if icon_req:
            log.info("RX [%s]: ICON_REQUEST pkg=%s fmt=0x%02x %dx%d", stage, *icon_req)
        else:
            log.info("RX [%s]: endpoint=0x%04x payload=%s", stage, type_, payload.hex())


def build_call_packet(state_byte: int, name: str, number: str) -> bytes:
    """Gadgetbridge ZeppOsNotificationService.setCallState() 报文格式。"""
    buf = bytearray()
    buf.append(CMD_SEND)
    buf += (0).to_bytes(4, "little")
    buf.append(NOTIFICATION_TYPE_CALL)
    buf.append(state_byte)
    buf.append(0x00)
    buf += name.encode("utf-8") + b"\x00"
    buf += b"\x00\x00"
    buf += number.encode("utf-8") + b"\x00"
    buf.append(0x01 if number else 0x00)
    return bytes(buf)


def build_sms_packet(
    notification_id: int,
    title: str,
    body: str,
    caps: NotificationCapabilities,
) -> bytes:
    """Gadgetbridge ZeppOsNotificationService.sendNotification() 短信类型 (0x05)。"""
    buf = bytearray()
    buf.append(CMD_SEND)
    buf += notification_id.to_bytes(4, "little")
    buf += bytes([NOTIFICATION_TYPE_SMS, NOTIFICATION_SUBCMD_SHOW])
    buf += b"nodomain.freeyourgadget.gadgetbridge\x00"
    buf += title.encode("utf-8") + b"\x00"
    buf += body.encode("utf-8") + b"\x00"
    buf += b"FocusBreak\x00"
    buf.append(0x00)  # hasReply
    if caps.version >= 5:
        buf.append(0x00)  # silent = 0
    if caps.supports_pictures:
        buf.append(0x00)
    if caps.supports_notification_key:
        buf.append(0x00)
    return bytes(buf)


async def run_probe(selected: str) -> int:
    log_path = setup_logging()
    log = logging.getLogger("alert_probe")

    env = load_env()
    auth_key_text = (env.get("TREX2_AUTH_KEY") or "").strip()
    if not auth_key_text:
        log.error(".env 缺少 TREX2_AUTH_KEY")
        return 2
    auth_key = parse_auth_key(auth_key_text)
    address = await discover_watch_address((env.get("TREX2_ADDRESS") or "").strip(), log)

    auth = None
    try:
        auth = await open_authenticated_session(address, auth_key, log)
        log.info("authentication: PASS")

        # 读取标准电量（只读）
        try:
            batt = await auth.client.read_gatt_char(BATTERY_LEVEL_UUID)
            log.info("battery level: %d%%", batt[0])
        except Exception as exc:
            log.info("battery read skipped: %s", exc)

        # 服务列表与通知能力
        await auth.write_chunked(ENDPOINT_SERVICES, build_services_request(), encrypt=False)
        services = parse_services_response(
            await wait_endpoint(auth, ENDPOINT_SERVICES, log, "services")
        )
        notif_enc = services.get(ENDPOINT_NOTIFICATION, True)
        find_enc = services.get(ENDPOINT_FIND_DEVICE, True)
        log.info(
            "endpoints: notify(0x001e) enc=%s, find(0x001a) enc=%s",
            notif_enc,
            find_enc,
        )

        await auth.write_chunked(
            ENDPOINT_NOTIFICATION, build_capabilities_request(), encrypt=notif_enc
        )
        caps = parse_capabilities_response(
            await wait_endpoint(auth, ENDPOINT_NOTIFICATION, log, "notify_caps")
        )
        log.info("notify caps: version=%d", caps.version)

        # Probe 1: Find Device
        if selected in ("all", "find"):
            log.info("=== [PROBE 1] find (0x001a) START -> wait 2.5s -> STOP ===")
            await auth.write_chunked(
                ENDPOINT_FIND_DEVICE, bytes([FIND_BAND_START]), encrypt=find_enc
            )
            await drain_rx(auth, 2.5, log, "find_active")
            await auth.write_chunked(
                ENDPOINT_FIND_DEVICE, bytes([FIND_BAND_STOP_FROM_PHONE]), encrypt=find_enc
            )
            await drain_rx(auth, 1.5, log, "find_stopped")

        # Probe 2: Call Notification
        if selected in ("all", "call"):
            log.info("=== [PROBE 2] call (0x001e type=0x03) START -> wait 4s -> END ===")
            await auth.write_chunked(
                ENDPOINT_NOTIFICATION,
                build_call_packet(CALL_STATE_START, "休息一下", "FocusBreak"),
                encrypt=notif_enc,
            )
            await drain_rx(auth, 4.0, log, "call_ringing")
            await auth.write_chunked(
                ENDPOINT_NOTIFICATION,
                build_call_packet(CALL_STATE_END, "休息一下", "FocusBreak"),
                encrypt=notif_enc,
            )
            await drain_rx(auth, 1.5, log, "call_ended")

        # Probe 3: SMS Notification
        if selected in ("all", "sms"):
            log.info("=== [PROBE 3] sms (0x001e type=0x05) -> wait 5s ===")
            nid = int(time.time()) & 0xFFFFFFFF
            pkt = build_sms_packet(nid, "FocusBreak", "休息一下，远眺放松 20 秒", caps)
            await auth.write_chunked(ENDPOINT_NOTIFICATION, pkt, encrypt=notif_enc)
            await drain_rx(auth, 5.0, log, "sms")

        # Probe 4: Standard BLE New Alert (0x2a46)
        if selected in ("all", "new_alert"):
            log.info("=== [PROBE 4] standard New Alert (0x2a46) -> wait 3.5s ===")
            try:
                payload = bytes([0x05, 0x01]) + "FocusBreak\x00休息一下".encode("utf-8")
                await auth.client.write_gatt_char(NEW_ALERT_UUID, payload, response=True)
                log.info("New Alert write: OK")
            except BleakError as exc:
                log.warning("New Alert write failed: %s", exc)
            await drain_rx(auth, 3.5, log, "new_alert")

        log.info("probe sequence completed; log saved: %s", log_path)
        return 0
    except (ZeppAuthError, NotifyError, Exception) as exc:
        log.error("probe failed: %s: %s", type(exc).__name__, exc)
        return 1
    finally:
        if auth is not None:
            await auth.close()
            log.info("clean disconnect")


def main() -> int:
    parser = argparse.ArgumentParser(description="T-Rex 2 alert channel probe")
    parser.add_argument(
        "--probe",
        choices=("all", "find", "call", "sms", "new_alert"),
        default="all",
    )
    args = parser.parse_args()
    return asyncio.run(run_probe(args.probe))


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
