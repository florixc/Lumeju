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
            return Some(ColorImage::from_rgba_premultiplied([w as usize, h as usize], px.data().to_vec()));
        }
        let img = image::open(path).ok()?;
        // Cover: resize_to_fill riempie e ritaglia, senza deformare.
        let resized = image::imageops::resize_to_fill(&img.to_rgba8(), w.max(1), h.max(1), image::imageops::FilterType::Lanczos3);
        let (rw, rh) = (resized.width() as usize, resized.height() as usize);
        let mut rgba = resized.into_raw();
        // egui vuole premoltiplicato: image da non-premoltiplicato.
        for px in rgba.chunks_exact_mut(4) { let a = px[3] as u32; px[0]=((px[0] as u32*a)/255) as u8; px[1]=((px[1] as u32*a)/255) as u8; px[2]=((px[2] as u32*a)/255) as u8; }
        Some(ColorImage::from_rgba_premultiplied([rw, rh], rgba))
    }
    pub fn texture(&mut self, ctx: &egui::Context, cfg: &DesktopConfig, w: f32, h: f32, scale: f32) -> Option<TextureHandle> {
        let path = config::resolve_wallpaper(&cfg.desktop.wallpaper)?;
        let pw = (w*scale).round().max(1.0) as u32; let ph = (h*scale).round().max(1.0) as u32;
        let key = format!("{}|{}x{}", path.display(), pw, ph);
        if self.key == key { return self.tex.clone(); }
        let img = Self::load(&path, pw, ph)?;
        let tex = ctx.load_texture("lumeju-wallpaper", img, egui::TextureOptions::LINEAR);
        self.key = key; self.tex = Some(tex.clone()); Some(tex)
    }
}
