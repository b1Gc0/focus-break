use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use aes::{Aes128, Block};

pub const WRITE_CHARACTERISTIC_UUID: &str = "00000016-0000-3512-2118-0009af100700";
pub const READ_CHARACTERISTIC_UUID: &str = "00000017-0000-3512-2118-0009af100700";

const MAGIC: u8 = 0x03;
const FLAG_FIRST: u8 = 0x01;
const FLAG_LAST: u8 = 0x02;
const FLAG_ACK: u8 = 0x04;
const FLAG_ENCRYPTED: u8 = 0x08;

pub fn aes128_ecb_encrypt(data: &[u8], key: &[u8; 16]) -> Result<Vec<u8>, String> {
    if !data.len().is_multiple_of(16) {
        return Err("AES-ECB 输入长度必须是 16 的倍数".into());
    }
    let cipher = Aes128::new_from_slice(key).map_err(|e| format!("AES 初始化失败: {e}"))?;
    let mut out = data.to_vec();
    for block in out.as_chunks_mut::<16>().0 {
        cipher.encrypt_block(Block::from_mut_slice(block));
    }
    Ok(out)
}

pub fn aes128_ecb_decrypt(data: &[u8], key: &[u8; 16]) -> Result<Vec<u8>, String> {
    if !data.len().is_multiple_of(16) {
        return Err("AES-ECB 密文长度必须是 16 的倍数".into());
    }
    let cipher = Aes128::new_from_slice(key).map_err(|e| format!("AES 初始化失败: {e}"))?;
    let mut out = data.to_vec();
    for block in out.as_chunks_mut::<16>().0 {
        cipher.decrypt_block(Block::from_mut_slice(block));
    }
    Ok(out)
}

pub struct Chunked2021Encoder {
    mtu: usize,
    extended_header: bool,
    write_handle: u8,
    sequence: u32,
    session_key: Option<[u8; 16]>,
}

impl Chunked2021Encoder {
    pub fn new(mtu: usize) -> Self {
        Self {
            mtu: mtu.max(23),
            extended_header: true,
            write_handle: 0,
            sequence: 0,
            session_key: None,
        }
    }

    pub fn set_encryption(&mut self, sequence_number: u32, session_key: [u8; 16]) {
        self.sequence = sequence_number;
        self.session_key = Some(session_key);
    }

    pub fn encode(&mut self, endpoint: u16, payload: &[u8], encrypt: bool) -> Result<Vec<Vec<u8>>, String> {
        if encrypt && self.session_key.is_none() {
            return Err("未建立会话密钥，无法发送加密报文".into());
        }

        self.write_handle = self.write_handle.wrapping_add(1);
        let write_handle = self.write_handle;
        let declared_length = payload.len() as u32;

        let wire_data: Vec<u8> = if encrypt {
            let session_key = self.session_key.unwrap_or([0; 16]);
            let mut message_key = [0u8; 16];
            for (dst, src) in message_key.iter_mut().zip(session_key.iter()) {
                *dst = src ^ write_handle;
            }
            let seq_le = self.sequence.to_le_bytes();
            self.sequence = self.sequence.wrapping_add(1);

            let mut crc_hasher = crc32fast::Hasher::new();
            crc_hasher.update(payload);
            crc_hasher.update(&seq_le);
            let crc_le = crc_hasher.finalize().to_le_bytes();

            let mut plaintext = Vec::with_capacity(payload.len() + 8 + 16);
            plaintext.extend_from_slice(payload);
            plaintext.extend_from_slice(&seq_le);
            plaintext.extend_from_slice(&crc_le);
            let pad = (16 - (plaintext.len() % 16)) % 16;
            plaintext.resize(plaintext.len() + pad, 0);

            aes128_ecb_encrypt(&plaintext, &message_key)?
        } else {
            payload.to_vec()
        };

        let mut remaining = wire_data.len();
        let mut count: u8 = 0;
        let mut header_size = 10 + usize::from(self.extended_header);
        let mut chunks = Vec::new();

        while remaining > 0 {
            let max_chunk_length = self
                .mtu
                .saturating_sub(3)
                .saturating_sub(header_size);
            if max_chunk_length == 0 {
                return Err(format!("MTU 过小无法封装 2021 分片头: {}", self.mtu));
            }
            let copy_bytes = remaining.min(max_chunk_length);

            let mut flags = if encrypt { FLAG_ENCRYPTED } else { 0 };
            if count == 0 {
                flags |= FLAG_FIRST;
            }
            if remaining <= max_chunk_length {
                flags |= FLAG_LAST | FLAG_ACK;
            }

            let mut frame = Vec::with_capacity(header_size + copy_bytes);
            frame.push(MAGIC);
            frame.push(flags);
            if self.extended_header {
                frame.push(0x00);
            }
            frame.push(write_handle);
            frame.push(count);
            if count == 0 {
                frame.extend_from_slice(&declared_length.to_le_bytes());
                frame.extend_from_slice(&endpoint.to_le_bytes());
            }

            let start = wire_data.len() - remaining;
            frame.extend_from_slice(&wire_data[start..start + copy_bytes]);
            chunks.push(frame);

            remaining -= copy_bytes;
            header_size = 4 + usize::from(self.extended_header);
            count = count.wrapping_add(1);
        }

        Ok(chunks)
    }
}

pub struct DecodedMessage {
    pub needs_ack: bool,
    pub handle: u8,
    pub count: u8,
    pub endpoint: u16,
    pub payload: Vec<u8>,
}

pub struct Chunked2021Decoder {
    extended_header: bool,
    current_handle: Option<u8>,
    msg_type: u16,
    declared_length: usize,
    allocated: usize,
    buffer: Vec<u8>,
    session_key: Option<[u8; 16]>,
}

impl Default for Chunked2021Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Chunked2021Decoder {
    pub fn new() -> Self {
        Self {
            extended_header: true,
            current_handle: None,
            msg_type: 0,
            declared_length: 0,
            allocated: 0,
            buffer: Vec::new(),
            session_key: None,
        }
    }

    pub fn set_encryption(&mut self, session_key: [u8; 16]) {
        self.session_key = Some(session_key);
    }

    pub fn feed(&mut self, frame: &[u8]) -> Result<Option<DecodedMessage>, String> {
        if frame.len() < 2 || frame[0] != MAGIC {
            return Err(format!(
                "非 chunked 帧（首字节=0x{:02x}, len={}）",
                frame.first().copied().unwrap_or(0),
                frame.len()
            ));
        }

        let flags = frame[1];
        let encrypted = (flags & FLAG_ENCRYPTED) != 0;
        let first = (flags & FLAG_FIRST) != 0;
        let last = (flags & FLAG_LAST) != 0;
        let needs_ack = (flags & FLAG_ACK) != 0;

        let mut idx = 2 + usize::from(self.extended_header);
        if frame.len() < idx + 2 {
            return Err("chunked 帧头截断".into());
        }

        let handle = frame[idx];
        idx += 1;
        if self.current_handle.is_some_and(|h| h != handle) {
            return Ok(None);
        }
        let count = frame[idx];
        idx += 1;

        if first {
            if frame.len() < idx + 6 {
                return Err("chunked 首块头截断".into());
            }
            self.declared_length =
                u32::from_le_bytes(frame[idx..idx + 4].try_into().unwrap_or([0; 4])) as usize;
            idx += 4;
            self.msg_type = u16::from_le_bytes([frame[idx], frame[idx + 1]]);
            idx += 2;
            self.allocated = if encrypted {
                (self.declared_length + 8).div_ceil(16) * 16
            } else {
                self.declared_length
            };
            self.buffer.clear();
            self.current_handle = Some(handle);
        }

        let chunk = &frame[idx..];
        if self.buffer.len() + chunk.len() > self.allocated {
            return Err("chunked 载荷超出声明长度".into());
        }
        self.buffer.extend_from_slice(chunk);

        if !last {
            return Ok(None);
        }

        let mut payload = std::mem::take(&mut self.buffer);
        if encrypted {
            let session_key = self
                .session_key
                .ok_or_else(|| "收到加密帧但未设置 session key".to_string())?;
            let mut message_key = [0u8; 16];
            for (dst, src) in message_key.iter_mut().zip(session_key.iter()) {
                *dst = src ^ handle;
            }
            payload = aes128_ecb_decrypt(&payload, &message_key)?;
            payload.truncate(self.declared_length);
        }

        let endpoint = self.msg_type;
        self.current_handle = None;
        self.msg_type = 0;

        Ok(Some(DecodedMessage {
            needs_ack,
            handle,
            count,
            endpoint,
            payload,
        }))
    }
}

pub fn build_ack_frame(handle: u8, count: u8) -> [u8; 5] {
    [0x04, 0x00, handle, 0x01, count]
}

pub fn parse_ack_frame(frame: &[u8]) -> Option<(u8, u8)> {
    if frame.len() >= 5 && frame[0] == 0x04 && frame[1] == 0x00 {
        Some((frame[2], frame[4]))
    } else {
        None
    }
}
