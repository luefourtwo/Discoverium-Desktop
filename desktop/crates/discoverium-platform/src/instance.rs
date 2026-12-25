//! Startup check shared by the front ends: one running copy per data folder
//! (see [`discoverium_core::instance`]).

use std::path::Path;

use discoverium_core::instance::{self, Instance, InstanceLock};

/// Takes the data-folder lock, or ends this process: when another copy holds
/// it, that copy is asked to show its window; if it can't (a different
/// front end or an older build), a message says so. Keep the returned lock
/// alive for the whole run. If the lock can't be taken at all (e.g. a
/// read-only folder) the app still starts.
pub fn single_instance_or_exit(data_path: &Path) -> Option<InstanceLock> {
    match instance::acquire(data_path) {
        Ok(Instance::First(lock)) => Some(lock),
        Ok(Instance::AlreadyRunning { shown: true }) => std::process::exit(0),
        Ok(Instance::AlreadyRunning { shown: false }) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Info)
                .set_title("Discoverium is already running")
                .set_description(format!(
                    "Another Discoverium window is already open (possibly a different build) and is using\n{}\n\nOnly one can run at a time, so they don't overwrite each other's list. Close the other one first.",
                    data_path.display()
                ))
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
            std::process::exit(0)
        }
        Err(e) => {
            eprintln!("couldn't take the instance lock: {e:#}");
            None
        }
    }
}
