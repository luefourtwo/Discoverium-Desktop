//! Lists installed programs with suggested repos, and shows which tracked
//! apps (from the saved app list) match which program:
//! `cargo run -p discoverium-platform --example installed [-- --find N]`
//!
//! With `--find N`, also runs the online lookup ("Find repo": homepage links,
//! then GitHub search) for the first N programs that have no suggestion. The
//! saved app list is never written.
use std::time::Duration;

use discoverium_core::installed::{
    local_suggestions, merge, picked_link, program_for, reconcile, scrape_homepage, search_github,
};
use discoverium_core::service::{builtin_catalog, http_client, Store};
use discoverium_core::target::Os;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let find: usize = args
        .iter()
        .position(|a| a == "--find")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let list = discoverium_platform::installed::list()?;
    let catalog = builtin_catalog();
    let os = Os::current();
    let mut with = 0;
    let mut without = Vec::new();
    for p in &list {
        match local_suggestions(p, &catalog, os).first() {
            Some(s) => {
                with += 1;
                println!("{:<45} {:<16} -> {} ({:?})", p.name, p.version.as_deref().unwrap_or("-"), s.url, s.origin);
            }
            None => without.push(p),
        }
    }
    println!("\n{} installed programs, {} with a suggested repo\n", list.len(), with);

    let mut store = Store::load(&Store::default_path());
    reconcile(&mut store.apps, &list, os);
    for a in store.apps.iter().filter(|a| a.platform == os) {
        let p = program_for(a, &list);
        println!(
            "tracked {:<25} installed={:<14} program={} ({})",
            a.name,
            a.installed_version.as_deref().unwrap_or("NOT FOUND"),
            p.map(|p| p.name.as_str()).unwrap_or("-"),
            if picked_link(a).is_some() { "linked" } else { "matched by name" },
        );
    }

    if find > 0 {
        println!("\nOnline lookup for {} of {} programs without a suggestion:", find.min(without.len()), without.len());
        let client = http_client();
        let (mut cands, mut hit) = (0, 0);
        for (i, p) in without.iter().take(find).enumerate() {
            let mut found = Vec::new();
            let mut notes = Vec::new();
            match scrape_homepage(&client, p).await {
                Ok(s) => merge(&mut found, s),
                Err(e) => notes.push(format!("homepage: {e}")),
            }
            if !found.iter().any(|s| s.likely_official) {
                if i > 0 {
                    tokio::time::sleep(Duration::from_millis(6500)).await;
                }
                match search_github(&client, p).await {
                    Ok(s) => merge(&mut found, s),
                    Err(e) => notes.push(e.to_string()),
                }
            }
            cands += found.len();
            hit += usize::from(!found.is_empty());
            println!("  {} -> {} candidates{}", p.name, found.len(), if notes.is_empty() { String::new() } else { format!(" ({})", notes.join("; ")) });
            for s in found.iter().take(3) {
                println!("      {} [{:?}{}]", s.url, s.origin, if s.likely_official { ", likely official" } else { "" });
            }
        }
        println!("{cands} candidates for {hit} of {} programs looked up", find.min(without.len()));
    }
    Ok(())
}
