//! Disegno della barra. Le zone (Start | app | orologio | Mostra desktop)
//! vengono da `layout`, che usa anche il riconoscimento dei clic.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, vec2};
use lumeju_common::{config::PanelConfig, palette::Rgb};

use crate::icons::IconLoader;
use crate::layout::{Layout, Target};

/// Ciò che serve a disegnare una finestra aperta.
pub struct WindowView {
    pub title: String,
    pub app_id: String,
    pub dots: usize, // 0-3, puntini sotto icona in modalita ibrida/icone
    pub active: bool,
    pub minimized: bool,
}

/// Una voce della tray (da lumeju-tray).
pub struct TrayView { pub id: String, pub icon: String, pub tooltip: String, }

/// Testo dell'orologio, già formattato.
pub struct ClockText {
    pub time: String,
    pub date: String,
}

fn col(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

/// Disegna un'icona (per nome) centrata in `r`, con lato logico `side`.
/// Restituisce false se l'icona non esiste, così il chiamante disegna il segnaposto.
pub(crate) fn icon(ui: &egui::Ui, icons: &mut IconLoader, name: &str, r: Rect, side: f32, scale: f32) -> bool {
    icon_tint(ui, icons, name, r, side, scale, Color32::WHITE)
}

pub(crate) fn icon_tint(ui: &egui::Ui, icons: &mut IconLoader, name: &str, r: Rect, side: f32, scale: f32, tint: Color32) -> bool {
    let px = (side * scale).round().max(1.0) as u32;
    match icons.texture(ui.ctx(), name, px) {
        Some(tex) => {
            let dest = Rect::from_center_size(r.center(), vec2(side, side));
            ui.painter().image(
                tex.id(),
                dest,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                tint,
            );
            true
        }
        None => false,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    ui: &mut egui::Ui,
    cfg: &PanelConfig,
    layout: &Layout,
    windows: &[WindowView],
    tray: &[TrayView],
    icons: &mut IconLoader,
    hover: Option<Target>,
    clock: &ClockText,
    scale: f32,
) {
    let pal = &cfg.colors;
    let p = ui.painter().clone();
    let h = layout.start.height();
    let icon_side = (h * 0.6).round();

    // --- Start ---
    if hover == Some(Target::Start) {
        p.rect_filled(layout.start, 0.0, col(pal.button_hover));
    }
    if !icon(ui, icons, &cfg.launcher.icon, layout.start, icon_side, scale) {
        // segnaposto: quattro quadratini
        let c = layout.start.center();
        let s = h * 0.16;
        let g = h * 0.04;
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let center = c + vec2(dx * (s / 2.0 + g), dy * (s / 2.0 + g));
            p.rect_filled(Rect::from_center_size(center, vec2(s, s)), 0.0, col(pal.text));
        }
    }

    // --- finestre aperte ---
    let win_icon_side = (h * 0.5).round();
    for (i, (r, w)) in layout.apps.iter().zip(windows).enumerate() {
        let bg = if hover == Some(Target::Window(i)) {
            pal.button_hover
        } else if w.active {
            pal.button_active
        } else {
            pal.button_open
        };
        p.rect_filled(*r, 0.0, col(bg));

        let icon_rect = Rect::from_min_size(
            Pos2::new(r.left() + 8.0, r.center().y - win_icon_side / 2.0 - 1.0),
            vec2(win_icon_side, win_icon_side),
        );
        let drawn = icons
            .name_for_app(&w.app_id)
            .is_some_and(|name| icon(ui, icons, &name, icon_rect, win_icon_side, scale));
        if !drawn {
            // segnaposto: quadrato con l'iniziale
            p.rect_filled(icon_rect, 0.0, col(pal.button_hover));
            let initial = w
                .app_id
                .chars()
                .next()
                .or_else(|| w.title.chars().next())
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default();
            p.text(icon_rect.center(), Align2::CENTER_CENTER, initial, FontId::proportional(win_icon_side * 0.6), col(pal.text));
        }

        // titolo, solo se c'è spazio, tagliato al bordo del pulsante
        let text_left = icon_rect.right() + 8.0;
        if r.right() - text_left > 24.0 {
            let clip = Rect::from_min_max(Pos2::new(text_left, r.top()), Pos2::new(r.right() - 6.0, r.bottom()));
            let color = if w.minimized { col(pal.text).gamma_multiply(0.6) } else { col(pal.text) };
            p.with_clip_rect(clip).text(
                Pos2::new(text_left, r.center().y - 1.0),
                Align2::LEFT_CENTER,
                &w.title,
                FontId::proportional(13.0),
                color,
            );
        }

        // Ibrida / Icone: puntini sotto (fino a 3), non segmento lungo. Task: segmento lungo come prima.
        let is_task = matches!(cfg.panel.mode, lumeju_common::config::PanelMode::Task);
        if is_task {
            let seg = Rect::from_min_max(Pos2::new(r.left() + 6.0, r.bottom() - 3.0), Pos2::new(r.right() - 6.0, r.bottom()));
            p.rect_filled(seg, 0.0, col(pal.indicator));
        } else {
            let n = w.dots.min(3).max(1);
            let dot_r = 2.5;
            let gap = 8.0;
            let total = (n as f32 - 1.0) * gap;
            let cy = r.bottom() - 4.0;
            for k in 0..n {
                let cx = r.center().x - total / 2.0 + k as f32 * gap;
                p.circle_filled(Pos2::new(cx, cy), dot_r, col(pal.indicator));
            }
        }
    }

    // --- tray: a sinistra dell'orologio ---
    for (i, (r, tv)) in layout.tray.iter().zip(tray).enumerate() {
        if hover == Some(Target::Tray(i)) { p.rect_filled(*r, 0.0, col(pal.button_hover)); }
        let drawn = if tv.icon.contains('/') { false } else { icon(ui, icons, &tv.icon, *r, icon_side, scale) };
        if !drawn {
            let initial = tv.tooltip.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            p.text(r.center(), Align2::CENTER_CENTER, initial, FontId::proportional(icon_side * 0.55), col(pal.text));
        }
    }

    // --- orologio: due righe, ora e data ---
    if hover == Some(Target::Clock) {
        p.rect_filled(layout.clock, 0.0, col(pal.button_hover));
    }
    let c = layout.clock.center();
    p.text(c - vec2(0.0, 7.0), Align2::CENTER_CENTER, &clock.time, FontId::proportional(13.0), col(pal.text));
    p.text(c + vec2(0.0, 8.0), Align2::CENTER_CENTER, &clock.date, FontId::proportional(11.0), col(pal.text));

    // --- Mostra desktop ---
    if let Some(r) = layout.show_desktop {
        if hover == Some(Target::ShowDesktop) {
            p.rect_filled(r, 0.0, col(pal.button_hover));
        }
        if !icon(ui, icons, &cfg.panel.show_desktop_icon, r, icon_side, scale) {
            // segnaposto: rettangolo vuoto con bordo
            let box_r = Rect::from_center_size(r.center(), vec2(h * 0.45, h * 0.32));
            p.rect_stroke(box_r, 0.0, Stroke::new(1.5, col(pal.text)), egui::StrokeKind::Inside);
        }
        // linea di separazione sottile a sinistra
        p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0, col(pal.button_open)));
    }
}
