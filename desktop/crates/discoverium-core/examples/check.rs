//! `cargo run -p discoverium-core --example check -- <url> [windows|macos|linux|android] [x64|arm64]`
use discoverium_core::service::{app_from_url, check_app, http_client};
use discoverium_core::target::{Arch, Os, Target};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let url = args.first().map(String::as_str).unwrap_or("https://github.com/keepassxreboot/keepassxc");
    let os = match args.get(1).map(String::as_str) {
        Some("macos") => Os::Macos,
        Some("linux") => Os::Linux,
        Some("android") => Os::Android,
        _ => Os::Windows,
    };
    let arch = if args.get(2).map(String::as_str) == Some("arm64") { Arch::Arm64 } else { Arch::X64 };
    let mut app = app_from_url(url, os)?;
    check_app(&http_client(), &mut app, Target { os, arch }).await?;
    println!("{} {} -> {:?}", app.name, app.latest_version, app.latest_asset.map(|a| a.name));
    Ok(())
}
