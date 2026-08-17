use crate::apps::{prune_days, Day, DEFAULT_KEEP_DAYS};
use crate::paths::{atomic_write, ensure_dir};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct History {
    #[serde(default = "one")]
    pub v: u64,
    #[serde(default)]
    pub days: BTreeMap<String, Day>,
}

fn one() -> u64 {
    1
}

impl Default for History {
    fn default() -> Self {
        Self {
            v: 1,
            days: BTreeMap::new(),
        }
    }
}

impl History {
    pub fn day_mut(&mut self, key: &str) -> &mut Day {
        self.days.entry(key.to_string()).or_insert_with(Day::new)
    }

    pub fn day(&self, key: &str) -> Day {
        self.days.get(key).cloned().unwrap_or_else(Day::new)
    }

    pub fn add(&mut self, key: &str, app: &str, ms: u64) {
        if app.is_empty() || ms == 0 {
            return;
        }
        let day = self.day_mut(key);
        *day.apps.entry(app.to_string()).or_insert(0) += ms;
        day.total = day.total.saturating_add(ms);
    }

    pub fn prune(&mut self, today: &str, keep_days: u32) {
        self.days = prune_days(&self.days, today, keep_days.max(1));
    }
}

pub fn history_path(state_dir: &Path) -> PathBuf {
    state_dir.join("history.json")
}

pub fn snapshot_path(state_dir: &Path) -> PathBuf {
    state_dir.join("snapshot.json")
}

pub fn load_history(path: &Path) -> History {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return History::default(),
    };
    let value: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return History::default(),
    };
    if value.get("days").is_some() {
        return serde_json::from_value(value).ok().map(|mut h: History| {
            if h.v == 0 {
                h.v = 1;
            }
            h
        }).unwrap_or_default();
    }
    match serde_json::from_value::<BTreeMap<String, Day>>(value) {
        Ok(days) => History { v: 1, days },
        Err(_) => History::default(),
    }
}

pub fn save_history(path: &Path, history: &History) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    let mut buf = serde_json::to_vec_pretty(history)?;
    buf.push(b'\n');
    atomic_write(path, &buf)
}

pub fn save_snapshot(path: &Path, value: &serde_json::Value) -> io::Result<()> {
    let mut buf = serde_json::to_vec(value)?;
    buf.push(b'\n');
    crate::paths::atomic_write_relaxed(path, &buf)
}

pub fn load_snapshot(path: &Path) -> Option<serde_json::Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn normalize_keep_days(value: u32) -> u32 {
    value.clamp(1, 3650).max(1).min(365)
}

#[allow(dead_code)]
pub fn default_keep() -> u32 {
    DEFAULT_KEEP_DAYS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_prune() {
        let mut h = History::default();
        h.add("2026-08-01", "brave", 1000);
        h.add("2026-08-17", "brave", 2000);
        h.add("2026-08-17", "foot", 500);
        assert_eq!(h.day("2026-08-17").total, 2500);
        h.prune("2026-08-17", 7);
        assert!(h.days.get("2026-08-01").is_none());
        assert_eq!(h.day("2026-08-17").apps["brave"], 2000);
    }

    #[test]
    fn load_legacy_map() {
        let dir = std::env::temp_dir().join(format!(
            "omascreentime-store-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.json");
        fs::write(&path, r#"{"2026-08-17":{"total":10,"apps":{"a":10}}}"#).unwrap();
        let h = load_history(&path);
        assert_eq!(h.day("2026-08-17").total, 10);
        let _ = fs::remove_dir_all(dir);
    }
}
