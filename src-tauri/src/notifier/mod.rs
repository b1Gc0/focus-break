pub mod mock;
pub mod trex2_stub;

use std::future::Future;
use std::pin::Pin;

use crate::state::{Phase, WatchDeviceInfo, WatchDriverKind};

use self::mock::MockWatchNotifier;
use self::trex2_stub::Trex2StubNotifier;

#[derive(Debug, Clone)]
pub struct WatchNotificationPayload {
    pub title: String,
    pub body: String,
    pub phase: Phase,
}

#[derive(Debug, Clone)]
pub struct WatchDeliveryReceipt {
    pub latency_ms: u64,
    pub detail: String,
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait WatchNotifier: Send + Sync {
    fn driver_kind(&self) -> WatchDriverKind;
    fn device_info(&self) -> WatchDeviceInfo;
    fn connect(&self, latency_ms: u64, simulate_failure: bool) -> BoxFuture<'_, Result<WatchDeviceInfo, String>>;
    fn disconnect(&self) -> BoxFuture<'_, WatchDeviceInfo>;
    fn send_notification(
        &self,
        payload: WatchNotificationPayload,
        latency_ms: u64,
        simulate_failure: bool,
    ) -> BoxFuture<'_, Result<WatchDeliveryReceipt, String>>;
}

pub fn create_notifier(kind: WatchDriverKind) -> Box<dyn WatchNotifier> {
    match kind {
        WatchDriverKind::Mock => Box::new(MockWatchNotifier::new()),
        WatchDriverKind::Trex2Stub => Box::new(Trex2StubNotifier::new()),
    }
}
