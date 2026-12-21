//! Lists installed programs with suggested repos, and shows which tracked
//! apps (from the saved app list) get linked:
//! `cargo run -p discoverium-platform --example installed`
use discoverium_core::installed::{reconcile, suggest_repo, LINK_KEY};
use discoverium_core::service::{builtin_catalog, Store};
use discoverium_core::target::Os;

fn main() -> anyhow::Result<()> {
    let list = discoverium_platform::installed::list()?;
    let catalog = builtin_catalog();
    let os = Os::current();
    let mut with = 0;
    for p in &list {
        if let Some(s) = suggest_repo(p, &catalog, os) {
            with += 1;
            println!("{:<45} {:<16} -> {} ({:?})", p.name, p.version.as_deref().unwrap_or("-"), s.url, s.origin);
        }
    }
    println!("\n{} installed programs, {} with a suggested repo\n", list.len(), with);
    let mut store = Store::load(&Store::default_path());
    reconcile(&mut store.apps, &list, os);
    for a in store.apps.iter().filter(|a| a.platform == os) {
        println!(
            "tracked {:<25} installed={:<14} linked_to={}",
            a.name,
            a.installed_version.as_deref().unwrap_or("NOT FOUND"),
            a.setting_str(LINK_KEY).unwrap_or("-")
        );
    }
    Ok(())
}
