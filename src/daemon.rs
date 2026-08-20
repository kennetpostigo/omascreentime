use crate::hypr::{self, classify_event, ActiveWindow, EventStream, HyprEvent};
use crate::paths::{self, LockFile};
use crate::protocol::{emit_line, hello};
use crate::session;
use crate::store::{self, snapshot_path};
use crate::tracker::{Tracker, TrackerConfig};
use serde_json::Value;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::io::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static STOP: AtomicBool = AtomicBool::new(false);

const SUSPEND_GAP_SLOP_MS: u64 = 5_000;

extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

fn signaled() -> bool {
    STOP.load(Ordering::SeqCst)
}

fn install_signals() {
    unsafe {
        libc::signal(libc::SIGINT, on_signal as *const () as libc::sighandler_t);
        libc::signal(libc::SIGTERM, on_signal as *const () as libc::sighandler_t);
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
}

pub struct Paths {
    pub state_dir: PathBuf,
    pub socket: PathBuf,
    pub lock: PathBuf,
    pub pid: PathBuf,
}

impl Paths {
    pub fn new(state_dir: PathBuf, socket: PathBuf) -> Self {
        let lock = state_dir.join("daemon.lock");
        let pid = state_dir.join("daemon.pid");
        Self {
            state_dir,
            socket,
            lock,
            pid,
        }
    }
}

fn log_err(msg: &str) {
    let _ = writeln!(io::stderr(), "omascreentime-track: {msg}");
}

fn bind_socket(path: &Path) -> io::Result<UnixListener> {
    if let Some(parent) = path.parent() {
        paths::ensure_dir(parent)?;
    }
    let _ = fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    paths::chmod(path, 0o600);
    listener.set_nonblocking(true)?;
    Ok(listener)
}

fn read_request(stream: &mut UnixStream) -> io::Result<String> {
    stream.set_read_timeout(Some(Duration::from_millis(400)))?;
    stream.set_write_timeout(Some(Duration::from_millis(400)))?;
    let mut buf = String::new();
    let mut tmp = [0u8; 256];
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.push_str(&String::from_utf8_lossy(&tmp[..n]));
                if buf.contains('\n') || buf.len() > 1024 {
                    break;
                }
            }
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(buf.trim().to_string())
}

#[derive(Clone, PartialEq, Eq)]
struct SnapKey {
    secs: u64,
    goal: u64,
    tracking: bool,
    idle: bool,
    locked: bool,
    app: String,
}

fn snap_key(tracker: &Tracker, now: u64) -> SnapKey {
    let today = tracker.live_today(now);
    SnapKey {
        secs: today.total / 1000,
        goal: tracker.config.goal_ms,
        tracking: tracker.should_track(),
        idle: tracker.idle,
        locked: tracker.locked,
        app: tracker.active_app.clone(),
    }
}

fn handle_client(stream: &mut UnixStream, tracker: &mut Tracker, pid: u32) -> bool {
    let cmd = read_request(stream).unwrap_or_default();
    let now = crate::apps::now_ms();
    match cmd.as_str() {
        "view" => reply(stream, &tracker.view_event(now, true)),
        cmd if cmd.starts_with("goal ") => {
            if let Ok(mins) = cmd[5..].trim().parse::<u64>() {
                tracker.set_daily_goal(mins);
            }
            reply(stream, &tracker.view_event(now, true));
        }
        cmd if cmd.starts_with("app-goal-del ") => {
            tracker.remove_app_goal(cmd[13..].trim());
            reply(stream, &tracker.view_event(now, true));
        }
        cmd if cmd.starts_with("app-goal ") => {
            let rest = cmd[9..].trim();
            if let Some((id, mins)) = rest.rsplit_once(' ') {
                if let Ok(mins) = mins.parse::<u64>() {
                    tracker.set_app_goal(id.trim(), mins);
                }
            }
            reply(stream, &tracker.view_event(now, true));
        }
        "stop" => {
            reply(
                stream,
                &serde_json::json!({"v":1,"type":"hello","stopping":true}),
            );
            return true;
        }
        "ping" => reply(
            stream,
            &serde_json::json!({"v":1,"type":"hello","pid":pid}),
        ),
        _ => reply(stream, &tracker.status_event(now, true)),
    }
    false
}

fn reply(stream: &mut UnixStream, value: &Value) {
    let line = emit_line(value) + "\n";
    let _ = stream.write_all(line.as_bytes());
    let _ = stream.flush();
}

pub fn request(socket: &Path, cmd: &str) -> io::Result<Value> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(Duration::from_millis(800)))?;
    stream.set_write_timeout(Some(Duration::from_millis(800)))?;
    stream.write_all(format!("{cmd}\n").as_bytes())?;
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    serde_json::from_str(buf.trim())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}

pub fn socket_alive(socket: &Path) -> bool {
    request(socket, "ping").is_ok()
}

pub fn run(paths: Paths, config: TrackerConfig) -> i32 {
    install_signals();
    if let Err(err) = paths::ensure_dir(&paths.state_dir) {
        log_err(&format!("state dir: {err}"));
        return 2;
    }
    let Some(_lock) = (match LockFile::try_acquire(&paths.lock) {
        Ok(v) => v,
        Err(err) => {
            log_err(&format!("lock: {err}"));
            return 2;
        }
    }) else {
        log_err("daemon already running");
        return 0;
    };

    let listener = match bind_socket(&paths.socket) {
        Ok(l) => l,
        Err(err) => {
            log_err(&format!("socket: {err}"));
            return 2;
        }
    };
    let pid = std::process::id();
    let _ = paths::write_pid(&paths.pid, pid);

    let history = store::load_history(&store::history_path(&paths.state_dir));
    let goals_path = crate::goals::goals_path(&paths.state_dir);
    let goals_ok = crate::goals::goals_file_ok(&goals_path);
    let goals = crate::goals::load_goals(&goals_path);
    let mut tracker = Tracker::with_goals(history, config, goals, goals_path);
    persist(&paths, &tracker);
    if goals_ok {
        tracker.persist_goals();
    }
    let started_at = (crate::apps::now_ms() / 1000) as i64;
    let _ = writeln!(
        io::stderr(),
        "{}",
        emit_line(&hello(
            pid,
            &paths.state_dir.to_string_lossy(),
            started_at
        ))
    );

    let mut events = EventStream::connect().ok();
    if events.is_none() {
        log_err("hypr event socket unavailable; falling back to polling");
    }

    let mut last_session = Instant::now() - Duration::from_secs(30);
    let mut last_reconcile = Instant::now() - Duration::from_secs(30);
    let mut last_commit = Instant::now();
    let mut last_snapshot = Instant::now() - Duration::from_secs(30);
    let mut last_resolve = Instant::now();
    let mut last_persist = Instant::now();
    let mut last_hypr_retry = Instant::now();
    let mut hypr_backoff = Duration::from_secs(1);
    let mut last_snap_key: Option<SnapKey> = None;
    let mut session = session::SessionState::default();
    let mut dirty = true;
    let mut mono_tick = Instant::now();
    let mut wall_tick = crate::apps::now_ms();

    // Prime once so the first snapshot is not empty.
    if let Some(win) = hypr::active_window() {
        tracker.observe(&win, &session, crate::apps::now_ms(), true);
        dirty = true;
    }

    while !signaled() {
        if poll_once(events.as_ref().map(|e| e.as_fd()), listener.as_raw_fd(), 1000).is_err()
        {
            break;
        }

        // CLOCK_MONOTONIC (Instant) doesn't advance while the system is
        // suspended; wall-clock time does. A wall-clock jump far past the
        // monotonic elapsed means we just resumed from suspend/hibernate.
        // Close the open bucket at the last-known-good wall time instead of
        // crediting the entire sleep gap to whatever app was focused before
        // suspend.
        let mono_now = Instant::now();
        let wall_now = crate::apps::now_ms();
        let mono_elapsed_ms = mono_now.duration_since(mono_tick).as_millis() as u64;
        let wall_elapsed_ms = wall_now.saturating_sub(wall_tick);
        if wall_elapsed_ms > mono_elapsed_ms + SUSPEND_GAP_SLOP_MS {
            tracker.close_bucket(wall_tick.saturating_add(mono_elapsed_ms));
            dirty = true;
        }
        mono_tick = mono_now;
        wall_tick = wall_now;

        if events.is_none() {
            let now_inst = Instant::now();
            if now_inst.duration_since(last_hypr_retry) >= hypr_backoff {
                last_hypr_retry = now_inst;
                events = EventStream::connect().ok();
                if events.is_some() {
                    hypr_backoff = Duration::from_secs(1);
                    dirty = true;
                } else {
                    hypr_backoff = (hypr_backoff * 2).min(Duration::from_secs(15));
                }
            }
        }

        if let Some(stream) = events.as_mut() {
            match stream.read_lines() {
                Ok(lines) => {
                    let mut focus = false;
                    let mut lock_changed = false;
                    for line in lines {
                        match classify_event(&line) {
                            HyprEvent::ActiveWindow => focus = true,
                            HyprEvent::Lock => {
                                session.locked = true;
                                lock_changed = true;
                            }
                            HyprEvent::Unlock => {
                                session = session::query();
                                last_session = Instant::now();
                                lock_changed = true;
                            }
                            HyprEvent::Other => {}
                        }
                    }
                    if focus || lock_changed {
                        let win = hypr::active_window().unwrap_or_default();
                        tracker.observe(&win, &session, crate::apps::now_ms(), focus);
                        if focus {
                            last_resolve = Instant::now();
                        }
                        dirty = true;
                    }
                }
                Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => {
                    events = None;
                    last_hypr_retry = Instant::now();
                    hypr_backoff = Duration::from_secs(1);
                }
                Err(_) => {}
            }
        }

        loop {
            match listener.accept() {
                Ok((mut client, _)) => {
                    if handle_client(&mut client, &mut tracker, pid) {
                        STOP.store(true, Ordering::SeqCst);
                    }
                    dirty = true;
                }
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }

        let now_inst = Instant::now();
        if now_inst.duration_since(last_session) >= Duration::from_secs(5) {
            let next = session::query();
            last_session = now_inst;
            if next != session {
                session = next;
                let win = hypr::active_window().unwrap_or_else(|| ActiveWindow {
                    class: tracker.raw_class.clone(),
                    initial_class: tracker.last_initial_class.clone(),
                    pid: tracker.last_pid,
                    inhibiting_idle: tracker.inhibiting_idle,
                    tags: tracker.last_tags.clone(),
                    ..ActiveWindow::default()
                });
                tracker.observe(&win, &session, crate::apps::now_ms(), false);
                dirty = true;
            }
        }

        let reconcile_every = if events.is_some() {
            Duration::from_secs(10)
        } else {
            Duration::from_secs(2)
        };
        if now_inst.duration_since(last_reconcile) >= reconcile_every {
            last_reconcile = now_inst;
            if let Some(win) = hypr::active_window() {
                if win.class != tracker.raw_class || win.pid != tracker.last_pid {
                    tracker.observe(&win, &session, crate::apps::now_ms(), true);
                    last_resolve = Instant::now();
                    dirty = true;
                }
            }
        }

        if crate::apps::is_terminal_window(
            &tracker.raw_class,
            &tracker.last_initial_class,
            &tracker.last_tags,
        ) && now_inst.duration_since(last_resolve) >= Duration::from_secs(5)
        {
            let before = tracker.active_app.clone();
            tracker.refresh_terminal(crate::apps::now_ms());
            last_resolve = now_inst;
            if tracker.active_app != before {
                dirty = true;
            }
        }

        if now_inst.duration_since(last_commit) >= Duration::from_secs(30) {
            let now = crate::apps::now_ms();
            tracker.rollover_if_needed(now);
            tracker.commit_elapsed(now);
            last_commit = now_inst;
            dirty = true;
        }

        let snap_due = if tracker.should_track() {
            now_inst.duration_since(last_snapshot) >= Duration::from_secs(5)
        } else {
            now_inst.duration_since(last_snapshot) >= Duration::from_secs(15)
        };
        if dirty || snap_due {
            let now = crate::apps::now_ms();
            let key = snap_key(&tracker, now);
            let changed = last_snap_key.as_ref() != Some(&key);
            if changed || snap_due {
                let snap = tracker.view_event(now, true);
                if let Err(err) = store::save_snapshot(&snapshot_path(&paths.state_dir), &snap) {
                    log_err(&format!("snapshot: {err}"));
                }
                last_snap_key = Some(key);
                last_snapshot = now_inst;
            }
            dirty = false;
        }

        if now_inst.duration_since(last_persist) >= Duration::from_secs(30) {
            if tracker.history_dirty {
                persist(&paths, &tracker);
                tracker.history_dirty = false;
            }
            last_persist = now_inst;
        }
    }

    let now = crate::apps::now_ms();
    tracker.close_bucket(now);
    persist(&paths, &tracker);
    let snap = tracker.view_event(now, false);
    let _ = store::save_snapshot(&snapshot_path(&paths.state_dir), &snap);
    let _ = fs::remove_file(&paths.socket);
    let _ = fs::remove_file(&paths.pid);
    0
}

fn persist(paths: &Paths, tracker: &Tracker) {
    if let Err(err) = store::save_history(&store::history_path(&paths.state_dir), &tracker.history)
    {
        log_err(&format!("history: {err}"));
    }
}

fn poll_once(event_fd: Option<i32>, listen_fd: i32, timeout_ms: i32) -> io::Result<i32> {
    let mut fds = Vec::new();
    if let Some(fd) = event_fd {
        fds.push(libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
    }
    fds.push(libc::pollfd {
        fd: listen_fd,
        events: libc::POLLIN,
        revents: 0,
    });
    let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout_ms) };
    if n < 0 {
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            return Ok(0);
        }
        return Err(err);
    }
    Ok(n)
}

pub fn spawn_detached(exe: &Path, args: &[String]) -> io::Result<()> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    cmd.spawn()?;
    Ok(())
}

pub fn wait_for_socket(socket: &Path, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if socket_alive(socket) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    false
}

pub fn stop(socket: &Path, pid_path: &Path) -> i32 {
    if request(socket, "stop").is_ok() {
        for _ in 0..25 {
            if !socket_alive(socket) {
                return 0;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    if let Some(pid) = paths::read_pid(pid_path) {
        if paths::pid_alive(pid) {
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGTERM);
            }
            return 0;
        }
    }
    0
}
