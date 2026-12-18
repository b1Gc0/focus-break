use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use btleplug::api::{
    Central, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::StreamExt;
use rand::RngCore;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};
use uuid::Uuid;

use crate::state::{WatchConnectionState, WatchDeviceInfo, WatchDriverKind};

use super::zepp::auth::{
    build_pubkey_command, build_random_command, derive_session_key, encrypted_sequence_number,
    parse_auth_key, AUTH_FAIL, ENDPOINT_AUTH, RESPONSE, SUCCESS,
};
use super::zepp::chunked2021::{
    build_ack_frame, parse_ack_frame, Chunked2021Decoder, Chunked2021Encoder,
    READ_CHARACTERISTIC_UUID, WRITE_CHARACTERISTIC_UUID,
};
use super::zepp::ecdh_b163::{
    generate_public_key, generate_shared_secret, ECC_PRIVATE_KEY_SIZE, ECC_PUBLIC_KEY_SIZE,
};
use super::zepp::notify::{
    build_call_packet, build_capabilities_request, build_services_request,
    parse_capabilities_response, parse_services_response, ENDPOINT_NOTIFICATION, ENDPOINT_SERVICES,
};
use super::{
    BoxFuture, WatchDeliveryReceipt, WatchNotificationPayload, WatchNotifier, WatchRuntimeConfig,
};

const HUAMI_SERVICE_UUID: &str = "0000fee0-0000-1000-8000-00805f9b34fb";
const BATTERY_LEVEL_UUID: &str = "00002a19-0000-1000-8000-00805f9b34fb";
const SOFTWARE_REV_UUID: &str = "00002a28-0000-1000-8000-00805f9b34fb";

const ENDPOINT_CONNECTION: u16 = 0x0015;
const CONNECTION_CMD_PING: u8 = 0x03;
const CONNECTION_CMD_PONG: u8 = 0x04;

const SCAN_TIMEOUT_SECS: u64 = 10;
const CONNECT_TIMEOUT_SECS: u64 = 15;
const EXCHANGE_TIMEOUT_SECS: u64 = 10;

static SESSION_SEQ: AtomicU64 = AtomicU64::new(1);
static CALL_GEN: AtomicU64 = AtomicU64::new(0);

static CACHED_ADAPTER: OnceLock<tokio::sync::Mutex<Option<Adapter>>> = OnceLock::new();
static CACHED_PERIPHERAL: OnceLock<tokio::sync::Mutex<Option<(Peripheral, String, String)>>> =
    OnceLock::new();
static WARM_SESSION: OnceLock<Arc<tokio::sync::Mutex<Option<WarmSession>>>> = OnceLock::new();
static CONNECT_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

fn adapter_cache() -> &'static tokio::sync::Mutex<Option<Adapter>> {
    CACHED_ADAPTER.get_or_init(|| tokio::sync::Mutex::new(None))
}

fn peripheral_cache() -> &'static tokio::sync::Mutex<Option<(Peripheral, String, String)>> {
    CACHED_PERIPHERAL.get_or_init(|| tokio::sync::Mutex::new(None))
}

fn warm_session_slot() -> &'static Arc<tokio::sync::Mutex<Option<WarmSession>>> {
    WARM_SESSION.get_or_init(|| Arc::new(tokio::sync::Mutex::new(None)))
}

fn connect_lock() -> &'static tokio::sync::Mutex<()> {
    CONNECT_LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

struct WarmSession {
    id: u64,
    peripheral: Peripheral,
    write_char: Characteristic,
    encoder: Chunked2021Encoder,
    notif_encrypted: bool,
    info: WatchDeviceInfo,
    rx_task: Option<JoinHandle<()>>,
}

impl WarmSession {
    async fn write_chunked(
        &mut self,
        endpoint: u16,
        payload: &[u8],
        encrypt: bool,
    ) -> Result<(), String> {
        let chunks = self.encoder.encode(endpoint, payload, encrypt)?;
        for chunk in chunks {
            self.peripheral
                .write(&self.write_char, &chunk, WriteType::WithoutResponse)
                .await
                .map_err(|e| format!("BLE 写入失败: {e}"))?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Trex2BleNotifier;

impl Trex2BleNotifier {
    pub fn new() -> Self {
        Self
    }
}

impl WatchNotifier for Trex2BleNotifier {
    fn driver_kind(&self) -> WatchDriverKind {
        WatchDriverKind::Trex2Ble
    }

    fn device_info(&self) -> WatchDeviceInfo {
        WatchDeviceInfo {
            name: "Amazfit T-Rex 2".into(),
            model: "A2169 · Zepp OS 2021".into(),
            address: "自动扫描匹配".into(),
            firmware: "Zepp OS".into(),
            battery_percent: None,
            driver: WatchDriverKind::Trex2Ble,
            state: WatchConnectionState::Disconnected,
            last_error: None,
        }
    }

    fn connect(
        &self,
        config: WatchRuntimeConfig,
    ) -> BoxFuture<'_, Result<WatchDeviceInfo, String>> {
        Box::pin(async move {
            let auth_key = parse_auth_key(&config.auth_key)?;
            ensure_warm_session(auth_key).await
        })
    }

    fn disconnect(&self) -> BoxFuture<'_, WatchDeviceInfo> {
        Box::pin(async move {
            close_warm_session().await;
            self.device_info()
        })
    }

    fn send_notification(
        &self,
        payload: WatchNotificationPayload,
        config: WatchRuntimeConfig,
    ) -> BoxFuture<'_, Result<WatchDeliveryReceipt, String>> {
        Box::pin(async move {
            let auth_key = parse_auth_key(&config.auth_key)?;
            let started = Instant::now();

            let primary_text = if payload.body.trim().is_empty() {
                payload.title.trim().to_string()
            } else {
                payload.body.trim().to_string()
            };
            let secondary_text = if payload.title.trim().is_empty() {
                "FocusBreak".to_string()
            } else {
                payload.title.trim().to_string()
            };
            let start_pkt = build_call_packet(true, &primary_text, &secondary_text);

            // Fast path: reuse already-authenticated warm BLE connection (~50-150ms)
            let mut sent_info = try_send_over_warm(&start_pkt).await;
            if sent_info.is_none() {
                close_warm_session().await;
                let _ = ensure_warm_session(auth_key).await?;
                sent_info = Some(send_over_warm_or_err(&start_pkt).await?);
            }
            let info = sent_info.ok_or_else(|| "无法获取手表会话信息".to_string())?;

            // Schedule asynchronous hangup so UI returns immediately after START succeeds
            let hold_secs = config.call_duration_secs.clamp(2, 15);
            let gen = CALL_GEN.fetch_add(1, Ordering::SeqCst) + 1;
            let end_pkt = build_call_packet(false, &primary_text, &secondary_text);
            tokio::spawn(async move {
                sleep(Duration::from_secs(hold_secs)).await;
                if CALL_GEN.load(Ordering::SeqCst) == gen {
                    let _ = try_send_over_warm(&end_pkt).await;
                }
            });

            let elapsed = started.elapsed().as_millis() as u64;
            let batt_text = info
                .battery_percent
                .map(|b| format!(" · 电量 {b}%"))
                .unwrap_or_default();
            Ok(WatchDeliveryReceipt {
                latency_ms: elapsed,
                detail: format!("已推送至 {}{batt_text}", info.name),
                updated_device: Some(info),
            })
        })
    }
}

async fn try_send_over_warm(packet: &[u8]) -> Option<WatchDeviceInfo> {
    let slot = warm_session_slot();
    let mut guard = slot.lock().await;
    let session = guard.as_mut()?;
    if !session.peripheral.is_connected().await.unwrap_or(false) {
        return None;
    }
    let encrypted = session.notif_encrypted;
    if session
        .write_chunked(ENDPOINT_NOTIFICATION, packet, encrypted)
        .await
        .is_ok()
    {
        Some(session.info.clone())
    } else {
        None
    }
}

async fn send_over_warm_or_err(packet: &[u8]) -> Result<WatchDeviceInfo, String> {
    let slot = warm_session_slot();
    let mut guard = slot.lock().await;
    let session = guard
        .as_mut()
        .ok_or_else(|| "手表连接尚未就绪".to_string())?;
    let encrypted = session.notif_encrypted;
    session
        .write_chunked(ENDPOINT_NOTIFICATION, packet, encrypted)
        .await?;
    Ok(session.info.clone())
}

async fn close_warm_session() {
    let slot = warm_session_slot();
    let taken = { slot.lock().await.take() };
    if let Some(mut session) = taken {
        if let Some(task) = session.rx_task.take() {
            task.abort();
        }
        let _ = session.peripheral.disconnect().await;
    }
}

async fn ensure_warm_session(auth_key: [u8; 16]) -> Result<WatchDeviceInfo, String> {
    let _conn_guard = connect_lock().lock().await;

    // Return immediately if warm session is still alive
    {
        let slot = warm_session_slot();
        let guard = slot.lock().await;
        if let Some(session) = guard.as_ref() {
            if session.peripheral.is_connected().await.unwrap_or(false) {
                return Ok(session.info.clone());
            }
        }
    }

    close_warm_session().await;
    let session = open_warm_session(auth_key).await?;
    let info = session.info.clone();
    let slot = warm_session_slot();
    *slot.lock().await = Some(session);
    Ok(info)
}

async fn get_adapter() -> Result<Adapter, String> {
    let mut guard = adapter_cache().lock().await;
    if let Some(existing) = guard.as_ref() {
        return Ok(existing.clone());
    }
    let manager = Manager::new()
        .await
        .map_err(|e| format!("初始化蓝牙管理器失败: {e}"))?;
    let adapters = manager
        .adapters()
        .await
        .map_err(|e| format!("获取蓝牙适配器失败: {e}"))?;
    let adapter = adapters
        .into_iter()
        .next()
        .ok_or_else(|| "未检测到可用的系统蓝牙适配器".to_string())?;
    *guard = Some(adapter.clone());
    Ok(adapter)
}

async fn find_matching_in_adapter(
    adapter: &Adapter,
    huami_uuid: Uuid,
) -> Option<(Peripheral, String, String)> {
    let peripherals = adapter.peripherals().await.ok()?;
    for p in peripherals {
        if let Ok(Some(props)) = p.properties().await {
            let name = props.local_name.unwrap_or_default();
            let lower = name.to_ascii_lowercase();
            let name_hit =
                lower.contains("t-rex") || lower.contains("amazfit") || lower.contains("zepp");
            let uuid_hit = props.services.contains(&huami_uuid);
            if name_hit || uuid_hit {
                let display_name = if name.is_empty() {
                    "Amazfit T-Rex 2".to_string()
                } else {
                    name
                };
                let addr = props.address.to_string();
                return Some((p, display_name, addr));
            }
        }
    }
    None
}

async fn discover_watch() -> Result<(Peripheral, String, String), String> {
    let adapter = get_adapter().await?;
    let huami_uuid = Uuid::from_str(HUAMI_SERVICE_UUID).map_err(|e| e.to_string())?;

    // Check adapter's already-known peripherals first before running a scan
    if let Some(hit) = find_matching_in_adapter(&adapter, huami_uuid).await {
        *peripheral_cache().lock().await = Some(hit.clone());
        return Ok(hit);
    }

    adapter
        .start_scan(ScanFilter::default())
        .await
        .map_err(|e| format!("启动 BLE 扫描失败: {e}"))?;

    let deadline = tokio::time::Instant::now() + Duration::from_secs(SCAN_TIMEOUT_SECS);
    let mut found: Option<(Peripheral, String, String)> = None;

    while tokio::time::Instant::now() < deadline {
        if let Some(hit) = find_matching_in_adapter(&adapter, huami_uuid).await {
            found = Some(hit);
            break;
        }
        sleep(Duration::from_millis(120)).await;
    }

    let _ = adapter.stop_scan().await;
    if let Some(ref hit) = found {
        *peripheral_cache().lock().await = Some(hit.clone());
    }
    found.ok_or_else(|| {
        "未扫描到 Amazfit T-Rex 2（请确认手表在附近且已断开手机蓝牙/Zepp App）".into()
    })
}

async fn connect_watch_peripheral() -> Result<(Peripheral, String, String), String> {
    // Fast reconnect attempt using cached peripheral before scanning
    let cached = { peripheral_cache().lock().await.clone() };
    if let Some((p, name, addr)) = cached {
        let fast_attempt = timeout(Duration::from_secs(5), async {
            p.connect().await.map_err(|e| e.to_string())?;
            p.discover_services().await.map_err(|e| e.to_string())?;
            Ok::<(), String>(())
        })
        .await;
        if matches!(fast_attempt, Ok(Ok(()))) {
            return Ok((p, name, addr));
        }
        let _ = p.disconnect().await;
    }

    let (peripheral, watch_name, watch_addr) = discover_watch().await?;
    let connect_res = timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS), async {
        peripheral
            .connect()
            .await
            .map_err(|e| format!("BLE 连接失败: {e}"))?;
        peripheral
            .discover_services()
            .await
            .map_err(|e| format!("枚举 GATT 服务失败: {e}"))?;
        Ok::<(), String>(())
    })
    .await;

    match connect_res {
        Ok(Ok(())) => Ok((peripheral, watch_name, watch_addr)),
        Ok(Err(e)) => {
            let _ = peripheral.disconnect().await;
            Err(e)
        }
        Err(_) => {
            let _ = peripheral.disconnect().await;
            Err("BLE 连接超时".into())
        }
    }
}

struct HandshakeSession {
    peripheral: Peripheral,
    write_char: Characteristic,
    read_char: Characteristic,
    encoder: Chunked2021Encoder,
    decoder: Chunked2021Decoder,
    notif_stream:
        std::pin::Pin<Box<dyn futures::Stream<Item = btleplug::api::ValueNotification> + Send>>,
    notif_encrypted: bool,
    info: WatchDeviceInfo,
}

impl HandshakeSession {
    async fn write_chunked(
        &mut self,
        endpoint: u16,
        payload: &[u8],
        encrypt: bool,
    ) -> Result<(), String> {
        let chunks = self.encoder.encode(endpoint, payload, encrypt)?;
        for chunk in chunks {
            self.peripheral
                .write(&self.write_char, &chunk, WriteType::WithoutResponse)
                .await
                .map_err(|e| format!("BLE 写入失败: {e}"))?;
        }
        Ok(())
    }

    async fn wait_endpoint(&mut self, target: u16, stage: &str) -> Result<Vec<u8>, String> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(EXCHANGE_TIMEOUT_SECS);
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err(format!("{stage}: 等待手表响应超时"));
            }
            let item = timeout(remaining, self.notif_stream.next())
                .await
                .map_err(|_| format!("{stage}: 等待手表响应超时"))?;
            let Some(notif) = item else {
                return Err(format!("{stage}: 手表 BLE 通知流意外关闭"));
            };
            if notif.uuid != self.read_char.uuid || parse_ack_frame(&notif.value).is_some() {
                continue;
            }
            if let Some(decoded) = self.decoder.feed(&notif.value)? {
                if decoded.needs_ack {
                    let ack = build_ack_frame(decoded.handle, decoded.count);
                    let _ = self
                        .peripheral
                        .write(&self.read_char, &ack, WriteType::WithoutResponse)
                        .await;
                }
                if decoded.endpoint == target {
                    return Ok(decoded.payload);
                }
            }
        }
    }
}

async fn open_warm_session(auth_key: [u8; 16]) -> Result<WarmSession, String> {
    let (peripheral, watch_name, watch_addr) = connect_watch_peripheral().await?;
    let res = perform_handshake(peripheral.clone(), auth_key, watch_name, watch_addr).await;
    let hs = match res {
        Ok(s) => s,
        Err(err) => {
            let _ = peripheral.disconnect().await;
            return Err(err);
        }
    };

    let session_id = SESSION_SEQ.fetch_add(1, Ordering::SeqCst);
    let slot = warm_session_slot().clone();
    let rx_peripheral = hs.peripheral.clone();
    let rx_read_char = hs.read_char.clone();
    let mut rx_stream = hs.notif_stream;
    let mut rx_decoder = hs.decoder;

    // Background RX listener sends chunked ACKs & connection ping replies to keep link alive
    let rx_task = tokio::spawn(async move {
        while let Some(notif) = rx_stream.next().await {
            if notif.uuid != rx_read_char.uuid || parse_ack_frame(&notif.value).is_some() {
                continue;
            }
            if let Ok(Some(decoded)) = rx_decoder.feed(&notif.value) {
                if decoded.needs_ack {
                    let ack = build_ack_frame(decoded.handle, decoded.count);
                    let _ = rx_peripheral
                        .write(&rx_read_char, &ack, WriteType::WithoutResponse)
                        .await;
                }
                if decoded.endpoint == ENDPOINT_CONNECTION
                    && decoded.payload.first() == Some(&CONNECTION_CMD_PING)
                {
                    let mut guard = slot.lock().await;
                    if let Some(session) = guard.as_mut() {
                        if session.id == session_id {
                            let _ = session
                                .write_chunked(ENDPOINT_CONNECTION, &[CONNECTION_CMD_PONG], false)
                                .await;
                        }
                    }
                }
            }
        }
        // Stream ended -> clear only if this session is still the active one
        let mut guard = slot.lock().await;
        if guard.as_ref().is_some_and(|s| s.id == session_id) {
            *guard = None;
        }
    });

    Ok(WarmSession {
        id: session_id,
        peripheral: hs.peripheral,
        write_char: hs.write_char,
        encoder: hs.encoder,
        notif_encrypted: hs.notif_encrypted,
        info: hs.info,
        rx_task: Some(rx_task),
    })
}

async fn perform_handshake(
    peripheral: Peripheral,
    auth_key: [u8; 16],
    watch_name: String,
    watch_addr: String,
) -> Result<HandshakeSession, String> {
    let write_uuid = Uuid::from_str(WRITE_CHARACTERISTIC_UUID).map_err(|e| e.to_string())?;
    let read_uuid = Uuid::from_str(READ_CHARACTERISTIC_UUID).map_err(|e| e.to_string())?;
    let batt_uuid = Uuid::from_str(BATTERY_LEVEL_UUID).map_err(|e| e.to_string())?;
    let fw_uuid = Uuid::from_str(SOFTWARE_REV_UUID).map_err(|e| e.to_string())?;

    let chars = peripheral.characteristics();
    let write_char = chars
        .iter()
        .find(|c| c.uuid == write_uuid)
        .cloned()
        .ok_or_else(|| "未找到 2021 WRITE 特征 (0x0016)".to_string())?;
    let read_char = chars
        .iter()
        .find(|c| c.uuid == read_uuid)
        .cloned()
        .ok_or_else(|| "未找到 2021 READ 特征 (0x0017)".to_string())?;

    let notif_stream = peripheral
        .notifications()
        .await
        .map_err(|e| format!("打开通知流失败: {e}"))?;
    peripheral
        .subscribe(&read_char)
        .await
        .map_err(|e| format!("订阅 0x0017 失败: {e}"))?;

    let mut hs = HandshakeSession {
        peripheral: peripheral.clone(),
        write_char,
        read_char,
        encoder: Chunked2021Encoder::new(23),
        decoder: Chunked2021Decoder::new(),
        notif_stream: Box::pin(notif_stream),
        notif_encrypted: true,
        info: WatchDeviceInfo {
            name: watch_name,
            model: "A2169 · Zepp OS 2021".into(),
            address: watch_addr,
            firmware: "Zepp OS".into(),
            battery_percent: None,
            driver: WatchDriverKind::Trex2Ble,
            state: WatchConnectionState::Connected,
            last_error: None,
        },
    };

    let (private_key, public_key) = generate_ephemeral_keypair()?;
    hs.write_chunked(ENDPOINT_AUTH, &build_pubkey_command(&public_key), false)
        .await?;

    let challenge = hs.wait_endpoint(ENDPOINT_AUTH, "等待认证挑战").await?;
    if challenge.len() < 3 + 16 + ECC_PUBLIC_KEY_SIZE
        || challenge[0] != RESPONSE
        || challenge[1] != 0x04
        || challenge[2] != SUCCESS
    {
        return Err("手表拒绝了认证公钥挑战".into());
    }

    let mut remote_random = [0u8; 16];
    remote_random.copy_from_slice(&challenge[3..19]);
    let mut remote_public = [0u8; ECC_PUBLIC_KEY_SIZE];
    remote_public.copy_from_slice(&challenge[19..19 + ECC_PUBLIC_KEY_SIZE]);

    let shared_ec = generate_shared_secret(&private_key, &remote_public)
        .ok_or_else(|| "ECDH 共享密钥计算失败（公钥非法）".to_string())?;
    let session_key = derive_session_key(&shared_ec, &auth_key);
    let seq = encrypted_sequence_number(&shared_ec);

    let cmd2 = build_random_command(&remote_random, &auth_key, &session_key)?;
    hs.write_chunked(ENDPOINT_AUTH, &cmd2, false).await?;

    let auth_resp = hs.wait_endpoint(ENDPOINT_AUTH, "等待认证结果").await?;
    if auth_resp.len() < 3 || auth_resp[0] != RESPONSE || auth_resp[1] != 0x05 {
        return Err("认证响应格式异常".into());
    }
    if auth_resp[2] == AUTH_FAIL {
        return Err("Auth Key 校验失败（0x25），请核对 32 位十六进制密钥".into());
    }
    if auth_resp[2] != SUCCESS {
        return Err(format!("认证失败，状态码 0x{:02x}", auth_resp[2]));
    }

    hs.encoder.set_encryption(seq, session_key);
    hs.decoder.set_encryption(session_key);

    if let Some(batt_char) = chars.iter().find(|c| c.uuid == batt_uuid) {
        if let Ok(bytes) = peripheral.read(batt_char).await {
            if let Some(&lvl) = bytes.first() {
                hs.info.battery_percent = Some(lvl.min(100));
            }
        }
    }
    if let Some(fw_char) = chars.iter().find(|c| c.uuid == fw_uuid) {
        if let Ok(bytes) = peripheral.read(fw_char).await {
            let fw_text = String::from_utf8_lossy(&bytes)
                .trim_end_matches('\0')
                .trim()
                .to_string();
            if !fw_text.is_empty() {
                hs.info.firmware = format!("Zepp OS ({fw_text})");
            }
        }
    }

    hs.write_chunked(ENDPOINT_SERVICES, &build_services_request(), false)
        .await?;
    let services_payload = hs.wait_endpoint(ENDPOINT_SERVICES, "查询服务列表").await?;
    let services = parse_services_response(&services_payload)?;
    hs.notif_encrypted = *services
        .get(&ENDPOINT_NOTIFICATION)
        .ok_or_else(|| "手表服务列表缺少通知通道 0x001e".to_string())?;

    hs.write_chunked(
        ENDPOINT_NOTIFICATION,
        &build_capabilities_request(),
        hs.notif_encrypted,
    )
    .await?;
    let caps_payload = hs
        .wait_endpoint(ENDPOINT_NOTIFICATION, "查询通知能力")
        .await?;
    let _version = parse_capabilities_response(&caps_payload)?;

    Ok(hs)
}

fn generate_ephemeral_keypair() -> Result<([u8; ECC_PRIVATE_KEY_SIZE], [u8; ECC_PUBLIC_KEY_SIZE]), String> {
    let mut rng = rand::thread_rng();
    for _ in 0..8 {
        let mut priv_key = [0u8; ECC_PRIVATE_KEY_SIZE];
        rng.fill_bytes(&mut priv_key);
        if let Some(pub_key) = generate_public_key(&priv_key) {
            return Ok((priv_key, pub_key));
        }
    }
    Err("生成临时 ECDH 密钥对失败".into())
}
