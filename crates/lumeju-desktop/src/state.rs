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
    pub dragging: Option<usize>, pub drag_cell: Option<(u32, u32)>, pub drag_pos: Option<(f32, f32)>, pub last_click: Option<(usize, Instant, (f32, f32))>, pub ctx: Option<(usize, f32, f32)>, pub props: Option<usize>, pub selected: Option<usize>,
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
        let mut st = State { cfg, dir, items: Vec::new(), cols: 1, rows: 1, width: 800.0, height: 600.0, pointer: None, hover: None, pressed: None, press_at: None, press_pos: None, dragging: None, drag_cell: None, ctx: None, props: None, selected: None, drag_pos: None, last_click: None };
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
                        let icon = if icon.is_empty() { "application-x-executable".to_string() } else { icon };
                        let is_link = is_symlink || is_link_entry;
                        items.push(Item { path: p, link, display: display_lines(&name), name, icon, kind: Kind::Desktop { exec: clean_exec(&exec), url, is_link: is_link_entry }, is_link, x, y }); continue;
                    }
                }
                if is_symlink {
                    let target = std::fs::read_link(&p).unwrap_or_else(|_| PathBuf::from(""));
                    let is_dir = target.is_dir();
                    items.push(Item { path: p, link, display: display_lines(&name0), name: name0, icon: icon_for_file(&target, is_dir), kind: Kind::Symlink { target }, is_link: true, x, y }); continue;
                }
                let is_dir = p.is_dir(); let icon = icon_for_file(&p, is_dir);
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
    fn save(&self) {
        let v: Vec<(u32,u32,String)> = self.items.iter().map(|i| (i.x, i.y, i.link.clone())).collect();
        config::save_desktop_items(&v);
    }
    pub fn open_command(&self, idx: usize, admin: bool) -> Option<String> {
        let it = self.items.get(idx)?; let prefix = if admin { "pkexec " } else { "" };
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
        if let Some((idx, mx, my)) = self.ctx {
            let (rx, ry, rw, rh) = self.ctx_rect(mx, my);
            if x>=rx && x<rx+rw && y>=ry && y<ry+rh { if let Some(a)=self.ctx_action_at(x, y, mx, my) { return self.do_ctx(idx, a); } }
            self.ctx=None; return Outcome::Redraw;
        }
        if self.props.is_some() { if !self.in_props(x,y) { self.props=None; return Outcome::Redraw; } return Outcome::None; }
        if right { if let Some(i)=self.item_at_pos(x,y) { self.ctx=Some((i,x,y)); return Outcome::Redraw; } return Outcome::None; }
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
        // Se non pulisci pressed, il prossimo movimento del mouse (>5px) fa ripartire il drag da solo.
        let mut moved = false;
        if let Some(d)=self.dragging.take() {
            if let Some((tx,ty))=self.drag_cell.take() {
                let (sx,sy)=(self.items[d].x, self.items[d].y);
                if (sx,sy)!=(tx,ty) {
                    if let Some(b)=self.items.iter().position(|o| o.x==tx && o.y==ty) { self.items[b].x=sx; self.items[b].y=sy; }
                    self.items[d].x=tx; self.items[d].y=ty; self.save();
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
        Outcome::None
    }
}
