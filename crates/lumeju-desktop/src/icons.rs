//! Ricerca e disegno delle icone: tema freedesktop, cartelle extra, SVG e PNG.
//! (Copia di lumeju-panel/src/icons.rs, senza la parte per le finestre.
//! Da spostare in lumeju-gfx quando si potrà toccare anche il pannello.)

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use lumeju_common::config::{expand_tilde, IconSettings};
use resvg::{tiny_skia, usvg};

pub struct IconLoader {
    theme: String,
    extra_dirs: Vec<PathBuf>,
    textures: HashMap<(String, u32), Option<egui::TextureHandle>>,
}

impl IconLoader {
    pub fn new(cfg: &IconSettings) -> Self {
        IconLoader {
            theme: cfg.theme.clone(),
            extra_dirs: cfg.extra_dirs.iter().map(|d| expand_tilde(d)).collect(),
            textures: HashMap::new(),
        }
    }

    /// Trova il file di un'icona: percorso assoluto, cartelle extra, tema scelto, hicolor.
    fn find_file(&self, name: &str, size: u32) -> Option<PathBuf> {
        if name.starts_with('/') {
            let p = PathBuf::from(name);
            return p.is_file().then_some(p);
        }
        for d in &self.extra_dirs {
            for ext in ["svg", "png"] {
                let p = d.join(format!("{name}.{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        let size = size.min(u16::MAX as u32) as u16;
        // 1) Percorso diretto Papirus: freedesktop_icons a volte cade su hicolor/Adwaita
        //    (cache vecchia o tema Papirus-Dark) e user-home/user-trash escono bruttarelli.
        //    Si provano prima i percorsi veri di Papirus / Papirus-Dark / Papirus-Light.
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut bases: Vec<PathBuf> = vec![PathBuf::from("/usr/share/icons"), PathBuf::from("/usr/local/share/icons")];
        if let Some(h) = &home { bases.push(h.join(".local/share/icons")); bases.push(h.join(".icons")); }
        for theme in [self.theme.as_str(), "Papirus", "Papirus-Dark", "Papirus-Light"] {
            for base in &bases {
                for sub in ["places", "apps", "status", "devices", "mimetypes", "actions"] {
                    for sz in [size.to_string(), "48".to_string(), "64".to_string(), "32".to_string(), "scalable".to_string()] {
                        for ext in ["svg", "png"] {
                            let p = base.join(theme).join(&sz).join(sub).join(format!("{name}.{ext}"));
                            if p.is_file() { return Some(p); }
                        }
                    }
                }
            }
        }
        // 2) freedesktop_icons con tutti i temi Papirus, poi hicolor
        for theme in [self.theme.as_str(), "Papirus", "Papirus-Dark", "Papirus-Light", "hicolor"] {
            if let Some(p) = freedesktop_icons::lookup(name).with_size(size).with_theme(theme).with_cache().find() {
                return Some(p);
            }
        }
        None
    }

    /// Icona pronta da disegnare, rasterizzata a `px` pixel fisici. Vale `None` se non esiste.
    pub fn texture(&mut self, ctx: &egui::Context, name: &str, px: u32) -> Option<egui::TextureHandle> {
        let key = (name.to_string(), px);
        if let Some(t) = self.textures.get(&key) {
            return t.clone();
        }
        let tex = self
            .find_file(name, px)
            .and_then(|p| rasterize(&p, px))
            .map(|img| ctx.load_texture(format!("icon:{name}:{px}"), img, egui::TextureOptions::LINEAR));
        self.textures.insert(key, tex.clone());
        tex
    }

}

/// Rasterizza SVG o PNG in un quadrato `px` x `px` (l'icona è centrata, proporzioni mantenute).
fn rasterize(path: &Path, px: u32) -> Option<egui::ColorImage> {
    let data = std::fs::read(path).ok()?;
    let mut target = tiny_skia::Pixmap::new(px, px)?;
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "svg" => {
            let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).ok()?;
            let size = tree.size();
            let s = px as f32 / size.width().max(size.height());
            let tx = (px as f32 - size.width() * s) / 2.0;
            let ty = (px as f32 - size.height() * s) / 2.0;
            resvg::render(&tree, tiny_skia::Transform::from_scale(s, s).post_translate(tx, ty), &mut target.as_mut());
        }
        "png" => {
            let src = tiny_skia::Pixmap::decode_png(&data).ok()?;
            let s = px as f32 / src.width().max(src.height()) as f32;
            let tx = (px as f32 - src.width() as f32 * s) / 2.0;
            let ty = (px as f32 - src.height() as f32 * s) / 2.0;
            let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
            target.draw_pixmap(0, 0, src.as_ref(), &paint, tiny_skia::Transform::from_scale(s, s).post_translate(tx, ty), None);
        }
        _ => return None,
    }
    // tiny-skia produce RGBA premoltiplicato, che è ciò che vuole egui.
    Some(egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], target.data()))
}
