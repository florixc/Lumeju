//! Geometria delle due viste (solo std, pixel logici): mensile a misura fissa, annuale fluida
//! (il numero di colonne di mesi si sceglie in base allo spazio, come una pagina web).

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> R {
        R { x, y, w: w.max(0.0), h: h.max(0.0) }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
}

pub const PAD: f32 = 16.0;
pub const BTN: f32 = 36.0;
pub const TODAY_W: f32 = 84.0;
const CLOCK_H: f32 = 56.0;
const DATE_H: f32 = 24.0;
const NAV_H: f32 = 36.0;
const WEEKDAY_H: f32 = 24.0;
/// Altezza naturale di una riga della vista mensile.
const ROW_H: f32 = 40.0;
const FOOT_H: f32 = 36.0;
const LINE_H: f32 = 18.0;
const FOOT_TITLE_H: f32 = 24.0;

/// Accorcia `text` con "…" finché sta in `max_w`. `measure` dà la larghezza di una stringa.
pub fn ellipsize(text: &str, max_w: f32, measure: &dyn Fn(&str) -> f32) -> String {
    if measure(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    // il più lungo prefisso che, con "…", sta nella larghezza (ricerca binaria)
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cand: String = chars[..mid].iter().collect::<String>().trim_end().to_string() + "…";
        if measure(&cand) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>().trim_end().to_string() + "…"
}

/// Intestazione comune: orologio, data, pulsante di chiusura, linea di separazione.
#[derive(Clone, Debug, Default)]
pub struct Header {
    pub clock: R,
    pub date: R,
    pub close: R,
    pub sep: f32,
}

impl Header {
    fn new(w: f32) -> Header {
        Header {
            clock: R::new(PAD, PAD, w - 2.0 * PAD - BTN - 8.0, CLOCK_H),
            date: R::new(PAD, PAD + CLOCK_H, w - 2.0 * PAD, DATE_H),
            close: R::new(w - PAD - BTN, PAD, BTN, BTN),
            sep: PAD + CLOCK_H + DATE_H + 8.0,
        }
    }
    fn bottom(&self) -> f32 {
        self.sep + 1.0
    }
}

/// Un mese disegnato in un riquadro: titolo, sigle dei giorni, 6 righe da 7 giorni.
#[derive(Clone, Debug, Default)]
pub struct Mini {
    pub title: R,
    /// Riga delle sigle: la colonna `i` è larga come le celle sotto.
    pub weekdays: R,
    /// 42 celle, per righe.
    pub cells: Vec<R>,
}

pub fn mini(cell: R) -> Mini {
    let title_h = (cell.h * 0.14).clamp(16.0, 26.0);
    let wd_h = (cell.h * 0.11).clamp(12.0, 20.0);
    let row_h = ((cell.h - title_h - wd_h) / 6.0).max(1.0);
    let col_w = cell.w / 7.0;
    let y0 = cell.y + title_h + wd_h;
    let cells = (0..42)
        .map(|i| R::new(cell.x + (i % 7) as f32 * col_w, y0 + (i / 7) as f32 * row_h, col_w, row_h))
        .collect();
    Mini { title: R::new(cell.x, cell.y, cell.w, title_h), weekdays: R::new(cell.x, cell.y + title_h, cell.w, wd_h), cells }
}

#[derive(Clone, Debug, Default)]
pub struct MonthLayout {
    pub size: (f32, f32),
    pub header: Header,
    pub title: R,
    pub prev: R,
    pub next: R,
    /// Pulsante (quadrato, con icona) che passa alla vista annuale.
    pub toggle: R,
    pub sep_nav: f32,
    pub mini: Mini,
    pub sep_foot: f32,
    pub footer_text: R,
    pub today: R,
}

impl MonthLayout {
    /// Dimensioni che la vista chiede al compositore, data la larghezza.
    pub fn natural_size(width: u32) -> (u32, u32) {
        let w = width.clamp(300, 800) as f32;
        let hd = Header::new(w);
        let nav_y = hd.bottom() + 8.0;
        let y0 = nav_y + NAV_H + 8.0 + 1.0 + 4.0 + WEEKDAY_H + 4.0;
        let h = y0 + 6.0 * ROW_H + 8.0 + 1.0 + 8.0 + FOOT_H + PAD;
        (w as u32, h.ceil() as u32)
    }

    /// `w`, `h`: dimensioni concesse dal compositore. Se l'altezza è minore le righe si accorciano.
    pub fn new(w: f32, h: f32) -> MonthLayout {
        let header = Header::new(w);
        let nav_y = header.bottom() + 8.0;
        let toggle = R::new(w - PAD - BTN, nav_y, BTN, BTN);
        let next = R::new(toggle.x - 12.0 - BTN, nav_y, BTN, BTN);
        let prev = R::new(next.x - 4.0 - BTN, nav_y, BTN, BTN);
        let title = R::new(PAD, nav_y, prev.x - PAD - 8.0, NAV_H);
        let sep_nav = nav_y + NAV_H + 8.0;
        let wd_y = sep_nav + 1.0 + 4.0;
        let y0 = wd_y + WEEKDAY_H + 4.0;
        let foot_y = h - PAD - FOOT_H;
        let sep_foot = foot_y - 9.0;
        let rows_end = sep_foot - 8.0;
        let row_h = ((rows_end - y0) / 6.0).max(18.0);
        let col_w = (w - 2.0 * PAD) / 7.0;
        let cells = (0..42)
            .map(|i| R::new(PAD + (i % 7) as f32 * col_w, y0 + (i / 7) as f32 * row_h, col_w, row_h))
            .collect();
        MonthLayout {
            size: (w, h),
            header,
            title,
            prev,
            next,
            toggle,
            sep_nav,
            mini: Mini { title: R::default(), weekdays: R::new(PAD, wd_y, w - 2.0 * PAD, WEEKDAY_H), cells },
            sep_foot,
            footer_text: R::new(PAD, foot_y, w - 2.0 * PAD - TODAY_W - 12.0, FOOT_H),
            today: R::new(w - PAD - TODAY_W, foot_y, TODAY_W, FOOT_H),
        }
    }

    pub fn day_at(&self, px: f32, py: f32) -> Option<usize> {
        self.mini.cells.iter().position(|c| c.contains(px, py))
    }
}

#[derive(Clone, Debug, Default)]
pub struct YearLayout {
    pub size: (f32, f32),
    pub header: Header,
    pub prev: R,
    pub title: R,
    pub next: R,
    pub toggle: R,
    pub sep_nav: f32,
    /// I 12 riquadri dei mesi, per righe.
    pub months: Vec<R>,
    pub cols: u32,
    pub sep_foot: f32,
    /// Zona del titolo "Festività" e dell'elenco; l'elenco ha `list_lines` righe.
    pub footer_text: R,
    pub list_lines: usize,
    pub today: R,
}

/// Dimensioni minime di un mese perché sia leggibile (la base su cui si calcola la scala).
const MONTH_MIN_W: f32 = 230.0;
const MONTH_MIN_H: f32 = 170.0;
const GAP_X: f32 = 12.0;
const GAP_Y: f32 = 8.0;

/// Il numero di colonne di mesi (1-6) che dà i caratteri più grandi nello spazio dato.
pub fn best_columns(area_w: f32, area_h: f32) -> u32 {
    let mut best = (1u32, f32::MIN);
    for cols in 1..=6u32 {
        let rows = 12u32.div_ceil(cols);
        let cw = (area_w - (cols - 1) as f32 * GAP_X) / cols as f32;
        let ch = (area_h - (rows - 1) as f32 * GAP_Y) / rows as f32;
        let scale = (cw / MONTH_MIN_W).min(ch / MONTH_MIN_H);
        if scale > best.1 + 1e-4 {
            best = (cols, scale);
        }
    }
    best.0
}

impl YearLayout {
    /// `list_lines`: righe che occuperà l'elenco delle festività (stimate da chi chiama).
    pub fn new(w: f32, h: f32, list_lines: usize) -> YearLayout {
        let header = Header::new(w);
        let nav_y = header.bottom() + 8.0;
        let prev = R::new(PAD, nav_y, BTN, BTN);
        let title = R::new(prev.right() + 4.0, nav_y, 84.0, NAV_H);
        let next = R::new(title.right() + 4.0, nav_y, BTN, BTN);
        let toggle = R::new(w - PAD - BTN, nav_y, BTN, BTN);
        let sep_nav = nav_y + NAV_H + 8.0;
        let list_lines = list_lines.clamp(1, 8);
        let foot_h = (FOOT_TITLE_H + list_lines as f32 * LINE_H).max(FOOT_H);
        let foot_y = h - PAD - foot_h;
        let sep_foot = foot_y - 9.0;
        let (ax, ay) = (PAD, sep_nav + 1.0 + 8.0);
        let (aw, ah) = (w - 2.0 * PAD, (sep_foot - 8.0 - ay).max(60.0));
        let cols = best_columns(aw, ah);
        let rows = 12u32.div_ceil(cols);
        let cw = (aw - (cols - 1) as f32 * GAP_X) / cols as f32;
        let ch = (ah - (rows - 1) as f32 * GAP_Y) / rows as f32;
        let months = (0..12u32)
            .map(|i| R::new(ax + (i % cols) as f32 * (cw + GAP_X), ay + (i / cols) as f32 * (ch + GAP_Y), cw, ch))
            .collect();
        YearLayout {
            size: (w, h),
            header,
            prev,
            title,
            next,
            toggle,
            sep_nav,
            months,
            cols,
            sep_foot,
            footer_text: R::new(PAD, foot_y, w - 2.0 * PAD - TODAY_W - 12.0, foot_h),
            list_lines,
            today: R::new(w - PAD - TODAY_W, h - PAD - FOOT_H, TODAY_W, FOOT_H),
        }
    }

    pub fn month_at(&self, px: f32, py: f32) -> Option<u32> {
        self.months.iter().position(|r| r.contains(px, py)).map(|i| i as u32 + 1)
    }

    /// Altezza di una riga dell'elenco e del titolo (per chi disegna).
    pub const fn line_h() -> f32 {
        LINE_H
    }
    pub const fn title_h() -> f32 {
        FOOT_TITLE_H
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_natural_size_and_layout_agree() {
        let (w, h) = MonthLayout::natural_size(400);
        assert_eq!(w, 400);
        let l = MonthLayout::new(w as f32, h as f32);
        assert_eq!(l.mini.cells.len(), 42);
        // con l'altezza naturale le righe sono alte 40
        assert!((l.mini.cells[0].h - 40.0).abs() < 0.6, "{}", l.mini.cells[0].h);
        // tutto dentro la finestra, niente sovrapposizioni tra celle e piede
        let last = l.mini.cells[41];
        assert!(last.bottom() < l.sep_foot && l.sep_foot < l.today.y && l.today.bottom() <= h as f32);
        assert!(last.right() <= w as f32);
        assert!(l.title.w > 100.0, "spazio per il titolo del mese: {}", l.title.w);
    }

    #[test]
    fn month_hit_testing() {
        let (w, h) = MonthLayout::natural_size(400);
        let l = MonthLayout::new(w as f32, h as f32);
        let c = l.mini.cells[8];
        assert_eq!(l.day_at(c.x + 2.0, c.y + 2.0), Some(8));
        assert_eq!(l.day_at(1.0, 1.0), None);
        // pulsanti non si sovrappongono
        assert!(l.prev.right() <= l.next.x && l.next.right() <= l.toggle.x);
        assert!(l.header.close.bottom() < l.header.sep);
    }

    #[test]
    fn short_month_window_shrinks_rows_but_never_below_18() {
        let (w, _) = MonthLayout::natural_size(400);
        let l = MonthLayout::new(w as f32, 380.0);
        assert!(l.mini.cells[0].h < 40.0 && l.mini.cells[0].h >= 18.0);
    }

    #[test]
    fn year_columns_adapt_to_the_space() {
        // la schermata di riferimento: 864 x 1152 -> 3 colonne x 4 righe
        assert_eq!(best_columns(864.0 - 32.0, 700.0), 3);
        // molto larga e bassa: più colonne
        assert!(best_columns(1800.0, 380.0) >= 4);
        // stretta e alta: una colonna o due
        assert!(best_columns(300.0, 2400.0) <= 2);
    }

    #[test]
    fn year_layout_covers_12_months_inside_the_window() {
        let l = YearLayout::new(880.0, 1000.0, 3);
        assert_eq!(l.months.len(), 12);
        assert!(l.months.iter().all(|r| r.right() <= 880.0 && r.bottom() < l.sep_foot && r.w >= 100.0));
        // niente sovrapposizioni tra mesi della stessa riga
        let cols = l.cols as usize;
        for i in 0..11 {
            if (i + 1) % cols != 0 {
                assert!(l.months[i].right() <= l.months[i + 1].x);
            }
        }
        assert_eq!(l.month_at(l.months[4].x + 3.0, l.months[4].y + 3.0), Some(5));
        assert_eq!(l.month_at(2.0, 2.0), None);
        assert!(l.footer_text.bottom() <= l.size.1 - PAD + 0.01);
        assert!(l.today.x > l.footer_text.right());
    }

    #[test]
    fn more_list_lines_take_space_from_the_months() {
        let a = YearLayout::new(880.0, 1000.0, 2);
        let b = YearLayout::new(880.0, 1000.0, 6);
        assert!(b.months[11].bottom() < a.months[11].bottom() || b.cols != a.cols);
        assert_eq!(YearLayout::new(880.0, 1000.0, 99).list_lines, 8);
    }

    #[test]
    fn ellipsis() {
        let m = |s: &str| s.chars().count() as f32 * 7.0;
        assert_eq!(ellipsize("ciao", 100.0, &m), "ciao");
        let e = ellipsize("Lunedì dell'Angelo (Pasquetta)", 90.0, &m);
        assert!(e.ends_with('…') && m(&e) <= 90.0, "{e}");
        assert_eq!(ellipsize("abc", 5.0, &m), "…");
    }

    #[test]
    fn mini_month_cells() {
        let m = mini(R::new(10.0, 20.0, 280.0, 180.0));
        assert_eq!(m.cells.len(), 42);
        assert_eq!(m.cells[0].x, 10.0);
        assert!((m.cells[6].right() - 290.0).abs() < 0.01);
        assert!(m.cells[41].bottom() <= 200.01);
        assert!(m.title.bottom() <= m.weekdays.y + 0.01 && m.weekdays.bottom() <= m.cells[0].y + 0.01);
    }
}
