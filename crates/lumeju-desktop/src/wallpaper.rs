//! Sfondo del desktop: colore + immagine.
//! L'immagine si scala a coprire tutto lo schermo (cover: riempie, ritaglia i bordi,
//! senza deformare). SVG via resvg, PNG/JPG/GIF/WebP/BMP via crate `image`.
//! Cache: si ricarica solo se cambia file o dimensione dello schermo.
use std::path::PathBuf;
use egui::{ColorImage, TextureHandle};
use lumeju_common::config::{self, DesktopConfig};
use resvg::{tiny_skia, usvg};
pub struct WallpaperLoader { key: String, tex: Option<TextureHandle> }
impl WallpaperLoader {
    pub fn new() -> Self { WallpaperLoader { key: String::new(), tex: None } }
    pub fn bg_color(cfg: &DesktopConfig) -> lumeju_common::palette::Rgb {
        if let Some(c) = lumeju_common::palette::Rgb::parse(&cfg.desktop.wallpaper_color) { return c; }
        cfg.colors.bar_bg
    }
    /// Colore testo + ombra per un'etichetta, secondo [desktop] label_color.
    /// NESSUN calcolo di luminanza: lo sfondo non si campiona mai.
    /// - "white" (default, e anche "auto"/"local" vecchi: ora valgono come white) => testo bianco, ombra nera
    /// - "black" => testo nero, ombra bianca
    pub fn label_colors(&self, _cfg: &DesktopConfig, _x: f32, _y: f32, _w: f32, _h: f32, _sw: f32, _sh: f32) -> (egui::Color32, egui::Color32) {
        match _cfg.desktop.label_color.trim().to_ascii_lowercase().as_str() {
            "black" | "nero" => (egui::Color32::BLACK, egui::Color32::WHITE),
            _ => (egui::Color32::WHITE, egui::Color32::BLACK),
        }
    }

    fn load(path: &PathBuf, w: u32, h: u32) -> Option<ColorImage> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "svg" {
            let data = std::fs::read(path).ok()?;
            let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).ok()?;
            let mut px = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
            // Cover: scala per coprire, centra, ritaglia.
            let s = (w as f32 / tree.size().width()).max(h as f32 / tree.size().height());
            let tx = (w as f32 - tree.size().width()*s)/2.0; let ty = (h as f32 - tree.size().height()*s)/2.0;
            resvg::render(&tree, tiny_skia::Transform::from_scale(s,s).post_translate(tx,ty), &mut px.as_mut());
            return Some(ColorImage::from_rgba_premultiplied([w as usize, h as usize], px.data()));
        }
        let img = image::open(path).ok()?;
        // Cover: scala per coprire e ritaglia al centro, senza deformare.
        // (image 0.25 non ha piu` resize_to_fill, lo facciamo con resize + crop.)
        let rgba0 = img.to_rgba8();
        let (iw, ih) = (rgba0.width(), rgba0.height());
        let tw = w.max(1); let th = h.max(1);
        let s = (tw as f32 / iw as f32).max(th as f32 / ih as f32);
        let sw = ((iw as f32 * s).ceil() as u32).max(tw); let sh = ((ih as f32 * s).ceil() as u32).max(th);
        let scaled = image::imageops::resize(&rgba0, sw, sh, image::imageops::FilterType::Lanczos3);
        let ox = (sw - tw) / 2; let oy = (sh - th) / 2;
        let resized = image::imageops::crop_imm(&scaled, ox, oy, tw, th).to_image();
        let (rw, rh) = (resized.width() as usize, resized.height() as usize);
        let mut rgba = resized.into_raw();
        // egui vuole premoltiplicato: image da non-premoltiplicato.
        for px in rgba.chunks_exact_mut(4) { let a = px[3] as u32; px[0]=((px[0] as u32*a)/255) as u8; px[1]=((px[1] as u32*a)/255) as u8; px[2]=((px[2] as u32*a)/255) as u8; }
        Some(ColorImage::from_rgba_premultiplied([rw, rh], &rgba))
    }
    pub fn texture(&mut self, ctx: &egui::Context, cfg: &DesktopConfig, w: f32, h: f32, scale: f32) -> Option<TextureHandle> {
        let path = config::resolve_wallpaper(&cfg.desktop.wallpaper)?;
        let pw = (w*scale).round().max(1.0) as u32; let ph = (h*scale).round().max(1.0) as u32;
        let key = format!("{}|{}x{}", path.display(), pw, ph);
        if self.key == key { return self.tex.clone(); }
        // Sfondo scalato UNA volta per questa dimensione (alla partenza / al resize),
        // poi si riusa sempre la stessa texture. Prima si rileggeva il file anche per la miniatura.
        let img = Self::load(&path, pw, ph)?;
        // Niente miniatura, niente luminanza: lo sfondo si scala una volta e basta.
        let tex = ctx.load_texture("lumeju-wallpaper", img, egui::TextureOptions::LINEAR);
        self.key = key; self.tex = Some(tex.clone()); Some(tex)
    }
}
