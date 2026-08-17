use serde_json::{json, Value};

pub const PROTOCOL_VERSION: u64 = 1;

#[allow(dead_code)]
pub const EVENT_TYPES: &[&str] = &["hello", "status", "view", "error", "proto"];

pub fn emit_line(obj: &Value) -> String {
    serde_json::to_string(obj).unwrap_or_else(|_| "{}".to_string())
}

pub fn proto(state_dir: &str, socket: &str, pid: u32) -> Value {
    json!({
        "v": PROTOCOL_VERSION,
        "type": "proto",
        "protocol": PROTOCOL_VERSION,
        "stateDir": state_dir,
        "socket": socket,
        "pid": pid,
    })
}

pub fn hello(pid: u32, state_dir: &str, started_at: i64) -> Value {
    json!({
        "v": PROTOCOL_VERSION,
        "type": "hello",
        "pid": pid,
        "stateDir": state_dir,
        "startedAt": started_at,
    })
}

pub fn error(message: &str, fatal: bool) -> Value {
    json!({
        "v": PROTOCOL_VERSION,
        "type": "error",
        "message": message,
        "fatal": fatal,
    })
}

#[allow(dead_code)]
pub fn parse_line(line: &str) -> Option<Value> {
    let text = line.trim();
    if text.is_empty() {
        return None;
    }
    serde_json::from_str(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proto_is_v1() {
        let ev = proto("/tmp/s", "/tmp/s.sock", 7);
        assert_eq!(ev["v"], 1);
        assert_eq!(ev["type"], "proto");
        assert_eq!(ev["pid"], 7);
    }

    #[test]
    fn parse_skips_blank() {
        assert!(parse_line("  \n").is_none());
        let ev = parse_line(r#"{"v":1,"type":"status"}"#).unwrap();
        assert_eq!(ev["type"], "status");
    }
}
