//! Sfondo del desktop: colore + immagine.
//! L'immagine si scala a coprire tutto lo schermo (cover: riempie, ritaglia i bordi,
//! senza deformare). SVG via resvg, PNG/JPG/GIF/WebP/BMP via crate `image`.
//! Cache: si ricarica solo se cambia file o dimensione dello schermo.
use std::path::PathBuf;
use egui::{ColorImage, TextureHandle};
use lumeju_common::config::{self, DesktopConfig};
use resvg::{tiny_skia, usvg};
pub struct WallpaperLoader { key: String, tex: Option<TextureHandle>, thumb: Option<(u32, u32, Vec<u8>)> }
impl WallpaperLoader {
    pub fn new() -> Self { WallpaperLoader { key: String::new(), tex: None, thumb: None } }
    pub fn bg_color(cfg: &DesktopConfig) -> lumeju_common::palette::Rgb {
        if let Some(c) = lumeju_common::palette::Rgb::parse(&cfg.desktop.wallpaper_color) { return c; }
        cfg.colors.bar_bg
    }
    /// Luminanza media dello sfondo nella zona (x,y,w,h) in coordinate schermo.
    /// Se c'e` immagine, campiona la miniatura; altrimenti usa wallpaper_color.
    pub fn luminance_at(&self, cfg: &DesktopConfig, x: f32, y: f32, w: f32, h: f32, screen_w: f32, screen_h: f32) -> f32 {
        if let Some((tw, th, data)) = &self.thumb {
            if screen_w > 0.0 && screen_h > 0.0 && !data.is_empty() {
                let x0 = ((x/screen_w)*(*tw as f32)).floor().max(0.0) as usize;
                let y0 = ((y/screen_h)*(*th as f32)).floor().max(0.0) as usize;
                let x1 = (((x+w)/screen_w)*(*tw as f32)).ceil().max((x0+1) as f32) as usize;
                let y1 = (((y+h)/screen_h)*(*th as f32)).ceil().max((y0+1) as f32) as usize;
                let mut sum = 0f32; let mut n = 0f32;
                for yy in y0..y1.min(*th as usize) { for xx in x0..x1.min(*tw as usize) {
                    let i = (yy*(*tw as usize)+xx)*4;
                    if i+2 < data.len() {
                        let (r,g,b) = (data[i] as f32/255.0, data[i+1] as f32/255.0, data[i+2] as f32/255.0);
                        sum += 0.2126*r + 0.7152*g + 0.0722*b; n += 1.0;
                    }
                }}
                if n > 0.0 { return sum/n; }
            }
        }
        let c = Self::bg_color(cfg);
        0.2126*(c.0 as f32/255.0) + 0.7152*(c.1 as f32/255.0) + 0.0722*(c.2 as f32/255.0)
    }
    /// Luminanza media di TUTTO lo sfondo (versione facile alla Windows: un solo colore per tutte le etichette).
    pub fn luminance_global(&self, cfg: &DesktopConfig) -> f32 {
        if let Some((tw, th, data)) = &self.thumb {
            if !data.is_empty() {
                let mut sum = 0f32; let mut n = 0f32;
                for i in (0..data.len()).step_by(4) {
                    if i+2 < data.len() {
                        sum += 0.2126*(data[i] as f32/255.0) + 0.7152*(data[i+1] as f32/255.0) + 0.0722*(data[i+2] as f32/255.0); n += 1.0;
                    }
                }
                if n > 0.0 { return sum/n; }
            }
        }
        let c = Self::bg_color(cfg);
        0.2126*(c.0 as f32/255.0) + 0.7152*(c.1 as f32/255.0) + 0.0722*(c.2 as f32/255.0)
    }
    fn pair_for_lum(lum: f32) -> (egui::Color32, egui::Color32) {
        if lum > 0.55 { (egui::Color32::BLACK, egui::Color32::WHITE) } else { (egui::Color32::WHITE, egui::Color32::BLACK) }
    }
    /// Colore testo + ombra per un'etichetta, secondo [desktop] label_color:
    /// - "auto" (default, come Windows): un solo colore per tutte, dalla luminanza media di tutto lo sfondo.
    /// - "white" / "black": sempre quello.
    /// - "local": per ogni etichetta, dalla luminanza sotto quella etichetta (piu` preciso su sfondi meta` chiari meta` scuri).
    pub fn label_colors(&self, cfg: &DesktopConfig, x: f32, y: f32, w: f32, h: f32, sw: f32, sh: f32) -> (egui::Color32, egui::Color32) {
        match cfg.desktop.label_color.trim().to_ascii_lowercase().as_str() {
            "white" | "bianco" => (egui::Color32::WHITE, egui::Color32::BLACK),
            "black" | "nero" => (egui::Color32::BLACK, egui::Color32::WHITE),
            "local" | "per-icon" | "per-icona" => Self::pair_for_lum(self.luminance_at(cfg, x, y, w, h, sw, sh)),
            _ => Self::pair_for_lum(self.luminance_global(cfg)),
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
        // Miniatura 128x72 derivata dall'immagine gia` scalata, senza rileggere il file.
        {
            let mut rgba = Vec::with_capacity(128*72*4);
            let src = &img;
            for yy in 0..72usize {
                for xx in 0..128usize {
                    let sx = xx * src.size[0] / 128; let sy = yy * src.size[1] / 72;
                    let p = src.pixels[sy * src.size[0] + sx];
                    rgba.push(p.r()); rgba.push(p.g()); rgba.push(p.b()); rgba.push(p.a());
                }
            }
            self.thumb = Some((128, 72, rgba));
        }
        let tex = ctx.load_texture("lumeju-wallpaper", img, egui::TextureOptions::LINEAR);
        self.key = key; self.tex = Some(tex.clone()); Some(tex)
    }
}
