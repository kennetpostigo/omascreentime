use crate::apps::{canonical_app, last_component};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

const BROWSER_WORKERS: &[&str] = &[
    "web content",
    "forkserver",
    "socket",
    "rdd",
    "utility",
    "tab",
    "gpu process",
    "content process",
    "utility process",
    "isolated web app",
    "webextensions",
    "spellcheck",
    "renderer",
    "zygote",
    "gpu-process",
    "gpu",
    "crashpad handler",
    "chrome_childthread",
];

const RUNTIMES: &[&str] = &[
    "node",
    "nodejs",
    "node-mainthread",
    "electron",
    "deno",
    "bun",
    "python",
    "python2",
    "python3",
    "pypy",
    "pypy3",
    "ruby",
    "perl",
    "php",
    "lua",
    "luajit",
    "java",
    "java-wrapper",
    "jshell",
    "dotnet",
    "mono",
    "tclsh",
    "wish",
    "julia",
    "r",
    "rscript",
    "ocaml",
    "beam.smp",
    "erl",
];

const LAUNCHERS: &[&str] = &[
    "env",
    "nice",
    "ionice",
    "stdbuf",
    "timeout",
    "timelimit",
    "script",
    "scriptreplay",
    "setsid",
    "nohup",
    "watch",
    "rlwrap",
    "time",
    "chronic",
    "sudo",
    "doas",
    "pkexec",
    "dbus-launch",
    "dbus-run-session",
    "firejail",
    "bwrap",
    "bubblewrap",
    "flatpak",
    "flatpak-spawn",
    "snap",
    "appimage",
    "uv",
    "poetry",
    "pipx",
    "pipenv",
    "hatch",
    "pdm",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "bunx",
    "corepack",
    "mise",
    "asdf",
    "direnv",
    "nix",
    "nix-shell",
    "guix",
    "opam",
    "bundle",
    "bundler",
    "rbenv",
    "pyenv",
    "nvm",
    "fnm",
    "volta",
];

const HELPERS: &[&str] = &[
    "sleep",
    "systemd-inhibit",
    "pause",
    "true",
    "false",
    "yes",
    "cat",
    "tee",
    "stdbuf",
];

const SHELLS: &[&str] = &[
    "bash", "zsh", "fish", "sh", "dash", "ash", "mksh", "tcsh", "csh", "ksh", "nu", "pwsh",
    "ion", "elvish", "xonsh",
];

const GENERIC_SCRIPTS: &[&str] = &[
    "index", "cli", "main", "app", "server", "bundle", "start", "run", "__main__", "setup",
    "src", "bin", "dist", "lib",
];

const GENERIC_COMMS: &[&str] = &[
    "mainthread",
    "main",
    "thread",
    "worker",
    "task",
];

#[derive(Debug, Clone, Default)]
pub struct Proc {
    pub comm: String,
    pub ppid: i32,
    pub pgrp: i32,
    #[allow(dead_code)]
    pub session: i32,
    #[allow(dead_code)]
    pub ttynr: i32,
    pub tpgid: i32,
    pub argv: Vec<String>,
    pub exe: Option<String>,
    pub pts: Vec<String>,
}

impl Proc {
    fn from_stat(stat: ProcStat) -> Self {
        Self {
            comm: stat.comm,
            ppid: stat.ppid,
            pgrp: stat.pgrp,
            session: stat.session,
            ttynr: stat.ttynr,
            tpgid: stat.tpgid,
            ..Self::default()
        }
    }

    pub fn effective_name(&self) -> String {
        let comm = last_component(&self.comm);
        let argv0 = self
            .argv
            .first()
            .map(|s| last_component(s).to_string())
            .unwrap_or_default();
        let exe = self
            .exe
            .as_deref()
            .map(last_component)
            .unwrap_or("")
            .to_string();

        if is_browser_worker(comm) {
            return comm.to_string();
        }

        // A runtime whose comm was renamed to the app (prctl / linux comm).
        if !comm.is_empty()
            && !is_generic_comm(comm)
            && !is_runtime(comm)
            && !is_launcher(comm)
            && !is_helper(comm)
            && (argv0.is_empty() || is_runtime(&argv0) || is_launcher(&argv0) || names_eq(&argv0, comm))
        {
            return comm.to_string();
        }

        if is_runtime(&argv0) || is_launcher(&argv0) {
            if let Some(script) = script_from_argv(&self.argv) {
                return script;
            }
            if !exe.is_empty() && !is_runtime(&exe) && !is_launcher(&exe) {
                return exe;
            }
        }

        if !argv0.is_empty() && !is_runtime(&argv0) && !is_launcher(&argv0) {
            return argv0;
        }
        if !comm.is_empty() {
            return comm.to_string();
        }
        exe
    }
}

#[derive(Debug, Clone)]
pub struct ProcStat {
    pub comm: String,
    pub ppid: i32,
    pub pgrp: i32,
    pub session: i32,
    pub ttynr: i32,
    pub tpgid: i32,
}

pub fn parse_stat(data: &str) -> Option<ProcStat> {
    let lparen = data.find('(')?;
    let rparen = data.rfind(')')?;
    if rparen <= lparen {
        return None;
    }
    let comm = data[lparen + 1..rparen].to_string();
    let fields: Vec<&str> = data[rparen + 1..].split_whitespace().collect();
    if fields.len() < 8 {
        return None;
    }
    Some(ProcStat {
        comm,
        ppid: fields[1].parse().ok()?,
        pgrp: fields[2].parse().ok()?,
        session: fields[3].parse().ok()?,
        ttynr: fields[4].parse().ok()?,
        tpgid: fields[5].parse().ok()?,
    })
}

fn norm(name: &str) -> String {
    name.rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .trim()
        .trim_end_matches(".exe")
        .to_lowercase()
}

fn names_eq(a: &str, b: &str) -> bool {
    norm(a) == norm(b)
}

fn listed(name: &str, table: &[&str]) -> bool {
    let n = norm(name);
    table.iter().any(|item| n == *item)
}

pub fn is_runtime(name: &str) -> bool {
    let n = norm(name);
    if listed(&n, RUNTIMES) {
        return true;
    }
    n.starts_with("python")
        || n.starts_with("pypy")
        || n.starts_with("ruby")
        || n.starts_with("php")
        || n.starts_with("perl")
        || n.starts_with("node")
        || n.starts_with("lua")
        || n.starts_with("java")
}

pub fn is_launcher(name: &str) -> bool {
    listed(name, LAUNCHERS)
}

pub fn is_helper(name: &str) -> bool {
    listed(name, HELPERS)
}

pub fn is_shell(name: &str) -> bool {
    listed(name, SHELLS)
}

pub fn is_browser_worker(name: &str) -> bool {
    listed(name, BROWSER_WORKERS)
}

pub fn is_wrapper_name(name: &str) -> bool {
    is_runtime(name) || is_launcher(name) || is_browser_worker(name)
}

fn is_generic_comm(name: &str) -> bool {
    let n = norm(name);
    listed(&n, GENERIC_COMMS) || n.ends_with("thread") || n.ends_with("-thread")
}

fn is_generic_script(stem: &str) -> bool {
    listed(stem, GENERIC_SCRIPTS)
}

fn looks_like_flag(arg: &str) -> bool {
    arg.starts_with('-')
}

fn script_from_argv(argv: &[String]) -> Option<String> {
    if argv.len() < 2 {
        return None;
    }
    let mut i = 1;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--" {
            i += 1;
            break;
        }
        if arg == "-m" || arg == "--module" {
            return argv.get(i + 1).map(|m| {
                m.rsplit('/').next().unwrap_or(m).to_string()
            });
        }
        if arg == "-c" || arg == "-e" || arg == "--eval" || arg == "-command" {
            return None;
        }
        if looks_like_flag(arg) {
            // skip -c's already handled; skip option values that look like flags
            if arg == "-o" || arg == "--output" {
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        break;
    }
    let candidate = argv.get(i)?;
    if candidate.is_empty() || looks_like_flag(candidate) {
        return None;
    }
    let path = Path::new(candidate);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(last_component(candidate));
    if !is_generic_script(stem) {
        return Some(stem.to_string());
    }
    if let Some(parent) = path.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str()) {
        if !parent.is_empty() && parent != "/" && !is_generic_script(parent) {
            return Some(parent.to_string());
        }
    }
    Some(stem.to_string())
}

fn read_stat(pid: i32) -> Option<ProcStat> {
    let data = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    parse_stat(&data)
}

fn read_argv(pid: i32) -> Vec<String> {
    let Ok(raw) = fs::read(format!("/proc/{pid}/cmdline")) else {
        return Vec::new();
    };
    raw.split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect()
}

fn readlink(path: &str) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_symlink() {
        return None;
    }
    fs::read_link(path)
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

fn pts_fds(pid: i32) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(dir) = fs::read_dir(format!("/proc/{pid}/fd")) else {
        return out;
    };
    for entry in dir.flatten() {
        let Some(target) = readlink(&entry.path().to_string_lossy()) else {
            continue;
        };
        if target.starts_with("/dev/pts/") && !out.iter().any(|t| t == &target) {
            out.push(target);
        }
    }
    out
}

fn load_proc(pid: i32) -> Option<Proc> {
    let stat = read_stat(pid)?;
    let mut proc = Proc::from_stat(stat);
    proc.argv = read_argv(pid);
    proc.exe = readlink(&format!("/proc/{pid}/exe"));
    proc.pts = pts_fds(pid);
    Some(proc)
}

fn read_children(pid: i32) -> Option<Vec<i32>> {
    // Forks from a non-main thread (Ghostty, some browsers) only appear
    // under that task's children file, not /proc/{pid}/task/{pid}/children.
    let task_dir = format!("/proc/{pid}/task");
    let dir = fs::read_dir(&task_dir).ok()?;
    let mut kids = Vec::new();
    let mut saw = false;
    for entry in dir.flatten() {
        let path = entry.path().join("children");
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        saw = true;
        for s in text.split_whitespace() {
            if let Ok(child) = s.parse::<i32>() {
                if child > 0 && !kids.contains(&child) {
                    kids.push(child);
                }
            }
        }
    }
    if saw {
        Some(kids)
    } else {
        None
    }
}

fn collect_subtree_via_children(root: i32) -> Option<HashMap<i32, Proc>> {
    let mut infos = HashMap::new();
    let mut stack = vec![root];
    let mut seen = HashSet::new();
    while let Some(pid) = stack.pop() {
        if !seen.insert(pid) {
            continue;
        }
        let kids = read_children(pid)?;
        if let Some(proc) = load_proc(pid) {
            infos.insert(pid, proc);
        } else if pid == root {
            return None;
        }
        stack.extend(kids);
    }
    Some(infos)
}

fn collect_subtree_via_scan(root: i32) -> HashMap<i32, Proc> {
    let mut by_parent: HashMap<i32, Vec<i32>> = HashMap::new();
    let Ok(dir) = fs::read_dir("/proc") else {
        return HashMap::new();
    };
    for entry in dir.flatten() {
        let name = entry.file_name();
        let Some(text) = name.to_str() else { continue };
        if !text.as_bytes().iter().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(pid) = text.parse::<i32>() else { continue };
        let Some(stat) = read_stat(pid) else { continue };
        by_parent.entry(stat.ppid).or_default().push(pid);
    }

    let mut want = HashSet::new();
    let mut stack = vec![root];
    while let Some(pid) = stack.pop() {
        if !want.insert(pid) {
            continue;
        }
        if let Some(kids) = by_parent.get(&pid) {
            stack.extend(kids.iter().copied());
        }
    }

    let mut infos = HashMap::with_capacity(want.len());
    for pid in want {
        if let Some(proc) = load_proc(pid) {
            infos.insert(pid, proc);
        }
    }
    infos
}

fn scan_subtree(root: i32) -> HashMap<i32, Proc> {
    collect_subtree_via_children(root).unwrap_or_else(|| collect_subtree_via_scan(root))
}

fn is_descendant(mut pid: i32, root: i32, infos: &HashMap<i32, Proc>) -> bool {
    let mut seen = HashSet::new();
    while pid > 1 && seen.insert(pid) {
        if pid == root {
            return true;
        }
        pid = match infos.get(&pid) {
            Some(s) => s.ppid,
            None => return false,
        };
    }
    pid == root
}

fn children_of(pid: i32, infos: &HashMap<i32, Proc>) -> Vec<i32> {
    let mut kids: Vec<i32> = infos
        .iter()
        .filter(|(_, p)| p.ppid == pid)
        .map(|(id, _)| *id)
        .collect();
    kids.sort_unstable();
    kids
}

fn pick_foreground(terminal_pid: i32, infos: &HashMap<i32, Proc>) -> Option<i32> {
    let mut descendants: Vec<i32> = infos
        .keys()
        .copied()
        .filter(|pid| is_descendant(*pid, terminal_pid, infos))
        .collect();
    descendants.sort_unstable();

    let mut pty = None;
    for &pid in &descendants {
        let tpgid = infos.get(&pid).map(|s| s.tpgid).unwrap_or(-1);
        if tpgid <= 0 {
            continue;
        }
        if let Some(first) = infos.get(&pid).and_then(|p| p.pts.first()).cloned() {
            pty = Some(first);
            break;
        }
    }
    if pty.is_none() {
        for &pid in &descendants {
            if let Some(first) = infos.get(&pid).and_then(|p| p.pts.first()).cloned() {
                pty = Some(first);
                break;
            }
        }
    }
    let pty = pty?;

    let mut fallback = None;
    for &pid in &descendants {
        let Some(proc) = infos.get(&pid) else { continue };
        if proc.tpgid <= 0 {
            continue;
        }
        if !proc.pts.iter().any(|t| t == &pty) {
            continue;
        }
        fallback = Some(proc.tpgid);
        if pid == proc.tpgid {
            return Some(proc.tpgid);
        }
    }
    fallback.filter(|n| *n > 0)
}

fn score_child(child_pid: i32, child: &Proc, parent: &Proc) -> i32 {
    let name = child.effective_name();
    if is_helper(&name) || is_helper(&child.comm) {
        return -1000;
    }
    let mut score = 0;
    if !is_wrapper_name(&name) && !is_wrapper_name(&child.comm) {
        score += 50;
    }
    if !is_shell(&name) {
        score += 25;
    }
    if child.pgrp == parent.tpgid || child.tpgid == parent.tpgid || child.pgrp == parent.pgrp {
        score += 10;
    }
    if child.tpgid > 0 && child_pid == child.tpgid {
        score += 5;
    }
    if !child.pts.is_empty()
        && !parent.pts.is_empty()
        && child.pts.iter().any(|t| parent.pts.contains(t))
    {
        score += 5;
    }
    score
}

pub fn unwrap_to_app(mut pid: i32, infos: &HashMap<i32, Proc>) -> Option<(i32, String)> {
    if !infos.contains_key(&pid) {
        return None;
    }
    let mut guard = 0;
    while is_helper(&infos.get(&pid)?.effective_name()) && guard < 8 {
        guard += 1;
        let ppid = infos.get(&pid)?.ppid;
        if ppid <= 1 || !infos.contains_key(&ppid) {
            break;
        }
        pid = ppid;
    }

    guard = 0;
    while is_browser_worker(&infos.get(&pid)?.effective_name()) && guard < 16 {
        guard += 1;
        let ppid = infos.get(&pid)?.ppid;
        if ppid <= 1 || !infos.contains_key(&ppid) {
            break;
        }
        pid = ppid;
    }

    guard = 0;
    while guard < 16 {
        guard += 1;
        let proc = infos.get(&pid)?;
        let name = proc.effective_name();
        if !is_wrapper_name(&name) && !is_wrapper_name(&proc.comm) {
            return Some((pid, name));
        }
        let mut best: Option<(i32, i32)> = None;
        for child_pid in children_of(pid, infos) {
            let Some(child) = infos.get(&child_pid) else { continue };
            let s = score_child(child_pid, child, proc);
            if s <= 0 {
                continue;
            }
            if best.map(|(_, bs)| s > bs).unwrap_or(true) {
                best = Some((child_pid, s));
            }
        }
        match best {
            Some((child_pid, _)) if child_pid != pid => pid = child_pid,
            _ => return Some((pid, name)),
        }
    }
    infos.get(&pid).map(|p| (pid, p.effective_name()))
}

pub fn resolve_from_tree(terminal_pid: i32, infos: &HashMap<i32, Proc>) -> Option<String> {
    if terminal_pid <= 0 {
        return None;
    }
    let pid = pick_foreground(terminal_pid, infos)?;
    let (_, name) = unwrap_to_app(pid, infos)?;
    let canon = canonical_app(&name);
    if canon.is_empty() {
        None
    } else {
        Some(canon)
    }
}

pub fn resolve_terminal(terminal_pid: i32) -> Option<String> {
    if terminal_pid <= 0 {
        return None;
    }
    resolve_from_tree(terminal_pid, &scan_subtree(terminal_pid))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(
        comm: &str,
        ppid: i32,
        tpgid: i32,
        argv: &[&str],
        pts: &[&str],
    ) -> Proc {
        Proc {
            comm: comm.into(),
            ppid,
            pgrp: tpgid,
            session: tpgid,
            ttynr: if pts.is_empty() { 0 } else { 1 },
            tpgid,
            argv: argv.iter().map(|s| s.to_string()).collect(),
            exe: None,
            pts: pts.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn parse_stat_comm_with_spaces() {
        let line = "1200 (Web Content) S 1100 1200 1100 34816 1200 4194304 0 0 0 0 0 0 0 0 20 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0";
        let stat = parse_stat(line).unwrap();
        assert_eq!(stat.comm, "Web Content");
        assert_eq!(stat.ppid, 1100);
        assert_eq!(stat.tpgid, 1200);
    }

    #[test]
    fn parse_stat_rejects_short() {
        assert!(parse_stat("1 (x) S").is_none());
    }

    #[test]
    fn resolve_zero_is_none() {
        assert!(resolve_terminal(0).is_none());
        assert!(resolve_terminal(-1).is_none());
    }

    #[test]
    fn classifies_kinds() {
        assert!(is_runtime("node"));
        assert!(is_runtime("node-MainThread"));
        assert!(is_runtime("python3.13"));
        assert!(is_launcher("mise"));
        assert!(is_launcher("npx"));
        assert!(is_helper("systemd-inhibit"));
        assert!(is_shell("bash"));
        assert!(!is_wrapper_name("grok"));
        assert!(!is_wrapper_name("nvim"));
        assert!(!is_wrapper_name("opencode"));
    }

    #[test]
    fn comm_wins_over_runtime_argv() {
        let p = proc(
            "grok",
            1,
            10,
            &["/usr/bin/node", "/usr/lib/grok/dist/index.js"],
            &["/dev/pts/0"],
        );
        assert_eq!(p.effective_name(), "grok");
    }

    #[test]
    fn script_name_from_python_module() {
        let p = proc(
            "python3",
            1,
            10,
            &["python3", "-m", "http.server"],
            &["/dev/pts/0"],
        );
        assert_eq!(p.effective_name(), "http.server");
    }

    #[test]
    fn script_name_from_node_path() {
        let p = proc(
            "node",
            1,
            10,
            &["node", "/home/x/.local/bin/opencode"],
            &["/dev/pts/0"],
        );
        assert_eq!(p.effective_name(), "opencode");
    }

    #[test]
    fn generic_index_js_uses_parent_dir() {
        let p = proc(
            "node",
            1,
            10,
            &["node", "/opt/mytool/index.js"],
            &["/dev/pts/0"],
        );
        assert_eq!(p.effective_name(), "mytool");
    }

    #[test]
    fn unwraps_node_main_to_renamed_child() {
        let mut infos = HashMap::new();
        infos.insert(
            1,
            proc("ghostty", 0, -1, &["ghostty"], &[]),
        );
        infos.insert(
            2,
            proc("bash", 1, 3, &["bash"], &["/dev/pts/0"]),
        );
        infos.insert(
            3,
            proc(
                "node-MainThread",
                2,
                3,
                &["/usr/bin/node"],
                &["/dev/pts/0"],
            ),
        );
        infos.insert(
            4,
            proc(
                "grok",
                3,
                3,
                &["/usr/bin/node", "/usr/lib/grok/index.js"],
                &["/dev/pts/0"],
            ),
        );
        infos.insert(
            5,
            proc("systemd-inhibit", 4, -1, &["systemd-inhibit"], &["/dev/pts/0"]),
        );
        infos.insert(
            6,
            proc("python3", 4, -1, &["python3", "tool.py"], &["/dev/pts/0"]),
        );
        assert_eq!(resolve_from_tree(1, &infos).as_deref(), Some("grok"));
    }

    #[test]
    fn unwraps_npx_to_package() {
        let mut infos = HashMap::new();
        infos.insert(1, proc("foot", 0, -1, &["foot"], &[]));
        infos.insert(2, proc("bash", 1, 3, &["bash"], &["/dev/pts/1"]));
        infos.insert(3, proc("npm exec", 2, 3, &["npx", "opencode"], &["/dev/pts/1"]));
        infos.insert(
            4,
            proc("opencode", 3, 3, &["opencode"], &["/dev/pts/1"]),
        );
        // comm "npm exec" last component is "exec" — treat npx via argv0
        infos.get_mut(&3).unwrap().argv = vec!["npx".into(), "opencode".into()];
        infos.get_mut(&3).unwrap().comm = "npx".into();
        assert_eq!(resolve_from_tree(1, &infos).as_deref(), Some("opencode"));
    }

    #[test]
    fn mise_exec_to_nvim() {
        let mut infos = HashMap::new();
        infos.insert(1, proc("ghostty", 0, -1, &["ghostty"], &[]));
        infos.insert(2, proc("bash", 1, 3, &["bash"], &["/dev/pts/2"]));
        infos.insert(
            3,
            proc("mise", 2, 3, &["mise", "exec", "--", "nvim"], &["/dev/pts/2"]),
        );
        infos.insert(4, proc("nvim", 3, 3, &["nvim"], &["/dev/pts/2"]));
        assert_eq!(resolve_from_tree(1, &infos).as_deref(), Some("nvim"));
    }

    #[test]
    fn idle_bash_stays_bash() {
        let mut infos = HashMap::new();
        infos.insert(1, proc("ghostty", 0, -1, &["ghostty"], &[]));
        infos.insert(2, proc("bash", 1, 2, &["bash"], &["/dev/pts/3"]));
        assert_eq!(resolve_from_tree(1, &infos).as_deref(), Some("bash"));
    }

    #[test]
    fn python_repl_stays_python() {
        let mut infos = HashMap::new();
        infos.insert(1, proc("foot", 0, -1, &["foot"], &[]));
        infos.insert(2, proc("bash", 1, 3, &["bash"], &["/dev/pts/4"]));
        infos.insert(3, proc("python3", 2, 3, &["python3"], &["/dev/pts/4"]));
        assert_eq!(resolve_from_tree(1, &infos).as_deref(), Some("python3"));
    }

    #[test]
    fn does_not_follow_app_jobs() {
        let mut infos = HashMap::new();
        infos.insert(1, proc("ghostty", 0, -1, &["ghostty"], &[]));
        infos.insert(2, proc("bash", 1, 3, &["bash"], &["/dev/pts/5"]));
        infos.insert(3, proc("btop", 2, 3, &["btop"], &["/dev/pts/5"]));
        infos.insert(4, proc("sleep", 3, -1, &["sleep", "1"], &[]));
        assert_eq!(resolve_from_tree(1, &infos).as_deref(), Some("btop"));
    }
}
