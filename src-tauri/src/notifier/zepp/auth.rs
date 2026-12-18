use super::chunked2021::aes128_ecb_encrypt;

pub const ENDPOINT_AUTH: u16 = 0x0082;
pub const RESPONSE: u8 = 0x10;
pub const SUCCESS: u8 = 0x01;
pub const AUTH_FAIL: u8 = 0x25;

pub const CMD_SEND_PUBKEY: u8 = 0x04;
pub const CMD_SEND_ENCRYPTED_RANDOM: u8 = 0x05;

pub fn parse_auth_key(value: &str) -> Result<[u8; 16], String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("Auth Key 不能为空".into());
    }
    let hex_str = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if hex_str.len() != 32 {
        return Err(format!(
            "Auth Key 必须是 32 位十六进制字符（16 字节），当前长度 {}",
            hex_str.len()
        ));
    }

    let mut out = [0u8; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        let pair = &hex_str[i * 2..i * 2 + 2];
        *slot = u8::from_str_radix(pair, 16)
            .map_err(|_| "Auth Key 包含非十六进制字符".to_string())?;
    }
    Ok(out)
}

pub fn derive_session_key(shared_ec: &[u8; 48], auth_key: &[u8; 16]) -> [u8; 16] {
    let mut out = [0u8; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = shared_ec[i + 8] ^ auth_key[i];
    }
    out
}

pub fn encrypted_sequence_number(shared_ec: &[u8; 48]) -> u32 {
    u32::from_le_bytes([shared_ec[0], shared_ec[1], shared_ec[2], shared_ec[3]])
}

pub fn build_pubkey_command(public_key: &[u8; 48]) -> Vec<u8> {
    let mut out = Vec::with_capacity(52);
    out.extend_from_slice(&[CMD_SEND_PUBKEY, 0x02, 0x00, 0x02]);
    out.extend_from_slice(public_key);
    out
}

pub fn build_random_command(
    remote_random: &[u8; 16],
    auth_key: &[u8; 16],
    session_key: &[u8; 16],
) -> Result<Vec<u8>, String> {
    let enc_auth = aes128_ecb_encrypt(remote_random, auth_key)?;
    let enc_sess = aes128_ecb_encrypt(remote_random, session_key)?;
    let mut out = Vec::with_capacity(33);
    out.push(CMD_SEND_ENCRYPTED_RANDOM);
    out.extend_from_slice(&enc_auth);
    out.extend_from_slice(&enc_sess);
    Ok(out)
}
