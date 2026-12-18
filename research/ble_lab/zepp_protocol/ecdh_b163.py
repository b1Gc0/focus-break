"""NIST B-163 (sect163r2) ECDH —— 忠实移植 Gadgetbridge ECDH_B163.java。

Gadgetbridge 的 ECDH_B163.java 是 kokke/tiny-ECDH-c 的纯 Java 移植，
只保留 B-163 曲线。本模块逐行对应其 GF(2^163) 运算与点运算：

- 私钥：24 字节小端（随机数，需 bit_length >= 82；清除 >= 162 的位）
- 公钥：48 字节 = x(24B LE) || y(24B LE)
- 曲线：y^2 + xy = x^3 + a*x^2 + b，a=1（NIST B-163）
- 归约多项式：x^163 + x^7 + x^6 + x^3 + 1

公开 API 与 Java 一一对应：
- generate_public_key(private_key) -> 48B 公钥或 None（私钥过小）
- generate_shared_secret(private_key, remote_public) -> 48B 共享点或 None（公钥非法）
"""

from __future__ import annotations

CURVE_DEGREE = 163
ECC_PRIVATE_KEY_SIZE = 24
ECC_PUBLIC_KEY_SIZE = 48

# 小端 32 位字 {0x000000c9, 0, 0, 0, 0, 0x00000008}
POLYNOMIAL = 0x0800000000000000000000000000000000000000C9
# {0x4a3205fd, 0x512f7874, 0x1481eb10, 0xb8c953ca, 0x0a601907, 0x00000002}
COEFF_B = 0x020A601907B8C953CA1481EB10512F78744A3205FD
# {0xe8343e36, 0xd4994637, 0xa0991168, 0x86a2d57e, 0xf0eba162, 0x00000003}
BASE_X = 0x03F0EBA16286A2D57EA0991168D4994637E8343E36
# {0x797324f1, 0xb11c5c0c, 0xa2cdd545, 0x71a0094f, 0xd51fbc6c, 0x00000000}
BASE_Y = 0x00D51FBC6C71A0094FA2CDD545B11C5C0C797324F1
# {0xa4234c33, 0x77e70c12, 0x000292fe, 0, 0, 0x00000004}
BASE_ORDER = 0x4000000000000000000000000292FE77E70C12A4234C33

# Java: 清除 [degree(base_order)-1, 191] 的位 -> 标量 < 2^162
_SCALAR_MASK = (1 << (BASE_ORDER.bit_length() - 1)) - 1


def _gf_mul(x: int, y: int) -> int:
    """GF(2^163) 乘法（对应 gf2field_mul：Russian peasant + 归约）。"""
    result = 0
    tmp = x
    while y:
        if y & 1:
            result ^= tmp
        y >>= 1
        tmp <<= 1
        if tmp & (1 << CURVE_DEGREE):
            tmp ^= POLYNOMIAL
    return result


def _gf_inv(x: int) -> int:
    """GF(2^163) 求逆（对应 gf2field_inv：扩展二进制欧几里得）。"""
    u, v = x, POLYNOMIAL
    g, z = 0, 1
    while u != 1:
        i = u.bit_length() - v.bit_length()
        if i < 0:
            u, v = v, u
            g, z = z, g
            i = -i
        u ^= v << i
        z ^= g << i
    return z


def _point_double(x: int, y: int) -> tuple[int, int]:
    """仿射坐标二倍点（对应 gf2point_double，a=1）。"""
    if x == 0:
        return 0, 0
    l = _gf_mul(_gf_inv(x), y) ^ x  # λ = y/x + x
    y_sq = _gf_mul(x, x)
    x3 = _gf_mul(l, l) ^ l ^ 1  # x3 = λ^2 + λ + 1
    return x3, y_sq ^ _gf_mul(l ^ 1, x3)


def _point_add(x1: int, y1: int, x2: int, y2: int) -> tuple[int, int]:
    """仿射坐标点加（对应 gf2point_add）。"""
    if x2 == 0 and y2 == 0:
        return x1, y1
    if x1 == 0 and y1 == 0:
        return x2, y2
    if x1 == x2:
        if y1 == y2:
            return _point_double(x1, y1)
        return 0, 0
    a = y1 ^ y2
    b = x1 ^ x2
    c = _gf_mul(a, _gf_inv(b))  # λ = (y1+y2)/(x1+x2)
    d = _gf_mul(c, c) ^ c ^ b ^ 1  # x3 = λ^2 + λ + x1 + x2 + 1
    x3 = x1 ^ d
    return d, y1 ^ _gf_mul(x3, c) ^ d  # y3 = y1 + x3*λ + x3


def _point_mul(x: int, y: int, scalar: int) -> tuple[int, int]:
    """double-and-add 点乘（对应 gf2point_mul）。"""
    tx, ty = 0, 0
    for i in range(scalar.bit_length() - 1, -1, -1):
        tx, ty = _point_double(tx, ty)
        if (scalar >> i) & 1:
            tx, ty = _point_add(tx, ty, x, y)
    return tx, ty


def is_on_curve(x: int, y: int) -> bool:
    """校验 y^2 + x*y = x^3 + a*x^2 + b（对应 gf2point_on_curve）。"""
    if x == 0 and y == 0:
        return False
    lhs = _gf_mul(y, y) ^ _gf_mul(_gf_mul(x, x), x) ^ _gf_mul(x, x) ^ COEFF_B
    return lhs == _gf_mul(x, y)


def generate_public_key(private_key: bytes) -> bytes | None:
    """对应 ECDH_B163.ecdh_generate_public()。私钥过小(<82 bit)返回 None。"""
    if len(private_key) != ECC_PRIVATE_KEY_SIZE:
        raise ValueError(f"private key must be {ECC_PRIVATE_KEY_SIZE} bytes")
    scalar = int.from_bytes(private_key, "little")
    if scalar.bit_length() < CURVE_DEGREE // 2:
        return None
    scalar &= _SCALAR_MASK
    x, y = _point_mul(BASE_X, BASE_Y, scalar)
    return x.to_bytes(ECC_PRIVATE_KEY_SIZE, "little") + y.to_bytes(
        ECC_PRIVATE_KEY_SIZE, "little"
    )


def generate_shared_secret(private_key: bytes, remote_public: bytes) -> bytes | None:
    """对应 ECDH_B163.ecdh_generate_shared()。对方公钥非法返回 None。"""
    if len(private_key) != ECC_PRIVATE_KEY_SIZE:
        raise ValueError(f"private key must be {ECC_PRIVATE_KEY_SIZE} bytes")
    if len(remote_public) != ECC_PUBLIC_KEY_SIZE:
        raise ValueError(f"remote public key must be {ECC_PUBLIC_KEY_SIZE} bytes")
    rx = int.from_bytes(remote_public[:ECC_PRIVATE_KEY_SIZE], "little")
    ry = int.from_bytes(remote_public[ECC_PRIVATE_KEY_SIZE:], "little")
    if (rx == 0 and ry == 0) or not is_on_curve(rx, ry):
        return None
    scalar = int.from_bytes(private_key, "little") & _SCALAR_MASK
    x, y = _point_mul(rx, ry, scalar)
    return x.to_bytes(ECC_PRIVATE_KEY_SIZE, "little") + y.to_bytes(
        ECC_PRIVATE_KEY_SIZE, "little"
    )
