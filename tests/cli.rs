use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_omascreentime-track"))
}

fn unique_tmp(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "{prefix}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn parse_line(line: &str) -> Value {
    let obj: Value = serde_json::from_str(line.trim()).expect("json");
    assert_eq!(obj.get("v").and_then(Value::as_u64), Some(1));
    obj
}

struct Probe {
    tmp: PathBuf,
    state: PathBuf,
    socket: PathBuf,
}

impl Probe {
    fn new() -> Self {
        let tmp = unique_tmp("omascreentime-cli");
        let state = tmp.join("state");
        let socket = tmp.join("run").join("omascreentime.sock");
        fs::create_dir_all(&state).unwrap();
        fs::create_dir_all(socket.parent().unwrap()).unwrap();
        Self { tmp, state, socket }
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        let mut cmd = Command::new(bin());
        cmd.arg("--state-dir")
            .arg(&self.state)
            .arg("--socket")
            .arg(&self.socket);
        for a in args {
            cmd.arg(a);
        }
        cmd.output().expect("run")
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = Command::new(bin())
            .arg("--state-dir")
            .arg(&self.state)
            .arg("--socket")
            .arg(&self.socket)
            .arg("stop")
            .output();
        let _ = fs::remove_dir_all(&self.tmp);
    }
}

#[test]
fn proto_creates_state_dir() {
    let p = Probe::new();
    let out = p.run(&["proto"]);
    assert!(out.status.success(), "{:?}", out);
    let ev = parse_line(&String::from_utf8_lossy(&out.stdout));
    assert_eq!(ev["type"], "proto");
    assert_eq!(ev["protocol"], 1);
    assert!(p.state.is_dir());
}

#[test]
fn status_without_daemon_is_offline() {
    let p = Probe::new();
    let out = p.run(&["status"]);
    assert!(out.status.success());
    let ev = parse_line(&String::from_utf8_lossy(&out.stdout));
    assert_eq!(ev["type"], "status");
    assert_eq!(ev["daemon"], false);
    assert_eq!(ev["todayMs"], 0);
}

#[test]
fn view_from_history_fixture() {
    let p = Probe::new();
    let history = serde_json::json!({
        "v": 1,
        "days": {
            "2026-08-16": { "total": 7200000, "apps": { "firefox": 7200000 } },
            "2026-08-17": { "total": 3900000, "apps": { "brave": 3600000, "foot": 300000 } }
        }
    });
    fs::write(p.state.join("history.json"), history.to_string()).unwrap();
    let out = p.run(&["view"]);
    assert!(out.status.success(), "{:?}", out);
    let ev = parse_line(&String::from_utf8_lossy(&out.stdout));
    assert_eq!(ev["type"], "view");
    assert_eq!(ev["daemon"], false);
    assert!(ev["apps"].as_array().unwrap().len() >= 1);
    assert_eq!(ev["week"].as_array().unwrap().len(), 7);
    assert!(ev["insights"].as_array().is_some());
}

#[test]
fn unknown_command_is_usage() {
    let p = Probe::new();
    let out = p.run(&["nope"]);
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn help_is_usage() {
    let out = Command::new(bin()).arg("--help").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("omascreentime-track"));
}
