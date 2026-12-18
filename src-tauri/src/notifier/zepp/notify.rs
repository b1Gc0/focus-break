use std::collections::HashMap;

pub const ENDPOINT_SERVICES: u16 = 0x0000;
pub const ENDPOINT_NOTIFICATION: u16 = 0x001E;

const CMD_GET_LIST: u8 = 0x03;
const CMD_RET_LIST: u8 = 0x04;

const CMD_CAPABILITIES_REQUEST: u8 = 0x01;
const CMD_CAPABILITIES_RESPONSE: u8 = 0x02;
const CMD_SEND: u8 = 0x03;
pub const CMD_DISMISS: u8 = 0x05;

const NOTIFICATION_TYPE_CALL: u8 = 0x03;
const CALL_STATE_START: u8 = 0x00;
const CALL_STATE_END: u8 = 0x02;

pub fn build_services_request() -> [u8; 1] {
    [CMD_GET_LIST]
}

pub fn parse_services_response(payload: &[u8]) -> Result<HashMap<u16, bool>, String> {
    if payload.len() < 3 || payload[0] != CMD_RET_LIST {
        return Err("无效的 Zepp OS 服务列表响应".into());
    }
    let count = u16::from_le_bytes([payload[1], payload[2]]) as usize;
    let mut map = HashMap::with_capacity(count);
    let mut offset = 3;
    for _ in 0..count {
        if payload.len() < offset + 3 {
            return Err("Zepp OS 服务列表响应截断".into());
        }
        let endpoint = u16::from_le_bytes([payload[offset], payload[offset + 1]]);
        let encrypted = payload[offset + 2] != 0;
        map.insert(endpoint, encrypted);
        offset += 3;
    }
    Ok(map)
}

pub fn build_capabilities_request() -> [u8; 1] {
    [CMD_CAPABILITIES_REQUEST]
}

pub fn parse_capabilities_response(payload: &[u8]) -> Result<u8, String> {
    if payload.len() < 2 || payload[0] != CMD_CAPABILITIES_RESPONSE {
        return Err("无效的通知能力响应".into());
    }
    Ok(payload[1])
}

/// Builds the Gadgetbridge `ZeppOsNotificationService.setCallState()` payload,
/// verified on Amazfit T-Rex 2 to show prominent text and vibrate without needing icon transfer.
pub fn build_call_packet(start: bool, caller_name: &str, number: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + caller_name.len() + number.len());
    out.push(CMD_SEND);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.push(NOTIFICATION_TYPE_CALL);
    out.push(if start {
        CALL_STATE_START
    } else {
        CALL_STATE_END
    });
    out.push(0x00);
    out.extend_from_slice(caller_name.as_bytes());
    out.push(0x00);
    out.extend_from_slice(&[0x00, 0x00]);
    out.extend_from_slice(number.as_bytes());
    out.push(0x00);
    out.push(if number.is_empty() { 0x00 } else { 0x01 });
    out
}
