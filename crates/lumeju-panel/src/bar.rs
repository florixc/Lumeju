//! Disegno della barra. È divisa nei pezzi previsti, ciascuno con la sua zona:
//!
//!   [ Start ][ zona app (finestre aperte) ........ ][ tray + orologio ][ | ]
//!
//! Per ora sono vive solo "Start" (solo icona, senza menu) e la zona app;
//! tray, orologio e Mostra desktop sono segnaposto vuoti.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, vec2};
use lumeju_common::{
    config::{Alignment, PanelConfig},
    palette::Rgb,
};

/// Ciò che serve a disegnare una finestra aperta.
pub struct WindowView {
    pub title: String,
    pub app_id: String,
    pub active: bool,
    pub minimized: bool,
}

fn col(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

/// Larghezza dei pulsanti con testo, in pixel logici.
const BTN_MAX: f32 = 168.0;
const BTN_MIN: f32 = 44.0;
/// Spazio riservato (per ora vuoto) a tray + orologio, e striscia Mostra desktop.
const TRAY_W: f32 = 120.0;
const SHOW_DESKTOP_W: f32 = 10.0;

pub fn draw(ui: &mut egui::Ui, cfg: &PanelConfig, windows: &[WindowView]) {
    let pal = &cfg.colors;
    let bar = ui.max_rect();
    let h = bar.height();
    let painter = ui.painter().clone();

    // --- zone ---
    let start = Rect::from_min_size(bar.min, vec2(h, h));
    let show_desktop = Rect::from_min_max(Pos2::new(bar.right() - SHOW_DESKTOP_W, bar.top()), bar.max);
    let tray = Rect::from_min_max(
        Pos2::new(show_desktop.left() - TRAY_W, bar.top()),
        Pos2::new(show_desktop.left(), bar.bottom()),
    );
    let apps = Rect::from_min_max(Pos2::new(start.right(), bar.top()), Pos2::new(tray.left(), bar.bottom()));

    draw_start(&painter, start, pal.text);
    draw_apps(&painter, apps, cfg, windows);
    // tray / orologio: segnaposto, ancora niente da disegnare
    let _ = tray;
    // Mostra desktop: solo una linea sottile di separazione
    painter.line_segment(
        [show_desktop.left_top(), show_desktop.left_bottom()],
        Stroke::new(1.0, col(pal.button_open)),
    );
}

fn draw_start(p: &egui::Painter, r: Rect, color: Rgb) {
    // Icona segnaposto: quattro quadratini, come un logo generico.
    let c = r.center();
    let s = r.height() * 0.16;
    let g = r.height() * 0.04;
    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let center = c + vec2(dx * (s / 2.0 + g), dy * (s / 2.0 + g));
        p.rect_filled(Rect::from_center_size(center, vec2(s, s)), 0.0, col(color));
    }
}

fn draw_apps(p: &egui::Painter, area: Rect, cfg: &PanelConfig, windows: &[WindowView]) {
    if windows.is_empty() {
        return;
    }
    let pal = &cfg.colors;
    let h = area.height();
    let n = windows.len() as f32;
    let btn_w = (area.width() / n).clamp(BTN_MIN, BTN_MAX);
    let total = (btn_w * n).min(area.width());

    let x0 = match cfg.panel.alignment {
        Alignment::Left => area.left(),
        Alignment::Right => area.right() - total,
        Alignment::Center => {
            // Centrato rispetto all'area, senza uscirne.
            let c = area.center().x - total / 2.0;
            c.clamp(area.left(), (area.right() - total).max(area.left()))
        }
    };

    for (i, w) in windows.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x0 + i as f32 * btn_w, area.top()), vec2(btn_w, h));
        let bg = if w.active { pal.button_active } else { pal.button_open };
        p.rect_filled(r, 0.0, col(bg));

        // Icona segnaposto: quadrato con l'iniziale (le vere icone arrivano dopo).
        let icon_side = h * 0.5;
        let icon = Rect::from_min_size(
            Pos2::new(r.left() + 8.0, r.center().y - icon_side / 2.0 - 1.0),
            vec2(icon_side, icon_side),
        );
        p.rect_filled(icon, 0.0, col(pal.button_hover));
        let initial = w
            .app_id
            .chars()
            .next()
            .or_else(|| w.title.chars().next())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        p.text(icon.center(), Align2::CENTER_CENTER, initial, FontId::proportional(icon_side * 0.6), col(pal.text));

        // Titolo (solo se c'è spazio), tagliato al bordo del pulsante.
        let text_left = icon.right() + 8.0;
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

        // Finestra aperta, con testo: segmento lungo in basso.
        let seg = Rect::from_min_max(
            Pos2::new(r.left() + 6.0, r.bottom() - 3.0),
            Pos2::new(r.right() - 6.0, r.bottom()),
        );
        p.rect_filled(seg, 0.0, col(pal.indicator));
    }
}
