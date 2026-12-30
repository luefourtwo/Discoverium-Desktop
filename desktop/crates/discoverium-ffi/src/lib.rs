//! The Discoverium core as a C library, for front ends that aren't written in
//! Rust (the WinUI 3 prototype first; SwiftUI could use it the same way).
//!
//! The boundary is small on purpose: one call that takes a command name and
//! JSON arguments and returns JSON, plus a change callback. All the logic stays
//! in the core, so a new front end only draws what it is given.
//!
//! ```c
//! void*  dsc_open(const char* data_path);          // NULL: the usual data file
//! void*  dsc_open_offline(const char* data_path);  // no services or checks (tests)
//! char*  dsc_call(void* core, const char* command, const char* args_json);
//! void   dsc_free(char* text);                     // every string dsc_call returns
//! void   dsc_set_on_change(void* core, void (*f)(void* ctx), void* ctx);
//! void   dsc_close(void* core);
//! ```
//!
//! `dsc_call` always returns `{"ok": …}` or `{"error": "…"}`. Strings are
//! UTF-8. The change callback runs on a worker thread: the front end moves to
//! its UI thread and asks for a new snapshot. Tokens are never in any answer.

mod pages;

use discoverium_core::service::{Backend, Store};
use serde_json::{json, Value};
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

/// What `dsc_open` hands out.
pub struct Core {
    backend: Backend,
}

impl Core {
    /// The core as the desktop apps run it: platform services, the credential
    /// store and the background schedule.
    pub fn open(path: PathBuf) -> Core {
        let backend = Backend::new(path);
        backend.set_installed_provider(discoverium_platform::installed::provider());
        backend.set_file_version_reader(discoverium_platform::files::file_version_reader());
        backend.set_launcher(discoverium_platform::files::launcher());
        backend.set_alerter(discoverium_platform::notify::alerter());
        backend.set_alert_forget(std::sync::Arc::new(discoverium_platform::notify::forget));
        backend.set_secret_store(discoverium_platform::secrets::store());
        backend.start_scheduler();
        Core { backend }
    }

    /// The core with no platform services and no network checks (tests).
    pub fn offline(path: PathBuf) -> Core {
        let backend = Backend::new(path);
        backend.set_auto_check(false);
        Core { backend }
    }

    /// Runs one command. Unknown commands and bad arguments are errors, not panics.
    pub fn call(&self, command: &str, args: &Value) -> Result<Value, String> {
        let b = &self.backend;
        let s = |k: &str| args.get(k).and_then(Value::as_str);
        match command {
            "version" => Ok(json!({ "build": discoverium_platform::BUILD, "api": 1 })),
            "apps" => Ok(pages::apps(b)),
            "updates_page" => Ok(pages::updates_page(&b.snapshot().ui)),
            "appearance_page" => Ok(pages::appearance_page(&b.snapshot().ui)),
            "styles" => Ok(pages::styles()),
            // The look for a style and theme, as the shared tokens (colors,
            // radii, spacing scale). `dark` is what Windows is set to.
            "look" => {
                let mut ui = b.snapshot().ui;
                for k in ["style", "theme"] {
                    if let Some(v) = s(k) {
                        ui.insert(k.into(), json!(v));
                    }
                }
                let dark = args.get("dark").and_then(Value::as_bool).unwrap_or(true);
                serde_json::to_value(discoverium_core::view::look_env(&ui, dark, false)).map_err(|e| e.to_string())
            }
            "set_toggle" => {
                let key = s("key").ok_or("key is missing")?;
                let on = args.get("on").and_then(Value::as_bool).ok_or("on is missing")?;
                pages::settable(key)?;
                b.set_ui([(key.to_string(), json!(on))].into());
                Ok(Value::Null)
            }
            "set_choice" => {
                let key = s("key").ok_or("key is missing")?;
                let index = args.get("index").and_then(Value::as_u64).ok_or("index is missing")? as usize;
                pages::settable(key)?;
                b.set_ui([(key.to_string(), pages::choice_value(key, index)?)].into());
                Ok(Value::Null)
            }
            // One of the accent presets, or any "#rrggbb".
            "set_accent" => {
                let hex = s("hex").ok_or("hex is missing")?;
                if discoverium_core::view::parse_hex(hex).is_none() {
                    return Err(format!("{hex} isn't a color"));
                }
                b.set_ui([("accent".to_string(), json!(hex))].into());
                Ok(Value::Null)
            }
            // `url` and `os` together: one app; neither: every app.
            "check" => {
                let os = args.get("os").cloned().map(serde_json::from_value).transpose().map_err(|e| format!("os: {e}"))?;
                b.check(s("url").map(str::to_string).zip(os));
                Ok(Value::Null)
            }
            _ => Err(format!("unknown command: {command}")),
        }
    }
}

fn reply(r: Result<Value, String>) -> *mut c_char {
    let v = match r {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    };
    // serde_json escapes NUL, so this can't fail.
    CString::new(v.to_string()).unwrap_or_default().into_raw()
}

fn text<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        return None;
    }
    // SAFETY: the caller passes a NUL-terminated string that lives for the call.
    unsafe { CStr::from_ptr(p) }.to_str().ok()
}

/// Opens the core on `data_path` (NULL or "": the usual data file). Returns
/// NULL if it couldn't start.
#[no_mangle]
pub extern "C" fn dsc_open(data_path: *const c_char) -> *mut c_void {
    let path = text(data_path).filter(|p| !p.is_empty()).map(PathBuf::from).unwrap_or_else(Store::default_path);
    match catch_unwind(|| Core::open(path)) {
        Ok(core) => Box::into_raw(Box::new(core)).cast(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Like `dsc_open`, but with no platform services, no schedule and no
/// automatic checks: for tests and screenshots on a copy of the data.
#[no_mangle]
pub extern "C" fn dsc_open_offline(data_path: *const c_char) -> *mut c_void {
    let Some(path) = text(data_path).filter(|p| !p.is_empty()).map(PathBuf::from) else {
        return std::ptr::null_mut();
    };
    match catch_unwind(|| Core::offline(path)) {
        Ok(core) => Box::into_raw(Box::new(core)).cast(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Runs `command` with `args_json` (NULL: no arguments). Free the answer with `dsc_free`.
#[no_mangle]
pub extern "C" fn dsc_call(core: *mut c_void, command: *const c_char, args_json: *const c_char) -> *mut c_char {
    if core.is_null() {
        return reply(Err("no core".into()));
    }
    // SAFETY: `core` came from `dsc_open` and hasn't been closed.
    let core = unsafe { &*(core as *const Core) };
    let Some(command) = text(command) else {
        return reply(Err("command is missing or not UTF-8".into()));
    };
    let args = match text(args_json).filter(|a| !a.trim().is_empty()) {
        None => Value::Null,
        Some(a) => match serde_json::from_str(a) {
            Ok(v) => v,
            Err(e) => return reply(Err(format!("arguments: {e}"))),
        },
    };
    reply(catch_unwind(AssertUnwindSafe(|| core.call(command, &args))).unwrap_or_else(|_| Err(format!("{command} failed inside the core"))))
}

/// Frees a string `dsc_call` returned.
#[no_mangle]
pub extern "C" fn dsc_free(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: it came from `CString::into_raw` in `reply`.
        drop(unsafe { CString::from_raw(text) });
    }
}

/// A function pointer and its context, sent to the worker thread.
struct Callback(extern "C" fn(*mut c_void), usize);

/// Calls `f(ctx)` after every change (on a worker thread). NULL `f` stops it.
#[no_mangle]
pub extern "C" fn dsc_set_on_change(core: *mut c_void, f: Option<extern "C" fn(*mut c_void)>, ctx: *mut c_void) {
    if core.is_null() {
        return;
    }
    // SAFETY: as in `dsc_call`.
    let core = unsafe { &*(core as *const Core) };
    match f {
        Some(f) => {
            let cb = Callback(f, ctx as usize);
            core.backend.set_on_change(move || (cb.0)(cb.1 as *mut c_void));
        }
        None => core.backend.set_on_change(|| {}),
    }
}

/// Closes the core. Its pointer can't be used afterwards.
#[no_mangle]
pub extern "C" fn dsc_close(core: *mut c_void) {
    if !core.is_null() {
        // SAFETY: it came from `dsc_open` and is closed once.
        let core = unsafe { Box::from_raw(core as *mut Core) };
        core.backend.set_on_change(|| {});
        drop(core);
    }
}

#[cfg(test)]
mod tests;
