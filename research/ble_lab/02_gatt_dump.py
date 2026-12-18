"""FocusBreak 第一阶段 · 任务 2：连接 T-Rex 2 并枚举全部 GATT（只读）。

流程：扫描 -> 选择疑似设备（或手动输入 address）-> 连接 -> 枚举全部
service / characteristic / descriptor -> 高亮目标 UUID -> 正常断开。

本脚本不调用 write_gatt_char()，不订阅 notification，不进行 Zepp/Huami
认证，不修改 Windows 已有蓝牙配对状态。
完整结果保存到 logs/gatt_dump_<timestamp>.log。
"""

from __future__ import annotations

import asyncio
import logging
import re
import sys
from datetime import datetime
from pathlib import Path

from bleak import BleakClient, BleakError, BleakScanner

LOGS_DIR = Path(__file__).resolve().parents[2] / "logs"
SCAN_SECONDS = 15.0
CONNECT_TIMEOUT_SECONDS = 15.0
KEYWORDS = ("T-Rex", "Amazfit", "Zepp")
# Zepp 认证相关 characteristic（本阶段仅确认其是否存在，绝不写入）
TARGET_UUIDS = {
    "00000016-0000-3512-2118-0009af100700",
    "00000017-0000-3512-2118-0009af100700",
}
ADDRESS_RE = re.compile(r"^([0-9a-fA-F]{2}:){5}[0-9a-fA-F]{2}$")


def setup_logging() -> Path:
    LOGS_DIR.mkdir(parents=True, exist_ok=True)
    log_path = LOGS_DIR / f"gatt_dump_{datetime.now():%Y%m%d_%H%M%S}.log"
    logging.basicConfig(
        level=logging.INFO,
        format="%(asctime)s [%(levelname)s] %(message)s",
        handlers=[
            logging.StreamHandler(sys.stdout),
            logging.FileHandler(log_path, encoding="utf-8"),
        ],
    )
    return log_path


def match_keyword(name: str) -> bool:
    if not name:
        return False
    lowered = name.lower()
    return any(kw.lower() in lowered for kw in KEYWORDS)


def safe_get(fn, default: str = "(不可用)") -> str:
    """读取 Bleak 可选字段（description/handle 等），失败时不中断枚举。"""
    try:
        value = fn()
        return value if value is not None else default
    except Exception:
        return default


async def scan_candidates() -> list[tuple[str, str]]:
    """扫描并按 address 去重，返回 [(address, name)]，仅保留疑似设备。"""
    log = logging.getLogger("gatt_dump")
    log.info("重新扫描 %.0f 秒以查找疑似 T-Rex / Amazfit / Zepp 设备……", SCAN_SECONDS)
    found = await BleakScanner.discover(timeout=SCAN_SECONDS, return_adv=True)
    seen: dict[str, str] = {}
    for address, (device, adv) in found.items():
        name = device.name or adv.local_name or ""
        if match_keyword(name):
            seen[address] = name
    return sorted(seen.items())


def manual_address() -> str:
    """无法按名称找到设备时，允许手动输入扫描结果中的 address。"""
    print("请从 logs/ble_scan_*.log 中找到目标设备的 address 并输入，")
    print("格式：AA:BB:CC:DD:EE:FF")
    while True:
        try:
            raw = input("address: ").strip()
        except (EOFError, KeyboardInterrupt):
            print("\n已取消，退出。")
            raise SystemExit(1)
        if ADDRESS_RE.fullmatch(raw):
            return raw.upper()
        print("地址格式不正确（需要 6 组两位十六进制数、冒号分隔），请重试。")


def pick_address(candidates: list[tuple[str, str]]) -> str:
    log = logging.getLogger("gatt_dump")
    if not candidates:
        log.info("未发现名称含 T-Rex / Amazfit / Zepp 的设备。")
        log.info("T-Rex 2 可能不广播名称，或正被手机 Zepp 占用连接（可临时关闭手机蓝牙后重试）。")
        return manual_address()

    log.info("发现 %d 个疑似设备，请选择：", len(candidates))
    for i, (address, name) in enumerate(candidates, 1):
        log.info("  [%d] %s (address=%s)", i, name, address)
    while True:
        try:
            choice = input("请输入序号选择设备；或输入 m 手动输入 address：").strip().lower()
        except (EOFError, KeyboardInterrupt):
            print("\n已取消，退出。")
            raise SystemExit(1)
        if choice == "m":
            return manual_address()
        try:
            idx = int(choice) - 1
            if 0 <= idx < len(candidates):
                return candidates[idx][0]
        except ValueError:
            pass
        print("无效选择，请输入序号或 m。")


async def dump_gatt(address: str) -> int:
    log = logging.getLogger("gatt_dump")
    client = BleakClient(address, timeout=CONNECT_TIMEOUT_SECONDS)
    try:
        log.info("正在连接 %s（超时 %.0f 秒）……", address, CONNECT_TIMEOUT_SECONDS)
        await client.connect()
        if not client.is_connected:
            log.error("连接失败：is_connected() 返回 False。")
            return 1
        log.info("连接成功！开始枚举 GATT service……")

        services = client.services
        if not services:
            log.warning("未枚举到任何 GATT service（设备可能不支持标准 GATT 或枚举失败）。")

        service_count = 0
        char_count = 0
        target_hits: list[str] = []

        for service in services:
            service_count += 1
            desc = safe_get(lambda: service.description)
            svc_flag = "  <<< 命中目标 UUID" if service.uuid.lower() in TARGET_UUIDS else ""
            log.info(
                "Service[%02d] uuid=%s description=%s%s",
                service_count, service.uuid, desc, svc_flag,
            )
            for char in service.characteristics:
                char_count += 1
                props = ",".join(char.properties) if char.properties else "(无)"
                handle = safe_get(lambda: char.handle)
                char_desc = safe_get(lambda: char.description)
                hit = char.uuid.lower() in TARGET_UUIDS
                if hit:
                    target_hits.append(char.uuid)
                char_flag = "  <<< 命中目标 UUID（Zepp 认证相关，本阶段只读不写）" if hit else ""
                log.info(
                    "  Char[%03d] uuid=%s properties=[%s] handle=%s description=%s%s",
                    char_count, char.uuid, props, handle, char_desc, char_flag,
                )
                if char.descriptors:
                    for descriptor in char.descriptors:
                        log.info(
                            "    Descriptor uuid=%s",
                            safe_get(lambda: descriptor.uuid),
                        )

        log.info("=== GATT 汇总 ===")
        log.info("service=%d characteristic=%d", service_count, char_count)
        if target_hits:
            for hit_uuid in target_hits:
                log.info("命中目标 UUID：%s（仅确认存在，未写入任何数据）", hit_uuid)
        else:
            log.info("未发现目标 UUID：%s 等。", sorted(TARGET_UUIDS)[0])
            log.info("提示：目标 UUID 是 Zepp 认证 characteristic；若未出现，设备可能不是 T-Rex 2 或固件不同。")
        return 0

    except asyncio.TimeoutError:
        log.error("连接超时：%.0f 秒内未能建立 BLE 连接。", CONNECT_TIMEOUT_SECONDS)
        log.error("排查：1) 设备是否离电脑太远或已关机；2) 手机 Zepp 是否占用连接（可临时关闭手机蓝牙）；3) 稍后重试。")
        return 1
    except BleakError as exc:
        log.error("BLE 错误：%s: %s", type(exc).__name__, exc)
        log.error("排查：设备可能正被手机或其他程序占用，或需要靠近电脑后重试。")
        return 1
    except OSError as exc:
        log.error("Windows BLE 错误：%s: %s", type(exc).__name__, exc)
        log.error("排查：1) 蓝牙适配器是否正常；2) 设备是否正被手机占用（临时关闭手机蓝牙后重试）；3) 设备是否需要靠近电脑。")
        return 1
    except Exception as exc:
        log.error("未预期错误：%s: %s", type(exc).__name__, exc)
        return 1
    finally:
        if client.is_connected:
            try:
                await client.disconnect()
                log.info("已正常断开 BLE 连接。")
            except Exception as exc:
                log.warning("断开连接时出错（可忽略）：%s: %s", type(exc).__name__, exc)


async def main() -> int:
    log_path = setup_logging()
    log = logging.getLogger("gatt_dump")
    log.info("本脚本仅扫描、连接、枚举 GATT；不写入、不订阅、不认证、不修改配对状态。")
    try:
        candidates = await scan_candidates()
    except Exception as exc:
        log.error("扫描失败：%s: %s", type(exc).__name__, exc)
        log.error("排查：请确认 Windows 蓝牙已开启。")
        return 1

    address = pick_address(candidates)
    log.info("已选择设备 address=%s", address)
    rc = await dump_gatt(address)
    log.info("完整 GATT dump 已保存：%s", log_path)
    return rc


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(asyncio.run(main()))
