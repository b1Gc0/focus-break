"""FocusBreak 第二阶段：T-Rex 2 Zepp OS 2021 authentication smoke test。

认证编排已提取到 zepp_protocol/session.py（供 04_notify.py 复用），
本脚本只负责配置加载与结果输出。依据 Gadgetbridge InitOperation2021.java。

从项目根目录 .env 读取 TREX2_ADDRESS / TREX2_AUTH_KEY。
日志中不输出 auth key / session key；含密钥派生的 TX 数据脱敏。
完整日志保存到 logs/auth_<timestamp>.log。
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

from zepp_protocol.auth import parse_auth_key  # noqa: E402
from zepp_protocol.session import (  # noqa: E402
    ZeppAuthError,
    open_authenticated_session,
)

ADDRESS_RE = re.compile(r"^([0-9a-fA-F]{2}:){5}[0-9a-fA-F]{2}$")


class ConfigError(Exception):
    pass


def setup_logging() -> Path:
    LOGS_DIR.mkdir(parents=True, exist_ok=True)
    log_path = LOGS_DIR / f"auth_{datetime.now():%Y%m%d_%H%M%S}.log"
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
    """极简 .env 解析：KEY=VALUE，支持 # 注释与引号。"""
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


async def main() -> int:
    log_path = setup_logging()
    log = logging.getLogger("auth")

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
    log.info("authentication result: PASS")
    await auth.close()  # 认证 smoke test 到此为止，不再做任何初始化/写入
    log.info("clean disconnect")

    log.info("full log saved: %s", log_path)
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(asyncio.run(main()))
