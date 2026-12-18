"""FocusBreak 第一阶段 · 任务 1：BLE 扫描（只读，不连接任何设备）。

扫描附近 BLE 设备，输出 name / address / RSSI / advertised service UUIDs，
并标记名称含 T-Rex / Amazfit / Zepp 的疑似设备。
结果同时输出到终端并保存到 logs/ble_scan_<timestamp>.log。
"""

from __future__ import annotations

import asyncio
import logging
import sys
from datetime import datetime
from pathlib import Path

from bleak import BleakScanner

LOGS_DIR = Path(__file__).resolve().parents[2] / "logs"
SCAN_SECONDS = 15.0
KEYWORDS = ("T-Rex", "Amazfit", "Zepp")


def setup_logging() -> Path:
    LOGS_DIR.mkdir(parents=True, exist_ok=True)
    log_path = LOGS_DIR / f"ble_scan_{datetime.now():%Y%m%d_%H%M%S}.log"
    logging.basicConfig(
        level=logging.INFO,
        format="%(asctime)s [%(levelname)s] %(message)s",
        handlers=[
            logging.StreamHandler(sys.stdout),
            logging.FileHandler(log_path, encoding="utf-8"),
        ],
    )
    return log_path


def match_keyword(name: str) -> str | None:
    """返回命中的关键词；不假定 T-Rex 2 的名称一定包含什么。"""
    if not name:
        return None
    lowered = name.lower()
    for kw in KEYWORDS:
        if kw.lower() in lowered:
            return kw
    return None


async def main() -> int:
    log_path = setup_logging()
    log = logging.getLogger("ble_scan")
    log.info("开始 BLE 扫描（%.0f 秒）。本脚本只扫描，不连接、不写入任何数据。", SCAN_SECONDS)

    try:
        # return_adv=True 才能拿到 RSSI 与 advertised service UUIDs
        found = await BleakScanner.discover(timeout=SCAN_SECONDS, return_adv=True)
    except Exception as exc:
        log.error("扫描失败：%s: %s", type(exc).__name__, exc)
        log.error("排查：1) Windows 蓝牙是否已开启；2) 蓝牙服务是否正常；3) 是否被其他程序独占。")
        return 1

    if not found:
        log.warning("未扫描到任何 BLE 设备：蓝牙可能未开启，或附近没有广播中的设备。")
        return 1

    log.info("共发现 %d 个 BLE 设备：", len(found))
    candidates: list[tuple[str, str]] = []
    for address, (device, adv) in sorted(
        found.items(),
        key=lambda item: item[1][1].rssi or 0,
        reverse=True,
    ):
        name = device.name or adv.local_name or "(未广播名称)"
        rssi = adv.rssi
        service_uuids = list(adv.service_uuids or [])
        kw = match_keyword(name)
        if kw:
            candidates.append((address, name))
        marker = f"  <<< 疑似 {kw} 设备" if kw else ""
        log.info(
            "name=%-24s address=%s rssi=%s uuids=%s%s",
            name, address, rssi, service_uuids, marker,
        )

    if candidates:
        log.info("=== 疑似 T-Rex / Amazfit / Zepp 设备（记录其 address 供下一步连接）===")
        for address, name in candidates:
            log.info("address=%s  name=%s", address, name)
    else:
        log.info("未发现名称含 T-Rex / Amazfit / Zepp 的设备。")
        log.info("提示：T-Rex 2 可能不广播名称，或正被手机上的 Zepp 占用连接；")
        log.info("可临时关闭手机蓝牙后重扫（不要在 Zepp 中解绑手表）。")

    log.info("扫描完成，完整结果已保存：%s", log_path)
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(asyncio.run(main()))
