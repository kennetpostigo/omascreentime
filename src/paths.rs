use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};

pub const FILE_MODE: u32 = 0o600;
pub const DIR_MODE: u32 = 0o700;

pub fn home_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home);
        }
    }
    PathBuf::from("/")
}

pub fn default_state_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_STATE_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("omascreentime");
        }
    }
    home_dir().join(".local").join("state").join("omascreentime")
}

pub fn default_socket_path() -> PathBuf {
    if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
        if !runtime.is_empty() {
            return PathBuf::from(runtime)
                .join("omascreentime")
                .join("omascreentime.sock");
        }
    }
    default_state_dir().join("omascreentime.sock")
}

pub fn chmod(path: &Path, mode: u32) {
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

pub fn ensure_dir(dir: impl AsRef<Path>) -> io::Result<PathBuf> {
    let path = dir.as_ref().to_path_buf();
    fs::create_dir_all(&path)?;
    chmod(&path, DIR_MODE);
    Ok(path)
}

fn tmp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("tmp");
    path.with_file_name(format!("{name}.{}.tmp", std::process::id()))
}

pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    atomic_write_opts(path, data, true)
}

/// Rename-replace without fsync. For high-frequency snapshots where a crash
/// can replay from history.
pub fn atomic_write_relaxed(path: &Path, data: &[u8]) -> io::Result<()> {
    atomic_write_opts(path, data, false)
}

fn atomic_write_opts(path: &Path, data: &[u8], sync: bool) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    let tmp = tmp_path(path);
    let write = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(FILE_MODE)
            .open(&tmp)?;
        file.write_all(data)?;
        if sync {
            file.sync_all()?;
        } else {
            file.flush()?;
        }
        Ok(())
    })();
    if write.is_err() {
        let _ = fs::remove_file(&tmp);
        return write;
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    chmod(path, FILE_MODE);
    Ok(())
}

pub struct LockFile {
    _file: File,
}

impl LockFile {
    pub fn try_acquire(path: &Path) -> io::Result<Option<Self>> {
        if let Some(parent) = path.parent() {
            ensure_dir(parent)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .mode(FILE_MODE)
            .open(path)?;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::WouldBlock {
                return Ok(None);
            }
            // Some FS report EAGAIN via Other; treat EWOULDBLOCK/EAGAIN as taken.
            if err.raw_os_error() == Some(libc::EWOULDBLOCK)
                || err.raw_os_error() == Some(libc::EAGAIN)
            {
                return Ok(None);
            }
            return Err(err);
        }
        Ok(Some(Self { _file: file }))
    }
}

pub fn write_pid(path: &Path, pid: u32) -> io::Result<()> {
    atomic_write(path, format!("{pid}\n").as_bytes())
}

pub fn read_pid(path: &Path) -> Option<u32> {
    let text = fs::read_to_string(path).ok()?;
    text.trim().parse().ok()
}

pub fn pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    rc == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "omascreentime-paths-{}-{}",
            std::process::id(),
            now_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn now_nanos() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    }

    #[test]
    fn atomic_write_replaces() {
        let dir = tmp_dir();
        let path = dir.join("snap.json");
        atomic_write(&path, b"{\"a\":1}\n").unwrap();
        atomic_write(&path, b"{\"a\":2}\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\":2}\n");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn lock_is_exclusive() {
        let dir = tmp_dir();
        let path = dir.join("daemon.lock");
        let first = LockFile::try_acquire(&path).unwrap();
        assert!(first.is_some());
        let second = LockFile::try_acquire(&path).unwrap();
        assert!(second.is_none());
        drop(first);
        let third = LockFile::try_acquire(&path).unwrap();
        assert!(third.is_some());
        let _ = fs::remove_dir_all(dir);
    }
}
