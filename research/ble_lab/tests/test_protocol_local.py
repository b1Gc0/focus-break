"""本地协议测试（无需 BLE 硬件）。

运行：python ble_lab/tests/test_protocol_local.py
覆盖：GF(2^163) 运算、B-163 曲线、ECDH 对称性、chunked2021 编解码往返、
auth key 校验、双重 AES 命令、脱敏。
"""

from __future__ import annotations

import os
import random
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes  # noqa: E402

from zepp_protocol import ecdh_b163  # noqa: E402
from zepp_protocol import auth as zepp_auth  # noqa: E402
from zepp_protocol import notify as zepp_notify  # noqa: E402
from zepp_protocol import file_transfer as zepp_ft  # noqa: E402
from zepp_protocol import notification_icon as zepp_icon  # noqa: E402
from zepp_protocol.chunked2021 import (  # noqa: E402
    ENDPOINT_AUTH,
    Chunked2021Decoder,
    Chunked2021Encoder,
    ChunkedError,
    build_ack_frame,
    parse_ack_frame,
)


def check(name: str, condition: bool) -> None:
    if not condition:
        raise AssertionError(f"FAILED: {name}")
    print(f"PASS: {name}")


def test_gf2_field() -> None:
    rng = random.Random(20260807)
    for _ in range(50):
        x = rng.getrandbits(163)
        y = rng.getrandbits(163)
        z = rng.getrandbits(163)
        check("gf_mul commutative", ecdh_b163._gf_mul(x, y) == ecdh_b163._gf_mul(y, x))
        check(
            "gf_mul distributive",
            ecdh_b163._gf_mul(x, y ^ z)
            == (ecdh_b163._gf_mul(x, y) ^ ecdh_b163._gf_mul(x, z)),
        )
    for _ in range(20):
        x = rng.getrandbits(163) | 1
        inv = ecdh_b163._gf_inv(x)
        check("gf_inv", ecdh_b163._gf_mul(x, inv) == 1)


def test_curve_and_ecdh() -> None:
    check(
        "base point on curve",
        ecdh_b163.is_on_curve(ecdh_b163.BASE_X, ecdh_b163.BASE_Y),
    )

    # Gadgetbridge InitOperation2021.testAuth() 固定向量（真实会话）
    fixed_private = bytes([
        0x0b, 0x42, 0xb9, 0xe6, 0x1c, 0x23, 0x34, 0x0e, 0x35, 0xc1, 0x6e, 0x2e,
        0x7d, 0xe4, 0x33, 0xf4, 0xb5, 0x85, 0x9a, 0x72, 0xec, 0x11, 0x40, 0x27,
    ])
    fixed_remote_pub = bytes([
        0xe6, 0x01, 0x6a, 0xba, 0x1d, 0xe7, 0xac, 0x0f, 0x0c, 0x7f, 0x0f, 0xf7,
        0xe2, 0x24, 0x3e, 0x66, 0x62, 0xb5, 0xe0, 0x3b, 0x01, 0x00, 0x00, 0x00,
        0xad, 0x8a, 0x4b, 0xed, 0xc7, 0x6a, 0x1e, 0xfd, 0xe7, 0x72, 0x5c, 0xc6,
        0x62, 0xb5, 0x48, 0x35, 0x51, 0x3e, 0x3d, 0x57, 0x05, 0x00, 0x00, 0x00,
    ])
    rx = int.from_bytes(fixed_remote_pub[:24], "little")
    ry = int.from_bytes(fixed_remote_pub[24:], "little")
    check("GB fixed remote pub on curve", ecdh_b163.is_on_curve(rx, ry))

    fixed_pub = ecdh_b163.generate_public_key(fixed_private)
    check("GB fixed private -> public not None", fixed_pub is not None)
    px = int.from_bytes(fixed_pub[:24], "little")
    py = int.from_bytes(fixed_pub[24:], "little")
    check("generated public on curve", ecdh_b163.is_on_curve(px, py))
    print("  fixed publicEC:", fixed_pub.hex())

    shared = ecdh_b163.generate_shared_secret(fixed_private, fixed_remote_pub)
    check("GB fixed shared secret", shared is not None and len(shared) == 48)
    print("  fixed sharedEC:", shared.hex())

    # ECDH 对称性：shared(d1, pub(d2)) == shared(d2, pub(d1))
    rng = random.Random(42)
    for _ in range(5):
        d1 = rng.randbytes(24)
        d2 = rng.randbytes(24)
        p1 = ecdh_b163.generate_public_key(d1)
        p2 = ecdh_b163.generate_public_key(d2)
        check(
            "ECDH symmetry",
            ecdh_b163.generate_shared_secret(d1, p2)
            == ecdh_b163.generate_shared_secret(d2, p1),
        )

    # 非法公钥应被拒绝
    bad_pub = bytes(48)
    check(
        "zero public key rejected",
        ecdh_b163.generate_shared_secret(fixed_private, bad_pub) is None,
    )

    # 私钥过小应返回 None（小端：第一个字节是最低位）
    small = b"\x01" + b"\x00" * 23
    check("small private key rejected", ecdh_b163.generate_public_key(small) is None)


def test_chunked_roundtrip() -> None:
    payload = os.urandom(67)
    for mtu in (23, 64, 247):
        encoder = Chunked2021Encoder(mtu=mtu, extended_header=True)
        decoder = Chunked2021Decoder(extended_header=True)
        chunks = encoder.encode(ENDPOINT_AUTH, payload, encrypt=False)
        check(f"chunked mtu={mtu} chunks={len(chunks)}", len(chunks) >= 1)
        result = None
        for chunk in chunks:
            result = decoder.feed(chunk)
        check(f"chunked mtu={mtu} roundtrip", result is not None)
        needs_ack, type_, out = result
        check(f"chunked mtu={mtu} payload match", out == payload)
        check(f"chunked mtu={mtu} type match", type_ == ENDPOINT_AUTH)
        check(f"chunked mtu={mtu} needs_ack on last", needs_ack is True)

    # 短载荷单块
    encoder = Chunked2021Encoder(mtu=247, extended_header=True)
    decoder = Chunked2021Decoder(extended_header=True)
    chunks = encoder.encode(ENDPOINT_AUTH, b"\x10\x05\x01", encrypt=False)
    check("single chunk", len(chunks) == 1)
    needs_ack, type_, out = decoder.feed(chunks[0])
    check(
        "single chunk roundtrip",
        out == b"\x10\x05\x01" and type_ == ENDPOINT_AUTH and needs_ack,
    )

    # 加密往返（会话建立后的协议路径，认证本身不用）
    session_key = os.urandom(16)
    encoder = Chunked2021Encoder(mtu=64, extended_header=True)
    decoder = Chunked2021Decoder(extended_header=True)
    encoder.set_encryption(7, session_key)
    decoder.set_encryption(session_key)
    chunks = encoder.encode(ENDPOINT_AUTH, payload, encrypt=True)
    result = None
    for chunk in chunks:
        result = decoder.feed(chunk)
    check("encrypted roundtrip", result is not None and result[2] == payload)

    # 非法帧
    decoder2 = Chunked2021Decoder(extended_header=True)
    try:
        decoder2.feed(b"\x00\x01\x02")
        raise AssertionError("FAILED: non-chunked frame should raise")
    except ChunkedError:
        print("PASS: non-chunked frame raises ChunkedError")

    # 构造一个不同 handle 的完整消息并确认被忽略（GB 行为）
    encoder3 = Chunked2021Encoder(mtu=23, extended_header=True)
    decoder3 = Chunked2021Decoder(extended_header=True)
    chunks3 = encoder3.encode(ENDPOINT_AUTH, payload, encrypt=False)
    other = bytearray(chunks3[0])
    other[3] ^= 0x01
    check("foreign handle frame ignored", decoder3.feed(bytes(other)) is None)

    # ack 帧
    ack = build_ack_frame(0x12, 0x03)
    check("ack frame bytes", ack == bytes([0x04, 0x00, 0x12, 0x01, 0x03]))
    check("ack parse", parse_ack_frame(ack) == (0x12, 0x03))
    check("ack parse non-ack", parse_ack_frame(b"\x03\x07\x00\x01\x02") is None)


def test_auth_helpers() -> None:
    key = zepp_auth.parse_auth_key("0x0123456789ABCDEF0123456789ABCDEF")
    check(
        "auth key 0x prefix",
        key == bytes.fromhex("0123456789ABCDEF0123456789ABCDEF"),
    )
    key = zepp_auth.parse_auth_key("0123456789abcdef0123456789abcdef")
    check("auth key lowercase", len(key) == 16)
    for bad in ("", "0x00", "zz" * 16, "0" * 31, "0" * 33):
        try:
            zepp_auth.parse_auth_key(bad)
            raise AssertionError(f"FAILED: auth key accepted: {bad!r}")
        except ValueError:
            pass
    print("PASS: invalid auth keys rejected")

    shared = os.urandom(48)
    auth_key = os.urandom(16)
    session = zepp_auth.derive_session_key(shared, auth_key)
    check(
        "session key formula",
        session == bytes(shared[i + 8] ^ auth_key[i] for i in range(16)),
    )
    check(
        "seq number",
        zepp_auth.encrypted_sequence_number(shared)
        == int.from_bytes(shared[:4], "little"),
    )

    pub = os.urandom(48)
    cmd1 = zepp_auth.build_pubkey_command(pub)
    check("pubkey command", cmd1 == bytes([0x04, 0x02, 0x00, 0x02]) + pub)

    remote_random = os.urandom(16)
    cmd2 = zepp_auth.build_random_command(remote_random, auth_key, session)
    check("random command length", len(cmd2) == 33 and cmd2[0] == 0x05)

    def aes_dec(data: bytes, key: bytes) -> bytes:
        decryptor = Cipher(algorithms.AES(key), modes.ECB()).decryptor()
        return decryptor.update(data) + decryptor.finalize()

    check("cmd2 block1 = AES(rand, auth_key)",
          aes_dec(cmd2[1:17], auth_key) == remote_random)
    check("cmd2 block2 = AES(rand, session_key)",
          aes_dec(cmd2[17:33], session) == remote_random)

    masked = zepp_auth.redact(cmd2, keep=1)
    check("redact masks tail", "REDACTED" in masked and masked.startswith("05"))
    check("redact full", zepp_auth.redact(b"\x01\x02", keep=2) == "0102")


def test_notify_packets() -> None:
    # 服务列表请求
    check("services request", zepp_notify.build_services_request() == b"\x03")

    # 服务列表响应往返
    entries = [(0x001E, True), (0x0000, False), (0x0082, True)]
    payload = b"\x04" + len(entries).to_bytes(2, "little")
    for endpoint, encrypted in entries:
        payload += endpoint.to_bytes(2, "little") + bytes([1 if encrypted else 0])
    check(
        "services response parse",
        zepp_notify.parse_services_response(payload)
        == {0x001E: True, 0x0000: False, 0x0082: True},
    )
    try:
        zepp_notify.parse_services_response(b"\x03\x00\x00")
        raise AssertionError("FAILED: bad services response should raise")
    except zepp_notify.NotifyError:
        print("PASS: bad services response raises NotifyError")

    # capabilities：v5（含 unk 段 + pictures/key 标志）
    payload = (
        bytes([0x02, 0x05])
        + (100).to_bytes(2, "little") + bytes([0x01, 0x01])
        + (0).to_bytes(2, "little")
        + bytes([0x01, 0x00])
    )
    caps = zepp_notify.parse_capabilities_response(payload)
    check(
        "capabilities v5",
        caps.version == 5 and caps.supports_pictures
        and not caps.supports_notification_key,
    )
    # capabilities：v4（无 pictures/key 段）
    payload = (
        bytes([0x02, 0x04])
        + (100).to_bytes(2, "little") + bytes([0x01, 0x01])
        + (0).to_bytes(2, "little")
    )
    caps = zepp_notify.parse_capabilities_response(payload)
    check(
        "capabilities v4",
        caps.version == 4 and not caps.supports_pictures
        and not caps.supports_notification_key,
    )
    # capabilities：v3（最小）
    caps = zepp_notify.parse_capabilities_response(bytes([0x02, 0x03]))
    check("capabilities v3", caps.version == 3)

    # 容错：T-Rex 2 实际响应可能只有 v4 段（8 字节，无 pics/key 字段）
    payload8 = (
        bytes([0x02, 0x05])
        + (100).to_bytes(2, "little") + bytes([0x01, 0x01])
        + (0).to_bytes(2, "little")
    )
    caps = zepp_notify.parse_capabilities_response(payload8)
    check(
        "capabilities v5 partial (no flags field)",
        caps.version == 5
        and not caps.supports_pictures
        and not caps.supports_notification_key,
    )
    # 容错：只有 pics 字段（9 字节）
    caps = zepp_notify.parse_capabilities_response(payload8 + bytes([0x01]))
    check(
        "capabilities v5 partial (pictures only)",
        caps.supports_pictures and not caps.supports_notification_key,
    )
    # 容错：v4 段也缺失（仅 02 05）
    caps = zepp_notify.parse_capabilities_response(bytes([0x02, 0x05]))
    check(
        "capabilities v5 bare",
        caps.version == 5
        and not caps.supports_pictures
        and not caps.supports_notification_key,
    )
    # 容错：连 version 都没有（仅 02）
    caps = zepp_notify.parse_capabilities_response(bytes([0x02]))
    check("capabilities bare 0x02", caps.version == -1)

    # 通知报文：v5 + pictures + notification_key（字段最全）
    caps5 = zepp_notify.NotificationCapabilities(5, True, True)
    packet = zepp_notify.build_notification(1, "FocusBreak",
                                            "Bluetooth notification test",
                                            "FocusBreak", caps5)
    expected = (
        b"\x03" + (1).to_bytes(4, "little") + b"\xfa\x00"
        + b"com.focusbreak.test\x00"
        + b"FocusBreak\x00"
        + b"Bluetooth notification test\x00"
        + b"FocusBreak\x00"
        + b"\x00"  # hasReply
        + b"\x00"  # silent=0
        + b"\x00"  # 无图片
        + b"\x00"  # 空 key
    )
    check("notification packet v5 full", packet == expected)

    # 通知报文：v4（无尾部扩展字段）
    caps4 = zepp_notify.NotificationCapabilities(4, False, False)
    packet = zepp_notify.build_notification(1, "FocusBreak",
                                            "Bluetooth notification test",
                                            "FocusBreak", caps4)
    check("notification packet v4", packet == expected[:-3])

    # 通知报文：v5 但无 pictures/key 支持
    caps5b = zepp_notify.NotificationCapabilities(5, False, False)
    packet = zepp_notify.build_notification(1, "FocusBreak",
                                            "Bluetooth notification test",
                                            "FocusBreak", caps5b)
    check("notification packet v5 minimal", packet == expected[:-2])

    # ICON_REQUEST 解析（对应真实抓包：10 <pkg>\0 04 5000 5000）
    icon_payload = b"\x10com.focusbreak.test\x00\x04\x50\x00\x50\x00"
    parsed = zepp_notify.parse_icon_request(icon_payload)
    check(
        "icon request parse",
        parsed == ("com.focusbreak.test", 0x04, 80, 80),
    )
    check("icon request non-request", zepp_notify.parse_icon_request(b"\x03\x00") is None)

    # ICON_REQUEST_ACK（GB ackNotificationAfterIconSent 格式）
    ack = zepp_notify.build_icon_ack("com.focusbreak.test")
    check(
        "icon ack bytes",
        ack == b"\x11com.focusbreak.test\x00\x01",
    )


def test_file_transfer_and_icon() -> None:
    # ---- TGA 图标字节级验证 ----
    icon = zepp_icon.build_test_icon(80, 80)
    check("icon total length", len(icon) == 18 + 46 + 80 * 80 * 2)
    check("icon header fields",
          icon[0] == 46 and icon[1] == 0x00 and icon[2] == 0x02)
    check("icon color map spec zero", icon[3:8] == b"\x00" * 5)
    check("icon origin zero", icon[8:12] == b"\x00" * 4)
    check("icon dimensions",
          icon[12:14] == (80).to_bytes(2, "little")
          and icon[14:16] == (80).to_bytes(2, "little"))
    check("icon bpp + descriptor", icon[16] == 16 and icon[17] == 0x20)
    check("icon tga id magic", icon[18:23] == b"SOMHP")
    check("icon tga id zero padded", icon[23:64] == b"\x00" * 41)

    # 像素：Zepp 蓝 (30,136,229) -> value=0x1C5C -> 低字节在前 5C 1C
    first_pixel = icon[64:66]
    check("icon first pixel bytes", first_pixel == b"\x5c\x1c")
    check("icon uniform pixels", icon[64:] == b"\x5c\x1c" * (80 * 80))

    # 2x2 纯红：value = 31<<11 = 0xF800 -> 00 F8
    small = zepp_icon.build_test_icon(2, 2, color=(255, 0, 0))
    check("icon red pixel bytes", small[64:66] == b"\x00\xf8")
    check("icon small length", len(small) == 18 + 46 + 8)

    # ---- CRC32（Java CRC32 == zlib.crc32）----
    check("icon crc32 zlib", (zlib.crc32(icon) & 0xFFFFFFFF) >= 0)
    data = b"123456789"  # 标准 CRC-32 校验向量
    check("crc32 known vector", (zlib.crc32(data) & 0xFFFFFFFF) == 0xCBF43926)

    # ---- TRANSFER_REQUEST ----
    req = zepp_ft.build_transfer_request(0, "u", "f", data)
    check("transfer request prefix", req[:2] == b"\x03\x00")
    check("transfer request url", req[2:3] == b"u" and req[3:4] == b"\x00")
    check("transfer request length", req[-8:-4] == (9).to_bytes(4, "little"))
    check("transfer request crc",
          req[-4:] == (zlib.crc32(data) & 0xFFFFFFFF).to_bytes(4, "little"))
    req3 = zepp_ft.build_transfer_request(0, "u", "f", data, version=3)
    check("transfer request v3 prefix", req3[:2] == b"\x03\x00")
    check("transfer request v3 tail", req3[-2:] == b"\x00\x00")

    # ---- DATA_SEND 分片 ----
    d0 = zepp_ft.build_data_send(0, 0, b"abc", True, False)
    check("data send first",
          d0 == b"\x10\x01\x00\x00" + b"\x00\x00\x00\x00"
          + (3).to_bytes(2, "little") + b"abc")
    d1 = zepp_ft.build_data_send(0, 1, b"def", False, True)
    check("data send last", d1 == b"\x10\x02\x00\x01"
          + (3).to_bytes(2, "little") + b"def")
    d2 = zepp_ft.build_data_send(0, 2, b"g", False, False)
    check("data send mid", d2 == b"\x10\x00\x00\x02"
          + (1).to_bytes(2, "little") + b"g")

    # v3 数据帧：无 session、无首块 4 字节
    v3f = zepp_ft.build_data_v3_send(0, b"abc", True, False)
    check("data v3 send first", v3f == b"\x12\x01\x00"
          + (3).to_bytes(2, "little") + b"abc")
    v3l = zepp_ft.build_data_v3_send(1, b"def", False, True)
    check("data v3 send last", v3l == b"\x12\x02\x01"
          + (3).to_bytes(2, "little") + b"def")
    check("v3 ack parse",
          zepp_ft.parse_data_v3_ack(bytes([0x13, 0x00, 0x02, 0x01])) == (0, 2, 1))
    check("v3 ack non-ack",
          zepp_ft.parse_data_v3_ack(bytes([0x11, 0x00])) is None)

    # ---- 解析往返 ----
    caps = zepp_ft.parse_capabilities_response(
        bytes([0x02, 0x01]) + (512).to_bytes(2, "little")
    )
    check("ft caps v1", caps.version == 1 and caps.chunk_size == 512)
    # T-Rex 2 真实 capabilities 响应（v3，后续能力名称列表不解析）
    real_v3 = bytes.fromhex(
        "020300200020000008007465726d696e616c0061677073006e6f74696669636174"
        "696f6e006a7361707000737469636b795f6e6f74696669636174696f6e006e6663"
        "0073706f7274006874747070726f78790001100001"
    )
    caps3 = zepp_ft.parse_capabilities_response(real_v3)
    check(
        "ft caps v3 real",
        caps3.version == 3
        and caps3.chunk_size == 8192
        and caps3.compressed_chunk_size == 8192,
    )
    tr = zepp_ft.parse_transfer_response(
        bytes([0x04, 0x00, 0x00]) + (0).to_bytes(4, "little")
    )
    check("transfer response ok", tr == (0, 0, 0))
    tr2 = zepp_ft.parse_transfer_response(
        bytes([0x04, 0x02, 0x01]) + (128).to_bytes(4, "little")
    )
    check("transfer response fields", tr2 == (2, 1, 128))
    check("data ack parse", zepp_ft.parse_data_ack(bytes([0x11, 0x00, 0x00])) == (0, 0))
    check("data ack non-ack", zepp_ft.parse_data_ack(bytes([0x10, 0x00])) is None)
    try:
        zepp_ft.parse_capabilities_response(bytes([0x02, 0x05]))
        raise AssertionError("FAILED: unsupported ft version should raise")
    except zepp_ft.FileTransferError:
        print("PASS: unsupported ft version raises FileTransferError")

    # ---- URL / filename ----
    check(
        "icon url",
        zepp_icon.icon_url("com.focusbreak.test", 80, 80)
        == "notification://logo?app_id=com.focusbreak.test"
        "&width=80&height=80&format=TGA_RGB565_GCNANOLITE",
    )
    check("icon filename",
          zepp_icon.icon_filename("com.focusbreak.test")
          == "logo_com_focusbreak_test.tga")


def main() -> None:
    test_gf2_field()
    test_curve_and_ecdh()
    test_chunked_roundtrip()
    test_auth_helpers()
    test_notify_packets()
    test_file_transfer_and_icon()
    print("\nALL LOCAL TESTS PASSED")


if __name__ == "__main__":
    main()
