"""Zepp OS 2021 chunked 协议 —— 忠实移植 Gadgetbridge：

- Huami2021ChunkedEncoder.java
- Huami2021ChunkedDecoder.java
- HuamiService.UUID_CHARACTERISTIC_CHUNKEDTRANSFER_2021_READ/WRITE

帧格式（2021 / force2021Protocol=true，即 T-Rex 2 使用扩展头）：

    TX/RX chunk: [0]=0x03 [1]=flags [2]=0x00(扩展头) [3]=handle [4]=count
                 首块追加: [5..8]=payload 总长度(LE) [9..10]=endpoint type(LE)

flags: 0x01=首块 0x02=末块 0x04=需要 ack 0x08=加密
       （编码器末块总是置 0x06 = 末块+需要ack）

加密（仅会话建立后用于普通数据，认证本身不加密）：
    message_key[i] = session_key[i] ^ handle
    明文 = payload + seq(4B LE) + CRC32(payload+seq)(4B LE)，补齐到 16 的倍数，
    AES-128-ECB/NoPadding 加密。

ACK 帧: [0]=0x04 [1]=0x00 [2]=handle [3]=0x01 [4]=count（写入 2021 READ 特征，
        Gadgetbridge HuamiSupport.sendChunkedAck()）。
"""

from __future__ import annotations

import zlib

from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

# Gadgetbridge HuamiService：2021 chunked transfer characteristic
WRITE_CHARACTERISTIC_UUID = "00000016-0000-3512-2118-0009af100700"
READ_CHARACTERISTIC_UUID = "00000017-0000-3512-2118-0009af100700"

# Gadgetbridge Huami2021Service endpoints
ENDPOINT_AUTH = 0x0082

_MAGIC = 0x03
_FLAG_FIRST = 0x01
_FLAG_LAST = 0x02
_FLAG_ACK = 0x04
_FLAG_ENCRYPTED = 0x08


class ChunkedError(Exception):
    """2021 chunked 协议解析/编码错误。"""


def _aes_ecb(data: bytes, key: bytes) -> bytes:
    encryptor = Cipher(algorithms.AES(key), modes.ECB()).encryptor()
    return encryptor.update(data) + encryptor.finalize()


def _aes_ecb_decrypt(data: bytes, key: bytes) -> bytes:
    decryptor = Cipher(algorithms.AES(key), modes.ECB()).decryptor()
    return decryptor.update(data) + decryptor.finalize()


class Chunked2021Encoder:
    """对应 Gadgetbridge Huami2021ChunkedEncoder。

    extended_header=True 表示 T-Rex 2 使用的 2021 扩展头（force2021Protocol）。
    encode() 返回一个完整消息分片后的若干 chunk（不含 MTU 的 ATT 开销）。
    """

    def __init__(self, mtu: int = 23, extended_header: bool = True) -> None:
        self.mtu = mtu
        self.extended_header = extended_header
        self._write_handle = 0
        self._sequence = 0
        self._session_key: bytes | None = None

    def set_encryption(self, sequence_number: int, session_key: bytes) -> None:
        """对应 Huami2021ChunkedEncoder.setEncryptionParameters()。"""
        self._sequence = sequence_number
        self._session_key = session_key

    def encode(self, type_: int, data: bytes, encrypt: bool = False) -> list[bytes]:
        """把一条消息编码为 1..N 个 chunk（对应 write()）。handle 每次自增。"""
        if encrypt and self._session_key is None:
            raise ChunkedError("cannot encrypt without a shared session key")

        self._write_handle = (self._write_handle + 1) & 0xFF
        write_handle = self._write_handle
        length = len(data)
        remaining = length
        count = 0
        header_size = 10 + (1 if self.extended_header else 0)

        if encrypt:
            message_key = bytes(b ^ write_handle for b in self._session_key)
            sequence_le = self._sequence.to_bytes(4, "little")
            self._sequence = (self._sequence + 1) & 0xFFFFFFFF
            crc = zlib.crc32(data + sequence_le) & 0xFFFFFFFF
            plaintext = data + sequence_le + crc.to_bytes(4, "little")
            plaintext += b"\x00" * ((-len(plaintext)) % 16)
            data = _aes_ecb(plaintext, message_key)
            remaining = len(data)

        chunks: list[bytes] = []
        while remaining > 0:
            max_chunk_length = self.mtu - 3 - header_size
            if max_chunk_length <= 0:
                raise ChunkedError(f"MTU too small for chunked header: {self.mtu}")
            copy_bytes = min(remaining, max_chunk_length)

            flags = (0x08 if encrypt else 0) | (0x01 if count == 0 else 0)
            header = bytearray(5 if self.extended_header else 4)
            header[0] = _MAGIC
            header[1] = flags
            if self.extended_header:
                header[2] = 0x00
                header[3] = write_handle
                header[4] = count
            else:
                header[2] = write_handle
                header[3] = count
            if count == 0:
                header += length.to_bytes(4, "little")
                header += (type_ & 0xFFFF).to_bytes(2, "little")
            if remaining <= max_chunk_length:
                header[1] |= _FLAG_LAST | _FLAG_ACK  # 0x06，与 GB 一致

            start = len(data) - remaining  # GB: System.arraycopy(data, data.length - remaining, ...)
            chunks.append(bytes(header) + data[start:start + copy_bytes])
            remaining -= copy_bytes
            header_size = 5 if self.extended_header else 4
            count += 1
        return chunks


class Chunked2021Decoder:
    """对应 Gadgetbridge Huami2021ChunkedDecoder。

    feed() 喂入一个 RX chunk；消息完整时返回 (needs_ack, endpoint_type, payload)，
    否则返回 None。handle 不匹配的帧按 GB 行为忽略；非法帧抛 ChunkedError。
    """

    def __init__(self, extended_header: bool = True) -> None:
        self.extended_header = extended_header
        self._handle: int | None = None
        self._type = 0
        self._length = 0
        self._allocated = 0
        self._buffer = bytearray()
        self.last_handle = 0
        self.last_count = 0
        self._session_key: bytes | None = None

    def set_encryption(self, session_key: bytes) -> None:
        """对应 Huami2021ChunkedDecoder.setEncryptionParameters()。"""
        self._session_key = session_key

    def feed(self, frame: bytes) -> tuple[bool, int, bytes] | None:
        if len(frame) < 2 or frame[0] != _MAGIC:
            raise ChunkedError(
                f"not a chunked frame (first byte=0x{frame[0]:02x} len={len(frame)})"
            )
        flags = frame[1]
        encrypted = bool(flags & _FLAG_ENCRYPTED)
        first = bool(flags & _FLAG_FIRST)
        last = bool(flags & _FLAG_LAST)
        needs_ack = bool(flags & _FLAG_ACK)

        index = 2
        if self.extended_header:
            index += 1  # 跳过扩展头字节（GB: force2021Protocol）
        if len(frame) < index + 2:
            raise ChunkedError("truncated chunked header")
        handle = frame[index]
        index += 1
        if self._handle is not None and handle != self._handle:
            # GB: "ignoring handle X, expected Y" —— 忽略不属于当前消息的帧
            return None
        self.last_handle = handle
        self.last_count = frame[index]
        index += 1

        if first:
            if len(frame) < index + 6:
                raise ChunkedError("truncated first chunk header")
            self._length = int.from_bytes(frame[index:index + 4], "little")
            index += 4
            self._type = int.from_bytes(frame[index:index + 2], "little")
            index += 2
            self._allocated = self._length
            if encrypted:
                self._allocated = ((self._length + 8 + 15) // 16) * 16
            self._buffer = bytearray()
            self._handle = handle

        chunk = frame[index:]
        if len(self._buffer) + len(chunk) > self._allocated:
            raise ChunkedError("chunked payload exceeds declared length")
        self._buffer += chunk

        if not last:
            return None

        payload = bytes(self._buffer)
        if encrypted:
            if self._session_key is None:
                raise ChunkedError("encrypted frame received, but no session key set")
            message_key = bytes(b ^ handle for b in self._session_key)
            payload = _aes_ecb_decrypt(payload, message_key)
            payload = payload[: self._length]

        message_type = self._type
        self._handle = None
        self._type = 0
        return needs_ack, message_type, payload


def build_ack_frame(handle: int, count: int) -> bytes:
    """Gadgetbridge HuamiSupport.sendChunkedAck() 的 5 字节 ack。"""
    return bytes([0x04, 0x00, handle & 0xFF, 0x01, count & 0xFF])


def parse_ack_frame(frame: bytes) -> tuple[int, int] | None:
    """解析设备发来的 0x04 ack 帧（GB: handleChunked case 0x04），否则返回 None。"""
    if len(frame) >= 5 and frame[0] == 0x04 and frame[1] == 0x00:
        return frame[2], frame[4]
    return None
