//! Disegno del calendario con il painter di egui. Tutto piatto: angoli a 0 px, colori opachi.
//! Posizioni e stato vengono da `State` e dai layout; qui non si decide nulla.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, vec2};
use lumeju_common::{
    config::CalendarConfig,
    i18n::Translator,
    palette::{Palette, Rgb},
};

use crate::cal::Date;
use crate::holidays::Kind;
use crate::icons::IconLoader;
use crate::layout::{mini, Header, YearLayout, PAD, R};
use crate::state::{State, Target, View};

fn col(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

fn rect(r: R) -> Rect {
    Rect::from_min_size(Pos2::new(r.x, r.y), vec2(r.w, r.h))
}

fn text_width(p: &Painter, font: &FontId, s: &str) -> f32 {
    p.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x
}

/// Accorcia con "…" finché sta in `max_w`.
fn fit(p: &Painter, font: &FontId, s: &str, max_w: f32) -> String {
    crate::layout::ellipsize(s, max_w, &|t| text_width(p, font, t))
}

fn month_name(tr: &Translator, m: u32) -> String {
    tr.tr(&format!("calendar-month-{m}"))
}

fn weekday_short(tr: &Translator, wd: u32) -> String {
    tr.tr(&format!("calendar-weekday-short-{wd}"))
}

/// Il giorno della settimana (1-7) della colonna `i`, dato il primo giorno della settimana.
fn column_weekday(first: u32, i: usize) -> u32 {
    ((first - 1 + i as u32) % 7) + 1
}

/// Disegna l'icona `name` centrata in `center`, di lato `side`. False se non esiste nel tema.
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

fn button_box(p: &Painter, r: R, hovered: bool, pal: &Palette) {
    let fill = if hovered { pal.button_hover } else { pal.button_open };
    p.rect_filled(rect(r), 0.0, col(fill));
    p.rect_stroke(rect(r), 0.0, Stroke::new(1.0, col(pal.button_hover)), StrokeKind::Inside);
}

/// Pulsante quadrato con un'icona del tema (si prova ogni nome in ordine); se nessuno c'è, un
/// piccolo calendario disegnato a mano. Al passaggio del mouse compare l'etichetta sotto il pulsante.
#[allow(clippy::too_many_arguments)]
fn icon_button(ui: &egui::Ui, icons: &mut IconLoader, names: &[&str], r: R, hovered: bool, scale: f32, label: &str, pal: &Palette) {
    let p = ui.painter();
    button_box(p, r, hovered, pal);
    let c = rect(r).center();
    let found = names.iter().any(|n| icon(ui, icons, n, c, 22.0, scale, Color32::WHITE));
    if !found {
        let g = Rect::from_center_size(c, vec2(18.0, 16.0));
        let s = Stroke::new(1.5, col(pal.text));
        p.rect_stroke(g, 0.0, s, StrokeKind::Inside);
        p.line_segment([g.left_top() + vec2(0.0, 5.0), g.right_top() + vec2(0.0, 5.0)], s);
        for (dx, dy) in [(4.0, 9.0), (9.0, 9.0), (14.0, 9.0), (4.0, 13.0), (9.0, 13.0)] {
            p.circle_filled(g.left_top() + vec2(dx, dy), 1.0, col(pal.text));
        }
    }
    if hovered {
        let font = FontId::proportional(12.0);
        let w = text_width(p, &font, label) + 12.0;
        let tip = Rect::from_min_size(Pos2::new(r.right() - w, r.bottom() + 4.0), vec2(w, 22.0));
        p.rect_filled(tip, 0.0, col(pal.button_open));
        p.rect_stroke(tip, 0.0, Stroke::new(1.0, col(pal.button_hover)), StrokeKind::Inside);
        p.text(tip.center(), Align2::CENTER_CENTER, label, font, col(pal.text));
    }
}

/// Freccia `<` o `>` in un pulsante.
fn arrow_button(p: &Painter, r: R, hovered: bool, right: bool, pal: &Palette) {
    button_box(p, r, hovered, pal);
    let c = rect(r).center();
    let s = Stroke::new(1.8, col(pal.text));
    let k = if right { 1.0 } else { -1.0 };
    p.line_segment([c + vec2(-3.0 * k, -6.0), c + vec2(3.0 * k, 0.0)], s);
    p.line_segment([c + vec2(3.0 * k, 0.0), c + vec2(-3.0 * k, 6.0)], s);
}

fn text_button(p: &Painter, r: R, hovered: bool, label: &str, pal: &Palette) {
    button_box(p, r, hovered, pal);
    p.text(rect(r).center(), Align2::CENTER_CENTER, label, FontId::proportional(14.0), col(pal.text));
}

fn draw_header(p: &Painter, st: &State, tr: &Translator, hd: &Header, w: f32, pal: &Palette) {
    let (h, m, s) = st.time;
    p.text(
        Pos2::new(hd.clock.x, hd.clock.y + hd.clock.h / 2.0),
        Align2::LEFT_CENTER,
        format!("{h:02}:{m:02}:{s:02}"),
        FontId::monospace(44.0),
        col(pal.text),
    );
    let t = st.today;
    let (weekday, day, month, year) =
        (tr.tr(&format!("calendar-weekday-{}", t.weekday())), t.d.to_string(), month_name(tr, t.m), t.y.to_string());
    let date = tr.tr_strs(
        "calendar-date-long",
        &[("weekday", weekday.as_str()), ("day", day.as_str()), ("month", month.as_str()), ("year", year.as_str())],
    );
    p.text(
        Pos2::new(hd.date.x, hd.date.y + hd.date.h / 2.0),
        Align2::LEFT_CENTER,
        date,
        FontId::proportional(15.0),
        col(pal.text).gamma_multiply(0.7),
    );
    // pulsante di chiusura: una X
    let hovered = st.hover == Some(Target::Close);
    button_box(p, hd.close, hovered, pal);
    let c = rect(hd.close).center();
    let s = Stroke::new(1.8, col(pal.text));
    p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
    p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], s);
    p.line_segment([Pos2::new(PAD, hd.sep), Pos2::new(w - PAD, hd.sep)], Stroke::new(1.0, col(pal.button_hover)));
}

/// Come appare un giorno.
struct DayLook {
    in_month: bool,
    today: bool,
    selected: bool,
    hover: bool,
    sunday: bool,
    national: bool,
    observance: bool,
}

/// Un giorno in `r`. Oggi: quadrato pieno con il colore d'accento. Festività: numero rosso,
/// sfondo rosato e barretta rossa. Ricorrenza non festiva: numero normale, sfondo giallino e
/// barretta ambra. Il giorno selezionato ha un bordo. I giorni dei mesi vicini sono grigi.
fn draw_day(p: &Painter, r: R, label: &str, k: &DayLook, font: &FontId, pal: &Palette) {
    let cell = rect(r).shrink(1.5);
    let special = k.in_month && (k.national || k.observance);
    if k.today {
        p.rect_filled(cell, 0.0, col(pal.accent));
    } else if special {
        p.rect_filled(cell, 0.0, col(if k.national { pal.holiday_bg } else { pal.observance_bg }));
    } else if k.hover {
        p.rect_filled(cell, 0.0, col(pal.button_hover));
    }
    if k.hover && !k.today && special {
        p.rect_stroke(cell, 0.0, Stroke::new(1.0, col(pal.button_hover)), StrokeKind::Inside);
    }
    if k.selected && !k.today {
        p.rect_stroke(cell, 0.0, Stroke::new(1.5, col(pal.accent)), StrokeKind::Inside);
    }
    let color = if !k.in_month {
        col(pal.disabled_text)
    } else if k.today {
        Color32::WHITE
    } else if k.national || k.sunday {
        col(pal.holiday)
    } else {
        col(pal.text)
    };
    p.text(cell.center(), Align2::CENTER_CENTER, label, font.clone(), color);
    if special {
        let bar = if k.today {
            Color32::WHITE
        } else if k.national {
            col(pal.holiday)
        } else {
            col(pal.observance)
        };
        let bw = (cell.width() * 0.5).min(18.0);
        let by = cell.bottom() - 3.0;
        p.rect_filled(Rect::from_min_max(Pos2::new(cell.center().x - bw / 2.0, by - 1.0), Pos2::new(cell.center().x + bw / 2.0, by + 1.0)), 0.0, bar);
    }
}

fn look(st: &State, d: Date, in_month: bool, hover: bool) -> DayLook {
    let sp = st.specials(d);
    DayLook {
        in_month,
        today: d == st.today,
        selected: d == st.selected,
        hover,
        sunday: d.weekday() == 7,
        national: sp.iter().any(|h| h.kind == Kind::National),
        observance: sp.iter().any(|h| h.kind == Kind::Observance),
    }
}

fn kind_color(k: Kind, pal: &Palette) -> Color32 {
    match k {
        Kind::National => col(pal.holiday),
        Kind::Observance => col(pal.observance),
    }
}

fn draw_month_view(ui: &egui::Ui, st: &State, cfg: &CalendarConfig, tr: &Translator, icons: &mut IconLoader, scale: f32) {
    let p = ui.painter();
    let pal = &cfg.colors;
    let l = &st.month_lay;
    let (w, _) = l.size;
    draw_header(p, st, tr, &l.header, w, pal);

    // riga di navigazione
    let title_font = FontId::proportional(20.0);
    let title = format!("{} {}", month_name(tr, st.month), st.year);
    let title = fit(p, &title_font, &title, l.title.w);
    p.text(Pos2::new(l.title.x, l.title.y + l.title.h / 2.0), Align2::LEFT_CENTER, title, title_font, col(pal.text));
    arrow_button(p, l.prev, st.hover == Some(Target::Prev), false, pal);
    arrow_button(p, l.next, st.hover == Some(Target::Next), true, pal);
    icon_button(
        ui,
        icons,
        &[cfg.calendar.icon_year.as_str(), "view-calendar-list", "view-calendar"],
        l.toggle,
        st.hover == Some(Target::Toggle),
        scale,
        &tr.tr("calendar-show-year"),
        pal,
    );
    p.line_segment([Pos2::new(PAD, l.sep_nav), Pos2::new(w - PAD, l.sep_nav)], Stroke::new(1.0, col(pal.button_hover)));

    // sigle dei giorni
    let wd_font = FontId::proportional(13.0);
    for i in 0..7 {
        let c = l.mini.cells[i];
        p.text(
            Pos2::new(c.x + c.w / 2.0, l.mini.weekdays.y + l.mini.weekdays.h / 2.0),
            Align2::CENTER_CENTER,
            weekday_short(tr, column_weekday(st.first_weekday, i)),
            wd_font.clone(),
            col(pal.disabled_text),
        );
    }
    // giorni
    let day_font = FontId::proportional(18.0);
    for (i, d) in st.grid().iter().enumerate() {
        let in_month = (d.y, d.m) == (st.year, st.month);
        let k = look(st, *d, in_month, st.hover == Some(Target::Day(i)));
        draw_day(p, l.mini.cells[i], &d.d.to_string(), &k, &day_font, pal);
    }

    // piede: le ricorrenze del giorno selezionato, e "Oggi"
    p.line_segment([Pos2::new(PAD, l.sep_foot), Pos2::new(w - PAD, l.sep_foot)], Stroke::new(1.0, col(pal.button_hover)));
    let font = FontId::proportional(15.0);
    let mut x = l.footer_text.x;
    let cy = l.footer_text.y + l.footer_text.h / 2.0;
    for h in st.specials(st.selected) {
        let room = l.footer_text.right() - x;
        if room < 40.0 {
            break;
        }
        p.circle_filled(Pos2::new(x + 4.0, cy), 3.0, kind_color(h.kind, pal));
        let name = fit(p, &font, &h.name, room - 14.0);
        let tw = text_width(p, &font, &name);
        p.text(Pos2::new(x + 14.0, cy), Align2::LEFT_CENTER, name, font.clone(), col(pal.text));
        x += 14.0 + tw + 14.0;
    }
    text_button(p, l.today, st.hover == Some(Target::TodayBtn), &tr.tr("calendar-today"), pal);
}

/// L'anno nella riga di navigazione: testo che si evidenzia al passaggio del mouse; dopo un clic
/// (o digitando una cifra) diventa un campo con il cursore. Con il campo vuoto l'anno attuale
/// resta visibile, in grigio, e la prima cifra lo sostituisce.
fn draw_year_title(p: &Painter, st: &State, pal: &Palette) {
    let r = rect(st.year_lay.title);
    let font = FontId::proportional(24.0);
    let center = r.center();
    match &st.editing {
        Some(buf) => {
            p.rect_filled(r, 0.0, col(pal.button_open));
            p.rect_stroke(r, 0.0, Stroke::new(1.0, col(pal.accent)), StrokeKind::Inside);
            let caret = |x: f32| {
                p.line_segment([Pos2::new(x, r.top() + 7.0), Pos2::new(x, r.bottom() - 7.0)], Stroke::new(1.5, col(pal.text)));
            };
            if buf.is_empty() {
                let year = st.year.to_string();
                let tw = text_width(p, &font, &year);
                p.text(center, Align2::CENTER_CENTER, year, font, col(pal.disabled_text));
                caret(center.x - tw / 2.0 - 2.0);
            } else {
                let tw = text_width(p, &font, buf);
                p.text(center, Align2::CENTER_CENTER, buf, font, col(pal.text));
                caret(center.x + tw / 2.0 + 2.0);
            }
        }
        None => {
            if st.hover == Some(Target::YearTitle) {
                p.rect_filled(r, 0.0, col(pal.button_hover));
            }
            p.text(center, Align2::CENTER_CENTER, st.year.to_string(), font, col(pal.text));
        }
    }
}

fn draw_year_view(ui: &egui::Ui, st: &State, cfg: &CalendarConfig, tr: &Translator, icons: &mut IconLoader, scale: f32) {
    let p = ui.painter();
    let pal = &cfg.colors;
    let l: &YearLayout = &st.year_lay;
    let (w, _) = l.size;
    draw_header(p, st, tr, &l.header, w, pal);

    // riga di navigazione: < 2026 >  [icona mese]
    arrow_button(p, l.prev, st.hover == Some(Target::Prev), false, pal);
    draw_year_title(p, st, pal);
    arrow_button(p, l.next, st.hover == Some(Target::Next), true, pal);
    icon_button(
        ui,
        icons,
        &[cfg.calendar.icon_month.as_str(), "view-calendar-day", "view-calendar"],
        l.toggle,
        st.hover == Some(Target::Toggle),
        scale,
        &tr.tr("calendar-show-month"),
        pal,
    );
    p.line_segment([Pos2::new(PAD, l.sep_nav), Pos2::new(w - PAD, l.sep_nav)], Stroke::new(1.0, col(pal.button_hover)));

    // i dodici mesi
    for (i, cell) in l.months.iter().enumerate() {
        let m = i as u32 + 1;
        let mn = mini(*cell);
        if st.hover == Some(Target::Month(m)) {
            p.rect_filled(rect(*cell), 0.0, col(pal.button_open));
        }
        let current = (st.today.y, st.today.m) == (st.year, m);
        let tfont = FontId::proportional((mn.title.h * 0.72).clamp(11.0, 20.0));
        p.text(
            rect(mn.title).center(),
            Align2::CENTER_CENTER,
            month_name(tr, m),
            tfont,
            if current { col(pal.accent) } else { col(pal.text) },
        );
        let wfont = FontId::proportional((mn.weekdays.h * 0.8).clamp(8.0, 13.0));
        for c in 0..7 {
            let initial: String = weekday_short(tr, column_weekday(st.first_weekday, c)).chars().take(1).collect();
            let cc = mn.cells[c];
            p.text(Pos2::new(cc.x + cc.w / 2.0, mn.weekdays.y + mn.weekdays.h / 2.0), Align2::CENTER_CENTER, initial, wfont.clone(), col(pal.disabled_text));
        }
        let dfont = FontId::proportional((mn.cells[0].w * 0.5).min(mn.cells[0].h * 0.72).clamp(8.0, 18.0));
        for (i, d) in crate::cal::month_grid(st.year, m, st.first_weekday).iter().enumerate() {
            if d.m != m {
                continue;
            }
            let k = look(st, *d, true, false);
            // nell'annuale la selezione si vede solo nel mese aperto: qui basta oggi e le ricorrenze
            let k = DayLook { selected: false, ..k };
            draw_day(p, mn.cells[i], &d.d.to_string(), &k, &dfont, pal);
        }
    }

    // piede: elenco delle festività dell'anno
    p.line_segment([Pos2::new(PAD, l.sep_foot), Pos2::new(w - PAD, l.sep_foot)], Stroke::new(1.0, col(pal.button_hover)));
    let ft = l.footer_text;
    p.text(
        Pos2::new(ft.x, ft.y + YearLayout::title_h() / 2.0),
        Align2::LEFT_CENTER,
        tr.tr_strs("calendar-holidays-title", &[("year", st.year.to_string().as_str())]),
        FontId::proportional(15.0),
        col(pal.text),
    );
    let font = FontId::proportional(13.0);
    let sep = " • ";
    let sep_w = text_width(p, &font, sep);
    let (mut x, mut y) = (ft.x, ft.y + YearLayout::title_h());
    let mut first_on_line = true;
    let items = st.year_specials();
    for h in items.iter() {
        let (day, month) = (h.date.d.to_string(), tr.tr(&format!("calendar-month-short-{}", h.date.m)));
        let label = format!("{}:", tr.tr_strs("calendar-day-month", &[("day", day.as_str()), ("month", month.as_str())]));
        let (lw, nw) = (text_width(p, &font, &label), text_width(p, &font, &h.name));
        let item_w = lw + 4.0 + nw + if first_on_line { 0.0 } else { sep_w };
        if !first_on_line && x + item_w > ft.right() {
            x = ft.x;
            y += YearLayout::line_h();
            first_on_line = true;
        }
        if y + YearLayout::line_h() > ft.bottom() + 0.5 {
            // non c'è più posto (la stima delle righe era corta): si chiude con "…"
            p.text(Pos2::new(x, y), Align2::LEFT_TOP, "…", font.clone(), col(pal.disabled_text));
            break;
        }
        if !first_on_line {
            p.text(Pos2::new(x, y), Align2::LEFT_TOP, sep, font.clone(), col(pal.disabled_text));
            x += sep_w;
        }
        p.text(Pos2::new(x, y), Align2::LEFT_TOP, &label, font.clone(), kind_color(h.kind, pal));
        p.text(Pos2::new(x + lw + 4.0, y), Align2::LEFT_TOP, &h.name, font.clone(), col(pal.text));
        x += lw + 4.0 + nw;
        first_on_line = false;
    }
    text_button(p, l.today, st.hover == Some(Target::TodayBtn), &tr.tr("calendar-today"), pal);
}

pub fn draw(ui: &mut egui::Ui, st: &State, cfg: &CalendarConfig, tr: &Translator, icons: &mut IconLoader, scale: f32) {
    match st.view {
        View::Month => draw_month_view(ui, st, cfg, tr, icons, scale),
        View::Year => draw_year_view(ui, st, cfg, tr, icons, scale),
    }
    let (w, h) = match st.view {
        View::Month => st.month_lay.size,
        View::Year => st.year_lay.size,
    };
    ui.painter().rect_stroke(
        Rect::from_min_size(Pos2::ZERO, vec2(w, h)),
        0.0,
        Stroke::new(1.0, col(cfg.colors.button_hover)),
        StrokeKind::Inside,
    );
}
