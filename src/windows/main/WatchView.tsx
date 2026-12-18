import {
  AlertCircle,
  Battery,
  Bluetooth,
  CheckCircle2,
  Eye,
  EyeOff,
  KeyRound,
  Send,
  Watch,
} from "lucide-react";
import { useState } from "react";
import { api } from "../../shared/api";
import { SegmentedControl } from "../../shared/components/SegmentedControl";
import type { AppSettings, AppSnapshot, WatchDriverKind } from "../../shared/types";

interface WatchViewProps {
  snapshot: AppSnapshot;
  onSnapshot: (snap: AppSnapshot) => void;
}

const DRIVER_OPTIONS: { value: WatchDriverKind; label: string }[] = [
  { value: "mock", label: "Mock 模拟器" },
  { value: "trex2_ble", label: "T-Rex 2 BLE" },
];

export function WatchView({ snapshot, onSnapshot }: WatchViewProps) {
  const { watch, watch_logs, settings } = snapshot;
  const [testTitle, setTestTitle] = useState("FocusBreak");
  const [testBody, setTestBody] = useState("休息一下");
  const [sending, setSending] = useState(false);
  const [showKey, setShowKey] = useState(false);

  const isConnected = watch.state === "connected";
  const isConnecting = watch.state === "connecting";

  const patchSettings = async (partial: Partial<AppSettings>) => {
    onSnapshot(await api.updateSettings({ ...settings, ...partial }));
  };

  const handleConnectToggle = async () => {
    if (isConnected) {
      onSnapshot(await api.watchDisconnect());
    } else {
      onSnapshot(await api.watchConnect());
    }
  };

  const handleSendTest = async () => {
    setSending(true);
    try {
      onSnapshot(await api.watchSendTest(testTitle, testBody));
    } finally {
      setSending(false);
    }
  };

  return (
    <div className="flex h-full flex-col gap-3.5 overflow-y-auto px-6 pb-5 pt-1">
      <div className="flex items-center justify-start">
        <SegmentedControl
          layoutId="watch-driver-seg"
          options={DRIVER_OPTIONS}
          value={watch.driver}
          onChange={async (d) => onSnapshot(await api.watchSetDriver(d))}
          compact
        />
      </div>

      {/* Device Hero Card */}
      <div className="fb-card rounded-2xl p-4">
        <div className="flex items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <div
              className="flex h-12 w-12 items-center justify-center rounded-2xl"
              style={{
                background: isConnected
                  ? "rgba(48, 209, 88, 0.16)"
                  : "rgba(255, 255, 255, 0.7)",
                color: isConnected ? "#28cd41" : "var(--fb-text-secondary)",
                border: "1px solid rgba(255, 255, 255, 0.85)",
              }}
            >
              <Watch size={22} />
            </div>

            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-[14.5px] font-semibold">{watch.name}</h2>
                <span
                  className="rounded-full px-2 py-0.5 text-[10.5px] font-medium"
                  style={{
                    background: isConnected
                      ? "rgba(48, 209, 88, 0.16)"
                      : watch.state === "error"
                        ? "rgba(255, 59, 48, 0.14)"
                        : "rgba(15, 23, 42, 0.06)",
                    color: isConnected
                      ? "#22b33a"
                      : watch.state === "error"
                        ? "var(--fb-danger)"
                        : "var(--fb-text-secondary)",
                  }}
                >
                  {isConnected
                    ? "已就绪"
                    : isConnecting
                      ? "连接中..."
                      : watch.state === "error"
                        ? "异常"
                        : "未连接"}
                </span>
              </div>

              <div
                className="mt-1 flex flex-wrap items-center gap-3 text-[11.5px]"
                style={{ color: "var(--fb-text-secondary)" }}
              >
                <span className="inline-flex items-center gap-1">
                  <Bluetooth size={11} />
                  {watch.address}
                </span>
                <span>{watch.firmware}</span>
                {watch.battery_percent !== null && (
                  <span className="fb-tabular inline-flex items-center gap-1">
                    <Battery size={12} />
                    {watch.battery_percent}%
                  </span>
                )}
              </div>
            </div>
          </div>

          <button
            type="button"
            disabled={isConnecting}
            onClick={handleConnectToggle}
            className="fb-pressable cursor-pointer rounded-full px-4 py-1.5 text-[12.5px] font-semibold text-white shadow-sm disabled:opacity-60"
            style={{
              backgroundColor: isConnected
                ? "rgba(100, 116, 139, 0.72)"
                : "var(--fb-accent-focus)",
            }}
          >
            {isConnected ? "断开" : isConnecting ? "扫描认证中..." : "连接"}
          </button>
        </div>

        {watch.last_error && (
          <div
            className="mt-3 flex items-center gap-2 rounded-xl px-3 py-2 text-[11.5px]"
            style={{
              background: "rgba(255, 59, 48, 0.1)",
              color: "var(--fb-danger)",
            }}
          >
            <AlertCircle size={14} className="shrink-0" />
            <span>{watch.last_error}</span>
          </div>
        )}
      </div>

      {/* Real T-Rex 2 BLE Settings */}
      {watch.driver === "trex2_ble" && (
        <div className="fb-card flex flex-col gap-3 rounded-2xl p-4">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-1.5 text-[13px] font-semibold">
              <KeyRound size={13} className="text-[#007aff]" />
              <span>Zepp Auth Key</span>
            </div>
            <div className="flex flex-1 items-center gap-1.5">
              <input
                type={showKey ? "text" : "password"}
                value={settings.watch_auth_key}
                onChange={(e) =>
                  void patchSettings({ watch_auth_key: e.target.value })
                }
                placeholder="输入 32 位十六进制 Auth Key（自动扫描手表地址）"
                className="fb-glass-pill fb-tabular w-full rounded-xl px-3 py-1.5 text-[12px] outline-none"
              />
              <button
                type="button"
                onClick={() => setShowKey((v) => !v)}
                className="fb-pressable fb-glass-pill flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-xl"
                style={{ color: "var(--fb-text-secondary)" }}
                title={showKey ? "隐藏密钥" : "显示密钥"}
              >
                {showKey ? <EyeOff size={13} /> : <Eye size={13} />}
              </button>
            </div>
          </div>

          <div
            className="flex items-center justify-between border-t pt-2.5"
            style={{ borderColor: "var(--fb-border)" }}
          >
            <span
              className="text-[12.5px] font-medium"
              style={{ color: "var(--fb-text-secondary)" }}
            >
              震动提醒持续时间（来电通道）
            </span>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() =>
                  void patchSettings({
                    watch_call_duration_secs: Math.max(
                      2,
                      settings.watch_call_duration_secs - 1,
                    ),
                  })
                }
                className="fb-pressable h-6 w-6 cursor-pointer rounded-lg bg-white/90 text-[12px] font-semibold shadow-2xs"
              >
                −
              </button>
              <span className="fb-tabular w-10 text-center text-[12.5px] font-semibold">
                {settings.watch_call_duration_secs} 秒
              </span>
              <button
                type="button"
                onClick={() =>
                  void patchSettings({
                    watch_call_duration_secs: Math.min(
                      15,
                      settings.watch_call_duration_secs + 1,
                    ),
                  })
                }
                className="fb-pressable h-6 w-6 cursor-pointer rounded-lg bg-white/90 text-[12px] font-semibold shadow-2xs"
              >
                +
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Test Notification Sender */}
      <div className="fb-card rounded-2xl p-4">
        <h3 className="mb-2.5 text-[13.5px] font-semibold">发送测试提醒</h3>

        <div className="grid grid-cols-1 gap-2 sm:grid-cols-[150px_1fr_auto]">
          <input
            type="text"
            value={testTitle}
            onChange={(e) => setTestTitle(e.target.value)}
            placeholder="来源标题"
            className="fb-glass-pill rounded-xl px-3 py-1.5 text-[12.5px] outline-none"
          />
          <input
            type="text"
            value={testBody}
            onChange={(e) => setTestBody(e.target.value)}
            placeholder="屏幕主文字"
            className="fb-glass-pill rounded-xl px-3 py-1.5 text-[12.5px] outline-none"
          />
          <button
            type="button"
            disabled={sending}
            onClick={handleSendTest}
            className="fb-pressable inline-flex cursor-pointer items-center justify-center gap-1.5 rounded-xl px-3.5 py-1.5 text-[12.5px] font-medium text-white shadow-sm disabled:opacity-60"
            style={{ backgroundColor: "var(--fb-accent-focus)" }}
          >
            <Send size={12} />
            <span>{sending ? "发送中..." : "发送"}</span>
          </button>
        </div>
      </div>

      {/* Delivery Log */}
      <div className="fb-card flex flex-1 flex-col rounded-2xl p-4">
        <h3 className="mb-2.5 text-[13.5px] font-semibold">推送记录</h3>
        {watch_logs.length === 0 ? (
          <div
            className="flex flex-1 items-center justify-center py-4 text-[12.5px]"
            style={{ color: "var(--fb-text-tertiary)" }}
          >
            暂无推送记录
          </div>
        ) : (
          <div className="flex flex-col gap-1.5">
            {watch_logs.map((entry) => (
              <div
                key={entry.id}
                className="fb-glass-pill flex items-center justify-between rounded-xl px-3 py-2 text-[12px]"
              >
                <div className="flex items-center gap-2">
                  {entry.success ? (
                    <CheckCircle2
                      size={14}
                      className="shrink-0 text-[#28cd41]"
                    />
                  ) : (
                    <AlertCircle
                      size={14}
                      className="shrink-0 text-[#ff3b30]"
                    />
                  )}
                  <div>
                    <div className="font-medium">
                      {entry.title} — {entry.body}
                    </div>
                    <div
                      className="text-[11px]"
                      style={{ color: "var(--fb-text-secondary)" }}
                    >
                      {entry.detail}
                    </div>
                  </div>
                </div>
                <div
                  className="fb-tabular shrink-0 text-right text-[11px]"
                  style={{ color: "var(--fb-text-tertiary)" }}
                >
                  <div>{entry.timestamp}</div>
                  {entry.latency_ms > 0 && <div>{entry.latency_ms} ms</div>}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
