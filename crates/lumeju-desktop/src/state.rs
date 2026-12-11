use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use lumeju_common::config::{self, DesktopConfig};
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind { Desktop { exec: String, url: String, is_link: bool }, File { is_dir: bool }, Symlink { target: PathBuf } }
#[derive(Clone, Debug)]
pub struct Item { pub path: PathBuf, pub link: String, pub name: String, pub display: Vec<String>, pub icon: String, pub kind: Kind, pub is_link: bool, pub x: u32, pub y: u32 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { None, Redraw, Close }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtxAction { Open, OpenAdmin, Props, CloseMenu }
pub struct State {
    pub cfg: DesktopConfig, pub dir: PathBuf, pub items: Vec<Item>, pub cols: u32, pub rows: u32,
    pub width: f32, pub height: f32, pub pointer: Option<(f32, f32)>, pub hover: Option<usize>,
    pub pressed: Option<usize>, pub press_at: Option<Instant>, pub press_pos: Option<(f32, f32)>,
    pub dragging: Option<usize>, pub drag_cell: Option<(u32, u32)>, pub drag_pos: Option<(f32, f32)>, pub last_click: Option<(usize, Instant, (f32, f32))>, pub ctx: Option<(usize, f32, f32)>, pub ctx_empty: Option<(f32, f32)>, pub props: Option<usize>, pub selected: Option<usize>,
}

fn display_lines(name: &str) -> Vec<String> {
    // Etichetta su 1-2 righe, avvolta per parole, SOLO per conteggio caratteri, al rescan.
    // Niente layout egui, niente misura del testo: e` quello che costava a ogni frame.
    // Riga ~12 caratteri. Fino a 3 righe come pcmanfm. Tronca SOLO come ultima spiaggia: se dopo 3 righe resta ancora testo, … sulla 3a.
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in name.split_whitespace() {
        if cur.is_empty() {
            if w.chars().count() > 12 {
                // Parola singola lunghissima: spezza, senza layout.
                let mut it = w.chars();
                let a: String = it.by_ref().take(12).collect();
                let b: String = it.collect();
                lines.push(a);
                if lines.len() >= 3 {
                    // ultima spiaggia: tronca la 2a riga
                    let mut t: String = b.chars().take(11).collect();
                    if b.chars().count() > 11 { t.push('\u{2026}'); }
                    lines.push(t);
                    return lines;
                }
                cur = b;
            } else { cur = w.to_string(); }
        } else if cur.chars().count() + 1 + w.chars().count() <= 12 {
            cur.push(' '); cur.push_str(w);
        } else {
            lines.push(std::mem::take(&mut cur));
            if lines.len() >= 3 {
                // Non ci sta in 3 righe: tronca qui, ultima spiaggia.
                let mut t: String = w.chars().take(11).collect();
                if w.chars().count() > 11 { t.push('\u{2026}'); }
                // se c'erano altre parole dopo, metti … comunque
                lines.push(t);
                return lines;
            }
            cur = w.to_string();
        }
        if lines.len() >= 3 && !cur.is_empty() {
            // Abbiamo gia` 3 righe piene e avanza ancora: tronca la 2a.
            let mut t = lines.pop().unwrap();
            while t.chars().count() > 11 { t.pop(); }
            t.push('\u{2026}');
            lines.push(t);
            return lines;
        }
    }
    if !cur.is_empty() { lines.push(cur); }
    if lines.is_empty() { lines.push(name.to_string()); }
    lines
}

/// Icone Papirus per i nomi speciali: un symlink a una cartella NON e` una cartella generica.
/// Home -> user-home (casetta Papirus), Cestino -> user-trash (cestino Papirus),
/// Documenti/Scaricati/Immagini/Musica -> folder-documents / folder-download / folder-pictures / folder-music.
/// Prima Home e Cestino prendevano "folder" e sembravano cartelle generiche bruttarelle.
fn special_icon(name: &str, target: &PathBuf) -> Option<String> {
    let n = name.to_ascii_lowercase();
    // Nome sul Desktop
    if n == "home" || n == "casa" { return Some("user-home".into()); }
    if n == "cestino" || n == "trash" || n == "wastebasket" { return Some("user-trash".into()); }
    if n == "documenti" || n == "documents" { return Some("folder-documents".into()); }
    if n == "scaricati" || n == "downloads" || n == "download" { return Some("folder-download".into()); }
    if n == "immagini" || n == "pictures" || n == "images" { return Some("folder-pictures".into()); }
    if n == "musica" || n == "music" { return Some("folder-music".into()); }
    if n == "scrivania" || n == "desktop" { return Some("user-desktop".into()); }
    // Destinazione: symlink a ~ -> Home, symlink a .../Trash -> Cestino
    let t = target.to_string_lossy().to_ascii_lowercase();
    if t.ends_with("/trash") || t.ends_with("/trash/files") || t.contains("/trash/") { return Some("user-trash".into()); }
    if let Some(home) = std::env::var_os("HOME") {
        let h = home.to_string_lossy().to_ascii_lowercase();
        if t == h || t == format!("{}/", h) { return Some("user-home".into()); }
        if t == format!("{}/documenti", h) || t == format!("{}/documents", h) { return Some("folder-documents".into()); }
        if t == format!("{}/scaricati", h) || t == format!("{}/downloads", h) { return Some("folder-download".into()); }
        if t == format!("{}/immagini", h) || t == format!("{}/pictures", h) { return Some("folder-pictures".into()); }
        if t == format!("{}/musica", h) || t == format!("{}/music", h) { return Some("folder-music".into()); }
    }
    None
}
fn icon_for_file(path: &PathBuf, is_dir: bool) -> String {
    if is_dir { return "folder".into(); }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "txt"|"md"|"log" => "text-x-generic".into(),
        "png"|"jpg"|"jpeg"|"gif"|"bmp"|"svg"|"webp" => "image-x-generic".into(),
        "mp3"|"ogg"|"flac"|"wav" => "audio-x-generic".into(),
        "mp4"|"mkv"|"webm"|"avi" => "video-x-generic".into(),
        "pdf" => "application-pdf".into(),
        "zip"|"tar"|"gz"|"xz"|"7z" => "package-x-generic".into(),
        "html"|"htm" => "text-html".into(),
        _ => "text-x-generic".into(),
    }
}
fn parse_desktop(path: &PathBuf) -> Option<(String, String, String, String, bool)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut in_entry = false; let mut ty = String::new(); let mut name = String::new(); let mut icon = String::new(); let mut exec = String::new(); let mut url = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') { in_entry = line == "[Desktop Entry]"; continue; }
        if !in_entry { continue; }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() { "Type" => ty = v.trim().to_string(), "Name" => { if !k.contains('[') { name = v.trim().to_string(); } }, "Icon" => icon = v.trim().to_string(), "Exec" => exec = v.trim().to_string(), "URL" => url = v.trim().to_string(), _ => {} }
        }
    }
    if ty != "Application" && ty != "Link" { return None; }
    if name.is_empty() { name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(); }
    Some((name, icon, exec, url, ty == "Link"))
}
fn clean_exec(exec: &str) -> String { exec.split_whitespace().filter(|t| !t.starts_with('%')).collect::<Vec<_>>().join(" ") }
fn shell_quote(s: &str) -> String { format!("'{}'", s.replace('\'', "'\\''")) }
impl State {
    pub fn new(cfg: DesktopConfig) -> State {
        let dir = config::desktop_dir(&cfg.desktop.dir);
        let mut st = State { cfg, dir, items: Vec::new(), cols: 1, rows: 1, width: 800.0, height: 600.0, pointer: None, hover: None, pressed: None, press_at: None, press_pos: None, dragging: None, drag_cell: None, ctx: None, props: None, selected: None, drag_pos: None, last_click: None, ctx_empty: None };
        let _ = st.rescan(); st
    }
    pub fn tile(&self) -> f32 { self.cfg.desktop.tile.max(32) as f32 }
    pub fn gap(&self) -> f32 { self.cfg.desktop.gap as f32 }
    pub fn margin(&self) -> f32 { 16.0 }
    pub fn cols_for(&self, w: f32) -> u32 {
        if self.cfg.desktop.columns > 0 { return self.cfg.desktop.columns; }
        ((w - self.margin()*2.0 + self.gap()) / (self.tile()+self.gap())).floor().max(1.0) as u32
    }
    pub fn cell_rect(&self, x: u32, y: u32) -> (f32, f32, f32, f32) {
        let t = self.tile(); let g = self.gap();
        (self.margin()+x as f32*(t+g), self.margin()+y as f32*(t+g), t, t)
    }
    pub fn item_at_pos(&self, px: f32, py: f32) -> Option<usize> {
        for (i, it) in self.items.iter().enumerate() {
            let (x, y, w, h) = self.cell_rect(it.x, it.y);
            if px>=x && px<x+w && py>=y && py<y+h { return Some(i); }
        }
        None
    }
    pub fn cell_at_pos(&self, px: f32, py: f32) -> Option<(u32, u32)> {
        let t = self.tile()+self.gap();
        let x = ((px-self.margin())/t).floor(); let y = ((py-self.margin())/t).floor();
        if x<0.0 || y<0.0 { return None; }
        let (x, y) = (x as u32, y as u32);
        if x<self.cols && y<self.rows { Some((x, y)) } else { None }
    }
    pub fn rescan(&mut self) -> bool {
        let mut saved: HashMap<String, (u32, u32)> = HashMap::new();
        for it in &self.cfg.desktop.items { saved.insert(config::expand_desktop_link(&it.link).to_string_lossy().into_owned(), (it.x, it.y)); }
        let mut items: Vec<Item> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            let mut paths: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect(); paths.sort();
            for p in paths {
                let name0 = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                if name0.starts_with('.') { continue; }
                let is_symlink = std::fs::symlink_metadata(&p).map(|m| m.file_type().is_symlink()).unwrap_or(false);
                let link = config::compact_desktop_link(&p);
                let (x, y) = saved.get(&p.to_string_lossy().into_owned()).copied().unwrap_or((u32::MAX, u32::MAX));
                // .desktop anche se e` un symlink: e` proprio cosi` che "Aggiungi al desktop" del menu
                // li crea (symlink a /usr/share/applications/*.desktop). read_to_string segue
                // il symlink, quindi parse_desktop legge il file vero. is_link = symlink oppure Link.
                if p.extension().and_then(|e| e.to_str())==Some("desktop") {
                    if let Some((name, icon, exec, url, is_link_entry)) = parse_desktop(&p) {
                        let icon = self.cfg.desktop.icons.get(&name).cloned()
                            .or_else(|| self.cfg.desktop.icons.get(&name.to_ascii_lowercase()).cloned())
                            .unwrap_or_else(|| if icon.is_empty() { "application-x-executable".to_string() } else { icon });
                        let is_link = is_symlink || is_link_entry;
                        items.push(Item { path: p, link, display: display_lines(&name), name, icon, kind: Kind::Desktop { exec: clean_exec(&exec), url, is_link: is_link_entry }, is_link, x, y }); continue;
                    }
                }
                if is_symlink {
                    let target = std::fs::read_link(&p).unwrap_or_else(|_| PathBuf::from(""));
                    let is_dir = target.is_dir();
                    let icon = self.cfg.desktop.icons.get(&name0).cloned()
                        .or_else(|| self.cfg.desktop.icons.get(&name0.to_ascii_lowercase()).cloned())
                        .or_else(|| special_icon(&name0, &target))
                        .unwrap_or_else(|| icon_for_file(&target, is_dir));
                    items.push(Item { path: p, link, display: display_lines(&name0), name: name0, icon, kind: Kind::Symlink { target }, is_link: true, x, y }); continue;
                }
                let is_dir = p.is_dir(); let icon = self.cfg.desktop.icons.get(&name0).cloned()
                    .or_else(|| self.cfg.desktop.icons.get(&name0.to_ascii_lowercase()).cloned())
                    .or_else(|| special_icon(&name0, &p))
                    .unwrap_or_else(|| icon_for_file(&p, is_dir));
                let name = if p.extension().and_then(|e| e.to_str())==Some("desktop") { name0.trim_end_matches(".desktop").to_string() } else { name0 };
                items.push(Item { path: p, link, display: display_lines(&name), name, icon, kind: Kind::File { is_dir }, is_link: false, x, y });
            }
        }
        let mut used: Vec<(u32,u32)> = items.iter().filter(|i| i.x!=u32::MAX).map(|i| (i.x, i.y)).collect();
        let cols = self.cols.max(1); let mut nx=0u32; let mut ny=0u32;
        for it in items.iter_mut() {
            if it.x!=u32::MAX { continue; }
            loop { if !used.contains(&(nx,ny)) { break; } nx+=1; if nx>=cols { nx=0; ny+=1; } }
            it.x=nx; it.y=ny; used.push((nx,ny)); nx+=1; if nx>=cols { nx=0; ny+=1; }
        }
        let changed = self.items.len() != items.len() || self.items.iter().zip(items.iter()).any(|(a,b)| a.path != b.path || a.x != b.x || a.y != b.y);
        self.items = items; self.relayout(self.width, self.height);
        changed
    }
    pub fn relayout(&mut self, w: f32, h: f32) {
        self.width=w; self.height=h; self.cols=self.cols_for(w);
        self.rows=((h-self.margin()*2.0+self.gap())/(self.tile()+self.gap())).floor().max(1.0) as u32;
    }
    fn save(&mut self) {
        // PRIMA si aggiorna la cfg in memoria, POI si scrive il file.
        // rescan() legge le posizioni da self.cfg, non dal file: se non aggiorni la cfg,
        // il rescan ogni 10s rimette le icone alle posizioni vecchie ("tornate alla base").
        self.cfg.desktop.items = self.items.iter().map(|i| config::DesktopItem { x: i.x, y: i.y, link: i.link.clone() }).collect();
        let v: Vec<(u32,u32,String)> = self.items.iter().map(|i| (i.x, i.y, i.link.clone())).collect();
        config::save_desktop_items(&v);
    }

    // --- Regole Windows al rilascio (solo dopo il rilascio del mouse, mai durante il drag) ---
    // 1) Su cella vuota -> sposta in griglia (come prima).
    // 2) Su cartella -> il file finisce DENTRO la cartella (spostamento fisico, niente scambio).
    // 3) Su eseguibile (.desktop app / file eseguibile / symlink a .desktop) -> Apri con: lancia l'eseguibile con il file come argomento.
    // 4) Su altro (file normale, immagine, ecc.) -> ANNULLA: niente scambio, l'icona resta dov'era. Come nel menu.
    fn target_folder(&self, idx: usize) -> Option<PathBuf> {
        let it = self.items.get(idx)?;
        // Cestino: come il Cestino di Windows, non una cartella normale (vedi release).
        // Cartella vera o symlink a cartella: path.is_dir() segue il symlink.
        if it.path.is_dir() { return Some(it.path.clone()); }
        // Launcher .desktop che fa "xdg-open <cartella>": es. un launcher cartella fatto con .desktop.
        if let Kind::Desktop { exec, .. } = &it.kind {
            let parts: Vec<&str> = exec.split_whitespace().collect();
            if parts.len() >= 2 && parts[0] == "xdg-open" {
                let p = PathBuf::from(parts[1].trim_matches('\''));
                let p = if p.is_absolute() { p } else { config::desktop_dir(&self.cfg.desktop.dir).join(p) };
                if p.is_dir() { return Some(p); }
            }
        }
        None
    }
    fn is_cestino(&self, idx: usize) -> bool {
        let it = match self.items.get(idx) { Some(v) => v, None => return false };
        if it.name.eq_ignore_ascii_case("Cestino") { return true; }
        if it.path.to_string_lossy().contains("Trash") { return true; }
        if it.link.contains("Trash") { return true; }
        // Launcher .desktop che punta a trash:/// o a ~/.local/share/Trash
        if let Kind::Desktop { exec, url, .. } = &it.kind {
            if url.contains("trash:") || exec.contains("Trash") || exec.contains("trash:") { return true; }
        }
        if let Kind::Symlink { target } = &it.kind {
            if target.to_string_lossy().contains("Trash") { return true; }
        }
        false
    }
    // Ritorna il comando "apri con" per il target, con %f/%F/%u/%U sostituiti dal file trascinato.
    fn open_with_cmd(&self, target_idx: usize, dragged_path: &PathBuf) -> Option<String> {
        let it = self.items.get(target_idx)?;
        let arg = shell_quote(&dragged_path.to_string_lossy());
        match &it.kind {
            Kind::Desktop { exec, is_link, .. } => {
                if *is_link || exec.is_empty() { return None; }
                // exec e` gia` pulito (clean_exec toglie i %...), quindi si appende l'argomento.
                // Se l'exec originale aveva %f/%u, clean_exec li ha tolti: appendere e` il comportamento "Apri con" di Windows.
                Some(format!("{} {}", exec, arg))
            }
            Kind::File { .. } => {
                // File eseguibile vero (permesso +x).
                use std::os::unix::fs::PermissionsExt;
                let m = std::fs::metadata(&it.path).ok()?;
                if m.permissions().mode() & 0o111 == 0 { return None; }
                Some(format!("{} {}", shell_quote(&it.path.to_string_lossy()), arg))
            }
            Kind::Symlink { target } => {
                // Symlink a .desktop (launcher da menu) -> come Desktop.
                let real = if target.is_absolute() { target.clone() } else { self.dir.join(target) };
                if real.extension().and_then(|e| e.to_str()) == Some("desktop") {
                    if let Some((_n, _i, exec, _u, _l)) = parse_desktop(&real) {
                        let exec = clean_exec(&exec);
                        if exec.is_empty() { return None; }
                        return Some(format!("{} {}", exec, arg));
                    }
                    return None;
                }
                // Symlink a eseguibile vero.
                use std::os::unix::fs::PermissionsExt;
                let m = std::fs::metadata(&it.path).ok()?;
                if m.permissions().mode() & 0o111 == 0 { return None; }
                Some(format!("{} {}", shell_quote(&it.path.to_string_lossy()), arg))
            }
        }
    }


    // Spingi la colonna in basso da (tx,ty) in poi, come Windows.
    // - Blocco continuo da ty in giu`: si sposta di 1 in giu`, si ferma al primo buco.
    // - Se la colonna e` tutta continua fino in fondo: l'ultimo sotto riappare sopra a destra,
    //   cioe` in (tx+1, 0). Se anche li` e` occupato, si spinge anche quella colonna (ricorsione).
    // - Se siamo nell'ultima colonna in basso a destra (spigolo): non c'e` destra.
    //   L'ultimo sparisce dal desktop grafico (x=y=MAX) ma resta nella cartella reale.
    //   Riappare con "Riordina icone per nome".
    // Ritorna true se l'inserimento e` riuscito (c'e` posto per il trascinato in (tx,ty)).
    fn push_column(&mut self, tx: u32, ty: u32, depth: u32) -> bool {
        if depth > 32 { return false; } // sicurezza anti-loop
        let rows = self.rows.max(1);
        let cols = self.cols.max(1);
        // Trova blocco continuo in colonna tx da ty in giu`
        let mut block: Vec<usize> = Vec::new();
        let mut y = ty;
        while y < rows {
            if let Some(idx) = self.items.iter().position(|o| o.x == tx && o.y == y) {
                block.push(idx); y += 1;
            } else { break; }
        }
        if block.is_empty() { return true; } // cella vuota, niente da spingere
        let full_to_bottom = block.len() as u32 + ty >= rows && y >= rows;
        // Se c'e` un buco (blocco non arriva in fondo): spingi blocco di 1, fatto.
        if !full_to_bottom {
            for &idx in block.iter().rev() { self.items[idx].y += 1; }
            return true;
        }
        // Colonna tutta continua fino in fondo: l'ultimo deve andare sopra a destra.
        if tx + 1 >= cols {
            // Spigolo in basso a destra: sparisce dal grafico, resta nella cartella reale.
            let last = *block.last().unwrap();
            self.items[last].x = u32::MAX; self.items[last].y = u32::MAX;
            // Spingi il resto del blocco (senza ultimo) di 1.
            for &idx in block[..block.len()-1].iter().rev() { self.items[idx].y += 1; }
            return true;
        }
        // L'ultimo va in (tx+1, 0): se li` e` occupato, spingi prima quella colonna.
        // Per spingere quella colonna, prima spostiamo l'ultimo in una posizione temporanea,
        // poi facciamo push_column su (tx+1, 0) con un "fantasma" - invece: facciamo push diretto:
        // se (tx+1,0) e` occupata, spingi la colonna tx+1 da 0 in giu` (ricorsione senza trascinato).
        // Implementazione: sposta l'ultimo fuori, spingi colonna destra, poi metti l'ultimo in (tx+1,0).
        let last = *block.last().unwrap();
        // Se la cella (tx+1,0) e` occupata, bisogna fare spazio: spingi la colonna destra.
        // Lo facciamo spostando temporaneamente l'ultimo a MAX, poi push_column su destra,
        // poi rimettiamo l'ultimo in (tx+1,0) che ora e` libera (o con buco).
        let need_push = self.items.iter().any(|o| o.x == tx+1 && o.y == 0);
        if need_push {
            // Togli l'ultimo dal blocco per non confondere il push (e` a MAX temporaneamente)
            self.items[last].x = u32::MAX; self.items[last].y = u32::MAX;
            // Spingi colonna destra: usiamo un trucco - chiamiamo push_column con una cella fittizia?
            // Invece spingiamo a mano: se la colonna destra ha buco, spingi; se e` piena, ricorri.
            // Per semplicita`: richiama push_column su (tx+1,0) che spostera` il blocco destro.
            // Ma push_column si aspetta che la cella sia occupata: lo e`.
            // Attenzione: push_column spostera` anche l'ultimo se fosse li`, ma e` a MAX, quindi ok.
            // Dobbiamo pero` evitare che push_column pensi che (tx+1,0) sia libera: non lo e`.
            let _ = self.push_column(tx+1, 0, depth+1);
        }
        // Ora (tx+1,0) dovrebbe essere libera (o l'ultimo era gia` li` e si e` spostato).
        // Se e` ancora occupata (caso limite), l'ultimo sparisce dal grafico.
        if self.items.iter().any(|o| o.x == tx+1 && o.y == 0) {
            self.items[last].x = u32::MAX; self.items[last].y = u32::MAX;
        } else {
            self.items[last].x = tx+1; self.items[last].y = 0;
        }
        for &idx in block[..block.len()-1].iter().rev() { self.items[idx].y += 1; }
        true
    }
    // Riordina icone per nome: riassegna tutte le posizioni in ordine alfabetico,
    // comprese quelle nascoste (MAX) che cosi` riappaiono.
    pub fn reorder_by_name(&mut self) {
        // Ordina indici per nome (case-insensitive)
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by_key(|&i| self.items[i].name.to_lowercase());
        let cols = self.cols.max(1);
        for (pos, &idx) in order.iter().enumerate() {
            let p = pos as u32;
            self.items[idx].x = p % cols;
            self.items[idx].y = p / cols;
        }
        self.save();
    }

    // Cestino senza dipendere da `gio` (su Debian core puo` mancare libglib2.0-bin).
    // 1) gio trash (se c'e`)
    // 2) trash-cli (se c'e`)
    // 3) Manuale, spec freedesktop: sposta in ~/.local/share/Trash/files/ + file .trashinfo in .../Trash/info/
    fn trash_file(path: &PathBuf) -> bool {
        // 1) gio
        if std::process::Command::new("gio").arg("trash").arg(path).status().map(|st| st.success()).unwrap_or(false) {
            return true;
        }
        // 2) trash-cli
        if std::process::Command::new("trash").arg(path).status().map(|st| st.success()).unwrap_or(false) {
            return true;
        }
        // 3) Manuale
        let home = match std::env::var_os("HOME") { Some(h) => PathBuf::from(h), None => return false };
        let trash_dir = home.join(".local/share/Trash");
        let files_dir = trash_dir.join("files");
        let info_dir = trash_dir.join("info");
        if std::fs::create_dir_all(&files_dir).is_err() { return false; }
        if std::fs::create_dir_all(&info_dir).is_err() { return false; }
        let name = match path.file_name() { Some(n) => n.to_string_lossy().into_owned(), None => return false };
        // Se esiste gia`, aggiungi .1, .2...
        let mut dest = files_dir.join(&name);
        let mut info = info_dir.join(format!("{}.trashinfo", name));
        let mut i = 1;
        while dest.exists() || info.exists() {
            dest = files_dir.join(format!("{}.{}", name, i));
            info = info_dir.join(format!("{}.{}.trashinfo", name, i));
            i += 1;
        }
        if std::fs::rename(path, &dest).is_err() { return false; }
        // .trashinfo: Path assoluto (url-encoded) + data
        let abs = if path.is_absolute() { path.clone() } else { std::env::current_dir().unwrap_or(home.clone()).join(path) };
        // url-encode minimale: % -> %25, spazio -> %20, resto lasciato com'e`
        let encoded = abs.to_string_lossy().replace('%', "%25").replace(' ', "%20");
        // Data in formato YYYY-MM-DDTHH:MM:SS (senza chrono: usa date Unix via `date`? No: calcola da SystemTime con algoritmo civile)
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let days = (secs / 86400) as i64; let rem = secs % 86400;
        let (hh, mm, ss) = (rem / 3600, (rem % 3600) / 60, rem % 60);
        // Giorni -> data civile (algoritmo di Howard Hinnant)
        let z = days + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe/1460 + doe/36524 - doe/146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365*yoe + yoe/4 - yoe/100);
        let mp = (5*doy + 2)/153;
        let d = doy - (153*mp+2)/5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        let content = format!("[Trash Info]\nPath={}\nDeletionDate={:04}-{:02}-{:02}T{:02}:{:02}:{:02}\n", encoded, y, m, d, hh, mm, ss);
        std::fs::write(&info, content).is_ok()
    }
    // Tooltip Windows: cosa sta per succedere, PRIMA del rilascio. SOLO su cella piena.
    // Si calcola solo quando cambia la cella (drag_cell), quindi non costa niente durante il drag.
    // Ritorna None se non c'e` drag o se la cella e` quella di partenza.
    pub fn drop_tooltip(&self) -> Option<String> {
        let d = self.dragging?;
        let (tx, ty) = self.drag_cell?;
        let (sx, sy) = (self.items.get(d)?.x, self.items.get(d)?.y);
        if (sx, sy) == (tx, ty) { return None; }
        let dragged_name = self.items.get(d)?.name.clone();
        let dragged_is_desktop = matches!(self.items.get(d)?.kind, Kind::Desktop{..});
        // Cella occupata?
        if let Some(b) = self.items.iter().position(|o| o.x == tx && o.y == ty) {
            let target_name = self.items.get(b)?.name.clone();
            if self.is_cestino(b) {
                return Some(format!("Sposta nel Cestino: {}", dragged_name));
            }
            if self.target_folder(b).is_some() {
                return Some(format!("Sposta in {}: {}", target_name, dragged_name));
            }
            if self.open_with_cmd(b, &self.items.get(d)?.path.clone()).is_some() {
                if dragged_is_desktop { return Some("Annulla: un launcher non si apre con un programma".to_string()); }
                return Some(format!("Apri con {}: {}", target_name, dragged_name));
            }
            return Some(format!("Sposta qui, spingi giu` la colonna: {}", target_name));
        }
        // Cella vuota: NIENTE tooltip. Il rettangolo bianco basta gia` a dire dove atterra.
        // Il tooltip serve solo su cella piena, dove non si capisce cosa sta per succedere.
        // (Prima diceva "Sposta qui", ma era rumore: il rettangolo lo dice gia`.)
        let _ = dragged_name;
        None
    }
    pub fn open_command(&self, idx: usize, admin: bool) -> Option<String> {
        let it = self.items.get(idx)?; let prefix = if admin { "pkexec " } else { "" };
        // Cestino: trash:/// non e` una cartella vera, xdg-open non lo apre.
        // Si apre la cartella vera: ~/.local/share/Trash/files con xdg-open.
        // NIENTE pcmanfm-qt nel codice: xdg-open usa il file manager predefinito
        // (quello in mimeapps.list per inode/directory). Se togli pcmanfm, funziona lo stesso.
        if self.is_cestino(idx) {
            let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("~"));
            let files = home.join(".local/share/Trash/files");
            let _ = std::fs::create_dir_all(&files);
            return Some(format!("{prefix}xdg-open {}", shell_quote(&files.to_string_lossy())));
        }
        let cmd = match &it.kind {
            Kind::Desktop { exec, url, is_link } => {
                if *is_link && !url.is_empty() { format!("{prefix}xdg-open {}", shell_quote(url)) }
                else if !exec.is_empty() { format!("{prefix}{exec}") } else { return None; }
            }
            Kind::File { .. } => format!("{prefix}xdg-open {}", shell_quote(&it.path.to_string_lossy())),
            Kind::Symlink { target } => { let p = if target.is_absolute() { target.clone() } else { it.path.clone() }; format!("{prefix}xdg-open {}", shell_quote(&p.to_string_lossy())) }
        };
        Some(cmd)
    }
    fn open(&self, idx: usize, admin: bool) { if let Some(cmd)=self.open_command(idx, admin) { let _ = std::process::Command::new("sh").arg("-c").arg(cmd).spawn(); } }
    pub fn motion(&mut self, x: f32, y: f32) -> Outcome {
        self.pointer=Some((x,y));
        // MOUSE DA SOLO: NON RIDISENGNA MAI. Come pcmanfm: il passaggio del mouse non invalida niente.
        // Prima ogni cambio di hover rifaceva un frame intero 1920x1080: da li` gli scatti.
        // Si ridisegna solo: drag (se cambia cella), clic (selezione), rilascio.
        if self.dragging.is_some() {
            // Rettangolo SOLO sulla griglia, come il menu: scatta di cella in cella, NON segue il mouse.
            // Il mouse puo` muoversi quanto vuole dentro la stessa cella: zero redraw.
            // Si ridisegna SOLO quando cambia la cella di destinazione.
            let cell = self.cell_at_pos(x,y);
            self.drag_pos = Some((x,y));
            if cell == self.drag_cell { return Outcome::None; }
            self.drag_cell = cell; return Outcome::Redraw;
        }
        if let (Some(p), Some((px,py))) = (self.pressed, self.press_pos) {
            if (px-x).abs()>5.0 || (py-y).abs()>5.0 { self.dragging=Some(p); self.drag_cell=self.cell_at_pos(x,y); self.drag_pos=Some((x,y)); return Outcome::Redraw; }
        }
        // Hover aggiornato in memoria, ma senza redraw: il focus visivo e` solo al clic (testo invertito).
        self.hover=self.item_at_pos(x,y);
        Outcome::None
    }
    pub fn leave(&mut self) -> Outcome { self.pointer=None; self.hover=None; Outcome::None }
    pub fn press(&mut self, x: f32, y: f32, right: bool) -> Outcome {
        // Menu su cella vuota: "Riordina icone per nome"
        if let Some((mx, my)) = self.ctx_empty {
            let (rx, ry, rw, rh) = self.ctx_rect(mx, my);
            // Il menu vuoto ha 1 sola riga (28px). Se clicchi li`, riordina.
            if x>=rx && x<rx+rw && y>=ry && y<ry+28.0 {
                self.ctx_empty=None; self.reorder_by_name(); return Outcome::Redraw;
            }
            self.ctx_empty=None; return Outcome::Redraw;
        }
        if let Some((idx, mx, my)) = self.ctx {
            let (rx, ry, rw, rh) = self.ctx_rect(mx, my);
            if x>=rx && x<rx+rw && y>=ry && y<ry+rh { if let Some(a)=self.ctx_action_at(x, y, mx, my) { return self.do_ctx(idx, a); } }
            self.ctx=None; return Outcome::Redraw;
        }
        if self.props.is_some() { if !self.in_props(x,y) { self.props=None; return Outcome::Redraw; } return Outcome::None; }
        if right { if let Some(i)=self.item_at_pos(x,y) { self.ctx=Some((i,x,y)); return Outcome::Redraw; } self.ctx_empty=Some((x,y)); return Outcome::Redraw; }
        if !right && self.item_at_pos(x,y).is_none() && self.selected.is_some() { self.selected = None; return Outcome::Redraw; }
        if let Some(i)=self.item_at_pos(x,y) {
            // Clic = seleziona: evidenziato SOLO il testo (nero su bianco traslucido, come pcmanfm).
            // L'icona non si tocca. E` l'unico redraw del clic.
            // IMPORTANTE: si mette SEMPRE pressed/press_pos, anche al primo clic (selezione).
            // Prima tornava subito dopo la selezione senza mettere pressed: il drag partiva
            // solo al secondo clic, e pressed restava sporco dopo il rilascio.
            let now=Instant::now();
            let is_double=self.last_click.map(|(li,lt,(lx,ly))| li==i && now.duration_since(lt).as_millis()<400 && (lx-x).abs()<6.0 && (ly-y).abs()<6.0).unwrap_or(false);
            self.selected = Some(i);
            self.pressed=Some(i); self.press_at=Some(now); self.press_pos=Some((x,y));
            self.last_click=Some((i, now, (x,y)));
            if is_double { self.pressed=None; self.press_pos=None; self.last_click=None; self.open(i,false); return Outcome::Redraw; }
            return Outcome::Redraw;
        }
        Outcome::None
    }
    pub fn release(&mut self, _x: f32, _y: f32) -> Outcome {
        // Il drag MUORE qui, sempre. Si pulisce tutto: dragging, pressed, press_pos, drag_pos, drag_cell.
        let mut moved = false;
        if let Some(d)=self.dragging.take() {
            if let Some((tx,ty))=self.drag_cell.take() {
                let (sx,sy)=(self.items[d].x, self.items[d].y);
                if (sx,sy)!=(tx,ty) {
                    // Cella occupata? MAI scambio. Regole Windows, decise SOLO al rilascio:
                    if let Some(b)=self.items.iter().position(|o| o.x==tx && o.y==ty) {
                        let dragged_path = self.items[d].path.clone();
                        let dragged_name = self.items[d].name.clone();
                        let dragged_is_desktop = matches!(self.items[d].kind, Kind::Desktop{..});
                        if self.is_cestino(b) {
                            // Su Cestino -> cestina (gio trash). Se fallisce, annulla.
                            let ok = Self::trash_file(&dragged_path);
                            if ok { let _ = self.rescan(); self.save(); }
                            // In ogni caso niente scambio, niente spostamento in griglia.
                        } else if let Some(folder) = self.target_folder(b) {
                            // Su cartella -> il file finisce DENTRO la cartella (spostamento fisico).
                            // Anche il launcher: come .lnk di Windows, e` un file (o symlink) in ~/Desktop.
                            // Spostarlo in una cartella lo toglie dal desktop, non cancella l'app.
                            {
                                let dest = folder.join(dragged_path.file_name().unwrap_or_default());
                                if !dest.exists() && std::fs::rename(&dragged_path, &dest).is_ok() {
                                    let _ = self.rescan(); self.save();
                                }
                                // Se dest esiste o rename fallisce: annulla, resta dov'era.
                            }
                        } else if let Some(cmd) = self.open_with_cmd(b, &dragged_path) {
                            // Su eseguibile -> Apri con (Windows): lancia l'eseguibile con il file come argomento.
                            // Solo file veri: un launcher non e` un documento, non si apre con un programma.
                            if !dragged_is_desktop {
                                let _ = std::process::Command::new("sh").arg("-c").arg(cmd).spawn();
                            }
                            // Launcher .desktop su eseguibile: annulla.
                        } else {
                            // Su altro (file normale, immagine, ecc.): NON annulla piu`, NON scambia.
                            // Regola Windows: spingi tutta la colonna in basso da quel punto in poi.
                            // Se c'e` un buco, lo spostamento si ferma al buco.
                            // Se la colonna e` tutta continua, l'ultimo sotto riappare sopra a destra.
                            // Se e` lo spigolo in basso a destra, l'ultimo sparisce dal grafico (resta nella cartella).
                            let _ = self.push_column(tx, ty, 0);
                            self.items[d].x = tx; self.items[d].y = ty;
                            self.save();
                        }
                        let _ = dragged_name;
                    } else {
                        // Cella vuota -> sposta in griglia, come prima.
                        self.items[d].x=tx; self.items[d].y=ty; self.save();
                    }
                }
            }
            moved = true;
        }
        self.drag_cell=None; self.drag_pos=None; self.pressed=None; self.press_pos=None; self.press_at=None;
        if moved { return Outcome::Redraw; }
        Outcome::None
    }
    pub fn ctx_rect(&self, mx: f32, my: f32) -> (f32, f32, f32, f32) {
        let w=220.0f32; let h=4.0*28.0;
        let x=if mx+w>self.width-8.0 { (self.width-8.0-w).max(0.0) } else { mx };
        let y=if my+h>self.height-8.0 { (self.height-8.0-h).max(0.0) } else { my };
        (x,y,w,h)
    }
    fn ctx_action_at(&self, x: f32, y: f32, mx: f32, my: f32) -> Option<CtxAction> {
        let (rx, ry, _, _) = self.ctx_rect(mx, my); let _ = x;
        match ((y-ry)/28.0).floor() as i32 { 0=>Some(CtxAction::Open), 1=>Some(CtxAction::OpenAdmin), 2=>Some(CtxAction::Props), 3=>Some(CtxAction::CloseMenu), _=>None }
    }
    fn do_ctx(&mut self, idx: usize, a: CtxAction) -> Outcome {
        self.ctx=None;
        match a { CtxAction::Open=>self.open(idx,false), CtxAction::OpenAdmin=>self.open(idx,true), CtxAction::Props=>self.props=Some(idx), CtxAction::CloseMenu=>{} }
        Outcome::Redraw
    }
    fn in_props(&self, x: f32, y: f32) -> bool {
        let (w,h)=(360.0f32,200.0f32); let (rx,ry)=((self.width-w)/2.0,(self.height-h)/2.0);
        x>=rx && x<rx+w && y>=ry && y<ry+h
    }
    pub fn close_props(&mut self) -> Outcome { self.props=None; Outcome::Redraw }
    pub fn key_escape(&mut self) -> Outcome {
        if self.props.is_some() { return self.close_props(); }
        if self.ctx.is_some() { self.ctx=None; return Outcome::Redraw; }
        if self.ctx_empty.is_some() { self.ctx_empty=None; return Outcome::Redraw; }
        Outcome::None
    }
}
