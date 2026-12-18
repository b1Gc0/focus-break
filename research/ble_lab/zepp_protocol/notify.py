"""Zepp OS 通知协议 —— 忠实移植 Gadgetbridge：

- service/devices/huami/zeppos/services/ZeppOsNotificationService.java
- service/devices/huami/zeppos/services/ZeppOsServicesService.java

两条消息通道（都走 2021 chunked，endpoint 区分）：

1. 服务列表（ZeppOsServicesService，endpoint 0x0000，明文）：
   请求 [0x03]；响应 [0x04] + count(2B LE) + {endpoint(2B LE), encrypted(1B)}*count
   —— 手表自行上报每个 endpoint 是否加密（GB 用 mIsEncrypted 记录）。

2. 通知服务（ZeppOsNotificationService，endpoint 0x001e，加密与否按上报标志）：
   capabilities 请求 [0x01] -> 响应 [0x02] + version
     (version>=4: unk1(2B) unk2(1B) unk3(1B) count(2B) skip)
     (version>=5: supportsPictures(1B) supportsNotificationKey(1B))
   发送 [0x03] + id(4B LE) + 0xfa(NORMAL) + 0x00(SHOW)
     + app package\0 + title\0 + body\0 + app name\0
     + hasReply(1B)
     + [version>=5] silent(1B, 0=不静音)
     + [supportsPictures] hasPicture(1B)
     + [supportsNotificationKey] key\0

字符串均为 UTF-8、NUL 结尾；body 截断到 512（maxLength()）。
发送后无 ack/response；振动由手表自身通知设置决定（GB 不发送振动命令）。
"""

from __future__ import annotations

from dataclasses import dataclass

ENDPOINT_SERVICES = 0x0000
ENDPOINT_NOTIFICATION = 0x001E

# ZeppOsServicesService
CMD_GET_LIST = 0x03
CMD_RET_LIST = 0x04

# ZeppOsNotificationService
CMD_CAPABILITIES_REQUEST = 0x01
CMD_CAPABILITIES_RESPONSE = 0x02
CMD_SEND = 0x03
CMD_REPLY = 0x04
CMD_DISMISS = 0x05
CMD_ICON_REQUEST = 0x10
CMD_ICON_REQUEST_ACK = 0x11
CMD_PICTURE_REQUEST = 0x19

NOTIFICATION_TYPE_NORMAL = 0xFA
NOTIFICATION_SUBCMD_SHOW = 0x00
MAX_BODY_LENGTH = 512  # ZeppOsNotificationService.maxLength()


class NotifyError(Exception):
    """通知协议构造/解析错误。"""


def build_services_request() -> bytes:
    """ZeppOsServicesService.requestServices()。"""
    return bytes([CMD_GET_LIST])


def parse_services_response(payload: bytes) -> dict[int, bool]:
    """解析 CMD_RET_LIST：返回 {endpoint: encrypted}。"""
    if len(payload) < 3 or payload[0] != CMD_RET_LIST:
        raise NotifyError(
            f"invalid services response (first byte=0x{payload[0]:02x}, len={len(payload)})"
        )
    count = int.from_bytes(payload[1:3], "little")
    services: dict[int, bool] = {}
    offset = 3
    for _ in range(count):
        if len(payload) < offset + 3:
            raise NotifyError("truncated services response")
        endpoint = int.from_bytes(payload[offset:offset + 2], "little")
        services[endpoint] = payload[offset + 2] != 0
        offset += 3
    return services


def build_capabilities_request() -> bytes:
    """ZeppOsNotificationService.requestCapabilities()。"""
    return bytes([CMD_CAPABILITIES_REQUEST])


@dataclass
class NotificationCapabilities:
    version: int
    supports_pictures: bool
    supports_notification_key: bool


def parse_capabilities_response(payload: bytes) -> NotificationCapabilities:
    """解析 CMD_CAPABILITIES_RESPONSE（按 Gadgetbridge 的容错行为）。

    GB 的 handlePayload 逐字段读取，字节不足时抛 BufferUnderflowException，
    但被上层 catch：此时 version 已更新、缺失的标志保持默认 false，发送流程
    照常继续（部分手表如 T-Rex 2 的响应可能不含 version>=5 的字段）。
    这里同样：能读多少读多少，缺失字段用默认值，只有首字节异常才抛错。
    """
    if len(payload) < 1 or payload[0] != CMD_CAPABILITIES_RESPONSE:
        raise NotifyError(
            f"invalid capabilities response (first byte=0x{payload[0]:02x}, "
            f"len={len(payload)})"
        )
    version = payload[1] if len(payload) >= 2 else -1
    offset = 2
    if version >= 4:
        if len(payload) >= offset + 6:
            skip = int.from_bytes(payload[offset + 4:offset + 6], "little")
            offset += 6 + skip
        else:
            offset = len(payload)  # v4 扩展段缺失（GB：读取失败即止）
    supports_pictures = False
    supports_notification_key = False
    if version >= 5:
        if len(payload) >= offset + 1:
            supports_pictures = payload[offset] != 0
        if len(payload) >= offset + 2:
            supports_notification_key = payload[offset + 1] != 0
    return NotificationCapabilities(
        version, supports_pictures, supports_notification_key
    )


def build_notification(
    notification_id: int,
    title: str,
    body: str,
    app_name: str,
    capabilities: NotificationCapabilities,
    package: str = "com.focusbreak.test",
) -> bytes:
    """ZeppOsNotificationService.sendNotification() 的 payload（UTF-8/NUL 结尾）。"""
    if notification_id < 0 or notification_id > 0xFFFFFFFF:
        raise NotifyError("notification id must fit in uint32")

    packet = bytearray()
    packet += bytes([CMD_SEND])
    packet += notification_id.to_bytes(4, "little")
    packet += bytes([NOTIFICATION_TYPE_NORMAL, NOTIFICATION_SUBCMD_SHOW])
    packet += package.encode("utf-8") + b"\x00"
    packet += title.encode("utf-8") + b"\x00"
    packet += body.encode("utf-8")[:MAX_BODY_LENGTH] + b"\x00"
    packet += app_name.encode("utf-8") + b"\x00"
    packet += bytes([0x00])  # hasReply = false
    if capabilities.version >= 5:
        packet += bytes([0x00])  # silent = 0（不静音；是否振动由手表设置决定）
    if capabilities.supports_pictures:
        packet += bytes([0x00])  # 无图片
    if capabilities.supports_notification_key:
        packet += bytes([0x00])  # 空 key + 结束符
    return bytes(packet)


def parse_icon_request(payload: bytes) -> tuple[str, int, int, int] | None:
    """解析 0x10 图标请求：返回 (package, icon_format, width, height)，非图标请求返回 None。

    格式（GB handlePayload case ICON_REQUEST）：package\0 + format(1B)
    + width(2B LE) + height(2B LE)。
    """
    if len(payload) < 2 or payload[0] != CMD_ICON_REQUEST:
        return None
    end = payload.find(b"\x00", 1)
    if end < 0:
        return None
    package = payload[1:end].decode("utf-8", errors="replace")
    pos = end + 1
    if len(payload) < pos + 5:
        return None
    icon_format = payload[pos]
    width = int.from_bytes(payload[pos + 1:pos + 3], "little")
    height = int.from_bytes(payload[pos + 3:pos + 5], "little")
    return package, icon_format, width, height


def build_icon_ack(package: str) -> bytes:
    """ZeppOsNotificationService.ackNotificationAfterIconSent() 的 0x11 应答。

    注意：GB 在图标文件上传成功后才发送此 ack；本阶段不传输图标文件，
    仅按协议格式应答，用于验证手表是否在收到 ack 后显示通知（无图标）。
    """
    return (
        bytes([CMD_ICON_REQUEST_ACK])
        + package.encode("utf-8")
        + b"\x00"
        + b"\x01"
    )
