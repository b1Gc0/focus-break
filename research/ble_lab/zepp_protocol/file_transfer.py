"""Zepp OS 文件传输（v1/v2/v3 最小实现）—— 忠实移植 Gadgetbridge
ZeppOsFileTransferService.java。

本模块只支持通知图标的单会话上传，不做通用文件传输。

协议（endpoint 0x000d，加密标志以服务列表上报为准）：

1. capabilities 请求 [0x01]
   -> 响应 [0x02] + version(1B) + chunkSize(2B LE) [+ v3: compressedChunkSize(4B LE)]
2. TRANSFER_REQUEST [0x03] + session(1B) + url\0 + filename\0
   + length(4B LE) + crc32(4B LE)
   -> TRANSFER_RESPONSE [0x04] + session + status(1B) + existingProgress(4B LE)
3. v1/v2 每块 DATA_SEND [0x10] + flags(1B) + session + index(1B)
   + [首块: 00 00 00 00] + size(2B LE) + data
   flags: 0x01=首块 0x02=末块
   -> DATA_ACK [0x11] + session + status(1B)
   v3 每块 DATA_V3_SEND [0x12] + flags(1B) + index(1B) + size(2B LE) + data，
   直接分片写入 0x0023 characteristic（不经 chunked2021，无 session 字段）
   -> DATA_V3_ACK [0x13] + status(1B) + chunkIndex(1B) + unk1(1B)
4. 一发一等；全部块 ACK 后由调用方发送通知服务的最终 ACK（0x11）。

chunkSize 取手表上报值；chunked2021 encoder 会按 MTU 自动分片。
"""

from __future__ import annotations

import zlib
from dataclasses import dataclass

ENDPOINT_FILE_TRANSFER = 0x000D
# HuamiService.UUID_CHARACTERISTIC_ZEPP_OS_FILE_TRANSFER_V3
CHARACTERISTIC_FILE_TRANSFER_V3 = "00000023-0000-3512-2118-0009af100700"

CMD_CAPABILITIES_REQUEST = 0x01
CMD_CAPABILITIES_RESPONSE = 0x02
CMD_TRANSFER_REQUEST = 0x03
CMD_TRANSFER_RESPONSE = 0x04
CMD_DATA_SEND = 0x10
CMD_DATA_ACK = 0x11
CMD_DATA_V3_SEND = 0x12
CMD_DATA_V3_ACK = 0x13

FLAG_FIRST_CHUNK = 0x01
FLAG_LAST_CHUNK = 0x02


class FileTransferError(Exception):
    """文件传输协议构造/解析错误。"""


@dataclass
class FileTransferCapabilities:
    version: int
    chunk_size: int
    compressed_chunk_size: int | None = None


def build_capabilities_request() -> bytes:
    """ZeppOsFileTransferService.requestCapability()。"""
    return bytes([CMD_CAPABILITIES_REQUEST])


def parse_capabilities_response(payload: bytes) -> FileTransferCapabilities:
    """解析 [0x02] version chunkSize(2B LE) [v3: compressedChunkSize(4B LE)]。

    v3 后续的能力名称列表（GB "TODO parse the rest for v3"）不解析。
    """
    if len(payload) < 4 or payload[0] != CMD_CAPABILITIES_RESPONSE:
        raise FileTransferError(
            f"invalid file transfer capabilities response "
            f"(first byte=0x{payload[0]:02x}, len={len(payload)})"
        )
    version = payload[1]
    chunk_size = int.from_bytes(payload[2:4], "little")
    if version not in (1, 2, 3):
        raise FileTransferError(f"unsupported file transfer version: {version}")
    compressed_chunk_size = None
    if version == 3:
        if len(payload) < 8:
            raise FileTransferError("truncated file transfer capabilities (v3)")
        compressed_chunk_size = int.from_bytes(payload[4:8], "little")
    return FileTransferCapabilities(version, chunk_size, compressed_chunk_size)


def build_transfer_request(
    session: int, url: str, filename: str, data: bytes, version: int = 1
) -> bytes:
    """ZeppOsFileTransferService.sendFile() 的 TRANSFER_REQUEST。"""
    if session < 0 or session > 0xFF:
        raise FileTransferError("session must fit in one byte")
    crc32 = zlib.crc32(data) & 0xFFFFFFFF
    request = (
        bytes([CMD_TRANSFER_REQUEST, session])
        + url.encode("utf-8") + b"\x00"
        + filename.encode("utf-8") + b"\x00"
        + len(data).to_bytes(4, "little")
        + crc32.to_bytes(4, "little")
    )
    if version == 3:
        # GB: 压缩标志(0=不压缩) + 结尾 0；compress=true 时还会追加 compressedChunkSize
        request += bytes([0x00, 0x00])
    return request


def parse_transfer_response(payload: bytes) -> tuple[int, int, int]:
    """解析 [0x04] session status existingProgress(4B LE)，返回三元组。"""
    if len(payload) < 7 or payload[0] != CMD_TRANSFER_RESPONSE:
        raise FileTransferError(
            f"invalid transfer response (first byte=0x{payload[0]:02x}, "
            f"len={len(payload)})"
        )
    session = payload[1]
    status = payload[2]
    existing_progress = int.from_bytes(payload[3:7], "little")
    return session, status, existing_progress


def build_data_send(
    session: int, index: int, data: bytes, first: bool, last: bool
) -> bytes:
    """ZeppOsFileTransferService.writeChunkV1() 的 DATA_SEND 包。"""
    if len(data) > 0xFFFF:
        raise FileTransferError("data chunk exceeds uint16 size")
    flags = 0
    if first:
        flags |= FLAG_FIRST_CHUNK
    if last:
        flags |= FLAG_LAST_CHUNK
    packet = bytearray([CMD_DATA_SEND, flags, session & 0xFF, index & 0xFF])
    if first:
        packet += b"\x00\x00\x00\x00"  # GB: 首块 4 字节未知字段
    packet += len(data).to_bytes(2, "little")
    packet += data
    return bytes(packet)


def build_data_v3_send(
    index: int, data: bytes, first: bool, last: bool
) -> bytes:
    """ZeppOsFileTransferService.writeChunkV3() 的 DATA_V3_SEND 帧。

    v3 无 session 字段、无首块 4 字节；帧随 0x0023 characteristic 直接发送。
    """
    if len(data) > 0xFFFF:
        raise FileTransferError("data chunk exceeds uint16 size")
    flags = 0
    if first:
        flags |= FLAG_FIRST_CHUNK
    if last:
        flags |= FLAG_LAST_CHUNK
    return (
        bytes([CMD_DATA_V3_SEND, flags, index & 0xFF])
        + len(data).to_bytes(2, "little")
        + data
    )


def parse_data_ack(payload: bytes) -> tuple[int, int] | None:
    """解析 [0x11] session status；非 DATA_ACK 返回 None。"""
    if len(payload) < 3 or payload[0] != CMD_DATA_ACK:
        return None
    return payload[1], payload[2]


def parse_data_v3_ack(payload: bytes) -> tuple[int, int, int] | None:
    """解析 [0x13] status chunkIndex unk1；非 v3 ack 返回 None。"""
    if len(payload) < 4 or payload[0] != CMD_DATA_V3_ACK:
        return None
    return payload[1], payload[2], payload[3]
