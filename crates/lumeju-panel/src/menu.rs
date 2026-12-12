//! Menu contestuale: un popup xdg agganciato alla barra, con "grab" del compositore
//! (un clic fuori lo chiude da solo). Disegno piatto, opaco, bordo da 1 px.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, vec2};
use lumeju_common::{config::PanelConfig, palette::Rgb};
use smithay_client_toolkit::shell::xdg::popup::Popup;
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1;

use lumeju_gfx::{Canvas, Gpu};

pub const WIDTH: f32 = 200.0;
const ROW_H: f32 = 30.0;
const PAD: f32 = 4.0;

#[derive(Clone)]
pub enum MenuAction {
    WindowRestore(ZwlrForeignToplevelHandleV1),
    WindowMinimize(ZwlrForeignToplevelHandleV1),
    WindowClose(ZwlrForeignToplevelHandleV1),
    WindowNewWindow(String),
    /// Attiva una finestra specifica (lista titoli).
    WindowActivate(ZwlrForeignToplevelHandleV1),
    /// Separa / Raggruppa per-app (chiave = app_id, minuscolo in HybridState).
    HybridSeparate(String),
    HybridGroup(String),
}

pub struct MenuItem {
    pub label: String,
    pub action: MenuAction,
}

/// Misure del menu in pixel logici, da dare al posizionatore del popup.
pub fn size_for(n_items: usize) -> (u32, u32) {
    (WIDTH as u32, (n_items as f32 * ROW_H + PAD * 2.0) as u32)
}

pub struct Menu {
    // Ordine dei campi importante: il Canvas (superficie wgpu) va distrutto prima del popup.
    canvas: Canvas,
    pub popup: Popup,
    pub items: Vec<MenuItem>,
    pub hover: Option<usize>,
    pub configured: bool,
}

fn col(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

impl Menu {
    pub fn new(canvas: Canvas, popup: Popup, items: Vec<MenuItem>) -> Menu {
        Menu { canvas, popup, items, hover: None, configured: false }
    }

    fn row_rect(i: usize) -> Rect {
        Rect::from_min_size(Pos2::new(PAD, PAD + i as f32 * ROW_H), vec2(WIDTH - PAD * 2.0, ROW_H))
    }

    /// Riga sotto il mouse (coordinate logiche nel popup).
    pub fn hit(&self, p: Pos2) -> Option<usize> {
        (0..self.items.len()).find(|&i| Self::row_rect(i).contains(p))
    }

    pub fn draw(&mut self, gpu: &Gpu, cfg: &PanelConfig, scale: i32) {
        if !self.configured {
            return;
        }
        let (w, h) = size_for(self.items.len());
        let pal = cfg.colors.clone();
        let hover = self.hover;
        let labels: Vec<String> = self.items.iter().map(|i| i.label.clone()).collect();
        self.popup.wl_surface().set_buffer_scale(scale);
        self.canvas.draw(gpu, w, h, scale as f32, pal.menu_bg, |ui| {
            let p = ui.painter().clone();
            for (i, label) in labels.iter().enumerate() {
                let r = Self::row_rect(i);
                if hover == Some(i) {
                    p.rect_filled(r, 0.0, col(pal.button_hover));
                }
                p.text(
                    Pos2::new(r.left() + 10.0, r.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(13.0),
                    col(pal.text),
                );
            }
            // bordo da 1 px attorno a tutto il menu
            p.rect_stroke(ui.max_rect(), 0.0, Stroke::new(1.0, col(pal.button_hover)), egui::StrokeKind::Inside);
        });
    }
}
