use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::AppHandle;

use crate::state::BreakBackground;
use crate::timer::resolve_data_dir;

pub const MAX_IMAGE_BYTES: usize = 15 * 1024 * 1024;

static BG_SEQ: AtomicU64 = AtomicU64::new(1);

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_ALPHABET[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ALPHABET[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if !cleaned.len().is_multiple_of(4) {
        return Err("无效的 Base64 数据长度".into());
    }
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }

    let decode_byte = |b: u8| -> Result<u8, String> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("Base64 数据包含非法字符".into()),
        }
    };

    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    let (chunks, _) = cleaned.as_chunks::<4>();
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_last = idx == chunks.len() - 1;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if (pad2 && !pad3) || ((pad2 || pad3) && !is_last) {
            return Err("Base64 填充格式错误".into());
        }

        let v0 = decode_byte(chunk[0])? as u32;
        let v1 = decode_byte(chunk[1])? as u32;
        let v2 = if pad2 { 0 } else { decode_byte(chunk[2])? as u32 };
        let v3 = if pad3 { 0 } else { decode_byte(chunk[3])? as u32 };
        let n = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;

        out.push(((n >> 16) & 0xff) as u8);
        if !pad2 {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if !pad3 {
            out.push((n & 0xff) as u8);
        }
    }
    Ok(out)
}

pub fn backgrounds_dir(app: &AppHandle) -> Option<PathBuf> {
    resolve_data_dir(app).map(|dir| dir.join("backgrounds"))
}

fn extension_for_mime(mime: &str) -> Option<(&'static str, &'static str)> {
    match mime.trim().to_ascii_lowercase().as_str() {
        "image/png" => Some(("png", "image/png")),
        "image/jpeg" | "image/jpg" => Some(("jpg", "image/jpeg")),
        "image/webp" => Some(("webp", "image/webp")),
        _ => None,
    }
}

pub fn validate_and_save_background(
    app: &AppHandle,
    display_name: String,
    mime_type: String,
    data_base64: String,
) -> Result<BreakBackground, String> {
    let (ext, normalized_mime) = extension_for_mime(&mime_type)
        .ok_or_else(|| "仅支持 PNG、JPG、WebP 格式图片".to_string())?;

    let payload = data_base64
        .split_once(',')
        .map(|(_, rest)| rest)
        .unwrap_or(&data_base64);

    let bytes = base64_decode(payload)?;
    if bytes.is_empty() {
        return Err("图片内容为空".into());
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("单张图片大小不能超过 15 MB".into());
    }

    let dir = backgrounds_dir(app).ok_or_else(|| "无法定位应用数据目录".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建背景目录失败: {e}"))?;

    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = BG_SEQ.fetch_add(1, Ordering::Relaxed);
    let id = format!("bg_{millis}_{seq}");
    let filename = format!("{id}.{ext}");
    let file_path = dir.join(&filename);
    std::fs::write(&file_path, &bytes).map_err(|e| format!("保存图片失败: {e}"))?;

    let clean_name = display_name.trim();
    let final_name = if clean_name.is_empty() {
        filename.clone()
    } else {
        clean_name.to_string()
    };

    Ok(BreakBackground {
        id,
        name: final_name,
        filename,
        mime_type: normalized_mime.to_string(),
        selected: true,
    })
}

pub fn read_background_data_url(app: &AppHandle, bg: &BreakBackground) -> Result<String, String> {
    let dir = backgrounds_dir(app).ok_or_else(|| "无法定位应用数据目录".to_string())?;
    let safe_name = std::path::Path::new(&bg.filename)
        .file_name()
        .ok_or_else(|| "无效的背景文件名".to_string())?;
    let bytes =
        std::fs::read(dir.join(safe_name)).map_err(|e| format!("读取背景图片失败: {e}"))?;
    let encoded = base64_encode(&bytes);
    Ok(format!("data:{};base64,{encoded}", bg.mime_type))
}

pub fn delete_background_file(app: &AppHandle, filename: &str) {
    let Some(dir) = backgrounds_dir(app) else {
        return;
    };
    if let Some(safe_name) = std::path::Path::new(filename).file_name() {
        let _ = std::fs::remove_file(dir.join(safe_name));
    }
}
