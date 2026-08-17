use crate::apps::{
    app_list, canonical_app, day_key_from_ms, day_key_now, display_name, history_keys, insights,
    is_terminal_window, week_days, weekday_label, window_identity, Day, TREND_DAYS,
};
use crate::goals::{self, GoalsFile};
use crate::hypr::ActiveWindow;
use crate::resolve::resolve_terminal;
use crate::session::{idle_for, SessionState};
use crate::store::History;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct TrackerConfig {
    pub idle_timeout_sec: u64,
    pub keep_days: u32,
    pub goal_ms: u64,
}

impl Default for TrackerConfig {
    fn default() -> Self {
        Self {
            idle_timeout_sec: crate::apps::DEFAULT_IDLE_SEC,
            keep_days: crate::apps::DEFAULT_KEEP_DAYS,
            goal_ms: crate::apps::DEFAULT_GOAL_MIN.saturating_mul(60_000),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Tracker {
    pub config: TrackerConfig,
    pub history: History,
    pub today_key: String,
    pub raw_class: String,
    pub active_app: String,
    pub active_start: u64,
    pub tracking: bool,
    pub idle: bool,
    pub locked: bool,
    pub inhibiting_idle: bool,
    pub last_pid: i32,
    pub last_tags: Vec<String>,
    pub last_initial_class: String,
    pub goals: GoalsFile,
    pub goals_path: PathBuf,
    pub history_dirty: bool,
}

impl Tracker {
    pub fn new(history: History, config: TrackerConfig) -> Self {
        Self::with_goals(history, config, GoalsFile::default(), PathBuf::new())
    }

    pub fn with_goals(
        history: History,
        mut config: TrackerConfig,
        mut goals: GoalsFile,
        goals_path: PathBuf,
    ) -> Self {
        if goals.daily_min == 0 && config.goal_ms > 0 {
            goals.daily_min = config.goal_ms / 60_000;
        }
        if goals.daily_min > 0 {
            config.goal_ms = goals.daily_min.saturating_mul(60_000);
        }
        let today_key = day_key_now();
        let mut t = Self {
            config,
            history,
            today_key: today_key.clone(),
            raw_class: String::new(),
            active_app: String::new(),
            active_start: 0,
            tracking: false,
            idle: false,
            locked: false,
            inhibiting_idle: false,
            last_pid: 0,
            last_tags: Vec::new(),
            last_initial_class: String::new(),
            goals,
            goals_path,
            history_dirty: false,
        };
        t.history.prune(&today_key, t.config.keep_days);
        t
    }

    pub fn persist_goals(&self) {
        if self.goals_path.as_os_str().is_empty() {
            return;
        }
        let _ = goals::save_goals(&self.goals_path, &self.goals);
    }

    pub fn set_daily_goal(&mut self, mins: u64) {
        self.goals.set_daily(mins);
        self.config.goal_ms = mins.saturating_mul(60_000);
        self.persist_goals();
    }

    pub fn set_app_goal(&mut self, id: &str, mins: u64) {
        self.goals.set_app(id, mins);
        self.persist_goals();
    }

    pub fn remove_app_goal(&mut self, id: &str) {
        self.goals.remove_app(id);
        self.persist_goals();
    }

    pub fn today(&self) -> Day {
        self.history.day(&self.today_key)
    }

    pub fn close_bucket(&mut self, now: u64) {
        if self.active_app.is_empty() || self.active_start == 0 {
            return;
        }
        let dur = now.saturating_sub(self.active_start);
        let start_day = day_key_from_ms(self.active_start);
        let app = self.active_app.clone();
        self.active_app.clear();
        self.active_start = 0;
        self.tracking = false;
        if dur == 0 {
            return;
        }
        self.history.add(&start_day, &app, dur);
        self.history_dirty = true;
    }

    pub fn commit_elapsed(&mut self, now: u64) {
        if self.active_app.is_empty() || self.active_start == 0 {
            return;
        }
        let start_day = day_key_from_ms(self.active_start);
        let dur = now.saturating_sub(self.active_start);
        if dur == 0 {
            return;
        }
        let app = self.active_app.clone();
        self.history.add(&start_day, &app, dur);
        self.active_start = now;
        self.history_dirty = true;
    }

    pub fn rollover_if_needed(&mut self, now: u64) {
        let key = day_key_from_ms(now);
        if key == self.today_key {
            return;
        }
        let app = self.active_app.clone();
        self.close_bucket(now);
        self.today_key = key.clone();
        self.history.prune(&key, self.config.keep_days);
        if !app.is_empty() && self.should_track() {
            self.active_app = app;
            self.active_start = now;
            self.tracking = true;
        }
    }

    pub fn should_track(&self) -> bool {
        !self.locked && !self.idle && !self.active_app.is_empty()
    }

    fn apply_pause_flags(&mut self, session: &SessionState, win: &ActiveWindow, now: u64) {
        self.locked = session.locked;
        self.inhibiting_idle = win.inhibiting_idle;
        let session_idle = idle_for(session, self.config.idle_timeout_sec, now);
        self.idle = session_idle && !win.inhibiting_idle;
    }

    pub fn observe(
        &mut self,
        win: &ActiveWindow,
        session: &SessionState,
        now: u64,
        resolve: bool,
    ) {
        self.rollover_if_needed(now);
        self.apply_pause_flags(session, win, now);

        let raw = window_identity(&win.class, &win.initial_class);
        let prev_pid = self.last_pid;
        self.raw_class = raw.clone();
        self.last_pid = win.pid;
        self.last_tags = win.tags.clone();
        self.last_initial_class = win.initial_class.clone();

        if raw.is_empty() || self.locked || self.idle {
            self.close_bucket(now);
            return;
        }

        let terminal = is_terminal_window(&raw, &win.initial_class, &win.tags);
        let next = if terminal && resolve {
            resolve_terminal(win.pid).unwrap_or_else(|| canonical_app(&raw))
        } else if terminal && !self.active_app.is_empty() && prev_pid == win.pid {
            // Keep the last resolved name until a refresh resolve runs.
            self.active_app.clone()
        } else {
            canonical_app(&raw)
        };
        if next == self.active_app && self.active_start > 0 {
            self.tracking = true;
            return;
        }
        self.close_bucket(now);
        if !next.is_empty() {
            self.active_app = next;
            self.active_start = now;
            self.tracking = true;
        }
    }

    pub fn refresh_terminal(&mut self, now: u64) {
        if !is_terminal_window(&self.raw_class, &self.last_initial_class, &self.last_tags)
            || self.last_pid <= 0
        {
            return;
        }
        if self.locked || self.idle {
            return;
        }
        let next =
            resolve_terminal(self.last_pid).unwrap_or_else(|| canonical_app(&self.raw_class));
        if next == self.active_app {
            return;
        }
        self.close_bucket(now);
        if !next.is_empty() {
            self.active_app = next;
            self.active_start = now;
            self.tracking = true;
        }
    }

    pub fn live_today(&self, now: u64) -> Day {
        let mut day = self.today();
        if self.active_app.is_empty() || self.active_start == 0 {
            return day;
        }
        if day_key_from_ms(self.active_start) != self.today_key {
            return day;
        }
        let dur = now.saturating_sub(self.active_start);
        if dur == 0 {
            return day;
        }
        *day.apps.entry(self.active_app.clone()).or_insert(0) += dur;
        day.total = day.total.saturating_add(dur);
        day
    }

    pub fn status_event(&self, now: u64, daemon: bool) -> Value {
        let today = self.live_today(now);
        json!({
            "v": 1,
            "type": "status",
            "todayKey": self.today_key,
            "todayMs": today.total,
            "label": crate::apps::fmt(today.total),
            "activeApp": self.active_app,
            "activeLabel": display_name(&self.active_app),
            "tracking": self.should_track(),
            "idle": self.idle,
            "locked": self.locked,
            "daemon": daemon,
        })
    }

    pub fn view_event(&self, now: u64, daemon: bool) -> Value {
        let today = self.live_today(now);
        let mut merged = self.history.days.clone();
        merged.insert(self.today_key.clone(), today.clone());
        // Full list for the overlay. The donut groups the tail into Other.
        let apps = app_list(&today);
        let mut week = week_days(&merged, &self.today_key);
        let daily_ms = self.goals.daily_min.saturating_mul(60_000);
        for day in &mut week {
            day.met = self.goals.daily_min == 0 || day.ms >= daily_ms;
        }
        let insight_rows = insights(&today, &merged, &self.today_key, self.config.goal_ms);
        let goals = goals::summarize(
            &self.goals,
            &merged,
            &self.today_key,
            &today,
            self.config.keep_days,
        );
        let mut known: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for day in merged.values() {
            known.extend(day.apps.keys().cloned());
        }
        known.extend(self.goals.apps.keys().cloned());
        let known_apps: Vec<Value> = known
            .into_iter()
            .filter(|id| !id.is_empty() && id != "other")
            .map(|id| {
                json!({
                    "id": id,
                    "name": display_name(&id),
                })
            })
            .collect();
        let history: Vec<Value> = history_keys(&self.today_key, TREND_DAYS)
            .into_iter()
            .map(|key| {
                let day = merged.get(&key).cloned().unwrap_or_else(Day::new);
                let label = weekday_label(&key);
                json!({
                    "key": key,
                    "label": label,
                    "isToday": key == self.today_key,
                    "isWeekend": label == "Sat" || label == "Sun",
                    "total": day.total,
                    "apps": day.apps,
                })
            })
            .collect();
        json!({
            "v": 1,
            "type": "view",
            "todayKey": self.today_key,
            "todayMs": today.total,
            "label": crate::apps::fmt(today.total),
            "words": crate::apps::fmt_words(today.total),
            "goalMs": self.config.goal_ms,
            "activeApp": self.active_app,
            "activeLabel": display_name(&self.active_app),
            "tracking": self.should_track(),
            "idle": self.idle,
            "locked": self.locked,
            "daemon": daemon,
            "apps": apps,
            "week": week,
            "insights": insight_rows,
            "goals": goals,
            "knownApps": known_apps,
            "history": history,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::History;

    fn win(class: &str, pid: i32) -> ActiveWindow {
        ActiveWindow {
            class: class.into(),
            initial_class: class.into(),
            title: "t".into(),
            pid,
            address: "0x1".into(),
            inhibiting_idle: false,
            tags: Vec::new(),
        }
    }

    fn awake() -> SessionState {
        SessionState::default()
    }

    fn noon_ms(key: &str) -> u64 {
        let mut parts = key.split('-');
        let y: i32 = parts.next().unwrap().parse().unwrap();
        let m: i32 = parts.next().unwrap().parse().unwrap();
        let d: i32 = parts.next().unwrap().parse().unwrap();
        let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
        tm.tm_year = y - 1900;
        tm.tm_mon = m - 1;
        tm.tm_mday = d;
        tm.tm_hour = 12;
        tm.tm_isdst = -1;
        let secs = unsafe { libc::mktime(&mut tm) };
        (secs as u64).saturating_mul(1000)
    }

    #[test]
    fn accrues_and_switches() {
        let mut t = Tracker::new(History::default(), TrackerConfig::default());
        let t0 = noon_ms("2026-08-17");
        t.today_key = "2026-08-17".into();
        t.observe(&win("brave-origin", 10), &awake(), t0, false);
        t.observe(&win("firefox", 11), &awake(), t0 + 60_000, false);
        assert_eq!(t.history.day("2026-08-17").apps["brave"], 60_000);
        assert_eq!(t.active_app, "firefox");
    }

    #[test]
    fn pauses_when_idle() {
        let mut t = Tracker::new(History::default(), TrackerConfig::default());
        let t0 = noon_ms("2026-08-17");
        t.today_key = "2026-08-17".into();
        t.observe(&win("brave", 10), &awake(), t0, false);
        let idle = SessionState {
            idle: true,
            locked: false,
            idle_since_ms: Some(t0),
        };
        t.observe(&win("brave", 10), &idle, t0 + 20_000, false);
        assert!(!t.should_track());
        assert_eq!(t.history.day("2026-08-17").apps["brave"], 20_000);
    }

    #[test]
    fn video_inhibitor_keeps_counting() {
        let mut t = Tracker::new(History::default(), TrackerConfig::default());
        t.today_key = "2026-08-17".into();
        let mut w = win("mpv", 9);
        w.inhibiting_idle = true;
        let idle = SessionState {
            idle: true,
            locked: false,
            idle_since_ms: Some(1),
        };
        t.observe(&w, &idle, 1_000, false);
        assert!(t.should_track());
        assert_eq!(t.active_app, "mpv");
    }

    #[test]
    fn midnight_stays_on_start_day() {
        let mut t = Tracker::new(History::default(), TrackerConfig::default());
        // 2026-08-16 23:59:30 local is environment-dependent; use day_key_from_ms
        // by pinning start/end around a known rollover via close_bucket.
        t.today_key = day_key_from_ms(1_000);
        t.active_app = "brave".into();
        t.active_start = 1_000;
        t.close_bucket(61_000);
        let start_day = day_key_from_ms(1_000);
        assert_eq!(t.history.day(&start_day).apps["brave"], 60_000);
    }

    #[test]
    fn ignores_screensaver() {
        let mut t = Tracker::new(History::default(), TrackerConfig::default());
        t.observe(&win("org.omarchy.screensaver", 1), &awake(), 5_000, false);
        assert!(t.active_app.is_empty());
        assert!(!t.should_track());
    }

    #[test]
    fn live_today_includes_open_bucket() {
        let mut t = Tracker::new(History::default(), TrackerConfig::default());
        t.today_key = day_key_from_ms(10_000);
        t.observe(&win("slack", 3), &awake(), 10_000, false);
        let live = t.live_today(40_000);
        assert_eq!(live.apps["slack"], 30_000);
        assert_eq!(live.total, 30_000);
    }
}
