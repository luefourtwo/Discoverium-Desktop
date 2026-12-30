//! Embeds a Windows application manifest: Common Controls v6 (needed by the
//! tray menu's dialogs when the workspace is built together with Tauri),
//! per-monitor DPI awareness and UTF-8. Without it the exe can fail to start
//! with "entry point not found" (0xC0000139).
fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest::embed_manifest(embed_manifest::new_manifest("Discoverium.slint"))
            .expect("embed manifest");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
