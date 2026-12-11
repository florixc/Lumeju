//! Geometria della barra in pixel logici. La usano sia il disegno sia il
//! riconoscimento dei clic, così coincidono sempre.
//!
//!   [ Start ][ zona app ................ ][ orologio ][ Mostra desktop ]

use egui::{Pos2, Rect, vec2};
use lumeju_common::config::{Alignment, PanelConfig};

pub const BTN_MAX: f32 = 168.0;
pub const BTN_MIN: f32 = 44.0;
pub const CLOCK_W: f32 = 76.0;

/// Cosa c'è sotto il mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Start,
    /// Indice nell'elenco delle finestre *visibili* (quelle con `ready`).
    Window(usize),
    Clock,
    ShowDesktop,
    /// Indice nella zona tray (icone SNI / associate).
    Tray(usize),
}

pub struct Layout {
    pub start: Rect,
    pub apps: Vec<Rect>,
    pub tray: Vec<Rect>,
    pub clock: Rect,
    pub show_desktop: Option<Rect>,
}

pub fn compute(cfg: &PanelConfig, width: f32, height: f32, n_windows: usize, n_tray: usize) -> Layout {
    let bar = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
    let h = height;

    let start = Rect::from_min_size(bar.min, vec2(h, h));
    let show_desktop = cfg
        .panel
        .show_desktop
        .then(|| Rect::from_min_size(Pos2::new(bar.right() - h, bar.top()), vec2(h, h)));
    let right_edge = show_desktop.map_or(bar.right(), |r| r.left());
    let clock = Rect::from_min_max(
        Pos2::new(right_edge - CLOCK_W, bar.top()),
        Pos2::new(right_edge, bar.bottom()),
    );
    // Zona tray: un quadrato per icona, subito a sinistra dell'orologio.
    let mut tray = Vec::new();
    {
        let mut x = clock.left();
        for _ in 0..n_tray {
            x -= h;
            tray.push(Rect::from_min_size(Pos2::new(x, bar.top()), vec2(h, h)));
        }
        tray.reverse();
    }
    let area = Rect::from_min_max(Pos2::new(start.right(), bar.top()), Pos2::new(tray.first().map_or(clock.left(), |r| r.left()), bar.bottom()));

    let mut apps = Vec::with_capacity(n_windows);
    if n_windows > 0 {
        let n = n_windows as f32;
        let btn_w = (area.width() / n).clamp(BTN_MIN, BTN_MAX);
        let total = (btn_w * n).min(area.width());
        let x0 = match cfg.panel.alignment {
            Alignment::Left => area.left(),
            Alignment::Right => area.right() - total,
            Alignment::Center => {
                let c = bar.center().x - total / 2.0; // centrata rispetto allo schermo
                c.clamp(area.left(), (area.right() - total).max(area.left()))
            }
        };
        for i in 0..n_windows {
            apps.push(Rect::from_min_size(Pos2::new(x0 + i as f32 * btn_w, area.top()), vec2(btn_w, h)));
        }
    }
    Layout { start, apps, tray, clock, show_desktop }
}

impl Layout {
    pub fn hit(&self, p: Pos2) -> Option<Target> {
        if self.start.contains(p) {
            return Some(Target::Start);
        }
        if let Some(r) = self.show_desktop {
            if r.contains(p) {
                return Some(Target::ShowDesktop);
            }
        }
        if self.clock.contains(p) {
            return Some(Target::Clock);
        }
        if let Some(i) = self.tray.iter().position(|r| r.contains(p)) {
            return Some(Target::Tray(i));
        }
        self.apps.iter().position(|r| r.contains(p)).map(Target::Window)
    }
}
