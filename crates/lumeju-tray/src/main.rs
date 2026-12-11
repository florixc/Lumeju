//! lumeju-tray: demone tray SNI-only + associazioni da lumeju-common.conf.
//!
//! - Fa da StatusNotifierWatcher / Host su D-Bus: le app SNI si registrano da lui.
//! - Tiene le icone aggiornate e scrive lo stato in
//!   `~/.local/state/lumeju/tray-items.txt` (una riga per icona):
//!   `id | icona | tooltip | percorso-png | servizio | oggetto | tipo`
//!   Il panel legge SOLO questo file: disegna le icone e, al clic sinistro,
//!   lancia `lumeju-tray --activate <id>`.
//! - Clic sinistro su una voce associata (wifi, bluetooth, audio) lancia il
//!   programma di `[tray.item.<nome>] command` in lumeju-common.conf
//!   (o lumeju-tray.conf, che vince). Clic su una voce SNI vera chiama
//!   `Activate` sull'Item.
//! - Niente XEmbed: solo SNI. Le icone delle app che usano XEmbed non compaiono
//!   (scelta voluta, sono roba X11 morta su Wayland).
//!
//! Uso:
//!   lumeju-tray                demone (lo lancia la sessione / il panel)
//!   lumeju-tray --activate ID  attiva una voce (lo lancia il panel al clic)
//!   lumeju-tray --list         stampa le voci attuali (debug)

mod dbus;
mod png;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use dbus::{Conn, Value};
use lumeju_common::config::{self, tray_resolve};

#[derive(Clone, Debug)]
struct Item {
    id: String,
    icon: String,      // nome tema o percorso PNG
    tooltip: String,
    service: String,   // servizio D-Bus dell'Item (vuoto = associata)
    path: String,      // oggetto D-Bus dell'Item
    kind: String,      // "assoc" | "sni"
    command: String,   // solo assoc: programma da lanciare
}

fn state_path() -> PathBuf { config::state_dir().join("tray-items.txt") }
fn png_path(id: &str) -> PathBuf { config::state_dir().join(format!("tray-{id}.png")) }

fn in_path(cmd: &str) -> bool {
    let first = cmd.split_whitespace().next().unwrap_or("");
    if first.contains('/') { return std::path::Path::new(first).exists(); }
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(first).is_file())).unwrap_or(false)
}

fn read_items() -> Vec<Item> {
    let mut out = Vec::new();
    if let Ok(text) = std::fs::read_to_string(state_path()) {
        for line in text.lines() {
            let f: Vec<&str> = line.split(" | ").collect();
            if f.len() >= 7 {
                out.push(Item { id: f[0].into(), icon: f[1].into(), tooltip: f[2].into(), service: f[4].into(), path: f[5].into(), kind: f[6].into(), command: String::new() });
            }
        }
    }
    // i comandi delle associate li rilegge dalla config (il file di stato non li tiene)
    let cfg = config::load_tray();
    let assoc = tray_resolve(&cfg.tray);
    for it in &mut out {
        if it.kind == "assoc" {
            if let Some(a) = assoc.iter().find(|a| a.id == it.id) { it.command = a.command.clone(); }
        }
    }
    out
}

fn write_items(items: &[Item]) {
    let _ = std::fs::create_dir_all(config::state_dir());
    let mut text = String::new();
    for it in items {
        // campo 3 (indice 3) tenuto per compatibilita' futura: resta vuoto
        text.push_str(&format!("{} | {} | {} |  | {} | {} | {}\n", it.id, it.icon, it.tooltip, it.service, it.path, it.kind));
    }
    let _ = std::fs::write(state_path(), text);
}

/// Lancia un comando in background, senza aspettarlo, senza ereditare i nostri fd.
fn spawn_detached(cmd: &str) {
    if cmd.trim().is_empty() { return; }
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    if parts.is_empty() { return; }
    let _ = Command::new(parts[0]).args(&parts[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// Chiama Properties.Get su un Item SNI: restituisce il valore (Variant) o None.
fn item_get(conn: &mut Conn, service: &str, path: &str, prop: &str) -> Option<Value> {
    let reply = conn.call(service, path, "org.freedesktop.DBus.Properties", "Get", "ss",
        &[Value::Str("org.kde.StatusNotifierItem".into()), Value::Str(prop.into())])?;
    let vals = dbus::decode_body(&reply);
    if let Some(Value::Variant(v)) = vals.into_iter().next() { Some(*v) } else { None }
}

/// Aggiorna un Item SNI: icona (nome o pixmap -> PNG) e tooltip.
fn refresh_sni(conn: &mut Conn, it: &mut Item) {
    if let Some(Value::Str(name)) = item_get(conn, &it.service, &it.path, "IconName") {
        if !name.is_empty() { it.icon = name; }
    }
    if let Some(Value::Str(title)) = item_get(conn, &it.service, &it.path, "Title") {
        if !title.is_empty() { it.tooltip = title; }
    }
    // Tooltip vero: proprieta' ToolTip = (s, a(iiay), s, s) -> prendiamo il primo campo
    if let Some(Value::Struct(fields)) = item_get(conn, &it.service, &it.path, "ToolTip") {
        if let Some(Value::Str(t)) = fields.into_iter().next() {
            if !t.is_empty() { it.tooltip = t; }
        }
    }
    // Se non c'e' nome icona, prova la pixmap: prendi la piu' grande, scrivi PNG
    if it.icon.is_empty() {
        if let Some(Value::Array(pixmaps)) = item_get(conn, &it.service, &it.path, "IconPixmap") {
            let mut best: Option<(u32, u32, Vec<u8>)> = None;
            for p in pixmaps {
                if let Value::Struct(f) = p {
                    if f.len() == 3 {
                        if let (Value::I32(w), Value::I32(h), Value::Array(bytes)) = (&f[0], &f[1], &f[2]) {
                            let data: Vec<u8> = bytes.iter().filter_map(|b| if let Value::Byte(x) = b { Some(*x) } else { None }).collect();
                            if best.as_ref().map_or(true, |(bw, _, _)| (*w as u32) > *bw) {
                                best = Some((*w as u32, *h as u32, data));
                            }
                        }
                    }
                }
            }
            if let Some((w, h, data)) = best {
                let bytes = png::encode_argb(w, h, &data);
                let p = png_path(&it.id);
                if std::fs::write(&p, bytes).is_ok() { it.icon = p.to_string_lossy().into_owned(); }
            }
        }
    }
}

fn daemon() {
    let cfg = config::load_tray();
    let assoc = tray_resolve(&cfg.tray);
    let mut items: BTreeMap<String, Item> = BTreeMap::new();
    // Voci associate: solo se il programma esiste (cosi' niente icone morte)
    for a in &assoc {
        if a.command.is_empty() { continue; }
        if a.needs.as_deref().map_or(true, |n| in_path(n)) {
            items.insert(a.id.clone(), Item { id: a.id.clone(), icon: a.icon.clone(), tooltip: a.label.clone(), service: String::new(), path: String::new(), kind: "assoc".into(), command: a.command.clone() });
        }
    }
    let mut conn = Conn::connect();
    if let Some(c) = conn.as_mut() {
        // Diventa Watcher + Host SNI
        let _ = c.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName", "su",
            &[Value::Str("org.kde.StatusNotifierWatcher".into()), Value::U32(4)]);
        let _ = c.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", "s",
            &[Value::Str("type='method_call',interface='org.kde.StatusNotifierWatcher',member='RegisterStatusNotifierItem'".into())]);
        let _ = c.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", "s",
            &[Value::Str("type='signal',interface='org.freedesktop.DBus',member='NameOwnerChanged'".into())]);
        eprintln!("lumeju-tray: watcher SNI attivo (org.kde.StatusNotifierWatcher)");
    } else {
        eprintln!("lumeju-tray: niente bus di sessione, solo voci associate");
    }
    let mut last_write = std::time::Instant::now() - std::time::Duration::from_secs(10);
    loop {
        let mut changed = false;
        if let Some(c) = conn.as_mut() {
            // Leggi tutti i messaggi in coda (timeout 200 ms in lettura)
            for _ in 0..50 {
                match c.read_msg() {
                    Some(m) if m.mtype == 1 && m.iface == "org.kde.StatusNotifierWatcher" && m.member == "RegisterStatusNotifierItem" => {
                        let vals = dbus::decode_body(&m);
                        if let Some(Value::Str(arg)) = vals.into_iter().next() {
                            // arg = ":1.23" oppure ":1.23/StatusNotifierItem"
                            let (service, path) = match arg.split_once('/') {
                                Some((s, p)) => (s.to_string(), format!("/{p}")),
                                None => (arg.clone(), "/StatusNotifierItem".to_string()),
                            };
                            let id = format!("sni-{}", service.trim_start_matches(':').replace(['.', '-'], "_"));
                            let mut it = Item { id: id.clone(), icon: String::new(), tooltip: service.clone(), service, path, kind: "sni".into(), command: String::new() };
                            refresh_sni(c, &mut it);
                            items.insert(id, it);
                            changed = true;
                        }
                    }
                    Some(m) if m.mtype == 4 && m.member == "NameOwnerChanged" => {
                        let vals = dbus::decode_body(&m);
                        if vals.len() >= 3 {
                            if let (Value::Str(name), Value::Str(_old), Value::Str(new)) = (&vals[0], &vals[1], &vals[2]) {
                                if new.is_empty() {
                                    let before = items.len();
                                    items.retain(|_, it| !(it.kind == "sni" && &it.service == name));
                                    if items.len() != before { changed = true; }
                                }
                            }
                        }
                    }
                    Some(_) => {}
                    None => break,
                }
            }
        }
        if changed || last_write.elapsed().as_secs() >= 5 {
            write_items(&items.values().cloned().collect::<Vec<_>>());
            last_write = std::time::Instant::now();
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

fn activate(id: &str) {
    let items = read_items();
    let Some(it) = items.iter().find(|i| i.id == id) else {
        eprintln!("lumeju-tray: nessuna voce tray con id {id}");
        return;
    };
    if it.kind == "assoc" {
        // Rileggi il comando dalla config (e' li' che l'utente lo cambia)
        let cfg = config::load_tray();
        let cmd = tray_resolve(&cfg.tray).iter().find(|a| a.id == id).map(|a| a.command.clone()).unwrap_or_else(|| it.command.clone());
        if cmd.is_empty() { eprintln!("lumeju-tray: {id} non ha programma associato"); return; }
        eprintln!("lumeju-tray: {id} -> {cmd}");
        spawn_detached(&cmd);
        return;
    }
    // Voce SNI vera: chiama Activate(x, y) sull'Item
    let Some(mut conn) = Conn::connect() else { eprintln!("lumeju-tray: niente bus"); return; };
    conn.call_noreply(&it.service, &it.path, "org.kde.StatusNotifierItem", "Activate", "ii",
        &[Value::I32(0), Value::I32(0)]);
    std::thread::sleep(std::time::Duration::from_millis(100));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("--activate") => {
            if let Some(id) = args.get(2) { activate(id); } else { eprintln!("uso: lumeju-tray --activate <id>"); }
        }
        Some("--list") => {
            for it in read_items() { println!("{} | {} | {} | {}", it.id, it.icon, it.tooltip, it.kind); }
        }
        Some("--help") | Some("-h") => {
            println!("lumeju-tray: demone tray SNI-only.\n  lumeju-tray                demone\n  lumeju-tray --activate <id>  clic sinistro su un'icona\n  lumeju-tray --list           voci attuali");
        }
        _ => daemon(),
    }
    let _ = std::io::stdout().flush();
}
