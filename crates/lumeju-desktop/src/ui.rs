use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, vec2};
use lumeju_common::{config::DesktopConfig, palette::{Palette, Rgb}};
use crate::{icons::IconLoader, state::State, wallpaper::WallpaperLoader};
fn col(c: Rgb) -> Color32 { Color32::from_rgb(c.0, c.1, c.2) }
fn icon(ui: &egui::Ui, icons: &mut IconLoader, name: &str, center: Pos2, side: f32, scale: f32) -> bool {
    if name.is_empty() { return false; }
    let px=(side*scale).round().max(1.0) as u32;
    match icons.texture(ui.ctx(), name, px) {
        Some(tex) => { ui.painter().image(tex.id(), Rect::from_center_size(center, vec2(side,side)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0,1.0)), Color32::WHITE); true }
        None => false,
    }
}
pub fn draw(ui: &mut egui::Ui, st: &State, cfg: &DesktopConfig, icons: &mut IconLoader, wallpaper: &mut WallpaperLoader, scale: f32) {
    let pal: &Palette = &cfg.colors;
    let p = ui.painter();
    // Sfondo: prima l'immagine (cover: scala e ritaglia, senza deformare), sotto il colore.
    let bg = WallpaperLoader::bg_color(cfg);
    p.rect_filled(ui.max_rect(), 0.0, col(bg));
    if let Some(tex) = wallpaper.texture(ui.ctx(), cfg, st.width, st.height, scale) {
        p.image(tex.id(), ui.max_rect(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
    let font = FontId::new(12.0, egui::FontFamily::Proportional);
    let small = FontId::new(11.0, egui::FontFamily::Proportional);
    for (i, it) in st.items.iter().enumerate() {
        let (x, y, t, _) = st.cell_rect(it.x, it.y);
        let rect = Rect::from_min_size(Pos2::new(x, y), vec2(t, t));
        let hovered = st.hover == Some(i) || st.dragging == Some(i);
        let dragging = st.dragging == Some(i);
        if hovered {
            let r = if dragging { Rect::from_min_size(Pos2::new(x-2.0, y-2.0), vec2(t+4.0, t+4.0)) } else { rect };
            p.rect_filled(r, 4.0, Color32::from_rgba_premultiplied(255,255,255,28));
            p.rect_stroke(r, 4.0, Stroke::new(1.0, Color32::from_rgba_premultiplied(255,255,255,60)), StrokeKind::Inside);
        }
        let icon_side = cfg.desktop.icon.max(16) as f32;
        let center = Pos2::new(x + t/2.0, y + 8.0 + icon_side/2.0);
        if !icon(ui, icons, &it.icon, center, icon_side, scale) {
            // Fallback: quadrato con iniziale.
            p.rect_filled(Rect::from_center_size(center, vec2(icon_side, icon_side)), 4.0, col(pal.button_open));
            let ch = it.name.chars().next().unwrap_or('?').to_string();
            p.text(center, Align2::CENTER_CENTER, ch, FontId::new(22.0, egui::FontFamily::Proportional), col(pal.text));
        }
        if it.is_link {
            // Freccetta in basso a sinistra, come su Windows.
            let ax = x + 6.0; let ay = y + 8.0 + icon_side - 14.0;
            let pts = vec![Pos2::new(ax, ay+12.0), Pos2::new(ax+12.0, ay+12.0), Pos2::new(ax+12.0, ay)];
            p.add(egui::Shape::convex_polygon(pts, Color32::WHITE, Stroke::new(1.0, Color32::BLACK)));
            p.line_segment([Pos2::new(ax+2.0, ay+10.0), Pos2::new(ax+10.0, ay+2.0)], Stroke::new(2.0, Color32::BLACK));
        }
        // Etichetta sotto l'icona, su due righe al massimo, con ombra.
        let label = it.name.clone();
        let ty = y + 8.0 + icon_side + 4.0;
        let max_w = t - 6.0;
        let galley = p.layout_no_wrap(label.clone(), font.clone(), Color32::WHITE);
        let text = if galley.size().x > max_w {
            // Tronca con ellissi: stima in un colpo solo, poi al massimo 2 ritocchi.
            // Prima si faceva un layout per ogni carattere tolto, ad ogni frame: in VM era quello che inchiodava il drag.
            let n = label.chars().count();
            let mut keep = ((n as f32 * max_w / galley.size().x).floor() as usize).saturating_sub(1);
            let mut s: String = label.chars().take(keep).collect();
            // Ritocchi: al massimo 2 layout in piu`, non n.
            for _ in 0..2 {
                if p.layout_no_wrap(format!("{s}…"), font.clone(), Color32::WHITE).size().x <= max_w { break; }
                s.pop(); keep = keep.saturating_sub(1);
            }
            format!("{s}…")
        } else { label };
        let g2 = p.layout_no_wrap(text, font.clone(), Color32::WHITE);
        let tx = x + (t - g2.size().x)/2.0;
        // Colore etichetta adattivo: si calcola dallo sfondo vero sotto l'etichetta
        // (immagine o wallpaper_color), non dal [colors] text che e` per menu/pannello.
        let (fg, shadow) = wallpaper.label_colors(cfg, x, ty, t, 16.0, st.width, st.height);
        p.text(Pos2::new(tx+1.0, ty+1.0), Align2::LEFT_TOP, g2.text(), font.clone(), shadow);
        p.text(Pos2::new(tx, ty), Align2::LEFT_TOP, g2.text(), font.clone(), fg);
        let _ = small;
    }
    // Menu contestuale: Apri / Apri come amministratore / Proprieta` / Chiudi.
    if let Some((idx, mx, my)) = st.ctx {
        let (rx, ry, rw, rh) = st.ctx_rect(mx, my);
        let r = Rect::from_min_size(Pos2::new(rx, ry), vec2(rw, rh));
        p.rect_filled(r, 4.0, col(pal.menu_bg));
        p.rect_stroke(r, 4.0, Stroke::new(1.0, col(pal.button_hover)), StrokeKind::Inside);
        let labels = ["Apri", "Apri come amministratore", "Proprietà…", "Chiudi"];
        for (i, lab) in labels.iter().enumerate() {
            let yy = ry + i as f32 * 28.0;
            let hovered = st.pointer.map(|(px,py)| px>=rx && px<rx+rw && py>=yy && py<yy+28.0).unwrap_or(false);
            if hovered { p.rect_filled(Rect::from_min_size(Pos2::new(rx+2.0, yy+2.0), vec2(rw-4.0, 24.0)), 2.0, col(pal.button_hover)); }
            p.text(Pos2::new(rx+10.0, yy+7.0), Align2::LEFT_TOP, *lab, font.clone(), col(pal.text));
        }
        let _ = idx;
    }
    // Finestra Proprieta`: solo lettura (v1).
    if let Some(idx) = st.props {
        if let Some(it) = st.items.get(idx) {
            let (w, h) = (360.0f32, 210.0f32);
            let (rx, ry) = ((st.width - w)/2.0, (st.height - h)/2.0);
            let r = Rect::from_min_size(Pos2::new(rx, ry), vec2(w, h));
            p.rect_filled(Rect::from_min_size(Pos2::new(0.0,0.0), vec2(st.width, st.height)), 0.0, Color32::from_rgba_premultiplied(0,0,0,90));
            p.rect_filled(r, 6.0, col(pal.menu_bg));
            p.rect_stroke(r, 6.0, Stroke::new(1.0, col(pal.button_hover)), StrokeKind::Inside);
            p.text(Pos2::new(rx+14.0, ry+12.0), Align2::LEFT_TOP, "Proprietà", FontId::new(15.0, egui::FontFamily::Proportional), col(pal.text));
            let lines = [
                format!("Nome: {}", it.name),
                format!("Percorso: {}", it.path.display()),
                format!("Tipo: {}", match &it.kind { crate::state::Kind::Desktop{is_link,..} => if *is_link { "Collegamento (.desktop)".to_string() } else { "Lanciatore (.desktop)".to_string() }, crate::state::Kind::File{is_dir} => if *is_dir { "Cartella".to_string() } else { "File".to_string() }, crate::state::Kind::Symlink{..} => "Collegamento simbolico".to_string() }),
                format!("Cella: ({}, {})", it.x, it.y),
            ];
            for (i, l) in lines.iter().enumerate() {
                p.text(Pos2::new(rx+14.0, ry+42.0+i as f32*22.0), Align2::LEFT_TOP, l, font.clone(), col(pal.text));
            }
            p.text(Pos2::new(rx+14.0, ry+h-30.0), Align2::LEFT_TOP, "Clic fuori per chiudere. Taglia/Copia/Incolla: non ancora.", small.clone(), col(pal.text));
        }
    }
}
