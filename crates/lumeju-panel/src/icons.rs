//! Ricerca e disegno delle icone: tema freedesktop, cartelle extra, SVG e PNG.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use lumeju_common::config::{expand_tilde, IconSettings};
use resvg::{tiny_skia, usvg};

pub struct IconLoader {
    theme: String,
    extra_dirs: Vec<PathBuf>,
    /// SOLO l'immagine rasterizzata (CPU), mai l'handle GPU.
    /// Perché il fix precedente non bastava: un `TextureHandle` appartiene al
    /// `Context` (e al `Renderer`) del `Canvas` che l'ha creato. Il panel ha 3 Canvas
    /// (barra, menu, pannello rapido). La cache per-indirizzo del Context falliva lo
    /// stesso: quando un popup viene distrutto, il Context nuovo riusa spesso lo
    /// stesso indirizzo di memoria del vecchio, e la cache credeva fosse lo stesso
    /// contesto, riusando un handle morto -> icone sparite (bluetooth e altre).
    /// Ora: a ogni `texture()` si crea un handle FRESCO in quel Context
    /// (`load_texture`), usato per quel fotogramma e poi distrutto. La
    /// rasterizzazione (cara) resta in cache, il caricamento GPU è rifatto
    /// ogni volta ma è piccolo.
    images: HashMap<(String, u32), Option<egui::ColorImage>>,
    app_icon_names: HashMap<String, Option<String>>,
}

impl IconLoader {
    pub fn new(cfg: &IconSettings) -> Self {
        IconLoader {
            theme: cfg.theme.clone(),
            extra_dirs: cfg.extra_dirs.iter().map(|d| expand_tilde(d)).collect(),
            images: HashMap::new(),
            app_icon_names: HashMap::new(),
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
        // Stesso fix del desktop: Papirus diretto, prima di freedesktop_icons,
        // altrimenti cade su hicolor/Adwaita e i lanciatori sul panel escono bruttarelli.
        // Fallback nomi Start: start-here-lumeju -> start-here -> lumeju-start
        let mut names: Vec<String> = vec![name.to_string()];
        if name == "start-here-lumeju" { names.push("start-here".into()); names.push("lumeju-start".into()); }
        if name == "lumeju-start" { names.push("start-here-lumeju".into()); names.push("start-here".into()); }
        if name == "lumeju-show-desktop" { names.push("show-desktop".into()); names.push("user-desktop".into()); }
        for n in &names {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let mut bases: Vec<PathBuf> = vec![PathBuf::from("/usr/share/icons"), PathBuf::from("/usr/local/share/icons")];
            if let Some(h) = &home { bases.push(h.join(".local/share/icons")); bases.push(h.join(".icons")); }
            for theme in [self.theme.as_str(), "Papirus", "Papirus-Dark", "Papirus-Light", "Lumeju-icons"] {
                for base in &bases {
                    for sub in ["places", "apps", "status", "devices", "mimetypes", "actions"] {
                        for sz in [size.to_string(), "48".to_string(), "64".to_string(), "32".to_string(), "scalable".to_string()] {
                            for ext in ["svg", "png"] {
                                let p = base.join(theme).join(&sz).join(sub).join(format!("{n}.{ext}"));
                                if p.is_file() { return Some(p); }
                            }
                        }
                    }
                }
            }
            for theme in [self.theme.as_str(), "Papirus", "Papirus-Dark", "Papirus-Light", "Lumeju-icons", "hicolor"] {
                if let Some(p) = freedesktop_icons::lookup(n).with_size(size).with_theme(theme).with_cache().find() {
                    return Some(p);
                }
            }
        }
        None
    }

    /// Icona pronta da disegnare, rasterizzata a `px` pixel fisici. Vale `None` se non esiste.
    pub fn texture(&mut self, ctx: &egui::Context, name: &str, px: u32) -> Option<egui::TextureHandle> {
        let key = (name.to_string(), px);
        if !self.images.contains_key(&key) {
            let img = self.find_file(name, px).and_then(|p| rasterize(&p, px));
            self.images.insert(key.clone(), img);
        }
        let img = self.images.get(&key)?.clone()?;
        Some(ctx.load_texture(format!("icon:{name}:{px}"), img, egui::TextureOptions::LINEAR))
    }

    /// Nome dell'icona di una finestra, dal suo app_id: prima il file .desktop, poi l'app_id stesso.
    pub fn name_for_app(&mut self, app_id: &str) -> Option<String> {
        if app_id.is_empty() {
            return None;
        }
        if let Some(v) = self.app_icon_names.get(app_id) {
            return v.clone();
        }
        let found = icon_from_desktop_file(app_id).or_else(|| Some(app_id.to_lowercase()));
        self.app_icon_names.insert(app_id.to_string(), found.clone());
        found
    }
}

fn data_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    match std::env::var_os("XDG_DATA_HOME") {
        Some(d) if !d.is_empty() => v.push(PathBuf::from(d)),
        _ => {
            if let Some(h) = std::env::var_os("HOME") {
                v.push(PathBuf::from(h).join(".local/share"));
            }
        }
    }
    let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let dirs = if dirs.is_empty() { "/usr/local/share:/usr/share".to_string() } else { dirs };
    v.extend(dirs.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    v
}

/// Legge `Icon=` dal file .desktop che corrisponde all'app_id (nome esatto o in minuscolo).
fn icon_from_desktop_file(app_id: &str) -> Option<String> {
    for dir in data_dirs() {
        for stem in [app_id.to_string(), app_id.to_lowercase()] {
            let path = dir.join("applications").join(format!("{stem}.desktop"));
            if let Ok(text) = std::fs::read_to_string(&path) {
                let mut in_entry = false;
                for line in text.lines() {
                    let line = line.trim();
                    if line.starts_with('[') {
                        in_entry = line == "[Desktop Entry]";
                    } else if in_entry {
                        if let Some(v) = line.strip_prefix("Icon=") {
                            let v = v.trim();
                            if !v.is_empty() {
                                return Some(v.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    None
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
