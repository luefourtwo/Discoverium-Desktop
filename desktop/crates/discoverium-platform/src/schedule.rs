//! The opt-in Windows scheduled task that checks for updates while
//! Discoverium is closed. Only created when the user turns it on.

use discoverium_core::service::records::{task_create_args, task_delete_args};

/// Creates or replaces the task (`on`), or removes it.
pub fn set_task(on: bool, hours: i64) -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let args = if on {
            task_create_args(&std::env::current_exe()?, hours)
        } else {
            task_delete_args()
        };
        let out = std::process::Command::new("schtasks.exe").args(&args).creation_flags(0x0800_0000).output()?;
        // Removing a task that isn't there is fine.
        if !out.status.success() && on {
            anyhow::bail!("Task Scheduler said: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (on, hours, task_create_args, task_delete_args);
        anyhow::bail!("scheduled checks are only on Windows so far")
    }
}

/// When started with `--check-only` (by the scheduled task): checks quietly
/// and exits, without a window. Does nothing when Discoverium is open (it
/// keeps its own schedule). Returns normally only without the flag.
pub fn check_only_if_asked() {
    use discoverium_core::service::{records::CHECK_ONLY_FLAG, Backend, Store};
    if !std::env::args().any(|a| a == CHECK_ONLY_FLAG) {
        return;
    }
    let path = Store::default_path();
    if let Ok(Some(_lock)) = discoverium_core::instance::acquire_quiet(&path) {
        let backend = Backend::new(path);
        backend.set_secret_store(crate::secrets::store());
        backend.set_installed_provider(crate::installed::provider());
        backend.set_alerter(crate::notify::alerter());
        backend.check_all_and_wait(std::time::Duration::from_secs(600));
    }
    std::process::exit(0);
}
