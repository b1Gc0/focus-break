use crate::state::{WatchConnectionState, WatchDeviceInfo, WatchDriverKind};

use super::{BoxFuture, WatchDeliveryReceipt, WatchNotificationPayload, WatchNotifier};

/// Placeholder driver for real Amazfit T-Rex 2 BLE transport.
///
/// Protocol reference already verified in Python lives under `research/ble_lab/zepp_protocol/`:
/// - `ecdh_b163.py` + `auth.py`: Zepp OS 2021 B-163 ECDH + AES-128-ECB handshake
/// - `chunked2021.py`: 0x0016/0x0017 chunked transport & encryption
/// - `notify.py` + `file_transfer.py`: endpoint 0x001e notifications, 0x000d/0x0023 icon upload
///
/// Future implementation will bridge Windows WinRT (`windows` crate) or cross-platform `btleplug`
/// once the physical watch is available for real-device vibration/popup verification.
#[derive(Default)]
pub struct Trex2StubNotifier;

impl Trex2StubNotifier {
    pub fn new() -> Self {
        Self
    }
}

impl WatchNotifier for Trex2StubNotifier {
    fn driver_kind(&self) -> WatchDriverKind {
        WatchDriverKind::Trex2Stub
    }

    fn device_info(&self) -> WatchDeviceInfo {
        WatchDeviceInfo {
            name: "Amazfit T-Rex 2 (BLE 实机驱动)".into(),
            model: "A2169 · Zepp OS 2021".into(),
            address: "待从 .env / 蓝牙扫描接入".into(),
            firmware: "Zepp OS (未连接)".into(),
            battery_percent: None,
            driver: WatchDriverKind::Trex2Stub,
            state: WatchConnectionState::Disconnected,
            last_error: None,
        }
    }

    fn connect(
        &self,
        _latency_ms: u64,
        _simulate_failure: bool,
    ) -> BoxFuture<'_, Result<WatchDeviceInfo, String>> {
        Box::pin(async move {
            Err("T-Rex 2 实机 BLE 驱动尚未接入（当前仅预留接口，请先切换回 Mock 模拟器测试完整流程）".into())
        })
    }

    fn disconnect(&self) -> BoxFuture<'_, WatchDeviceInfo> {
        Box::pin(async move { self.device_info() })
    }

    fn send_notification(
        &self,
        _payload: WatchNotificationPayload,
        _latency_ms: u64,
        _simulate_failure: bool,
    ) -> BoxFuture<'_, Result<WatchDeliveryReceipt, String>> {
        Box::pin(async move {
            Err("T-Rex 2 实机 BLE 驱动尚未实现通知发送，请先使用 Mock 模拟器".into())
        })
    }
}
