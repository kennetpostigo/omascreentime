use crate::apps::{
    display_name, fmt, prev_key, week_keys, Day, DEFAULT_GOAL_MIN,
};
use crate::paths::{atomic_write, ensure_dir};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalsFile {
    #[serde(default = "one")]
    pub v: u64,
    #[serde(default = "default_daily", rename = "dailyMin")]
    pub daily_min: u64,
    #[serde(default)]
    pub apps: BTreeMap<String, u64>,
}

fn one() -> u64 {
    1
}

fn default_daily() -> u64 {
    DEFAULT_GOAL_MIN
}

impl Default for GoalsFile {
    fn default() -> Self {
        Self {
            v: 1,
            daily_min: DEFAULT_GOAL_MIN,
            apps: BTreeMap::new(),
        }
    }
}

impl GoalsFile {
    pub fn set_daily(&mut self, mins: u64) {
        self.daily_min = mins;
    }

    pub fn set_app(&mut self, id: &str, mins: u64) {
        let id = id.trim();
        if id.is_empty() {
            return;
        }
        if mins == 0 {
            self.apps.remove(id);
        } else {
            self.apps.insert(id.to_string(), mins);
        }
    }

    pub fn remove_app(&mut self, id: &str) {
        self.apps.remove(id);
    }
}

pub fn goals_path(state_dir: &Path) -> PathBuf {
    state_dir.join("goals.json")
}

pub fn goals_file_ok(path: &Path) -> bool {
    match fs::read_to_string(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => true,
        Ok(text) => serde_json::from_str::<GoalsFile>(&text).is_ok(),
        Err(_) => false,
    }
}

pub fn load_goals(path: &Path) -> GoalsFile {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return GoalsFile::default(),
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_goals(path: &Path, goals: &GoalsFile) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    let mut buf = serde_json::to_vec_pretty(goals)?;
    buf.push(b'\n');
    atomic_write(path, &buf)
}

fn met_total(ms: u64, goal_min: u64) -> bool {
    goal_min > 0 && ms >= goal_min.saturating_mul(60_000)
}

fn day_app_ms(days: &BTreeMap<String, Day>, key: &str, app: &str) -> u64 {
    days.get(key)
        .and_then(|d| d.apps.get(app))
        .copied()
        .unwrap_or(0)
}

fn current_streak(today: &str, keep: u32, hit: impl Fn(&str) -> bool) -> u32 {
    let mut n = 0u32;
    let mut key = today.to_string();
    for _ in 0..keep {
        if !hit(&key) {
            break;
        }
        n += 1;
        key = prev_key(&key);
    }
    n
}

fn best_streak(today: &str, keep: u32, hit: impl Fn(&str) -> bool) -> u32 {
    let mut best = 0u32;
    let mut run = 0u32;
    let mut key = today.to_string();
    for _ in 0..keep {
        if hit(&key) {
            run += 1;
            if run > best {
                best = run;
            }
        } else {
            run = 0;
        }
        key = prev_key(&key);
    }
    best
}

fn week_score(today: &str, hit: impl Fn(&str) -> bool) -> (u32, u32) {
    let mut hits = 0u32;
    let mut misses = 0u32;
    for key in week_keys(today) {
        if hit(&key) {
            hits += 1;
        } else {
            misses += 1;
        }
    }
    (hits, misses)
}

pub fn summarize(
    goals: &GoalsFile,
    days: &BTreeMap<String, Day>,
    today_key: &str,
    today: &Day,
    keep_days: u32,
) -> Value {
    let keep = keep_days.max(7);
    let daily_min = goals.daily_min;
    let daily_ms = daily_min.saturating_mul(60_000);
    let today_ms = today.total;
    let daily_met = met_total(today_ms, daily_min);
    let daily_hit = |key: &str| {
        let ms = if key == today_key {
            today_ms
        } else {
            days.get(key).map(|d| d.total).unwrap_or(0)
        };
        met_total(ms, daily_min)
    };
    let streak = current_streak(today_key, keep, daily_hit);
    let best = best_streak(today_key, keep, daily_hit);
    let (week_hits, week_misses) = week_score(today_key, daily_hit);

    let mut apps = Vec::new();
    for (id, &mins) in &goals.apps {
        if mins == 0 {
            continue;
        }
        let today_app = today.apps.get(id).copied().unwrap_or(0);
        let app_hit = |key: &str| {
            let ms = if key == today_key {
                today_app
            } else {
                day_app_ms(days, key, id)
            };
            met_total(ms, mins)
        };
        let (wh, wm) = week_score(today_key, app_hit);
        apps.push(json!({
            "id": id,
            "name": display_name(id),
            "dailyMin": mins,
            "todayMs": today_app,
            "met": met_total(today_app, mins),
            "streak": current_streak(today_key, keep, app_hit),
            "best": best_streak(today_key, keep, app_hit),
            "weekHits": wh,
            "weekMisses": wm,
            "label": fmt(today_app),
            "target": fmt(mins.saturating_mul(60_000)),
        }));
    }

    json!({
        "dailyMin": daily_min,
        "dailyMs": daily_ms,
        "todayMs": today_ms,
        "met": daily_met,
        "streak": streak,
        "best": best,
        "weekHits": week_hits,
        "weekMisses": week_misses,
        "label": fmt(today_ms),
        "target": if daily_min == 0 { "off".to_string() } else { fmt(daily_ms) },
        "apps": apps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day_with(total: u64, apps: &[(&str, u64)]) -> Day {
        let mut d = Day::new();
        d.total = total;
        for (k, v) in apps {
            d.apps.insert((*k).into(), *v);
        }
        d
    }

    #[test]
    fn streak_counts_back_from_today() {
        let mut days = BTreeMap::new();
        days.insert("2026-08-15".into(), day_with(8 * 3_600_000, &[]));
        days.insert("2026-08-16".into(), day_with(8 * 3_600_000, &[]));
        let today = day_with(8 * 3_600_000, &[]);
        let mut g = GoalsFile::default();
        g.daily_min = 480;
        let sum = summarize(&g, &days, "2026-08-17", &today, 31);
        assert_eq!(sum["streak"], 3);
        assert_eq!(sum["weekHits"], 3);
        assert_eq!(sum["met"], true);
    }

    #[test]
    fn miss_today_breaks_streak() {
        let mut days = BTreeMap::new();
        days.insert("2026-08-16".into(), day_with(8 * 3_600_000, &[]));
        let today = day_with(10 * 60_000, &[]);
        let mut g = GoalsFile::default();
        g.daily_min = 480;
        let sum = summarize(&g, &days, "2026-08-17", &today, 31);
        assert_eq!(sum["streak"], 0);
        assert_eq!(sum["met"], false);
    }

    #[test]
    fn missing_goals_file_is_ok() {
        let path = std::env::temp_dir().join(format!(
            "omascreentime-goals-missing-{}",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);
        assert!(goals_file_ok(&path));
    }

    #[test]
    fn corrupt_goals_file_is_not_ok() {
        let path = std::env::temp_dir().join(format!(
            "omascreentime-goals-bad-{}",
            std::process::id()
        ));
        fs::write(&path, "{not-json").unwrap();
        assert!(!goals_file_ok(&path));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn app_goal_tracks_independently() {
        let mut days = BTreeMap::new();
        days.insert("2026-08-16".into(), day_with(200_000, &[("grok", 2 * 3_600_000)]));
        let today = day_with(200_000, &[("grok", 2 * 3_600_000)]);
        let mut g = GoalsFile::default();
        g.daily_min = 0;
        g.set_app("grok", 60);
        let sum = summarize(&g, &days, "2026-08-17", &today, 31);
        let apps = sum["apps"].as_array().unwrap();
        assert_eq!(apps[0]["id"], "grok");
        assert_eq!(apps[0]["met"], true);
        assert_eq!(apps[0]["streak"], 2);
    }
}
