//! One running copy per data folder.
//!
//! Every front end takes an exclusive OS lock on `discoverium.lock` in the
//! folder that holds apps.json before it reads anything, so two builds (or
//! two different front ends) never write the same file at once. The OS
//! releases the lock when the process ends, crashes included, so there is
//! no stale state to clean up.
//!
//! A front end that can bring its window forward also listens on a loopback
//! port (written to `discoverium.port`); a second launch then asks it to
//! show itself and exits.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;

const LOCK_FILE: &str = "discoverium.lock";
const PORT_FILE: &str = "discoverium.port";
const ASK: &[u8] = b"discoverium-show\n";
const REPLY: &str = "discoverium-ok";

/// Held for as long as the process runs.
#[derive(Debug)]
pub struct InstanceLock {
    _file: File,
    dir: PathBuf,
}

#[derive(Debug)]
pub enum Instance {
    /// This process is the only one; keep the lock alive.
    First(InstanceLock),
    /// Another copy holds the folder. `shown` says whether it answered the
    /// request to bring its window forward (only the Tauri app does).
    AlreadyRunning { shown: bool },
}

/// Takes the lock for the folder that holds `data_path` (apps.json), or
/// asks the copy that holds it to show itself.
pub fn acquire(data_path: &Path) -> anyhow::Result<Instance> {
    let dir = data_path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).with_context(|| format!("couldn't create {}", dir.display()))?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK_FILE))
        .context("couldn't open the instance lock")?;
    match file.try_lock() {
        Ok(()) => {
            let mut f = &file;
            let _ = f.write_all(format!("{}\n", std::process::id()).as_bytes());
            Ok(Instance::First(InstanceLock { _file: file, dir }))
        }
        Err(std::fs::TryLockError::WouldBlock) => Ok(Instance::AlreadyRunning { shown: ask_to_show(&dir) }),
        Err(std::fs::TryLockError::Error(e)) => Err(e).context("couldn't lock the data folder"),
    }
}

/// Takes the lock without disturbing a running copy: `None` when one holds
/// it (for the headless `--check-only` run, which then has nothing to do).
pub fn acquire_quiet(data_path: &Path) -> anyhow::Result<Option<InstanceLock>> {
    let dir = data_path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).with_context(|| format!("couldn't create {}", dir.display()))?;
    let file = OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(LOCK_FILE)).context("couldn't open the instance lock")?;
    match file.try_lock() {
        Ok(()) => Ok(Some(InstanceLock { _file: file, dir })),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e).context("couldn't lock the data folder"),
    }
}

/// Asks the running copy (if it listens) to show its window.
fn ask_to_show(dir: &Path) -> bool {
    let Some(port) = std::fs::read_to_string(dir.join(PORT_FILE)).ok().and_then(|s| s.trim().parse::<u16>().ok()) else {
        return false;
    };
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(800)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
    if s.write_all(ASK).is_err() {
        return false;
    }
    let mut reply = String::new();
    // Only our own listener answers this; a stale port file pointing at
    // something else gets no such reply.
    BufReader::new(s).read_line(&mut reply).is_ok() && reply.trim() == REPLY
}

impl InstanceLock {
    /// Listens for later launches asking this copy to show itself; `show` runs
    /// on a background thread for each request.
    pub fn listen(&self, show: impl Fn() + Send + 'static) -> anyhow::Result<()> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        std::fs::write(self.dir.join(PORT_FILE), port.to_string())?;
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
                let mut buf = [0u8; 32];
                let mut s = stream;
                let n = s.read(&mut buf).unwrap_or(0);
                if buf[..n] == *ASK {
                    show();
                    let _ = s.write_all(format!("{REPLY}\n").as_bytes());
                }
            }
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn one_copy_per_folder_and_the_second_launch_shows_the_first() {
        let dir = std::env::temp_dir().join(format!("discoverium-instance-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = dir.join("apps.json");
        let Instance::First(lock) = acquire(&data).unwrap() else { panic!("first launch should get the lock") };
        // A front end that doesn't listen (Slint): no window to show.
        assert!(matches!(acquire(&data).unwrap(), Instance::AlreadyRunning { shown: false }));
        let shown = Arc::new(AtomicUsize::new(0));
        let s = shown.clone();
        lock.listen(move || {
            s.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        assert!(matches!(acquire(&data).unwrap(), Instance::AlreadyRunning { shown: true }));
        assert_eq!(shown.load(Ordering::SeqCst), 1);
        // Another folder is another copy.
        assert!(matches!(acquire(&dir.join("other").join("apps.json")).unwrap(), Instance::First(_)));
        // Ending the first copy frees the folder (the OS drops the lock, as on a crash).
        drop(lock);
        let again = acquire(&data).unwrap();
        assert!(matches!(again, Instance::First(_)));
        drop(again);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stale_port_file_is_not_trusted() {
        let dir = std::env::temp_dir().join(format!("discoverium-instance-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Something else listening on the recorded port.
        let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        std::fs::write(dir.join(PORT_FILE), other.local_addr().unwrap().port().to_string()).unwrap();
        std::thread::spawn(move || {
            if let Some(Ok(mut s)) = other.incoming().next() {
                let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
            }
        });
        assert!(!ask_to_show(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
