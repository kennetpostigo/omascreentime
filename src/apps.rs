use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[allow(dead_code)]
pub const DONUT_MAX_SLICES: usize = 6;
pub const MIN_LIST_MS: u64 = 5_000;
pub const DEFAULT_KEEP_DAYS: u32 = 31;
pub const DEFAULT_IDLE_SEC: u64 = 60;
pub const DEFAULT_GOAL_MIN: u64 = 480;

const WEEKDAY_NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

const BROWSER_ALIASES: &[(&str, &str)] = &[
    ("zen-bin", "zen"),
    ("zen_browser", "zen"),
    ("zen", "zen"),
    ("firefox", "firefox"),
    ("librewolf", "librewolf"),
    ("waterfox", "waterfox"),
    ("tor-browser", "tor-browser"),
    ("mullvad-browser", "mullvad-browser"),
    ("google-chrome", "google-chrome"),
    ("chrome", "google-chrome"),
    ("chromium", "chromium"),
    ("brave", "brave"),
    ("brave-browser", "brave"),
    ("brave-origin", "brave"),
    ("vivaldi", "vivaldi"),
    ("microsoft-edge", "microsoft-edge"),
    ("edge", "microsoft-edge"),
];

const TERMINALS: &[&str] = &[
    "foot",
    "alacritty",
    "kitty",
    "ghostty",
    "wezterm",
    "konsole",
    "gnome-terminal",
    "tilix",
    "xfce4-terminal",
    "termite",
    "st",
    "xterm",
    "rio",
    "warp",
    "terminator",
    "com.mitchellh.ghostty",
    "org.wezfurlong.wezterm",
];

const IGNORED: &[&str] = &[
    "",
    "null",
    "desktop",
    "org.omarchy.screensaver",
    "hyprlock",
    "swaylock",
];

const DISPLAY_NAMES: &[(&str, &str)] = &[
    ("zen", "Zen"),
    ("firefox", "Firefox"),
    ("librewolf", "LibreWolf"),
    ("google-chrome", "Chrome"),
    ("chromium", "Chromium"),
    ("brave", "Brave"),
    ("vivaldi", "Vivaldi"),
    ("microsoft-edge", "Edge"),
    ("code", "VS Code"),
    ("code-url-handler", "VS Code"),
    ("slack", "Slack"),
    ("discord", "Discord"),
    ("spotify", "Spotify"),
    ("obsidian", "Obsidian"),
    ("steam", "Steam"),
    ("steamwebhelper", "Steam"),
    ("tensaku", "Tensaku"),
    ("dev.tensaku.Tensaku", "Tensaku"),
    ("ghostty", "Ghostty"),
    ("foot", "foot"),
    ("alacritty", "Alacritty"),
    ("kitty", "Kitty"),
    ("org.mozilla.firefox", "Firefox"),
    ("nvim", "Neovim"),
    ("neovim", "Neovim"),
    ("lazyvim", "LazyVim"),
    ("nautilus", "Files"),
    ("org.gnome.nautilus", "Files"),
    ("nautiluspreviewer", "Files Preview"),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Day {
    pub total: u64,
    #[serde(default)]
    pub apps: BTreeMap<String, u64>,
}

impl Day {
    pub fn new() -> Self {
        Self {
            total: 0,
            apps: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRow {
    pub id: String,
    pub name: String,
    pub ms: u64,
    pub pct: u32,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeekDay {
    pub key: String,
    pub label: String,
    pub ms: u64,
    #[serde(rename = "isToday")]
    pub is_today: bool,
    #[serde(rename = "isWeekend", default)]
    pub is_weekend: bool,
    #[serde(default)]
    pub met: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Insight {
    pub label: String,
    pub value: String,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn pad2(n: i32) -> String {
    format!("{n:02}")
}

pub fn day_key_from_ms(ms: u64) -> String {
    let secs = (ms / 1000) as libc::time_t;
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe {
        libc::localtime_r(&secs, &mut tm);
    }
    format!(
        "{:04}-{}-{}",
        tm.tm_year + 1900,
        pad2(tm.tm_mon + 1),
        pad2(tm.tm_mday)
    )
}

pub fn day_key_now() -> String {
    day_key_from_ms(now_ms())
}

pub fn prev_key(key: &str) -> String {
    let (y, m, d) = parse_key(key).unwrap_or((1970, 1, 1));
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    tm.tm_year = y - 1900;
    tm.tm_mon = m - 1;
    tm.tm_mday = d - 1;
    tm.tm_hour = 12;
    tm.tm_isdst = -1;
    let secs = unsafe { libc::mktime(&mut tm) };
    if secs < 0 {
        return key.to_string();
    }
    day_key_from_ms((secs as u64).saturating_mul(1000))
}

fn parse_key(key: &str) -> Option<(i32, i32, i32)> {
    let mut parts = key.split('-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    Some((y, m, d))
}

pub fn week_keys(today: &str) -> Vec<String> {
    history_keys(today, 7)
}

pub fn history_keys(today: &str, days: u32) -> Vec<String> {
    let n = days.max(1) as usize;
    let mut keys = Vec::with_capacity(n);
    let mut key = today.to_string();
    for _ in 0..n {
        keys.push(key.clone());
        key = prev_key(&key);
    }
    keys.reverse();
    keys
}

pub const TREND_DAYS: u32 = 14;

pub fn weekday_label(key: &str) -> String {
    let (y, m, d) = match parse_key(key) {
        Some(v) => v,
        None => return key.to_string(),
    };
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    tm.tm_year = y - 1900;
    tm.tm_mon = m - 1;
    tm.tm_mday = d;
    tm.tm_hour = 12;
    tm.tm_isdst = -1;
    let secs = unsafe { libc::mktime(&mut tm) };
    if secs < 0 {
        return key.to_string();
    }
    WEEKDAY_NAMES[tm.tm_wday.clamp(0, 6) as usize].to_string()
}

pub fn relative_day_label(key: &str, today: &str) -> String {
    if key == today {
        return "Today".into();
    }
    if key == prev_key(today) {
        return "Yesterday".into();
    }
    weekday_label(key)
}

pub fn is_steam_client(id: &str) -> bool {
    let n = id.to_lowercase();
    n == "steam"
        || n == "steamwebhelper"
        || n == "steamos"
        || n.starts_with("steamwebhelper")
        || n == "com.valvesoftware.steam"
        || n.ends_with(".steam")
}

pub fn window_identity(class: &str, initial_class: &str) -> String {
    for candidate in [class, initial_class] {
        let trimmed = candidate.trim();
        if !trimmed.is_empty() && !is_ignored(trimmed) {
            return canonical_app(trimmed);
        }
    }
    String::new()
}

pub fn last_component(name: &str) -> &str {
    name.rsplit(['.', '/']).next().unwrap_or(name)
}

pub fn canonical_app(name: &str) -> String {
    if name.is_empty() {
        return String::new();
    }
    let raw = last_component(name).to_string();
    let lower = raw.to_lowercase();
    if is_steam_client(&lower) {
        return "steam".to_string();
    }
    for (from, to) in BROWSER_ALIASES {
        if lower == *from {
            return (*to).to_string();
        }
    }
    raw
}

pub fn display_name(id: &str) -> String {
    if id.is_empty() {
        return String::new();
    }
    let lower = id.to_lowercase();
    for (from, to) in DISPLAY_NAMES {
        if lower == *from {
            return (*to).to_string();
        }
    }
    let leaf = last_component(id);
    let mut out = String::new();
    let mut cap = true;
    for ch in leaf.chars() {
        if ch == '-' || ch == '_' {
            out.push(' ');
            cap = true;
            continue;
        }
        if cap {
            for c in ch.to_uppercase() {
                out.push(c);
            }
            cap = false;
        } else {
            out.push(ch);
        }
    }
    if out.is_empty() {
        id.to_string()
    } else {
        out
    }
}

fn terminal_token_match(hay: &str, term: &str) -> bool {
    if hay == term {
        return true;
    }
    if let Some(prefix) = hay.strip_suffix(term) {
        if prefix.ends_with('.') || prefix.ends_with('-') {
            return true;
        }
    }
    if let Some(suffix) = hay.strip_prefix(term) {
        if suffix.starts_with('.') || suffix.starts_with('-') {
            return true;
        }
    }
    let t = term.as_bytes();
    hay.as_bytes().windows(t.len() + 2).any(|w| {
        (w[0] == b'.' || w[0] == b'-')
            && (w[w.len() - 1] == b'.' || w[w.len() - 1] == b'-')
            && &w[1..w.len() - 1] == t
    })
}

pub fn is_terminal(class: &str) -> bool {
    if class.is_empty() {
        return false;
    }
    let c = class.to_ascii_lowercase();
    TERMINALS.iter().any(|term| terminal_token_match(&c, term))
}

pub fn has_terminal_tag(tags: &[String]) -> bool {
    tags.iter().any(|tag| {
        let n = tag.trim().trim_end_matches('*').to_lowercase();
        n == "terminal" || n.ends_with("-terminal") || n.ends_with(".terminal")
    })
}

pub fn is_terminal_window(class: &str, initial_class: &str, tags: &[String]) -> bool {
    is_terminal(class) || is_terminal(initial_class) || has_terminal_tag(tags)
}

pub fn is_ignored(class: &str) -> bool {
    let c = class.trim().to_lowercase();
    IGNORED.contains(&c.as_str())
}

pub fn fmt(ms: u64) -> String {
    if ms == 0 {
        return "0m".into();
    }
    if ms < 60_000 {
        return format!("{}s", (ms / 1000).max(1));
    }
    let mins = ((ms as f64) / 60_000.0).round() as u64;
    if mins < 60 {
        return format!("{mins}m");
    }
    let h = mins / 60;
    let m = mins % 60;
    if m == 0 {
        format!("{h}h")
    } else {
        format!("{h}h {m}m")
    }
}

pub fn fmt_words(ms: u64) -> String {
    if ms == 0 {
        return "0 MINUTES".into();
    }
    if ms < 60_000 {
        let s = (ms / 1000).max(1);
        return if s == 1 {
            "1 SECOND".into()
        } else {
            format!("{s} SECONDS")
        };
    }
    let mins = ((ms as f64) / 60_000.0).round() as u64;
    if mins < 60 {
        return if mins == 1 {
            "1 MINUTE".into()
        } else {
            format!("{mins} MINUTES")
        };
    }
    let h = mins / 60;
    let m = mins % 60;
    let mut part = if h == 1 {
        "1 HOUR".to_string()
    } else {
        format!("{h} HOURS")
    };
    if m > 0 {
        part.push_str(&format!(" {m} MINUTES"));
    }
    part
}

pub fn fmt_delta(ms: i64) -> String {
    let sign = if ms < 0 { "-" } else { "+" };
    format!("{sign}{}", fmt(ms.unsigned_abs()))
}

pub fn app_list(day: &Day) -> Vec<AppRow> {
    let mut out: Vec<AppRow> = day
        .apps
        .iter()
        .filter_map(|(id, &ms)| {
            if ms < MIN_LIST_MS {
                return None;
            }
            let pct = if day.total > 0 {
                ((ms as f64) * 100.0 / (day.total as f64)).round() as u32
            } else {
                0
            };
            Some(AppRow {
                id: id.clone(),
                name: display_name(id),
                ms,
                pct,
                kind: "app".into(),
            })
        })
        .collect();
    out.sort_by(|a, b| b.ms.cmp(&a.ms).then_with(|| a.id.cmp(&b.id)));
    out
}

#[allow(dead_code)]
pub fn grouped_apps(apps: &[AppRow], max_slices: usize) -> Vec<AppRow> {
    if apps.len() <= max_slices {
        return apps.to_vec();
    }
    if max_slices == 0 {
        return Vec::new();
    }
    let keep = max_slices.saturating_sub(1);
    let mut head = apps.iter().take(keep).cloned().collect::<Vec<_>>();
    let tail_ms: u64 = apps.iter().skip(keep).map(|a| a.ms).sum();
    let total: u64 = apps.iter().map(|a| a.ms).sum();
    let pct = if total > 0 {
        ((tail_ms as f64) * 100.0 / (total as f64)).round() as u32
    } else {
        0
    };
    head.push(AppRow {
        id: "other".into(),
        name: "Other".into(),
        ms: tail_ms,
        pct,
        kind: "other".into(),
    });
    head
}

pub fn total_for(days: &BTreeMap<String, Day>, key: &str) -> u64 {
    days.get(key).map(|d| d.total).unwrap_or(0)
}

pub fn week_days(days: &BTreeMap<String, Day>, today: &str) -> Vec<WeekDay> {
    week_keys(today)
        .into_iter()
        .map(|key| {
            let is_today = key == today;
            let label = weekday_label(&key);
            let is_weekend = label == "Sat" || label == "Sun";
            WeekDay {
                label,
                ms: total_for(days, &key),
                is_today,
                is_weekend,
                met: false,
                key,
            }
        })
        .collect()
}

pub fn busiest_week_day(days: &BTreeMap<String, Day>, today: &str) -> (String, u64) {
    let mut best_key = today.to_string();
    let mut best_total = 0u64;
    for key in week_keys(today) {
        let total = total_for(days, &key);
        if total > best_total {
            best_key = key;
            best_total = total;
        }
    }
    (best_key, best_total)
}

pub fn prune_days(days: &BTreeMap<String, Day>, today: &str, keep_days: u32) -> BTreeMap<String, Day> {
    if keep_days == 0 {
        return BTreeMap::new();
    }
    let mut cutoff = today.to_string();
    for _ in 1..keep_days {
        cutoff = prev_key(&cutoff);
    }
    days.iter()
        .filter(|(k, _)| k.as_str() >= cutoff.as_str())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

pub fn insights(today: &Day, days: &BTreeMap<String, Day>, today_key: &str, goal_ms: u64) -> Vec<Insight> {
    let mut list = Vec::new();
    if today.total < MIN_LIST_MS {
        return list;
    }
    let apps = app_list(today);
    if let Some(top) = apps.first() {
        list.push(Insight {
            label: "Top app".into(),
            value: format!("{} · {} ({}%)", top.name, fmt(top.ms), top.pct),
        });
    }
    let yesterday = total_for(days, &prev_key(today_key));
    if yesterday > 0 {
        list.push(Insight {
            label: "vs yesterday".into(),
            value: fmt_delta(today.total as i64 - yesterday as i64),
        });
    }
    let (busy_key, busy_total) = busiest_week_day(days, today_key);
    if busy_total > 0 {
        list.push(Insight {
            label: "Busiest day (7d)".into(),
            value: format!("{} · {}", relative_day_label(&busy_key, today_key), fmt(busy_total)),
        });
    }
    if goal_ms > 0 {
        if today.total >= goal_ms {
            list.push(Insight {
                label: "Daily goal".into(),
                value: format!("met · {}", fmt(today.total)),
            });
        } else {
            list.push(Insight {
                label: "Daily goal".into(),
                value: format!("{} left of {}", fmt(goal_ms - today.total), fmt(goal_ms)),
            });
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_compact() {
        assert_eq!(fmt(0), "0m");
        assert_eq!(fmt(1_500), "1s");
        assert_eq!(fmt(45_000), "45s");
        assert_eq!(fmt(23 * 60_000), "23m");
        assert_eq!(fmt(3 * 3_600_000), "3h");
        assert_eq!(fmt(2 * 3_600_000 + 14 * 60_000), "2h 14m");
    }

    #[test]
    fn fmt_words_units() {
        assert_eq!(fmt_words(0), "0 MINUTES");
        assert_eq!(fmt_words(1_000), "1 SECOND");
        assert_eq!(fmt_words(12 * 60_000), "12 MINUTES");
        assert_eq!(fmt_words(2 * 3_600_000 + 14 * 60_000), "2 HOURS 14 MINUTES");
    }

    #[test]
    fn canonical_folds_browsers() {
        assert_eq!(canonical_app("zen-bin"), "zen");
        assert_eq!(canonical_app("brave-origin"), "brave");
        assert_eq!(canonical_app("chrome"), "google-chrome");
        assert_eq!(canonical_app("foot"), "foot");
        assert_eq!(canonical_app(""), "");
        assert_eq!(canonical_app("steam"), "steam");
        assert_eq!(canonical_app("steamwebhelper"), "steam");
        assert_eq!(window_identity("", "steam"), "steam");
        assert_eq!(display_name("steam"), "Steam");
        assert_eq!(display_name("nvim"), "Neovim");
        assert_eq!(display_name("lazyvim"), "LazyVim");
    }

    #[test]
    fn terminal_matches_ghostty() {
        assert!(is_terminal("com.mitchellh.ghostty"));
        assert!(is_terminal("foot"));
        assert!(is_terminal("Alacritty"));
        assert!(!is_terminal("brave-origin"));
        assert!(!is_terminal(""));
        assert!(has_terminal_tag(&["default-opacity*".into(), "terminal*".into()]));
        assert!(is_terminal_window(
            "unknown",
            "",
            &["terminal*".into()]
        ));
        assert!(!has_terminal_tag(&["default-opacity*".into()]));
    }

    #[test]
    fn ignored_desktop() {
        assert!(is_ignored(""));
        assert!(is_ignored("org.omarchy.screensaver"));
        assert!(is_ignored("hyprlock"));
        assert!(!is_ignored("foot"));
    }

    #[test]
    fn day_key_roundtrip() {
        let key = day_key_from_ms(1_755_302_400_000);
        assert_eq!(key.len(), 10);
        let prev = prev_key(&key);
        assert_ne!(prev, key);
        assert_eq!(prev_key(&prev_key(&prev_key("2026-01-01"))), "2025-12-29");
    }

    #[test]
    fn week_keys_are_seven() {
        let keys = week_keys("2026-08-17");
        assert_eq!(keys.len(), 7);
        assert_eq!(keys[6], "2026-08-17");
        assert_eq!(keys[0], "2026-08-11");
    }

    #[test]
    fn prune_keeps_window() {
        let mut days = BTreeMap::new();
        days.insert("2026-08-01".into(), Day::new());
        days.insert("2026-08-16".into(), Day::new());
        days.insert("2026-08-17".into(), Day::new());
        let kept = prune_days(&days, "2026-08-17", 7);
        assert!(!kept.contains_key("2026-08-01"));
        assert!(kept.contains_key("2026-08-16"));
        assert!(kept.contains_key("2026-08-17"));
    }

    #[test]
    fn grouped_collapses_tail() {
        let apps: Vec<AppRow> = (0..8)
            .map(|i| AppRow {
                id: format!("a{i}"),
                name: format!("A{i}"),
                ms: (8 - i) * 60_000,
                pct: 10,
                kind: "app".into(),
            })
            .collect();
        let grouped = grouped_apps(&apps, 6);
        assert_eq!(grouped.len(), 6);
        assert_eq!(grouped[5].id, "other");
        assert_eq!(grouped[5].ms, (3 + 2 + 1) * 60_000);
    }

    #[test]
    fn app_list_drops_under_five_seconds() {
        let mut day = Day::new();
        day.apps.insert("brave".into(), 5 * 60_000);
        day.apps.insert("x".into(), 4_000);
        day.total = 5 * 60_000 + 4_000;
        let list = app_list(&day);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "brave");
        assert_eq!(list[0].name, "Brave");
    }

    #[test]
    fn app_list_keeps_five_seconds() {
        let mut day = Day::new();
        day.apps.insert("steam".into(), 5_000);
        day.total = 5_000;
        let list = app_list(&day);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "steam");
        assert_eq!(list[0].name, "Steam");
    }

    #[test]
    fn insights_empty_when_no_time() {
        assert!(insights(&Day::new(), &BTreeMap::new(), "2026-08-17", 0).is_empty());
    }

    #[test]
    fn insights_include_goal() {
        let mut day = Day::new();
        day.total = 60 * 60_000;
        day.apps.insert("brave".into(), 60 * 60_000);
        let rows = insights(&day, &BTreeMap::new(), "2026-08-17", 8 * 3_600_000);
        assert!(rows.iter().any(|r| r.label == "Daily goal"));
        assert!(rows.iter().any(|r| r.label == "Top app"));
    }
}
