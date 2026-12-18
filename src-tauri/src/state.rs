use chrono::Local;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Focus,
    ShortBreak,
    LongBreak,
}

impl Phase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Phase::Focus => "专注",
            Phase::ShortBreak => "短休",
            Phase::LongBreak => "长休",
        }
    }

    pub fn completion_message(self, next: Phase) -> (&'static str, &'static str) {
        match self {
            Phase::Focus => match next {
                Phase::LongBreak => ("专注已完成", "这一轮很棒，去进行一次长休吧"),
                _ => ("专注已完成", "站起来活动一下，准备短休"),
            },
            Phase::ShortBreak | Phase::LongBreak => ("休息结束", "回到桌面，开始下一段专注"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerStatus {
    Idle,
    Running,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerPreset {
    pub id: String,
    pub name: String,
    pub focus_minutes: u32,
    pub short_break_minutes: u32,
    pub long_break_minutes: u32,
    pub cycles_before_long_break: u32,
}

impl TimerPreset {
    pub fn defaults() -> Vec<Self> {
        vec![
            Self {
                id: "deep".into(),
                name: "深度专注".into(),
                focus_minutes: 45,
                short_break_minutes: 10,
                long_break_minutes: 20,
                cycles_before_long_break: 3,
            },
            Self {
                id: "classic".into(),
                name: "经典节律".into(),
                focus_minutes: 25,
                short_break_minutes: 5,
                long_break_minutes: 15,
                cycles_before_long_break: 4,
            },
            Self {
                id: "sprint".into(),
                name: "短程冲刺".into(),
                focus_minutes: 15,
                short_break_minutes: 3,
                long_break_minutes: 10,
                cycles_before_long_break: 4,
            },
        ]
    }

    pub fn duration_seconds(&self, phase: Phase) -> u32 {
        let mins = match phase {
            Phase::Focus => self.focus_minutes,
            Phase::ShortBreak => self.short_break_minutes,
            Phase::LongBreak => self.long_break_minutes,
        };
        mins.max(1) * 60
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchDriverKind {
    Mock,
    #[serde(rename = "trex2_ble", alias = "trex2_stub")]
    Trex2Ble,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchDeviceInfo {
    pub name: String,
    pub model: String,
    pub address: String,
    pub firmware: String,
    pub battery_percent: Option<u8>,
    pub driver: WatchDriverKind,
    pub state: WatchConnectionState,
    pub last_error: Option<String>,
}

impl Default for WatchDeviceInfo {
    fn default() -> Self {
        Self {
            name: "Amazfit T-Rex 2 (Mock)".into(),
            model: "A2169 · Zepp OS".into(),
            address: "MOCK:T-REX-2".into(),
            firmware: "Zepp OS 1.0 (Simulated)".into(),
            battery_percent: Some(86),
            driver: WatchDriverKind::Mock,
            state: WatchConnectionState::Disconnected,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchNotificationLog {
    pub id: u64,
    pub timestamp: String,
    pub title: String,
    pub body: String,
    pub driver: WatchDriverKind,
    pub success: bool,
    pub latency_ms: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyFocusStat {
    pub date: String,
    pub sessions: u32,
    pub minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletedSession {
    pub id: u64,
    pub phase: Phase,
    pub duration_minutes: u32,
    pub completed_at: String,
    pub watch_notified: bool,
}

fn default_true() -> bool {
    true
}

fn default_call_secs() -> u64 {
    4
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub auto_start_breaks: bool,
    pub auto_start_focus: bool,
    pub desktop_notifications: bool,
    pub watch_notifications: bool,
    #[serde(default = "default_true")]
    pub fullscreen_break_reminder: bool,
    pub mock_latency_ms: u64,
    pub mock_simulate_failure: bool,
    #[serde(default)]
    pub watch_auth_key: String,
    #[serde(default = "default_call_secs")]
    pub watch_call_duration_secs: u64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_start_breaks: false,
            auto_start_focus: false,
            desktop_notifications: true,
            watch_notifications: true,
            fullscreen_break_reminder: true,
            mock_latency_ms: 260,
            mock_simulate_failure: false,
            watch_auth_key: String::new(),
            watch_call_duration_secs: 4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BreakBackground {
    pub id: String,
    pub name: String,
    pub filename: String,
    pub mime_type: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerEngine {
    pub phase: Phase,
    pub status: TimerStatus,
    pub remaining_seconds: u32,
    pub total_seconds: u32,
    pub active_preset_id: String,
    pub presets: Vec<TimerPreset>,
    pub completed_focus_in_cycle: u32,
    pub total_focus_sessions_today: u32,
    pub total_focus_minutes_today: u32,
    pub daily_stats: Vec<DailyFocusStat>,
    pub sessions: Vec<CompletedSession>,
    pub next_session_id: u64,
}

impl Default for TimerEngine {
    fn default() -> Self {
        let presets = TimerPreset::defaults();
        let initial_secs = presets[0].duration_seconds(Phase::Focus);
        Self {
            phase: Phase::Focus,
            status: TimerStatus::Idle,
            remaining_seconds: initial_secs,
            total_seconds: initial_secs,
            active_preset_id: presets[0].id.clone(),
            presets,
            completed_focus_in_cycle: 0,
            total_focus_sessions_today: 0,
            total_focus_minutes_today: 0,
            daily_stats: Vec::new(),
            sessions: Vec::new(),
            next_session_id: 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TickOutcome {
    pub completed_phase: Phase,
    pub next_phase: Phase,
    pub completed_minutes: u32,
    pub session_id: u64,
    pub auto_started: bool,
    pub record_history: bool,
}

impl TimerEngine {
    pub fn active_preset(&self) -> &TimerPreset {
        self.presets
            .iter()
            .find(|p| p.id == self.active_preset_id)
            .unwrap_or(&self.presets[0])
    }

    pub fn active_preset_mut(&mut self) -> &mut TimerPreset {
        let id = self.active_preset_id.clone();
        if let Some(pos) = self.presets.iter().position(|p| p.id == id) {
            &mut self.presets[pos]
        } else {
            &mut self.presets[0]
        }
    }

    pub fn start(&mut self) {
        if self.remaining_seconds == 0 {
            self.remaining_seconds = self.total_seconds.max(1);
        }
        self.status = TimerStatus::Running;
    }

    pub fn pause(&mut self) {
        if self.status == TimerStatus::Running {
            self.status = TimerStatus::Paused;
        }
    }

    pub fn reset(&mut self) {
        let secs = self.active_preset().duration_seconds(self.phase);
        self.status = TimerStatus::Idle;
        self.total_seconds = secs;
        self.remaining_seconds = secs;
    }

    pub fn select_phase(&mut self, phase: Phase) {
        let secs = self.active_preset().duration_seconds(phase);
        self.phase = phase;
        self.status = TimerStatus::Idle;
        self.total_seconds = secs;
        self.remaining_seconds = secs;
    }

    pub fn select_preset(&mut self, preset_id: &str) -> bool {
        if !self.presets.iter().any(|p| p.id == preset_id) {
            return false;
        }
        self.active_preset_id = preset_id.to_string();
        let secs = self.active_preset().duration_seconds(self.phase);
        self.status = TimerStatus::Idle;
        self.total_seconds = secs;
        self.remaining_seconds = secs;
        true
    }

    pub fn set_custom_durations(
        &mut self,
        focus_minutes: u32,
        short_break_minutes: u32,
        long_break_minutes: u32,
    ) {
        let preset = self.active_preset_mut();
        preset.focus_minutes = focus_minutes.clamp(1, 180);
        preset.short_break_minutes = short_break_minutes.clamp(1, 60);
        preset.long_break_minutes = long_break_minutes.clamp(1, 90);
        if self.status == TimerStatus::Idle {
            let secs = self.active_preset().duration_seconds(self.phase);
            self.total_seconds = secs;
            self.remaining_seconds = secs;
        }
    }

    /// Advances one second if running. Returns `Some(TickOutcome)` when the phase finishes.
    pub fn tick(&mut self, settings: &AppSettings) -> Option<TickOutcome> {
        if self.status != TimerStatus::Running {
            return None;
        }
        if self.remaining_seconds > 1 {
            self.remaining_seconds -= 1;
            return None;
        }
        self.remaining_seconds = 0;
        Some(self.finish_current_phase(settings, true))
    }

    pub fn skip(&mut self, settings: &AppSettings) -> TickOutcome {
        self.finish_current_phase(settings, false)
    }

    fn finish_current_phase(&mut self, settings: &AppSettings, record_history: bool) -> TickOutcome {
        let completed_phase = self.phase;
        let completed_minutes = (self.total_seconds / 60).max(1);
        let cycles = self.active_preset().cycles_before_long_break.max(1);

        let next_phase = match completed_phase {
            Phase::Focus => {
                if record_history {
                    self.completed_focus_in_cycle += 1;
                    self.total_focus_sessions_today += 1;
                    self.total_focus_minutes_today += completed_minutes;
                } else {
                    self.completed_focus_in_cycle += 1;
                }
                if self.completed_focus_in_cycle >= cycles {
                    self.completed_focus_in_cycle = 0;
                    Phase::LongBreak
                } else {
                    Phase::ShortBreak
                }
            }
            Phase::ShortBreak | Phase::LongBreak => Phase::Focus,
        };

        let session_id = self.next_session_id;
        if record_history {
            self.next_session_id += 1;
            let now = Local::now();
            if completed_phase == Phase::Focus {
                let today = now.format("%Y-%m-%d").to_string();
                self.record_daily_focus(&today, completed_minutes);
            }
            self.sessions.insert(
                0,
                CompletedSession {
                    id: session_id,
                    phase: completed_phase,
                    duration_minutes: completed_minutes,
                    completed_at: now.format("%H:%M").to_string(),
                    watch_notified: false,
                },
            );
            if self.sessions.len() > 40 {
                self.sessions.truncate(40);
            }
        }

        let next_secs = self.active_preset().duration_seconds(next_phase);
        self.phase = next_phase;
        self.total_seconds = next_secs;
        self.remaining_seconds = next_secs;

        let should_auto_start = match next_phase {
            Phase::Focus => settings.auto_start_focus,
            Phase::ShortBreak | Phase::LongBreak => settings.auto_start_breaks,
        };
        self.status = if should_auto_start {
            TimerStatus::Running
        } else {
            TimerStatus::Idle
        };

        TickOutcome {
            completed_phase,
            next_phase,
            completed_minutes,
            session_id,
            auto_started: should_auto_start,
            record_history,
        }
    }

    fn record_daily_focus(&mut self, date: &str, minutes: u32) {
        if let Some(existing) = self.daily_stats.iter_mut().find(|d| d.date == date) {
            existing.sessions += 1;
            existing.minutes += minutes;
        } else {
            self.daily_stats.push(DailyFocusStat {
                date: date.to_string(),
                sessions: 1,
                minutes,
            });
            self.daily_stats.sort_by(|a, b| a.date.cmp(&b.date));
            if self.daily_stats.len() > 365 {
                let excess = self.daily_stats.len() - 365;
                self.daily_stats.drain(0..excess);
            }
        }
    }

    pub fn load_daily_stats(&mut self, mut stats: Vec<DailyFocusStat>) {
        stats.sort_by(|a, b| a.date.cmp(&b.date));
        if stats.len() > 365 {
            let excess = stats.len() - 365;
            stats.drain(0..excess);
        }
        let today = Local::now().format("%Y-%m-%d").to_string();
        if let Some(today_stat) = stats.iter().find(|d| d.date == today) {
            self.total_focus_sessions_today = today_stat.sessions;
            self.total_focus_minutes_today = today_stat.minutes;
        }
        self.daily_stats = stats;
    }

    pub fn mark_session_watch_notified(&mut self, session_id: u64) {
        if let Some(item) = self.sessions.iter_mut().find(|s| s.id == session_id) {
            item.watch_notified = true;
        }
    }

    pub fn apply_persisted_presets(&mut self, active_preset_id: String, presets: Vec<TimerPreset>) {
        if !presets.is_empty() {
            self.presets = presets;
        }
        if self.presets.iter().any(|p| p.id == active_preset_id) {
            self.active_preset_id = active_preset_id;
        } else if let Some(first) = self.presets.first() {
            self.active_preset_id = first.id.clone();
        }
        if self.status == TimerStatus::Idle {
            let secs = self.active_preset().duration_seconds(self.phase);
            self.total_seconds = secs;
            self.remaining_seconds = secs;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedConfig {
    pub active_preset_id: String,
    pub presets: Vec<TimerPreset>,
    pub settings: AppSettings,
    #[serde(default)]
    pub break_backgrounds: Vec<BreakBackground>,
    #[serde(default)]
    pub break_bg_cursor: usize,
    #[serde(default)]
    pub watch_driver: Option<WatchDriverKind>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSnapshot {
    pub timer: TimerEngine,
    pub watch: WatchDeviceInfo,
    pub watch_logs: Vec<WatchNotificationLog>,
    pub settings: AppSettings,
    pub break_backgrounds: Vec<BreakBackground>,
    pub active_break_bg_id: Option<String>,
}
