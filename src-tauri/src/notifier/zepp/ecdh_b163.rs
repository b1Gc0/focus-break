//! NIST B-163 (sect163r2) ECDH ported faithfully from Gadgetbridge `ECDH_B163.java`.
//!
//! Curve: y^2 + x*y = x^3 + x^2 + b over GF(2^163), reduction polynomial x^163 + x^7 + x^6 + x^3 + 1.

pub const CURVE_DEGREE: usize = 163;
pub const ECC_PRIVATE_KEY_SIZE: usize = 24;
pub const ECC_PUBLIC_KEY_SIZE: usize = 48;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct U192([u64; 3]);

impl U192 {
    const ZERO: Self = Self([0, 0, 0]);
    const ONE: Self = Self([1, 0, 0]);

    const fn from_words(w0: u64, w1: u64, w2: u64) -> Self {
        Self([w0, w1, w2])
    }

    fn from_le_bytes_24(bytes: &[u8]) -> Self {
        let mut buf = [0u8; 24];
        buf.copy_from_slice(&bytes[..24]);
        Self([
            u64::from_le_bytes(buf[0..8].try_into().unwrap_or([0; 8])),
            u64::from_le_bytes(buf[8..16].try_into().unwrap_or([0; 8])),
            u64::from_le_bytes(buf[16..24].try_into().unwrap_or([0; 8])),
        ])
    }

    fn to_le_bytes_24(self) -> [u8; 24] {
        let mut out = [0u8; 24];
        out[0..8].copy_from_slice(&self.0[0].to_le_bytes());
        out[8..16].copy_from_slice(&self.0[1].to_le_bytes());
        out[16..24].copy_from_slice(&self.0[2].to_le_bytes());
        out
    }

    fn is_zero(self) -> bool {
        self.0 == [0, 0, 0]
    }

    fn bit_len(self) -> usize {
        if self.0[2] != 0 {
            128 + (64 - self.0[2].leading_zeros() as usize)
        } else if self.0[1] != 0 {
            64 + (64 - self.0[1].leading_zeros() as usize)
        } else {
            64 - self.0[0].leading_zeros() as usize
        }
    }

    fn bit(self, idx: usize) -> bool {
        if idx >= 192 {
            return false;
        }
        ((self.0[idx / 64] >> (idx % 64)) & 1) != 0
    }

    fn xor(self, rhs: Self) -> Self {
        Self([
            self.0[0] ^ rhs.0[0],
            self.0[1] ^ rhs.0[1],
            self.0[2] ^ rhs.0[2],
        ])
    }

    fn shl(self, shift: usize) -> Self {
        if shift == 0 {
            return self;
        }
        if shift >= 192 {
            return Self::ZERO;
        }
        let word_shift = shift / 64;
        let bit_shift = shift % 64;
        let mut out = [0u64; 3];
        for i in word_shift..3 {
            let src = self.0[i - word_shift];
            out[i] |= src << bit_shift;
            if bit_shift > 0 && i + 1 < 3 {
                out[i + 1] |= src >> (64 - bit_shift);
            }
        }
        Self(out)
    }
}

// Reduction polynomial x^163 + x^7 + x^6 + x^3 + 1
const POLYNOMIAL: U192 = U192::from_words(0x0000_0000_0000_00C9, 0, 0x0000_0008_0000_0000);
// Curve coefficient b
const COEFF_B: U192 = U192::from_words(0x512F_7874_4A32_05FD, 0xB8C9_53CA_1481_EB10, 0x0000_0002_0A60_1907);
// Base point X
const BASE_X: U192 = U192::from_words(0xD499_4637_E834_3E36, 0x86A2_D57E_A099_1168, 0x0000_0003_F0EB_A162);
// Base point Y
const BASE_Y: U192 = U192::from_words(0xB11C_5C0C_7973_24F1, 0x71A0_094F_A2CD_D545, 0x0000_0000_D51F_BC6C);
// Scalar mask: keep bits 0..161 (BASE_ORDER.bit_length() == 163 -> mask < 2^162)
const SCALAR_MASK_WORD2: u64 = 0x0000_0003_FFFF_FFFF;

fn gf_mul(x: U192, mut y: U192) -> U192 {
    let mut result = U192::ZERO;
    let mut tmp = x;
    while !y.is_zero() {
        if (y.0[0] & 1) != 0 {
            result = result.xor(tmp);
        }
        // shift y right by 1
        y = U192([
            (y.0[0] >> 1) | (y.0[1] << 63),
            (y.0[1] >> 1) | (y.0[2] << 63),
            y.0[2] >> 1,
        ]);
        tmp = tmp.shl(1);
        if tmp.bit(CURVE_DEGREE) {
            tmp = tmp.xor(POLYNOMIAL);
        }
    }
    result
}

fn gf_inv(x: U192) -> U192 {
    let mut u = x;
    let mut v = POLYNOMIAL;
    let mut g = U192::ZERO;
    let mut z = U192::ONE;
    while u != U192::ONE {
        let mut i = u.bit_len() as isize - v.bit_len() as isize;
        if i < 0 {
            std::mem::swap(&mut u, &mut v);
            std::mem::swap(&mut g, &mut z);
            i = -i;
        }
        let shift = i as usize;
        u = u.xor(v.shl(shift));
        z = z.xor(g.shl(shift));
    }
    z
}

fn point_double(x: U192, y: U192) -> (U192, U192) {
    if x.is_zero() {
        return (U192::ZERO, U192::ZERO);
    }
    let lambda = gf_mul(gf_inv(x), y).xor(x);
    let y_sq = gf_mul(x, x);
    let x3 = gf_mul(lambda, lambda).xor(lambda).xor(U192::ONE);
    let y3 = y_sq.xor(gf_mul(lambda.xor(U192::ONE), x3));
    (x3, y3)
}

fn point_add(x1: U192, y1: U192, x2: U192, y2: U192) -> (U192, U192) {
    if x2.is_zero() && y2.is_zero() {
        return (x1, y1);
    }
    if x1.is_zero() && y1.is_zero() {
        return (x2, y2);
    }
    if x1 == x2 {
        if y1 == y2 {
            return point_double(x1, y1);
        }
        return (U192::ZERO, U192::ZERO);
    }
    let a = y1.xor(y2);
    let b = x1.xor(x2);
    let c = gf_mul(a, gf_inv(b));
    let d = gf_mul(c, c).xor(c).xor(b).xor(U192::ONE);
    let x3 = x1.xor(d);
    let y3 = y1.xor(gf_mul(x3, c)).xor(d);
    (d, y3)
}

fn point_mul(x: U192, y: U192, scalar: U192) -> (U192, U192) {
    let mut tx = U192::ZERO;
    let mut ty = U192::ZERO;
    let bits = scalar.bit_len();
    for i in (0..bits).rev() {
        (tx, ty) = point_double(tx, ty);
        if scalar.bit(i) {
            (tx, ty) = point_add(tx, ty, x, y);
        }
    }
    (tx, ty)
}

fn is_on_curve_u192(x: U192, y: U192) -> bool {
    if x.is_zero() && y.is_zero() {
        return false;
    }
    let x_sq = gf_mul(x, x);
    let lhs = gf_mul(y, y)
        .xor(gf_mul(x_sq, x))
        .xor(x_sq)
        .xor(COEFF_B);
    lhs == gf_mul(x, y)
}

pub fn generate_public_key(private_key: &[u8; ECC_PRIVATE_KEY_SIZE]) -> Option<[u8; ECC_PUBLIC_KEY_SIZE]> {
    let mut scalar = U192::from_le_bytes_24(private_key);
    if scalar.bit_len() < CURVE_DEGREE / 2 {
        return None;
    }
    scalar.0[2] &= SCALAR_MASK_WORD2;
    let (x, y) = point_mul(BASE_X, BASE_Y, scalar);
    let mut out = [0u8; ECC_PUBLIC_KEY_SIZE];
    out[..24].copy_from_slice(&x.to_le_bytes_24());
    out[24..].copy_from_slice(&y.to_le_bytes_24());
    Some(out)
}

pub fn generate_shared_secret(
    private_key: &[u8; ECC_PRIVATE_KEY_SIZE],
    remote_public: &[u8; ECC_PUBLIC_KEY_SIZE],
) -> Option<[u8; ECC_PUBLIC_KEY_SIZE]> {
    let rx = U192::from_le_bytes_24(&remote_public[..24]);
    let ry = U192::from_le_bytes_24(&remote_public[24..]);
    if (rx.is_zero() && ry.is_zero()) || !is_on_curve_u192(rx, ry) {
        return None;
    }
    let mut scalar = U192::from_le_bytes_24(private_key);
    scalar.0[2] &= SCALAR_MASK_WORD2;
    let (x, y) = point_mul(rx, ry, scalar);
    let mut out = [0u8; ECC_PUBLIC_KEY_SIZE];
    out[..24].copy_from_slice(&x.to_le_bytes_24());
    out[24..].copy_from_slice(&y.to_le_bytes_24());
    Some(out)
}
