mod apps;
mod daemon;
mod goals;
mod hypr;
mod paths;
mod protocol;
mod resolve;
mod session;
mod store;
mod tracker;

use apps::{now_ms, DEFAULT_GOAL_MIN, DEFAULT_IDLE_SEC, DEFAULT_KEEP_DAYS};
use protocol::{emit_line, error, proto};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process;
use std::time::Duration;
use store::{load_history, load_snapshot};
use tracker::{Tracker, TrackerConfig};

const EXIT_OK: i32 = 0;
const EXIT_USAGE: i32 = 1;
const EXIT_IO: i32 = 2;

struct Options {
    state_dir: PathBuf,
    socket: PathBuf,
    idle_sec: u64,
    keep_days: u32,
    goal_min: u64,
    command: Command,
}

enum Command {
    Daemon,
    Ensure,
    Status,
    View,
    Stop,
    Proto,
    Resolve(i32),
    Goal(u64),
    AppGoalSet(String, u64),
    AppGoalDel(String),
}

fn usage() -> ! {
    let _ = writeln!(
        io::stderr(),
        "\
Usage: omascreentime-track <command> [options]

commands:
  daemon   Track focused windows and persist history (long-running)
  ensure   Start the daemon if needed, then print status
  status   Print one status event
  view     Print one view event (apps, week, insights)
  stop     Stop a running daemon
  proto    Print protocol version and ensure the state dir
  resolve [pid]  Print the app a terminal pid resolves to (hypr active window if omitted)
  goal <min>     Set the running daemon's daily goal in minutes (0 = hide)
  app-goal set <id> <min>   Set a per-app daily goal
  app-goal del <id>         Remove a per-app goal

options:
  --state-dir PATH   History and snapshot directory
  --socket PATH      Daemon control socket
  --idle-sec N       Pause after this many idle seconds (default {DEFAULT_IDLE_SEC}, 0 = session idle only)
  --keep-days N      Days of history to keep (default {DEFAULT_KEEP_DAYS})
  --goal-min N       Daily goal in minutes (default {DEFAULT_GOAL_MIN}, 0 = hide)

Exit codes: 0 ok, 1 usage, 2 io/lock"
    );
    process::exit(EXIT_USAGE);
}

fn take_value<'a>(args: &'a [String], i: &mut usize) -> Option<&'a str> {
    if *i + 1 >= args.len() {
        return None;
    }
    *i += 1;
    Some(args[*i].as_str())
}

fn parse_args() -> Options {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        usage();
    }
    let mut state_dir = None;
    let mut socket = None;
    let mut idle_sec = DEFAULT_IDLE_SEC;
    let mut keep_days = DEFAULT_KEEP_DAYS;
    let mut goal_min = DEFAULT_GOAL_MIN;
    let mut command = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--state-dir" => {
                state_dir = Some(PathBuf::from(take_value(&args, &mut i).unwrap_or_else(|| usage())));
            }
            "--socket" => {
                socket = Some(PathBuf::from(take_value(&args, &mut i).unwrap_or_else(|| usage())));
            }
            "--idle-sec" => {
                idle_sec = take_value(&args, &mut i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage());
            }
            "--keep-days" => {
                keep_days = take_value(&args, &mut i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage());
            }
            "--goal-min" => {
                goal_min = take_value(&args, &mut i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage());
            }
            "app-goal" => {
                if command.is_some() {
                    usage();
                }
                let sub = take_value(&args, &mut i).unwrap_or_else(|| usage());
                match sub {
                    "set" => {
                        let id = take_value(&args, &mut i).unwrap_or_else(|| usage());
                        let mins = take_value(&args, &mut i)
                            .and_then(|s| s.parse().ok())
                            .unwrap_or_else(|| usage());
                        command = Some(Command::AppGoalSet(id.to_string(), mins));
                    }
                    "del" | "delete" | "rm" => {
                        let id = take_value(&args, &mut i).unwrap_or_else(|| usage());
                        command = Some(Command::AppGoalDel(id.to_string()));
                    }
                    _ => usage(),
                }
            }
            "goal" => {
                if command.is_some() {
                    usage();
                }
                let mins = take_value(&args, &mut i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage());
                command = Some(Command::Goal(mins));
            }
            "resolve" => {
                if command.is_some() {
                    usage();
                }
                let pid = if i + 1 < args.len() && !args[i + 1].starts_with('-') {
                    i += 1;
                    args[i].parse().unwrap_or(0)
                } else {
                    hypr::active_window().map(|w| w.pid).unwrap_or(0)
                };
                command = Some(Command::Resolve(pid));
            }
            "daemon" | "ensure" | "status" | "view" | "stop" | "proto" => {
                if command.is_some() {
                    usage();
                }
                command = Some(match args[i].as_str() {
                    "daemon" => Command::Daemon,
                    "ensure" => Command::Ensure,
                    "status" => Command::Status,
                    "view" => Command::View,
                    "stop" => Command::Stop,
                    _ => Command::Proto,
                });
            }
            _ => usage(),
        }
        i += 1;
    }
    let command = command.unwrap_or_else(|| usage());
    Options {
        state_dir: state_dir.unwrap_or_else(paths::default_state_dir),
        socket: socket.unwrap_or_else(paths::default_socket_path),
        idle_sec,
        keep_days: store::normalize_keep_days(keep_days),
        goal_min,
        command,
    }
}

fn emit(obj: &serde_json::Value) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{}", emit_line(obj));
    let _ = out.flush();
}

fn config_from(opts: &Options) -> TrackerConfig {
    TrackerConfig {
        idle_timeout_sec: opts.idle_sec,
        keep_days: opts.keep_days,
        goal_ms: opts.goal_min.saturating_mul(60_000),
    }
}

fn offline_tracker(opts: &Options) -> Tracker {
    let history = load_history(&store::history_path(&opts.state_dir));
    Tracker::new(history, config_from(opts))
}

fn emit_offline(opts: &Options, view: bool) {
    if let Some(snap) = load_snapshot(&store::snapshot_path(&opts.state_dir)) {
        if snap.get("v").and_then(|v| v.as_u64()) == Some(1) {
            let mut ev = snap;
            if let Some(obj) = ev.as_object_mut() {
                obj.insert("daemon".into(), serde_json::json!(false));
                obj.insert(
                    "type".into(),
                    serde_json::json!(if view { "view" } else { "status" }),
                );
            }
            if !view {
                if let Some(obj) = ev.as_object_mut() {
                    obj.remove("apps");
                    obj.remove("week");
                    obj.remove("insights");
                    obj.remove("words");
                    obj.remove("goalMs");
                }
            }
            emit(&ev);
            return;
        }
    }
    let tracker = offline_tracker(opts);
    let now = now_ms();
    if view {
        emit(&tracker.view_event(now, false));
    } else {
        emit(&tracker.status_event(now, false));
    }
}

fn daemon_args(opts: &Options) -> Vec<String> {
    vec![
        "daemon".into(),
        "--state-dir".into(),
        opts.state_dir.to_string_lossy().into_owned(),
        "--socket".into(),
        opts.socket.to_string_lossy().into_owned(),
        "--idle-sec".into(),
        opts.idle_sec.to_string(),
        "--keep-days".into(),
        opts.keep_days.to_string(),
        "--goal-min".into(),
        opts.goal_min.to_string(),
    ]
}

fn main() {
    let opts = parse_args();
    let code = match opts.command {
        Command::Proto => {
            if let Err(err) = paths::ensure_dir(&opts.state_dir) {
                emit(&error(&format!("state dir: {err}"), true));
                EXIT_IO
            } else {
                if let Some(parent) = opts.socket.parent() {
                    let _ = paths::ensure_dir(parent);
                }
                emit(&proto(
                    &opts.state_dir.to_string_lossy(),
                    &opts.socket.to_string_lossy(),
                    process::id(),
                ));
                EXIT_OK
            }
        }
        Command::Daemon => {
            let paths = daemon::Paths::new(opts.state_dir.clone(), opts.socket.clone());
            daemon::run(paths, config_from(&opts))
        }
        Command::Ensure => {
            if !daemon::socket_alive(&opts.socket) {
                let exe = match std::env::current_exe() {
                    Ok(p) => p,
                    Err(err) => {
                        emit(&error(&format!("exe: {err}"), true));
                        process::exit(EXIT_IO);
                    }
                };
                if let Err(err) = daemon::spawn_detached(&exe, &daemon_args(&opts)) {
                    emit(&error(&format!("spawn: {err}"), true));
                    process::exit(EXIT_IO);
                }
                if !daemon::wait_for_socket(&opts.socket, Duration::from_secs(2)) {
                    emit(&error("daemon did not start", true));
                    process::exit(EXIT_IO);
                }
            }
            match daemon::request(&opts.socket, "status") {
                Ok(ev) => {
                    emit(&ev);
                    EXIT_OK
                }
                Err(_) => {
                    emit_offline(&opts, false);
                    EXIT_OK
                }
            }
        }
        Command::Status => match daemon::request(&opts.socket, "status") {
            Ok(ev) => {
                emit(&ev);
                EXIT_OK
            }
            Err(_) => {
                emit_offline(&opts, false);
                EXIT_OK
            }
        },
        Command::View => match daemon::request(&opts.socket, "view") {
            Ok(ev) => {
                emit(&ev);
                EXIT_OK
            }
            Err(_) => {
                emit_offline(&opts, true);
                EXIT_OK
            }
        },
        Command::AppGoalSet(id, mins) => {
            match daemon::request(&opts.socket, &format!("app-goal {id} {mins}")) {
                Ok(ev) => {
                    emit(&ev);
                    EXIT_OK
                }
                Err(err) => {
                    emit(&error(&format!("daemon: {err}"), true));
                    EXIT_IO
                }
            }
        }
        Command::AppGoalDel(id) => match daemon::request(&opts.socket, &format!("app-goal-del {id}")) {
            Ok(ev) => {
                emit(&ev);
                EXIT_OK
            }
            Err(err) => {
                emit(&error(&format!("daemon: {err}"), true));
                EXIT_IO
            }
        },
        Command::Goal(mins) => match daemon::request(&opts.socket, &format!("goal {mins}")) {
            Ok(ev) => {
                emit(&ev);
                EXIT_OK
            }
            Err(err) => {
                emit(&error(&format!("daemon: {err}"), true));
                EXIT_IO
            }
        },
        Command::Stop => {
            let pid = opts.state_dir.join("daemon.pid");
            process::exit(daemon::stop(&opts.socket, &pid));
        }
        Command::Resolve(pid) => {
            let win = hypr::active_window().unwrap_or_default();
            let use_pid = if pid > 0 { pid } else { win.pid };
            let name = resolve::resolve_terminal(use_pid).unwrap_or_default();
            emit(&serde_json::json!({
                "v": 1,
                "type": "status",
                "pid": use_pid,
                "class": win.class,
                "tags": win.tags,
                "terminal": apps::is_terminal_window(&win.class, &win.initial_class, &win.tags),
                "resolved": name,
            }));
            EXIT_OK
        }
    };
    process::exit(code);
}
