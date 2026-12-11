//! Disegno del menu con il painter di egui. Tutto piatto: angoli a 0 px, colori opachi.
//! Lo stato e le posizioni vengono da `State` e `Layout`; qui non si decide nulla.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, vec2};
use lumeju_common::{config::MenuConfig, i18n::Translator, palette::Rgb};

use crate::icons::IconLoader;
use crate::layout::{ellipsize, fit_lines, PAD, ROW_H, R};
use crate::state::{CtxItem, DragFrom, Row, State, Target, CTX_ITEM_H, CTX_W};

/// Intestazione: nome dell'utente e (se c'è) il file della sua foto.
pub struct UserView {
    pub name: String,
    pub avatar: Option<String>,
}

fn col(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

fn rect(r: R) -> Rect {
    Rect::from_min_size(Pos2::new(r.x, r.y), vec2(r.w, r.h))
}

/// Disegna l'icona `name` centrata in `center`, di lato `side`. False se non esiste.
fn icon(ui: &egui::Ui, icons: &mut IconLoader, name: &str, center: Pos2, side: f32, scale: f32, tint: Color32) -> bool {
    if name.is_empty() {
        return false;
    }
    let px = (side * scale).round().max(1.0) as u32;
    match icons.texture(ui.ctx(), name, px) {
        Some(tex) => {
            ui.painter().image(
                tex.id(),
                Rect::from_center_size(center, vec2(side, side)),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                tint,
            );
            true
        }
        None => false,
    }
}

/// Quadrato con l'iniziale, quando l'icona manca.
fn placeholder(p: &egui::Painter, center: Pos2, side: f32, label: &str, bg: Color32, fg: Color32) {
    p.rect_filled(Rect::from_center_size(center, vec2(side, side)), 0.0, bg);
    let initial = label.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    p.text(center, Align2::CENTER_CENTER, initial, FontId::proportional(side * 0.55), fg);
}

fn text_width(p: &egui::Painter, font: &FontId, s: &str) -> f32 {
    p.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x
}

fn ctx_label(tr: &Translator, item: CtxItem) -> String {
    tr.tr(match item {
        CtxItem::Launch => "menu-ctx-launch",
        CtxItem::AddFavorite => "menu-ctx-add-favorite",
        CtxItem::RemoveFavorite => "menu-ctx-remove-favorite",
        CtxItem::AddToPanel => "menu-ctx-add-panel",
        CtxItem::AddToDesktop => "menu-ctx-add-desktop",
    })
}

pub fn draw(ui: &mut egui::Ui, st: &State, cfg: &MenuConfig, tr: &Translator, icons: &mut IconLoader, user: &UserView, scale: f32) {
    let pal = &cfg.colors;
    let p = ui.painter().clone();
    let lay = &st.lay;
    let (w, h) = lay.size;
    let dragging = st.drag.as_ref().is_some_and(|d| d.active);

    // ---- intestazione ----
    {
        let r = lay.header;
        let side = r.h;
        let c = Pos2::new(r.x + side / 2.0, r.y + side / 2.0);
        let drawn = match &user.avatar {
            Some(path) => match icons.avatar(ui.ctx(), path, (side * scale).round() as u32) {
                Some(tex) => {
                    p.image(tex.id(), Rect::from_center_size(c, vec2(side, side)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    true
                }
                None => false,
            },
            None => false,
        };
        if !drawn {
            placeholder(&p, c, side, &user.name, col(pal.button_hover), col(pal.text));
        }
        let name_font = FontId::proportional(16.0);
        let name = ellipsize(&user.name, r.w - side - 12.0, &|s| text_width(&p, &name_font, s));
        p.text(Pos2::new(r.x + side + 12.0, r.y + r.h / 2.0), Align2::LEFT_CENTER, name, name_font, col(pal.text));
    }

    // ---- separatore tra le colonne ----
    p.line_segment([Pos2::new(lay.separator_x, PAD), Pos2::new(lay.separator_x, h - PAD)], Stroke::new(1.0, col(pal.button_hover)));

    // ---- colonna di sinistra: albero o risultati ----
    {
        let list = rect(lay.list);
        let lp = p.with_clip_rect(list);
        let rows = st.rows();
        let font = FontId::proportional(13.0);
        if rows.is_empty() && st.searching() {
            lp.text(Pos2::new(list.left() + 10.0, list.top() + ROW_H / 2.0), Align2::LEFT_CENTER, tr.tr("menu-no-results"), font.clone(), col(pal.disabled_text));
        }
        let first = (st.scroll / ROW_H).floor().max(0.0) as usize;
        let last = ((st.scroll + lay.list.h) / ROW_H).ceil() as usize;
        for (i, row) in rows.iter().enumerate().take(last.min(rows.len())).skip(first) {
            let y = list.top() + i as f32 * ROW_H - st.scroll;
            let rr = Rect::from_min_size(Pos2::new(list.left(), y), vec2(list.width(), ROW_H));
            let hovered = st.hover == Some(Target::Row(i)) && !dragging;
            let selected = st.searching() && st.selected == i;
            if hovered || selected {
                lp.rect_filled(rr, 0.0, col(pal.button_hover));
            }
            if selected {
                lp.rect_filled(Rect::from_min_size(rr.min, vec2(3.0, ROW_H)), 0.0, col(pal.accent));
            }
            let x0 = rr.left() + 8.0 + st.indent(*row);
            let cy = rr.center().y;
            match *row {
                Row::Category(c) => {
                    // freccia: > chiusa, v aperta
                    let open = st.expanded.contains(&c);
                    let a = Pos2::new(x0 + 5.0, cy);
                    let s = Stroke::new(1.5, col(pal.text));
                    if open {
                        lp.line_segment([a + vec2(-4.0, -2.0), a + vec2(0.0, 2.0)], s);
                        lp.line_segment([a + vec2(0.0, 2.0), a + vec2(4.0, -2.0)], s);
                    } else {
                        lp.line_segment([a + vec2(-2.0, -4.0), a + vec2(2.0, 0.0)], s);
                        lp.line_segment([a + vec2(2.0, 0.0), a + vec2(-2.0, 4.0)], s);
                    }
                    let ic = Pos2::new(x0 + 22.0 + 10.0, cy);
                    if !icon(ui, icons, c.icon(), ic, 20.0, scale, Color32::WHITE) {
                        icon(ui, icons, "folder", ic, 20.0, scale, Color32::WHITE);
                    }
                    lp.text(Pos2::new(x0 + 22.0 + 28.0, cy), Align2::LEFT_CENTER, tr.tr(&format!("menu-cat-{}", c.id())), font.clone(), col(pal.text));
                }
                Row::App(a) => {
                    let e = &st.apps[a].entry;
                    let ic = Pos2::new(x0 + 10.0, cy);
                    if !icon(ui, icons, &e.icon, ic, 20.0, scale, Color32::WHITE) {
                        placeholder(&lp, ic, 20.0, &e.name, col(pal.button_open), col(pal.text));
                    }
                    let tx = x0 + 28.0;
                    let name = ellipsize(&e.name, rr.right() - tx - 10.0, &|s| text_width(&p, &font, s));
                    lp.text(Pos2::new(tx, cy), Align2::LEFT_CENTER, name, font.clone(), col(pal.text));
                }
            }
        }
        // barra di scorrimento sottile
        let total = rows.len() as f32 * ROW_H;
        if total > lay.list.h {
            let bar_h = (lay.list.h * lay.list.h / total).max(24.0);
            let top = list.top() + (lay.list.h - bar_h) * (st.scroll / (total - lay.list.h));
            lp.rect_filled(Rect::from_min_size(Pos2::new(list.right() - 3.0, top), vec2(3.0, bar_h)), 0.0, col(pal.button_hover));
        }
    }

    // ---- campo di ricerca ----
    {
        let r = rect(lay.search);
        p.rect_filled(r, 0.0, col(pal.button_open));
        let border = if st.query.is_empty() { pal.button_hover } else { pal.accent };
        p.rect_stroke(r, 0.0, Stroke::new(1.0, col(border)), StrokeKind::Inside);
        let font = FontId::proportional(14.0);
        let cp = p.with_clip_rect(r.shrink(1.0));
        if st.query.is_empty() {
            cp.text(Pos2::new(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, tr.tr("menu-search-placeholder"), font, col(pal.disabled_text));
            // la ricerca ha sempre il focus: il cursore resta visibile anche a campo vuoto
            let cx = r.left() + 8.0;
            cp.line_segment([Pos2::new(cx, r.top() + 8.0), Pos2::new(cx, r.bottom() - 8.0)], Stroke::new(1.0, col(pal.text)));
        } else {
            let tw = text_width(&p, &font, &st.query);
            let avail = r.width() - 24.0;
            let x = r.left() + 10.0 - (tw - avail).max(0.0);
            cp.text(Pos2::new(x, r.center().y), Align2::LEFT_CENTER, &st.query, font, col(pal.text));
            let cx = x + tw + 1.0;
            cp.line_segment([Pos2::new(cx, r.top() + 8.0), Pos2::new(cx, r.bottom() - 8.0)], Stroke::new(1.0, col(pal.text)));
        }
    }

    // ---- griglia dei preferiti ----
    let tile = lay.cells.first().map_or(0.0, |c| c.w);
    let icon_side = (cfg.grid.icon as f32).min((tile - 42.0).max(16.0));
    let label_font = FontId::proportional(12.0);
    for y in 0..lay.rows {
        for x in 0..lay.cols {
            let Some(cr) = lay.cell(x, y) else { continue };
            let r = rect(cr);
            let over = st.hover == Some(Target::Cell(x, y));
            let fav = st.fav_at(x, y);
            let Some((f, entry)) = fav else {
                // cella vuota: si vede solo mentre si trascina
                if dragging {
                    p.rect_stroke(r, 0.0, Stroke::new(1.0, col(pal.button_hover)), StrokeKind::Inside);
                }
                if dragging && over {
                    p.rect_stroke(r, 0.0, Stroke::new(2.0, col(pal.accent)), StrokeKind::Inside);
                }
                continue;
            };
            let available = entry.is_some_and(|e| e.runnable());
            let being_dragged = st.drag.as_ref().is_some_and(|d| d.active && d.from == DragFrom::Cell(x, y));
            let (bg, fg) = if !available {
                (pal.disabled_bg, pal.disabled_text)
            } else if over && !dragging {
                (pal.button_hover, pal.text)
            } else {
                (pal.button_open, pal.text)
            };
            let (bg, fg) = (col(bg), col(fg));
            let (bg, fg) = if being_dragged { (bg.gamma_multiply(0.5), fg.gamma_multiply(0.5)) } else { (bg, fg) };
            p.rect_filled(r, 0.0, bg);
            let label = match entry {
                Some(e) => e.name.clone(),
                None => std::path::Path::new(&f.link).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            };
            let ic = Pos2::new(r.center().x, r.top() + 8.0 + icon_side / 2.0);
            let tint = if !available { Color32::from_gray(90) } else if being_dragged { Color32::WHITE.gamma_multiply(0.5) } else { Color32::WHITE };
            let iname = entry.map(|e| e.icon.as_str()).unwrap_or("");
            if !icon(ui, icons, iname, ic, icon_side, scale, tint) {
                placeholder(&p, ic, icon_side, &label, col(pal.button_hover), fg);
            }
            // etichetta: al massimo due righe, in fondo al quadratino
            let lines = fit_lines(&label, r.width() - 8.0, 2, &|s| text_width(&p, &label_font, s));
            let line_h = 14.0;
            let block_top = r.bottom() - 6.0 - 2.0 * line_h;
            let off = (2 - lines.len()) as f32 * line_h / 2.0;
            for (i, l) in lines.iter().enumerate() {
                p.text(Pos2::new(r.center().x, block_top + off + i as f32 * line_h), Align2::CENTER_TOP, l, label_font.clone(), fg);
            }
            if dragging && over {
                p.rect_stroke(r, 0.0, Stroke::new(2.0, col(pal.accent)), StrokeKind::Inside);
            }
        }
    }

    // ---- icona che segue il mouse durante il trascinamento ----
    if let Some(d) = st.drag.as_ref().filter(|d| d.active) {
        let c = Pos2::new(d.pos.0, d.pos.1);
        if !icon(ui, icons, &d.icon, c, 32.0, scale, Color32::WHITE.gamma_multiply(0.85)) {
            placeholder(&p, c, 32.0, &d.link, col(pal.button_hover), col(pal.text));
        }
    }

    // ---- menu contestuale ----
    if let Some(c) = &st.ctx {
        let r = Rect::from_min_size(Pos2::new(c.x, c.y), vec2(CTX_W, c.height()));
        p.rect_filled(r, 0.0, col(pal.button_open));
        p.rect_stroke(r, 0.0, Stroke::new(1.0, col(pal.button_hover)), StrokeKind::Inside);
        for (i, item) in c.items.iter().enumerate() {
            let ir = Rect::from_min_size(Pos2::new(c.x + 4.0, c.y + 4.0 + i as f32 * CTX_ITEM_H), vec2(CTX_W - 8.0, CTX_ITEM_H));
            if c.hover == Some(i) {
                p.rect_filled(ir, 0.0, col(pal.button_hover));
            }
            p.text(Pos2::new(ir.left() + 8.0, ir.center().y), Align2::LEFT_CENTER, ctx_label(tr, *item), FontId::proportional(13.0), col(pal.text));
        }
    }

    // ---- bordo di tutto il menu ----
    p.rect_stroke(Rect::from_min_size(Pos2::ZERO, vec2(w, h)), 0.0, Stroke::new(1.0, col(pal.button_hover)), StrokeKind::Inside);
}
