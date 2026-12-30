use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn temp_store(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dsc-ffi-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("apps.json")
}

/// Calls through the C functions, the way the WinUI app does.
fn c_call(core: *mut c_void, cmd: &str, args: &str) -> Value {
    let cmd = CString::new(cmd).unwrap();
    let args = CString::new(args).unwrap();
    let out = dsc_call(core, cmd.as_ptr(), args.as_ptr());
    let v: Value = serde_json::from_str(text(out).unwrap()).unwrap();
    dsc_free(out);
    v
}

fn offline_handle(name: &str) -> *mut c_void {
    Box::into_raw(Box::new(Core::offline(temp_store(name)))).cast()
}

#[test]
fn answers_are_ok_or_error() {
    let core = offline_handle("answers");
    assert_eq!(c_call(core, "version", "")["ok"]["api"], 1);
    assert!(c_call(core, "nope", "{}")["error"].as_str().unwrap().contains("unknown command"));
    assert!(c_call(core, "set_toggle", "{not json")["error"].as_str().unwrap().starts_with("arguments:"));
    assert!(c_call(std::ptr::null_mut(), "version", "")["error"].is_string());
    dsc_close(core);
}

#[test]
fn apps_list_on_an_empty_store() {
    let core = offline_handle("apps");
    let v = c_call(core, "apps", "");
    assert_eq!(v["ok"]["apps"], json!([]));
    assert!(v["ok"]["show"].as_array().is_some_and(|s| !s.is_empty()));
    dsc_close(core);
}

#[test]
fn updates_page_toggles_and_choices_round_trip() {
    let core = offline_handle("settings");
    let page = c_call(core, "updates_page", "")["ok"].clone();
    let headings: Vec<&str> = page["groups"].as_array().unwrap().iter().map(|g| g["heading"].as_str().unwrap()).collect();
    assert_eq!(headings, ["Versions", "Checking", "Notifications", "Window"]);

    assert_eq!(c_call(core, "set_toggle", r#"{"key":"checkOnStart","on":true}"#)["ok"], Value::Null);
    assert_eq!(c_call(core, "set_choice", r#"{"key":"updateInterval","index":2}"#)["ok"], Value::Null);
    let page = c_call(core, "updates_page", "")["ok"].clone();
    let row = |k: &str| page["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).find(|r| r["key"] == k).unwrap();
    assert_eq!(row("checkOnStart")["on"], true);
    assert_eq!(row("updateInterval")["index"], 2);
    // Back to the default: saved as no value.
    c_call(core, "set_choice", r#"{"key":"updateInterval","index":0}"#);
    assert_eq!(row("updateInterval")["index"], 2, "old page copy unchanged");
    let page = c_call(core, "updates_page", "")["ok"].clone();
    let interval = page["groups"][1]["rows"][0].clone();
    assert_eq!(interval["index"], 0);
    dsc_close(core);
}

#[test]
fn the_scheduled_task_and_other_keys_cannot_be_set() {
    let core = offline_handle("refuse");
    assert!(c_call(core, "set_toggle", r#"{"key":"scheduledTask","on":true}"#)["error"].as_str().unwrap().contains("can't be changed"));
    assert!(c_call(core, "set_toggle", r#"{"key":"appName","on":true}"#)["error"].as_str().unwrap().contains("isn't a setting"));
    dsc_close(core);
}

#[test]
fn look_gives_the_shared_tokens_per_style() {
    let core = offline_handle("look");
    let d = c_call(core, "look", r#"{"style":"default","theme":"dark","dark":true}"#)["ok"].clone();
    let m = c_call(core, "look", r#"{"style":"material","theme":"dark","dark":true}"#)["ok"].clone();
    assert_eq!(d["scale"], m["scale"], "every style shares one scale");
    assert_eq!(d["scale"]["font_page_title"], 28.0);
    assert_ne!(d["style"], m["style"]);
    assert_eq!(c_call(core, "styles", "")["ok"].as_array().unwrap().len(), 4);
    dsc_close(core);
}

static CHANGES: AtomicUsize = AtomicUsize::new(0);
extern "C" fn on_change(ctx: *mut c_void) {
    assert_eq!(ctx as usize, 42);
    CHANGES.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn change_callback_fires_with_its_context() {
    let core = offline_handle("change");
    dsc_set_on_change(core, Some(on_change), 42 as *mut c_void);
    c_call(core, "set_toggle", r#"{"key":"notifyUpdates","on":true}"#);
    let start = std::time::Instant::now();
    while CHANGES.load(Ordering::SeqCst) == 0 && start.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(CHANGES.load(Ordering::SeqCst) > 0);
    dsc_set_on_change(core, None, std::ptr::null_mut());
    dsc_close(core);
}

#[test]
fn appearance_sets_style_theme_and_accent() {
    let core = offline_handle("appearance");
    assert_eq!(c_call(core, "set_choice", r#"{"key":"style","index":3}"#)["ok"], Value::Null);
    assert_eq!(c_call(core, "set_choice", r#"{"key":"theme","index":2}"#)["ok"], Value::Null);
    assert_eq!(c_call(core, "set_accent", r##"{"hex":"#3b82f6"}"##)["ok"], Value::Null);
    assert!(c_call(core, "set_accent", r#"{"hex":"blue"}"#)["error"].is_string());
    let page = c_call(core, "appearance_page", "")["ok"].clone();
    assert_eq!(page["groups"][0]["rows"][0]["index"], 3);
    assert_eq!(page["groups"][0]["rows"][1]["index"], 2);
    assert_eq!(page["groups"][1]["rows"][0]["value"], "#3b82f6");
    // The saved look follows.
    let look = c_call(core, "look", r#"{"dark":true}"#)["ok"].clone();
    assert_eq!(look["style"]["key"], "redmond");
    assert_eq!(look["theme"], "light");
    assert!(c_call(core, "set_choice", r#"{"key":"style","index":9}"#)["error"].is_string());
    dsc_close(core);
}
