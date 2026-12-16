//! lumeju-start: assicura la config, poi lancia i programmi di [startup].
use std::process::Command;
use std::time::Duration;

fn main() {
    // 1. Config: se ~/.config/lumeju/lumeju-common.conf manca, la crea
    //    dai default (unica fonte: lumeju-common). Se esiste, non la tocca mai.
    match lumeju_common::config::ensure_config_exists() {
        Ok(true) => eprintln!("lumeju-start: config creata dai default"),
        Ok(false) => {}
        Err(e) => eprintln!("lumeju-start: config non creata: {e}"),
    }

    // 2. Componenti: [startup] in lumeju-common.conf. Niente fallback qui:
    //    i default stanno solo in lumeju-common.
    let cfg = lumeju_common::config::load_startup();
    let mut jobs: Vec<(String, u64)> = Vec::new();
    for id in &cfg.startup.items {
        if let Some(it) = cfg.startup.item.get(id) {
            if !it.command.trim().is_empty() {
                jobs.push((it.command.clone(), it.delay_secs));
            }
        }
    }
    for (cmd, delay) in jobs {
        if delay > 0 { std::thread::sleep(Duration::from_secs(delay)); }
        eprintln!("lumeju-start: {cmd}");
        let _ = Command::new("sh").arg("-c").arg(format!("exec {cmd}")).spawn();
    }
}
