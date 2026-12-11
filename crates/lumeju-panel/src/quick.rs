//! Pannello rapido: popup con riquadri (interruttori), cursori e collegamenti, guidato
//! dalla configurazione `[quick]`. Gli stati si leggono e si cambiano con comandi esterni,
//! eseguiti in thread a parte: la barra non si blocca mai ad aspettarli.

use std::process::{Command, Stdio};
use std::time::Instant;

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, vec2};
use lumeju_common::{
    config::PanelConfig,
    i18n::Translator,
    palette::Rgb,
    quick::{self, ItemKind, Placed, QuickItem},
};
use lumeju_gfx::{Canvas, Gpu};
use smithay_client_toolkit::{
    reexports::calloop::channel::Sender,
    shell::xdg::popup::Popup,
};

use crate::icons::IconLoader;

/// Risultato di un comando, spedito dal thread al ciclo principale.
pub struct QuickMsg {
    pub id: String,
    pub on: Option<bool>,
    pub value: Option<u32>,
    pub detail: Option<String>,
}

pub struct Item {
    pub def: QuickItem,
    /// Il programma che serve a questa voce esiste: se no, è mostrata spenta e non risponde.
    pub available: bool,
    pub label: String,
    pub on: bool,
    pub value: u32,
    pub detail: Option<String>,
}

pub struct Quick {
    // Il Canvas (superficie wgpu) va distrutto prima del popup: tenere questo ordine.
    canvas: Canvas,
    pub popup: Popup,
    pub items: Vec<Item>,
    placed: Vec<Placed>,
    pub size: (u32, u32),
    tile: f32,
    gap: f32,
    pad: f32,
    pub configured: bool,
    pub hover: Option<usize>,
    /// Cursore che si sta trascinando.
    pub drag: Option<usize>,
    pub last_set: Instant,
}

fn col(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

/// Il programma esiste nel PATH?
fn in_path(name: &str) -> bool {
    if name.contains('/') {
        return std::path::Path::new(name).exists();
    }
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
        .unwrap_or(false)
}

/// Voci disponibili, loro posizioni e dimensioni del popup (pixel logici).
pub fn prepare(cfg: &PanelConfig, tr: &Translator) -> Option<(Vec<Item>, Vec<Placed>, (u32, u32))> {
    let q = &cfg.quick;
    let items: Vec<Item> = quick::resolve(q)
        .into_iter()
        .map(|def| {
            let available = def.needs.as_deref().is_none_or(in_path);
            (def, available)
        })
        .filter(|(_, available)| *available || q.show_unavailable)
        .map(|(def, available)| {
            let label = def
                .label_id
                .as_deref()
                .map(|id| tr.tr(id))
                .or_else(|| def.label.clone())
                .unwrap_or_else(|| def.id.clone());
            Item { def, available, label, on: false, value: 0, detail: None }
        })
        .collect();
    let sizes: Vec<(u32, u32)> = items.iter().map(|i| (i.def.cols, i.def.rows)).collect();
    let (placed, rows) = quick::pack(&sizes, q.columns, q.rows, q.dense);
    if placed.is_empty() {
        return None;
    }
    let (t, g, p) = (q.tile, q.gap, q.padding);
    let cols = q.columns.max(1);
    let w = p * 2 + cols * t + (cols - 1) * g;
    let h = p * 2 + rows * t + (rows - 1) * g;
    Some((items, placed, (w, h)))
}

impl Quick {
    pub fn new(
        canvas: Canvas,
        popup: Popup,
        cfg: &PanelConfig,
        items: Vec<Item>,
        placed: Vec<Placed>,
        size: (u32, u32),
    ) -> Quick {
        let q = &cfg.quick;
        Quick {
            canvas,
            popup,
            items,
            placed,
            size,
            tile: q.tile as f32,
            gap: q.gap as f32,
            pad: q.padding as f32,
            configured: false,
            hover: None,
            drag: None,
            last_set: Instant::now(),
        }
    }

    fn rect_of(&self, p: &Placed) -> Rect {
        rect(self.tile, self.gap, self.pad, p)
    }

    /// Voce sotto il mouse.
    pub fn hit(&self, pos: Pos2) -> Option<usize> {
        self.placed.iter().find(|p| self.rect_of(p).contains(pos)).map(|p| p.index)
    }

    /// Valore (0-100) di un cursore per una certa posizione orizzontale del mouse.
    pub fn slider_value(&self, idx: usize, x: f32) -> u32 {
        let r = self.placed.iter().find(|p| p.index == idx).map(|p| self.rect_of(p)).unwrap_or(Rect::ZERO);
        if r.width() <= 0.0 {
            return 0;
        }
        (((x - r.left()) / r.width()) * 100.0).clamp(0.0, 100.0).round() as u32
    }

    pub fn draw(&mut self, gpu: &Gpu, cfg: &PanelConfig, icons: &mut IconLoader, tr: &Translator, scale: i32) {
        if !self.configured {
            return;
        }
        let pal = cfg.colors.clone();
        let (tile, gap, pad) = (self.tile, self.gap, self.pad);
        let (hover, drag) = (self.hover, self.drag);
        let (on_txt, off_txt) = (tr.tr("quick-state-on"), tr.tr("quick-state-off"));
        let na_txt = tr.tr("quick-state-unavailable");
        let Quick { canvas, items, placed, size, popup, .. } = self;
        popup.wl_surface().set_buffer_scale(scale);
        let scale_f = scale as f32;
        canvas.draw(gpu, size.0, size.1, scale_f, pal.bar_bg, |ui| {
            let p = ui.painter().clone();
            for pl in placed.iter() {
                let it = &items[pl.index];
                let r = rect(tile, gap, pad, pl);
                let is_on = it.available && it.def.kind == ItemKind::Toggle && it.on;
                let tint = if it.available { Color32::WHITE } else { Color32::WHITE.gamma_multiply(0.35) };
                let text_col = if it.available { col(pal.text) } else { col(pal.disabled_text) };
                let hovered = it.available && (hover == Some(pl.index) || drag == Some(pl.index));
                let bg = if !it.available {
                    pal.disabled_bg
                } else if is_on {
                    pal.button_hover
                } else if hovered {
                    pal.button_active
                } else {
                    pal.button_open
                };
                match it.def.kind {
                    ItemKind::Slider => {
                        p.rect_filled(r, 0.0, col(if it.available { pal.button_open } else { pal.disabled_bg }));
                        let fill_w = if it.available { r.width() * it.value as f32 / 100.0 } else { 0.0 };
                        if fill_w > 0.0 {
                            let f = Rect::from_min_size(r.min, vec2(fill_w, r.height()));
                            p.rect_filled(f, 0.0, col(pal.button_hover));
                            let u = Rect::from_min_max(Pos2::new(f.left(), f.bottom() - 3.0), f.right_bottom());
                            p.rect_filled(u, 0.0, col(pal.indicator));
                        }
                        let cell = Rect::from_min_size(r.min, vec2(tile, r.height()));
                        draw_icon(ui, icons, &it.def.icon, cell, 24.0, scale_f, &p, &pal, &it.label, tint, text_col);
                        let value_txt = if it.available { format!("{}%", it.value) } else { "—".to_string() };
                        p.text(
                            Pos2::new(r.right() - 10.0, r.center().y),
                            Align2::RIGHT_CENTER,
                            value_txt,
                            FontId::proportional(13.0),
                            text_col,
                        );
                    }
                    ItemKind::Toggle | ItemKind::Link => {
                        p.rect_filled(r, 0.0, col(bg));
                        let wide = r.width() > tile * 1.5;
                        if wide {
                            let cell = Rect::from_min_size(r.min, vec2(tile, r.height()));
                            draw_icon(ui, icons, &it.def.icon, cell, 24.0, scale_f, &p, &pal, &it.label, tint, text_col);
                            let clip = Rect::from_min_max(Pos2::new(r.left() + tile, r.top()), Pos2::new(r.right() - 6.0, r.bottom()));
                            let second = match (&it.detail, it.def.kind) {
                                _ if !it.available => Some(na_txt.clone()),
                                (Some(d), _) if !d.is_empty() => Some(d.clone()),
                                (_, ItemKind::Toggle) => Some(if it.on { on_txt.clone() } else { off_txt.clone() }),
                                _ => None,
                            };
                            let pp = p.with_clip_rect(clip);
                            let cy = r.center().y;
                            if let Some(s) = second {
                                pp.text(Pos2::new(clip.left(), cy - 9.0), Align2::LEFT_CENTER, &it.label, FontId::proportional(13.0), text_col);
                                pp.text(Pos2::new(clip.left(), cy + 8.0), Align2::LEFT_CENTER, s, FontId::proportional(11.0), text_col.gamma_multiply(0.7));
                            } else {
                                pp.text(Pos2::new(clip.left(), cy), Align2::LEFT_CENTER, &it.label, FontId::proportional(13.0), text_col);
                            }
                        } else {
                            let cell = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 18.0), vec2(24.0, 24.0));
                            draw_icon(ui, icons, &it.def.icon, cell, 24.0, scale_f, &p, &pal, &it.label, tint, text_col);
                            small_label(&p, &it.label, r, text_col);
                        }
                        if is_on {
                            let u = Rect::from_min_max(Pos2::new(r.left() + 6.0, r.bottom() - 3.0), Pos2::new(r.right() - 6.0, r.bottom()));
                            p.rect_filled(u, 0.0, col(pal.indicator));
                        }
                    }
                }
            }
            p.rect_stroke(ui.max_rect(), 0.0, Stroke::new(1.0, col(pal.button_hover)), egui::StrokeKind::Inside);
        });
    }
}

/// Nome sotto l'icona di un riquadro piccolo: va su due righe se ha più parole e il
/// carattere si rimpicciolisce (fino a un minimo) finché ci sta senza essere tagliato.
fn small_label(p: &egui::Painter, label: &str, r: Rect, color: Color32) {
    let max_w = r.width() - 6.0;
    let lines: Vec<&str> = match label.split_once(' ') {
        Some((a, b)) => vec![a, b],
        None => vec![label],
    };
    // larghezza della riga più lunga al corpo 10.5
    let widest = lines
        .iter()
        .map(|l| p.layout_no_wrap(l.to_string(), FontId::proportional(10.5), color).size().x)
        .fold(0.0_f32, f32::max);
    let size = if widest > max_w { (10.5 * max_w / widest).max(8.0) } else { 10.5 };
    let n = lines.len() as f32;
    let first_y = r.top() + 42.0 - (n - 1.0) * 5.5;
    for (i, l) in lines.iter().enumerate() {
        p.with_clip_rect(r.shrink(2.0)).text(
            Pos2::new(r.center().x, first_y + i as f32 * 11.0),
            Align2::CENTER_CENTER,
            *l,
            FontId::proportional(size),
            color,
        );
    }
}

fn rect(tile: f32, gap: f32, pad: f32, p: &Placed) -> Rect {
    let x = pad + p.col as f32 * (tile + gap);
    let y = pad + p.row as f32 * (tile + gap);
    let w = p.cols as f32 * tile + (p.cols - 1) as f32 * gap;
    let h = p.rows as f32 * tile + (p.rows - 1) as f32 * gap;
    Rect::from_min_size(Pos2::new(x, y), vec2(w, h))
}

/// Icona della voce; se non esiste, un cerchietto con l'iniziale.
#[allow(clippy::too_many_arguments)]
fn draw_icon(
    ui: &egui::Ui,
    icons: &mut IconLoader,
    name: &str,
    cell: Rect,
    side: f32,
    scale: f32,
    p: &egui::Painter,
    pal: &lumeju_common::palette::Palette,
    label: &str,
    tint: Color32,
    text_col: Color32,
) {
    let _ = pal;
    if !crate::bar::icon_tint(ui, icons, name, cell, side, scale, tint) {
        p.circle_stroke(cell.center(), side * 0.4, Stroke::new(1.5, text_col));
        let initial = label.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        p.text(cell.center(), Align2::CENTER_CENTER, initial, FontId::proportional(side * 0.5), text_col);
    }
}

// ---- comandi esterni (in thread) ----

/// Esegue un comando di shell: (riuscito, testo stampato).
/// Con timeout di 2 s (`timeout -k 1 2`): prima `.output()` aspettava per sempre, e
/// `bluetoothctl show` in VM senza bluetooth si piantava. A ogni apertura del pannello
/// rapido si accumulavano `sh + bluetoothctl + grep` mai terminati (visti in `qps`).
/// Se scade, `timeout` uccide il comando e qui arriva `None` = voce non accesa / nessun valore.
fn sh(cmd: &str) -> Option<(bool, String)> {
    let out = Command::new("timeout")
        .args(["-k", "1", "2", "sh", "-c", cmd])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    // 124 = timeout: il comando non ha finito, non fidarsi di output parziale.
    if out.status.code() == Some(124) {
        return None;
    }
    Some((out.status.success(), String::from_utf8_lossy(&out.stdout).trim().to_string()))
}

fn read_state(def: &QuickItem) -> QuickMsg {
    let mut msg = QuickMsg { id: def.id.clone(), on: None, value: None, detail: None };
    match def.kind {
        ItemKind::Toggle => msg.on = def.get.as_deref().and_then(sh).map(|(ok, _)| ok),
        ItemKind::Slider => {
            msg.value = def
                .get
                .as_deref()
                .and_then(sh)
                .and_then(|(_, out)| out.trim().parse::<f32>().ok())
                .map(|v| v.round().clamp(0.0, 100.0) as u32);
        }
        ItemKind::Link => {}
    }
    msg.detail = def.detail.as_deref().and_then(sh).map(|(_, t)| t).filter(|t| !t.is_empty());
    msg
}

/// Rilegge lo stato di una voce, senza bloccare.
pub fn refresh(tx: &Sender<QuickMsg>, def: &QuickItem) {
    let (tx, def) = (tx.clone(), def.clone());
    std::thread::spawn(move || {
        let _ = tx.send(read_state(&def));
    });
}

/// Esegue un comando e poi rilegge lo stato della voce.
pub fn run_then_refresh(tx: &Sender<QuickMsg>, def: &QuickItem, cmd: String) {
    let (tx, def) = (tx.clone(), def.clone());
    std::thread::spawn(move || {
        let _ = sh(&cmd);
        let _ = tx.send(read_state(&def));
    });
}

/// Lancia un comando senza aspettarlo (collegamenti).
pub fn spawn_detached(cmd: &str) {
    let cmd = format!("exec {cmd}");
    match Command::new("sh").arg("-c").arg(cmd).stdin(Stdio::null()).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => eprintln!("lumeju-panel: impossibile avviare il comando: {e}"),
    }
}
