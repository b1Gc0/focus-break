"""通知测试图标生成 —— 忠实移植 Gadgetbridge：

- BitmapUtil.convertToTgaRGB565()：TGA 头与像素布局
- ZeppOsNotificationService.BitmapFormat.TGA_RGB565_GCNANOLITE("SOMHP")

格式：uncompressed true-color TGA，16bpp RGB565：
  18 字节头：idLength=46, colorMapType=0, imageType=2, colorMapSpec=0,
  x/y origin=0, width(LE), height(LE), bpp=16, descriptor=0x20(顶部起始)
  + 46 字节 TGA ID（前 5 字节 "SOMHP"，手表要求此 ID）
  + 像素数据 width*height*2 字节，每像素 RGB565 低字节在前
    （Android RGB_565 内存序 == TGA BGR565 字节序）

总长 = 18 + 46 + w*h*2；CRC32 用 zlib.crc32（与 Java CRC32 一致）。
"""

from __future__ import annotations

TGA_HEADER_SIZE = 18
TGA_ID_SIZE = 46
TGA_ID_MAGIC = b"SOMHP"  # BitmapFormat.TGA_RGB565_GCNANOLITE.getTgaId()

# 固定测试图标：Zepp 蓝 (30, 136, 229)
ICON_COLOR = (30, 136, 229)


def rgb565_pixel(r: int, g: int, b: int) -> bytes:
    """单像素 2 字节：value = R<<11 | G<<5 | B（R/G/B 取高 5/6/5 位），小端。"""
    value = ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)
    return value.to_bytes(2, "little")


def build_test_icon(
    width: int, height: int, color: tuple[int, int, int] = ICON_COLOR
) -> bytes:
    """生成纯色 TGA RGB565 图标（对应 GB convertToTgaRGB565 + 46B "SOMHP" ID）。"""
    header = (
        bytes([TGA_ID_SIZE, 0x00, 0x02])
        + b"\x00" * 5  # color map spec
        + b"\x00\x00\x00\x00"  # x/y origin
        + width.to_bytes(2, "little")
        + height.to_bytes(2, "little")
        + bytes([16, 0x20])
    )
    assert len(header) == TGA_HEADER_SIZE
    tga_id = TGA_ID_MAGIC + b"\x00" * (TGA_ID_SIZE - len(TGA_ID_MAGIC))
    pixel = rgb565_pixel(*color)
    pixels = pixel * (width * height)
    return header + tga_id + pixels


def icon_url(package: str, width: int, height: int) -> str:
    """GB sendIconForPackage() 的 notification://logo URL。"""
    return (
        f"notification://logo?app_id={package}&width={width}"
        f"&height={height}&format=TGA_RGB565_GCNANOLITE"
    )


def icon_filename(package: str) -> str:
    """GB sendIconForPackage() 的 logo_<package 点转下划线>.tga。"""
    return f"logo_{package.replace('.', '_')}.tga"
