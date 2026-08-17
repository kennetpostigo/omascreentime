use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionState {
    pub idle: bool,
    pub locked: bool,
    pub idle_since_ms: Option<u64>,
}

fn session_id() -> Option<String> {
    if let Ok(id) = std::env::var("XDG_SESSION_ID") {
        let id = id.trim();
        if !id.is_empty() {
            return Some(id.to_string());
        }
    }
    None
}

fn show_session(id: &str) -> Option<SessionState> {
    let output = Command::new("loginctl")
        .args([
            "show-session",
            id,
            "-p",
            "IdleHint",
            "-p",
            "LockedHint",
            "-p",
            "IdleSinceHint",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(parse_loginctl(&String::from_utf8_lossy(&output.stdout)))
}

pub fn query() -> SessionState {
    if let Some(id) = session_id() {
        if let Some(state) = show_session(&id) {
            return state;
        }
    }
    show_session("self").unwrap_or_default()
}

pub fn parse_loginctl(text: &str) -> SessionState {
    let mut state = SessionState::default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("IdleHint=") {
            state.idle = rest.trim().eq_ignore_ascii_case("yes");
        } else if let Some(rest) = line.strip_prefix("LockedHint=") {
            state.locked = rest.trim().eq_ignore_ascii_case("yes");
        } else if let Some(rest) = line.strip_prefix("IdleSinceHint=") {
            if let Ok(us) = rest.trim().parse::<u64>() {
                if us > 0 {
                    state.idle_since_ms = Some(us / 1000);
                }
            }
        }
    }
    state
}

pub fn idle_for(state: &SessionState, idle_timeout_sec: u64, now_ms: u64) -> bool {
    if state.locked {
        return true;
    }
    if state.idle {
        return true;
    }
    if idle_timeout_sec == 0 {
        return false;
    }
    if let Some(since) = state.idle_since_ms {
        if since > 0 && now_ms.saturating_sub(since) >= idle_timeout_sec.saturating_mul(1000) {
            return true;
        }
    }
    false
}

#[allow(dead_code)]
pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_idle_locked() {
        let s = parse_loginctl("IdleHint=yes\nLockedHint=no\nIdleSinceHint=1750000000000000\n");
        assert!(s.idle);
        assert!(!s.locked);
        assert_eq!(s.idle_since_ms, Some(1_750_000_000_000));
    }

    #[test]
    fn idle_timeout_from_since() {
        let s = SessionState {
            idle: false,
            locked: false,
            idle_since_ms: Some(1_000),
        };
        assert!(!idle_for(&s, 60, 30_000));
        assert!(idle_for(&s, 60, 70_000));
        assert!(!idle_for(&s, 0, 70_000));
        let locked = SessionState {
            locked: true,
            ..SessionState::default()
        };
        assert!(idle_for(&locked, 0, 0));
    }

    #[test]
    fn parse_ignores_noise() {
        let s = parse_loginctl("Name=seat0\nIdleHint=no\nLockedHint=yes\n");
        assert!(!s.idle);
        assert!(s.locked);
        assert_eq!(s.idle_since_ms, None);
    }
}
