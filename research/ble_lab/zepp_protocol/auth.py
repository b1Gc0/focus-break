"""Zepp OS 2021 认证协议逻辑 —— 忠实移植 Gadgetbridge InitOperation2021.java。

握手（全部通过 chunked2021 通道，endpoint=0x0082，明文不加密）：

1. 手机 -> 手表: [0x04 0x02 0x00 0x02] + public_key(48B, B-163 ECDH)
2. 手表 -> 手机: [0x10 0x04 0x01] + remote_random(16B) + remote_public(48B)
3. 手机 -> 手表: [0x05] + AES_ECB(remote_random, auth_key)(16B)
                 + AES_ECB(remote_random, session_key)(16B)
4. 手表 -> 手机: [0x10 0x05 0x01] 成功；[0x10 0x05 0x25] 认证失败

会话参数（InitOperation2021.handle2021Payload）：
- shared_ec = ECDH_B163(private, remote_public)                # 48B
- encrypted_sequence = LE32(shared_ec[0:4])
- session_key[i] = shared_ec[i+8] ^ auth_key[i]               # 16B

AES：AES-128-ECB/NoPadding（CryptoUtils.encryptAES）。
"""

from __future__ import annotations

from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

ENDPOINT_AUTH = 0x0082
RESPONSE = 0x10  # HuamiService.RESPONSE
SUCCESS = 0x01  # HuamiService.SUCCESS
AUTH_FAIL = 0x25  # InitOperation2021 中 0x05 响应的失败码

CMD_SEND_PUBKEY = 0x04
CMD_SEND_ENCRYPTED_RANDOM = 0x05


def parse_auth_key(value: str) -> bytes:
    """校验 auth key：16 字节，32 个 hex 字符（可选 0x 前缀）。"""
    if not value or not value.strip():
        raise ValueError("auth key is empty")
    text = value.strip()
    if text.lower().startswith("0x"):
        text = text[2:]
    if len(text) != 32:
        raise ValueError(
            "auth key must be exactly 32 hex characters (16 bytes), got "
            f"{len(text)} characters"
        )
    try:
        return bytes.fromhex(text)
    except ValueError as exc:
        raise ValueError("auth key contains non-hex characters") from exc


def _aes_ecb(data: bytes, key: bytes) -> bytes:
    encryptor = Cipher(algorithms.AES(key), modes.ECB()).encryptor()
    return encryptor.update(data) + encryptor.finalize()


def derive_session_key(shared_ec: bytes, auth_key: bytes) -> bytes:
    """finalSharedSessionAES[i] = sharedEC[i+8] ^ secretKey[i]，16 字节。"""
    return bytes(shared_ec[i + 8] ^ auth_key[i] for i in range(16))


def encrypted_sequence_number(shared_ec: bytes) -> int:
    """sharedEC[0:4] 小端无符号 32 位，作为加密序号起点。"""
    return int.from_bytes(shared_ec[:4], "little")


def build_pubkey_command(public_key: bytes) -> bytes:
    """InitOperation2021.doPerform() 的 sendPubkeyCommand。"""
    if len(public_key) != 48:
        raise ValueError("public key must be 48 bytes")
    return bytes([CMD_SEND_PUBKEY, 0x02, 0x00, 0x02]) + public_key


def build_random_command(
    remote_random: bytes, auth_key: bytes, session_key: bytes
) -> bytes:
    """InitOperation2021 的 "Sending double encrypted random" 33 字节命令。"""
    if len(remote_random) != 16:
        raise ValueError("remote random must be 16 bytes")
    return (
        bytes([CMD_SEND_ENCRYPTED_RANDOM])
        + _aes_ecb(remote_random, auth_key)
        + _aes_ecb(remote_random, session_key)
    )


def redact(data: bytes, keep: int = 1) -> str:
    """十六进制日志辅助：只保留前 keep 字节，其余脱敏（用于含密钥派生的命令）。"""
    if not data:
        return "(empty)"
    if keep >= len(data):
        return data.hex()
    return data[:keep].hex() + f"..REDACTED({len(data) - keep}B).."
