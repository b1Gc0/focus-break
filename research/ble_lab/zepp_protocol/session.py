"""Zepp OS 2021 认证会话复用层。

从 ble_lab/03_auth.py 提取的认证编排（连接、查找 2021 特征、订阅通知、
认证握手），供 03_auth.py 与 04_notify.py 共用，避免重复实现认证。
逻辑与 Gadgetbridge InitOperation2021.java 一致。
"""

from __future__ import annotations

import asyncio
import logging
import os
from dataclasses import dataclass

from bleak import BleakClient, BleakError

from .auth import (
    AUTH_FAIL,
    CMD_SEND_ENCRYPTED_RANDOM,
    ENDPOINT_AUTH,
    RESPONSE,
    SUCCESS,
    build_pubkey_command,
    build_random_command,
    derive_session_key,
    encrypted_sequence_number,
)
from .chunked2021 import (
    READ_CHARACTERISTIC_UUID,
    WRITE_CHARACTERISTIC_UUID,
    Chunked2021Decoder,
    Chunked2021Encoder,
    ChunkedError,
    build_ack_frame,
    parse_ack_frame,
)
from .ecdh_b163 import (
    ECC_PRIVATE_KEY_SIZE,
    generate_public_key,
    generate_shared_secret,
)

CONNECT_TIMEOUT_SECONDS = 15.0
AUTH_RESPONSE_TIMEOUT_SECONDS = 10.0


class ZeppAuthError(Exception):
    """认证会话失败（连接、特征查找、订阅、握手等）。"""


@dataclass
class AuthenticatedSession:
    """认证成功后的会话：包含加密参数与 2021 通道收发能力。"""

    client: BleakClient
    encoder: Chunked2021Encoder
    decoder: Chunked2021Decoder
    session_key: bytes
    _queue: asyncio.Queue[bytes]
    _log: logging.Logger

    async def next_payload(self, timeout: float) -> tuple[bool, int, bytes]:
        """等待并重组下一条完整 chunked 消息，返回 (needs_ack, type, payload)。"""
        return await _next_payload(self.client, self.decoder, self._queue,
                                   self._log, timeout)

    async def write_chunked(self, endpoint: int, data: bytes, encrypt: bool) -> None:
        """按 2021 chunked 协议编码并写入 write characteristic。"""
        chunks = self.encoder.encode(endpoint, data, encrypt=encrypt)
        for chunk in chunks:
            await self.client.write_gatt_char(
                WRITE_CHARACTERISTIC_UUID, chunk, response=False
            )
        self._log.info("TX endpoint=0x%04x len=%d chunks=%d encrypt=%s",
                       endpoint, len(data), len(chunks), encrypt)

    async def close(self) -> None:
        if self.client.is_connected:
            try:
                await self.client.disconnect()
            except Exception as exc:  # noqa: BLE001
                self._log.warning("disconnect failed: %s: %s",
                                  type(exc).__name__, exc)

    async def start_extra_notify(
        self, characteristic_uuid: str
    ) -> asyncio.Queue[bytes]:
        """为附加 characteristic（如 0x0023 v3 文件传输）开启通知，返回其帧队列。

        该通道的帧不经过 chunked2021 解码，由调用方直接解析。
        """
        queue: asyncio.Queue[bytes] = asyncio.Queue()

        def _on_notification(_sender, data: bytearray) -> None:
            queue.put_nowait(bytes(data))

        await self.client.start_notify(characteristic_uuid, _on_notification)
        self._log.info("RX notification enabled on %s", characteristic_uuid)
        return queue


async def _next_payload(
    client: BleakClient,
    decoder: Chunked2021Decoder,
    queue: asyncio.Queue[bytes],
    log: logging.Logger,
    timeout: float,
) -> tuple[bool, int, bytes]:
    """从通知队列取帧并重组；0x04 ack 帧直接记录；解码错误记录后继续。"""
    while True:
        frame = await asyncio.wait_for(queue.get(), timeout)
        ack = parse_ack_frame(frame)
        if ack is not None:
            log.info("RX chunked ack from device: handle=0x%02x count=%d", *ack)
            continue
        try:
            result = decoder.feed(frame)
        except ChunkedError as exc:
            log.warning("protocol decode failure: %s", exc)
            log.warning("raw frame: %s", frame.hex())
            continue
        if result is None:
            log.debug("partial chunk reassembled (handle=0x%02x)",
                      decoder.last_handle)
            continue
        needs_ack, type_, payload = result
        if needs_ack:
            ack_frame = build_ack_frame(decoder.last_handle, decoder.last_count)
            await client.write_gatt_char(
                READ_CHARACTERISTIC_UUID, ack_frame, response=False
            )
            log.info("TX chunked ack: %s", ack_frame.hex())
        return needs_ack, type_, payload


async def _wait_auth_payload(
    client: BleakClient,
    decoder: Chunked2021Decoder,
    queue: asyncio.Queue[bytes],
    log: logging.Logger,
    timeout: float,
) -> bytes:
    """等待 endpoint=0x0082 的载荷；其他 endpoint 视为意外包，记录后继续等。"""
    while True:
        _, type_, payload = await _next_payload(client, decoder, queue, log, timeout)
        if type_ == ENDPOINT_AUTH:
            return payload
        log.warning("unexpected packet: endpoint=0x%04x payload=%s (ignored)",
                    type_, payload.hex())


async def _perform_auth_handshake(
    client: BleakClient,
    encoder: Chunked2021Encoder,
    decoder: Chunked2021Decoder,
    queue: asyncio.Queue[bytes],
    auth_key: bytes,
    log: logging.Logger,
    timeout: float,
) -> tuple[bytes, int]:
    """认证握手（对应 InitOperation2021.doPerform/handle2021Payload）。

    返回 (session_key, encrypted_sequence_number)。两者均不写入日志。
    """
    # 生成 B-163 密钥对（EC 私钥是临时会话密钥，不写入日志）
    while True:
        private_key = os.urandom(ECC_PRIVATE_KEY_SIZE)
        public_key = generate_public_key(private_key)
        if public_key is not None:
            break

    # 步骤 1：发送公钥（公开数据，可记录）
    command1 = build_pubkey_command(public_key)
    log.info("TX auth command 1 (send public key): %s", command1.hex())
    chunks = encoder.encode(ENDPOINT_AUTH, command1, encrypt=False)
    for chunk in chunks:
        await client.write_gatt_char(WRITE_CHARACTERISTIC_UUID, chunk,
                                     response=False)
    log.info("TX sent (%d chunks)", len(chunks))

    # 步骤 2：等待手表公钥 + 随机数
    challenge = await _wait_auth_payload(client, decoder, queue, log, timeout)
    log.info("RX auth challenge: %s", challenge.hex())
    if not (
        len(challenge) == 67
        and challenge[0] == RESPONSE
        and challenge[1] == 0x04
        and challenge[2] == SUCCESS
    ):
        raise ZeppAuthError(f"unexpected auth challenge payload (len={len(challenge)})")

    remote_random = challenge[3:19]
    remote_public = challenge[19:67]
    shared_ec = generate_shared_secret(private_key, remote_public)
    if shared_ec is None:
        raise ZeppAuthError("remote public key failed ECDH validation (not on curve)")

    session_key = derive_session_key(shared_ec, auth_key)  # 不进日志
    sequence = encrypted_sequence_number(shared_ec)
    encoder.set_encryption(sequence, session_key)
    decoder.set_encryption(session_key)

    # 步骤 3：发送双重加密随机数（含密钥派生数据，日志脱敏）
    command2 = build_random_command(remote_random, auth_key, session_key)
    log.info("TX auth command 2 (encrypted random): %s",
             command2[:1].hex() + f"..REDACTED({len(command2) - 1}B)..")
    chunks = encoder.encode(ENDPOINT_AUTH, command2, encrypt=False)
    for chunk in chunks:
        await client.write_gatt_char(WRITE_CHARACTERISTIC_UUID, chunk,
                                     response=False)
    log.info("TX sent (%d chunks)", len(chunks))

    # 步骤 4：等待认证结果
    result = await _wait_auth_payload(client, decoder, queue, log, timeout)
    log.info("RX auth result: %s", result.hex())
    if (
        len(result) >= 3
        and result[0] == RESPONSE
        and result[1] == CMD_SEND_ENCRYPTED_RANDOM
        and result[2] == SUCCESS
    ):
        return session_key, sequence
    if (
        len(result) >= 3
        and result[0] == RESPONSE
        and result[1] == CMD_SEND_ENCRYPTED_RANDOM
        and result[2] == AUTH_FAIL
    ):
        raise ZeppAuthError("authentication rejected by device (0x25), check auth key")
    raise ZeppAuthError("unexpected auth response payload")


async def open_authenticated_session(
    address: str,
    auth_key: bytes,
    log: logging.Logger,
    connect_timeout: float = CONNECT_TIMEOUT_SECONDS,
    auth_timeout: float = AUTH_RESPONSE_TIMEOUT_SECONDS,
) -> AuthenticatedSession:
    """连接 -> 查找 2021 特征 -> 订阅通知 -> 认证握手。

    任一环节失败抛 ZeppAuthError（内部已尽力断开）。
    """
    client = BleakClient(address, timeout=connect_timeout)
    try:
        await client.connect()
    except (BleakError, OSError, asyncio.TimeoutError) as exc:
        raise ZeppAuthError(
            f"BLE connection failure: {type(exc).__name__}: {exc}；"
            "排查：1) T-Rex 2 使用可解析随机地址会变化，请用 01_scan.py 取最新"
            " address；2) 手机 Zepp 占用连接时可临时关闭手机蓝牙；"
            "3) 手表是否在范围内且已开机。"
        ) from exc
    if not client.is_connected:
        raise ZeppAuthError("BLE connection failure: is_connected() returned False")
    log.info("BLE connected")

    mtu = max(client.mtu_size, 23)
    log.info("MTU=%d", mtu)
    encoder = Chunked2021Encoder(mtu=mtu, extended_header=True)
    decoder = Chunked2021Decoder(extended_header=True)

    write_char = None
    read_char = None
    for service in client.services:
        for char in service.characteristics:
            if char.uuid.lower() == WRITE_CHARACTERISTIC_UUID.lower():
                write_char = char
            elif char.uuid.lower() == READ_CHARACTERISTIC_UUID.lower():
                read_char = char
    if write_char is None or read_char is None:
        raise ZeppAuthError("2021 characteristic not found (00000016/00000017)")
    log.info("2021 characteristics found")

    queue: asyncio.Queue[bytes] = asyncio.Queue()

    def _on_notification(_sender, data: bytearray) -> None:
        queue.put_nowait(bytes(data))

    try:
        await client.start_notify(READ_CHARACTERISTIC_UUID, _on_notification)
    except Exception as exc:  # noqa: BLE001
        raise ZeppAuthError(
            f"notification subscription failure: {type(exc).__name__}: {exc}"
        ) from exc
    log.info("RX notification enabled")

    log.info("authentication started")
    try:
        session_key, sequence = await _perform_auth_handshake(
            client, encoder, decoder, queue, auth_key, log, auth_timeout
        )
    except asyncio.TimeoutError:
        raise ZeppAuthError(
            f"authentication timeout (no response within {auth_timeout:.0f}s)"
        ) from None
    except BleakError as exc:
        raise ZeppAuthError(
            f"BLE error during authentication: {type(exc).__name__}: {exc}"
        ) from exc
    except ChunkedError as exc:
        raise ZeppAuthError(f"protocol decode failure: {exc}") from exc

    return AuthenticatedSession(
        client=client,
        encoder=encoder,
        decoder=decoder,
        session_key=session_key,
        _queue=queue,
        _log=log,
    )
