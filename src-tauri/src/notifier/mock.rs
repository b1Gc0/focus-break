use std::time::Duration;

use tokio::time::sleep;

use crate::state::{WatchConnectionState, WatchDeviceInfo, WatchDriverKind};

use super::{
    BoxFuture, WatchDeliveryReceipt, WatchNotificationPayload, WatchNotifier, WatchRuntimeConfig,
};

/// Simulated Amazfit T-Rex 2 notifier for offline UI & workflow verification.
#[derive(Default)]
pub struct MockWatchNotifier;

impl MockWatchNotifier {
    pub fn new() -> Self {
        Self
    }
}

impl WatchNotifier for MockWatchNotifier {
    fn driver_kind(&self) -> WatchDriverKind {
        WatchDriverKind::Mock
    }

    fn device_info(&self) -> WatchDeviceInfo {
        WatchDeviceInfo::default()
    }

    fn connect(
        &self,
        config: WatchRuntimeConfig,
    ) -> BoxFuture<'_, Result<WatchDeviceInfo, String>> {
        Box::pin(async move {
            let delay = config.latency_ms.clamp(60, 2000);
            sleep(Duration::from_millis(delay)).await;
            if config.simulate_failure {
                return Err("模拟连接失败：未发现 T-Rex 2（请检查模拟失败开关）".into());
            }
            Ok(WatchDeviceInfo {
                state: WatchConnectionState::Connected,
                ..Default::default()
            })
        })
    }

    fn disconnect(&self) -> BoxFuture<'_, WatchDeviceInfo> {
        Box::pin(async move {
            WatchDeviceInfo {
                state: WatchConnectionState::Disconnected,
                ..Default::default()
            }
        })
    }

    fn send_notification(
        &self,
        payload: WatchNotificationPayload,
        config: WatchRuntimeConfig,
    ) -> BoxFuture<'_, Result<WatchDeliveryReceipt, String>> {
        Box::pin(async move {
            let delay = config.latency_ms.clamp(50, 2000);
            sleep(Duration::from_millis(delay)).await;
            if config.simulate_failure {
                return Err("模拟发送失败：BLE 通道超时（可在设置中关闭模拟失败）".into());
            }
            Ok(WatchDeliveryReceipt {
                latency_ms: delay,
                detail: format!(
                    "已模拟送达 T-Rex 2（阶段: {} · 标题: {}）",
                    payload.phase.label_zh(),
                    payload.title
                ),
                updated_device: None,
            })
        })
    }
}
