use serde_json::Value;
use std::env;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActiveWindow {
    pub class: String,
    pub initial_class: String,
    pub title: String,
    pub pid: i32,
    pub address: String,
    pub inhibiting_idle: bool,
    pub tags: Vec<String>,
}

impl ActiveWindow {
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.class.is_empty() || self.class.eq_ignore_ascii_case("null")
    }
}

pub fn instance_signature() -> Option<String> {
    let sig = env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    if sig.is_empty() {
        None
    } else {
        Some(sig)
    }
}

pub fn runtime_hypr_dir() -> Option<PathBuf> {
    let runtime = env::var("XDG_RUNTIME_DIR").ok()?;
    let sig = instance_signature()?;
    Some(PathBuf::from(runtime).join("hypr").join(sig))
}

pub fn command_socket() -> Option<PathBuf> {
    Some(runtime_hypr_dir()?.join(".socket.sock"))
}

pub fn event_socket() -> Option<PathBuf> {
    Some(runtime_hypr_dir()?.join(".socket2.sock"))
}

fn send_command(cmd: &str) -> io::Result<String> {
    let path = command_socket().ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "HYPRLAND_INSTANCE_SIGNATURE unset")
    })?;
    let mut stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(Duration::from_millis(400)))?;
    stream.set_write_timeout(Some(Duration::from_millis(400)))?;
    stream.write_all(cmd.as_bytes())?;
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    Ok(buf)
}

pub fn active_window() -> Option<ActiveWindow> {
    let raw = send_command("j/activewindow").ok()?;
    let text = raw.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("invalid") {
        return Some(ActiveWindow::default());
    }
    let value: Value = serde_json::from_str(text).ok()?;
    if !value.is_object() {
        return Some(ActiveWindow::default());
    }
    Some(ActiveWindow {
        class: value
            .get("class")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        initial_class: value
            .get("initialClass")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        title: String::new(),
        pid: value.get("pid").and_then(Value::as_i64).unwrap_or(0) as i32,
        address: value
            .get("address")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        inhibiting_idle: value
            .get("inhibitingIdle")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        tags: value
            .get("tags")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

pub struct EventStream {
    stream: UnixStream,
    buf: Vec<u8>,
}

impl EventStream {
    pub fn connect() -> io::Result<Self> {
        let path = event_socket()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "hypr event socket missing"))?;
        let stream = UnixStream::connect(path)?;
        stream.set_nonblocking(true)?;
        Ok(Self {
            stream,
            buf: Vec::new(),
        })
    }

    pub fn as_fd(&self) -> std::os::unix::io::RawFd {
        use std::os::unix::io::AsRawFd;
        self.stream.as_raw_fd()
    }

    pub fn read_lines(&mut self) -> io::Result<Vec<String>> {
        let mut tmp = [0u8; 4096];
        loop {
            match self.stream.read(&mut tmp) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "hypr event socket closed",
                    ))
                }
                Ok(n) => self.buf.extend_from_slice(&tmp[..n]),
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(err) => return Err(err),
            }
        }
        if self.buf.len() > 65_536 {
            self.buf.clear();
        }
        let mut lines = Vec::new();
        let mut start = 0;
        while let Some(rel) = self.buf[start..].iter().position(|b| *b == b'\n') {
            let end = start + rel;
            if end > start {
                lines.push(String::from_utf8_lossy(&self.buf[start..end]).into_owned());
            }
            start = end + 1;
        }
        if start > 0 {
            self.buf.drain(..start);
        }
        Ok(lines)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HyprEvent {
    ActiveWindow,
    Lock,
    Unlock,
    Other,
}

pub fn classify_event(line: &str) -> HyprEvent {
    let name = line.split(">>").next().unwrap_or(line);
    match name {
        "activewindow" | "activewindowv2" | "closewindow" | "openwindow" | "workspace"
        | "focusedmon" => HyprEvent::ActiveWindow,
        "lock" => HyprEvent::Lock,
        "unlock" => HyprEvent::Unlock,
        _ => HyprEvent::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_focus_events() {
        assert_eq!(
            classify_event("activewindowv2>>0x123"),
            HyprEvent::ActiveWindow
        );
        assert_eq!(classify_event("activewindow>>foot,~"), HyprEvent::ActiveWindow);
        assert_eq!(classify_event("windowtitle>>x"), HyprEvent::Other);
        assert_eq!(classify_event("lock>>"), HyprEvent::Lock);
        assert_eq!(classify_event("unlock>>"), HyprEvent::Unlock);
    }
}
