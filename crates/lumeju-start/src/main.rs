//! lumeju-start: lancia i programmi di [startup] in lumeju-common.conf.
use std::process::Command;
use std::time::Duration;
fn main() {
    let cfg = lumeju_common::config::load_startup();
    let mut jobs: Vec<(String, u64)> = Vec::new();
    if cfg.startup.items.is_empty() {
        jobs.push(("lumeju-panel".to_string(), 0));
        jobs.push(("lumeju-tray".to_string(), 0));
        jobs.push(("pcmanfm-qt --desktop --profile=lumeju".to_string(), 0));
    } else {
        for id in &cfg.startup.items { if let Some(it) = cfg.startup.item.get(id) { if !it.command.trim().is_empty() { jobs.push((it.command.clone(), it.delay_secs)); } } }
    }
    for (cmd, delay) in jobs {
        if delay > 0 { std::thread::sleep(Duration::from_secs(delay)); }
        eprintln!("lumeju-start: {cmd}");
        let _ = Command::new("sh").arg("-c").arg(format!("exec {cmd}")).spawn();
    }
}
