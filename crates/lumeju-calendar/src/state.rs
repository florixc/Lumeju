//! Stato e comportamento del calendario, senza nulla di grafico né di Wayland: riceve tasti e
//! gesti del mouse, restituisce cosa fare (`Outcome`). Così si prova tutto con i test.

use std::collections::HashMap;

use crate::cal::{self, Date};
use crate::holidays::{self, Holiday, RuleDef};
use crate::layout::{MonthLayout, YearLayout, PAD, TODAY_W};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Month,
    Year,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    Enter,
    Backspace,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Close,
    Prev,
    Next,
    Toggle,
    TodayBtn,
    /// Indice (0-41) nella griglia del mese mostrato.
    Day(usize),
    /// Mese (1-12) nella vista annuale.
    Month(u32),
    /// L'anno nella vista annuale: cliccandolo si può scrivere.
    YearTitle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    Redraw,
    Close,
    /// La vista è cambiata: la finestra va ridimensionata (poi, alla configure, si ridisegna).
    ViewChanged,
}

/// Rotellina: soglia (in unità del compositore) per cambiare mese o anno.
const SCROLL_STEP: f32 = 20.0;
/// Larghezza media stimata di un carattere dell'elenco delle festività (per prevedere le righe).
const EST_CHAR_W: f32 = 7.2;

pub struct State {
    pub today: Date,
    pub time: (u32, u32, u32),
    pub view: View,
    /// Anno (e, per la vista mensile, mese) mostrati.
    pub year: i32,
    pub month: u32,
    pub selected: Date,
    pub first_weekday: u32,
    pub month_width: u32,
    pub year_width: u32,
    pub hover: Option<Target>,
    /// Anno in corso di scrittura (vista annuale): `Some` = campo attivo, anche se vuoto.
    pub editing: Option<String>,
    pub month_lay: MonthLayout,
    pub year_lay: YearLayout,
    rules: Vec<RuleDef>,
    holidays: HashMap<i32, Vec<Holiday>>,
    grid: Vec<Date>,
    press: Option<Target>,
    scroll_acc: f32,
}

impl State {
    pub fn new(
        today: Date,
        time: (u32, u32, u32),
        first_weekday: u32,
        rules: Vec<RuleDef>,
        month_width: u32,
        year_width: u32,
    ) -> State {
        let (w, h) = MonthLayout::natural_size(month_width);
        let mut st = State {
            today,
            time,
            view: View::Month,
            year: today.y,
            month: today.m,
            selected: today,
            first_weekday: if first_weekday == 7 { 7 } else { 1 },
            month_width,
            year_width,
            hover: None,
            editing: None,
            month_lay: MonthLayout::new(w as f32, h as f32),
            year_lay: YearLayout::new(year_width as f32, 900.0, 2),
            rules,
            holidays: HashMap::new(),
            grid: Vec::new(),
            press: None,
            scroll_acc: 0.0,
        };
        st.refresh();
        st
    }

    /// Dimensioni da chiedere al compositore per la vista corrente; altezza 0 = tutta quella libera.
    pub fn requested_size(&self) -> (u32, u32) {
        match self.view {
            View::Month => MonthLayout::natural_size(self.month_width),
            View::Year => (self.year_width.clamp(300, 4000), 0),
        }
    }

    fn refresh(&mut self) {
        self.grid = cal::month_grid(self.year, self.month, self.first_weekday);
        for y in [self.year - 1, self.year, self.year + 1, self.today.y, self.selected.y] {
            self.holidays.entry(y).or_insert_with(|| holidays::for_year(&self.rules, y));
        }
    }

    pub fn grid(&self) -> &[Date] {
        &self.grid
    }

    /// Le ricorrenze di un giorno (anche di un mese adiacente a quello mostrato).
    pub fn specials(&self, d: Date) -> Vec<&Holiday> {
        self.holidays.get(&d.y).map(|v| v.iter().filter(|h| h.date == d).collect()).unwrap_or_default()
    }

    /// Le ricorrenze dell'anno mostrato, in ordine di data.
    pub fn year_specials(&self) -> &[Holiday] {
        self.holidays.get(&self.year).map(Vec::as_slice).unwrap_or(&[])
    }

    fn estimate_list_lines(&self, w: f32) -> usize {
        let avail = (w - 2.0 * PAD - TODAY_W - 12.0).max(80.0);
        let chars: usize = self.year_specials().iter().map(|h| h.name.chars().count() + 9).sum();
        let lines = (chars as f32 * EST_CHAR_W * 1.1 / avail).ceil() as usize;
        lines.max(1)
    }

    /// Il compositore ha concesso queste dimensioni alla vista corrente.
    pub fn relayout(&mut self, w: f32, h: f32) {
        match self.view {
            View::Month => self.month_lay = MonthLayout::new(w, h),
            View::Year => self.year_lay = YearLayout::new(w, h, self.estimate_list_lines(w)),
        }
    }

    /// Cambia l'ora corrente (di norma ogni secondo). Ridisegna sempre: c'è l'orologio.
    pub fn set_now(&mut self, today: Date, time: (u32, u32, u32)) -> Outcome {
        self.today = today;
        self.time = time;
        self.refresh();
        Outcome::Redraw
    }

    // ---- navigazione ----

    fn show_month(&mut self, y: i32, m: u32) {
        self.year = y;
        self.month = m;
        self.refresh();
    }

    fn step(&mut self, delta: i32) -> Outcome {
        match self.view {
            View::Month => {
                let d = Date { y: self.year, m: self.month, d: 1 }.add_months(delta);
                self.show_month(d.y, d.m);
            }
            View::Year => {
                self.year = (self.year + delta).clamp(1, 9999);
                self.refresh();
                // l'elenco delle festività cambia: serve rifare lo spazio
                let (w, h) = self.year_lay.size;
                self.relayout(w, h);
            }
        }
        Outcome::Redraw
    }

    fn go_today(&mut self) -> Outcome {
        self.selected = self.today;
        self.show_month(self.today.y, self.today.m);
        if self.view == View::Year {
            let (w, h) = self.year_lay.size;
            self.relayout(w, h);
        }
        Outcome::Redraw
    }

    fn toggle(&mut self) -> Outcome {
        match self.view {
            View::Month => self.view = View::Year,
            View::Year => {
                self.view = View::Month;
                self.selected = self.today;
                self.show_month(self.today.y, self.today.m);
            }
        }
        self.hover = None;
        self.editing = None;
        Outcome::ViewChanged
    }

    // ---- anno scrivibile ----

    /// Invio nel campo dell'anno: va a quell'anno se è valido (1-9999), altrimenti annulla.
    fn commit_year(&mut self) -> Outcome {
        let buf = self.editing.take().unwrap_or_default();
        if let Ok(y) = buf.parse::<i32>() {
            if (1..=9999).contains(&y) {
                self.year = y;
                self.refresh();
                let (w, h) = self.year_lay.size;
                self.relayout(w, h);
            }
        }
        Outcome::Redraw
    }

    /// Testo digitato: nella vista annuale le cifre scrivono l'anno (anche senza aver cliccato).
    pub fn text(&mut self, s: &str) -> Outcome {
        let digits: String = s.chars().filter(char::is_ascii_digit).collect();
        if digits.is_empty() || self.view != View::Year {
            return Outcome::None;
        }
        let buf = self.editing.get_or_insert_with(String::new);
        for c in digits.chars() {
            if buf.len() < 4 {
                buf.push(c);
            }
        }
        Outcome::Redraw
    }

    // ---- tastiera ----

    pub fn key(&mut self, key: Key) -> Outcome {
        if self.editing.is_some() {
            // mentre si scrive l'anno: Esc annulla (non chiude), Invio conferma
            return match key {
                Key::Escape => {
                    self.editing = None;
                    Outcome::Redraw
                }
                Key::Enter => self.commit_year(),
                Key::Backspace => {
                    if let Some(b) = &mut self.editing {
                        b.pop();
                    }
                    Outcome::Redraw
                }
                _ => Outcome::None,
            };
        }
        match key {
            Key::Enter | Key::Backspace => Outcome::None,
            Key::Escape => Outcome::Close,
            Key::Left | Key::Up | Key::PageUp => self.step(-1),
            Key::Right | Key::Down | Key::PageDown => self.step(1),
            Key::Home => self.go_today(),
            Key::Other => Outcome::None,
        }
    }

    // ---- mouse ----

    pub fn target_at(&self, px: f32, py: f32) -> Option<Target> {
        match self.view {
            View::Month => {
                let l = &self.month_lay;
                if l.header.close.contains(px, py) {
                    Some(Target::Close)
                } else if l.prev.contains(px, py) {
                    Some(Target::Prev)
                } else if l.next.contains(px, py) {
                    Some(Target::Next)
                } else if l.toggle.contains(px, py) {
                    Some(Target::Toggle)
                } else if l.today.contains(px, py) {
                    Some(Target::TodayBtn)
                } else {
                    l.day_at(px, py).map(Target::Day)
                }
            }
            View::Year => {
                let l = &self.year_lay;
                if l.header.close.contains(px, py) {
                    Some(Target::Close)
                } else if l.title.contains(px, py) {
                    Some(Target::YearTitle)
                } else if l.prev.contains(px, py) {
                    Some(Target::Prev)
                } else if l.next.contains(px, py) {
                    Some(Target::Next)
                } else if l.toggle.contains(px, py) {
                    Some(Target::Toggle)
                } else if l.today.contains(px, py) {
                    Some(Target::TodayBtn)
                } else {
                    l.month_at(px, py).map(Target::Month)
                }
            }
        }
    }

    pub fn motion(&mut self, px: f32, py: f32) -> Outcome {
        let t = self.target_at(px, py);
        if t != self.hover {
            self.hover = t;
            return Outcome::Redraw;
        }
        Outcome::None
    }

    pub fn leave(&mut self) -> Outcome {
        self.press = None;
        if self.hover.take().is_some() { Outcome::Redraw } else { Outcome::None }
    }

    pub fn press(&mut self, px: f32, py: f32) -> Outcome {
        let t = self.target_at(px, py);
        // un clic fuori dal campo dell'anno annulla la scrittura
        let cancelled = self.editing.is_some() && t != Some(Target::YearTitle);
        if cancelled {
            self.editing = None;
        }
        self.press = t;
        if cancelled { Outcome::Redraw } else { Outcome::None }
    }

    /// Il clic si completa al rilascio, se è sullo stesso elemento della pressione.
    pub fn release(&mut self, px: f32, py: f32) -> Outcome {
        let pressed = self.press.take();
        match (pressed, self.target_at(px, py)) {
            (Some(a), Some(b)) if a == b => self.activate(a),
            _ => Outcome::None,
        }
    }

    pub fn scroll_by(&mut self, dy: f32) -> Outcome {
        self.scroll_acc += dy;
        if self.scroll_acc.abs() < SCROLL_STEP {
            return Outcome::None;
        }
        let dir = if self.scroll_acc > 0.0 { 1 } else { -1 };
        self.scroll_acc = 0.0;
        self.step(dir)
    }

    fn activate(&mut self, t: Target) -> Outcome {
        match t {
            Target::Close => Outcome::Close,
            Target::Prev => self.step(-1),
            Target::Next => self.step(1),
            Target::Toggle => self.toggle(),
            Target::TodayBtn => self.go_today(),
            Target::YearTitle => {
                if self.editing.is_none() {
                    self.editing = Some(String::new());
                }
                Outcome::Redraw
            }
            Target::Day(i) => {
                let Some(&d) = self.grid.get(i) else { return Outcome::None };
                self.selected = d;
                // un giorno grigio (mese adiacente) porta a quel mese
                if (d.y, d.m) != (self.year, self.month) {
                    self.show_month(d.y, d.m);
                }
                Outcome::Redraw
            }
            Target::Month(m) => {
                self.view = View::Month;
                self.selected = if (self.today.y, self.today.m) == (self.year, m) {
                    self.today
                } else {
                    Date { y: self.year, m, d: 1 }
                };
                self.show_month(self.year, m);
                self.hover = None;
                Outcome::ViewChanged
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holidays::{Kind, Rule};

    fn d(y: i32, m: u32, dd: u32) -> Date {
        Date { y, m, d: dd }
    }

    fn rules() -> Vec<RuleDef> {
        let r = |rule, name: &str, kind| RuleDef { rule, name: name.into(), kind };
        vec![
            r(Rule::Fixed { m: 12, d: 8 }, "Immacolata Concezione", Kind::National),
            r(Rule::Fixed { m: 12, d: 25 }, "Natale", Kind::National),
            r(Rule::Fixed { m: 1, d: 1 }, "Capodanno", Kind::National),
            r(Rule::EasterOffset(-47), "Martedì Grasso", Kind::Observance),
        ]
    }

    fn state() -> State {
        let mut st = State::new(d(2026, 12, 8), (2, 47, 35), 1, rules(), 400, 880);
        let (w, h) = st.requested_size();
        st.relayout(w as f32, h as f32);
        st
    }

    fn click(st: &mut State, p: (f32, f32)) -> Outcome {
        st.motion(p.0, p.1);
        st.press(p.0, p.1);
        st.release(p.0, p.1)
    }

    fn center(r: crate::layout::R) -> (f32, f32) {
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    }

    #[test]
    fn starts_on_the_current_month_with_today_selected() {
        let st = state();
        assert_eq!((st.view, st.year, st.month, st.selected), (View::Month, 2026, 12, d(2026, 12, 8)));
        assert_eq!(st.grid().len(), 42);
        assert_eq!(st.grid()[0], d(2026, 11, 30));
        assert_eq!(st.requested_size().0, 400);
    }

    #[test]
    fn specials_are_found_also_on_adjacent_months() {
        let st = state();
        let s = st.specials(d(2026, 12, 8));
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].name, "Immacolata Concezione");
        // il 1 gennaio 2027 è nella griglia di dicembre 2026 (giorno grigio) ma è festivo
        assert_eq!(st.specials(d(2027, 1, 1))[0].name, "Capodanno");
        assert!(st.specials(d(2026, 12, 9)).is_empty());
        assert_eq!(st.year_specials().len(), 4);
    }

    #[test]
    fn month_navigation_wraps_years() {
        let mut st = state();
        st.key(Key::Right);
        assert_eq!((st.year, st.month), (2027, 1));
        assert_eq!(st.grid()[0], d(2026, 12, 28));
        st.key(Key::PageUp);
        st.key(Key::Left);
        assert_eq!((st.year, st.month), (2026, 11));
        st.key(Key::Home);
        assert_eq!((st.year, st.month, st.selected), (2026, 12, d(2026, 12, 8)));
        assert!(matches!(st.key(Key::Escape), Outcome::Close));
        assert!(matches!(st.key(Key::Other), Outcome::None));
    }

    #[test]
    fn buttons_navigate() {
        let mut st = state();
        let next = center(st.month_lay.next);
        click(&mut st, next);
        assert_eq!((st.year, st.month), (2027, 1));
        let prev = center(st.month_lay.prev);
        click(&mut st, prev);
        click(&mut st, prev);
        assert_eq!((st.year, st.month), (2026, 11));
        let today = center(st.month_lay.today);
        click(&mut st, today);
        assert_eq!((st.year, st.month), (2026, 12));
        let close = center(st.month_lay.header.close);
        assert!(matches!(click(&mut st, close), Outcome::Close));
    }

    #[test]
    fn clicking_a_day_selects_it_and_grey_days_change_month() {
        let mut st = state();
        let c = center(st.month_lay.mini.cells[1 + 14]); // 15 dicembre
        click(&mut st, c);
        assert_eq!(st.selected, d(2026, 12, 15));
        let gray = center(st.month_lay.mini.cells[41]); // 10 gennaio 2027
        click(&mut st, gray);
        assert_eq!((st.year, st.month, st.selected), (2027, 1, d(2027, 1, 10)));
    }

    #[test]
    fn press_and_release_on_different_things_is_not_a_click() {
        let mut st = state();
        let a = center(st.month_lay.mini.cells[10]);
        let b = center(st.month_lay.mini.cells[12]);
        let before = st.selected;
        st.press(a.0, a.1);
        assert!(matches!(st.release(b.0, b.1), Outcome::None));
        assert_eq!(st.selected, before);
    }

    #[test]
    fn year_view_and_back() {
        let mut st = state();
        let t = center(st.month_lay.toggle);
        assert!(matches!(click(&mut st, t), Outcome::ViewChanged));
        assert_eq!(st.view, View::Year);
        assert_eq!(st.requested_size(), (880, 0));
        st.relayout(880.0, 1000.0);
        assert_eq!(st.year_lay.months.len(), 12);
        // frecce: cambiano anno, e l'elenco delle festività segue
        let next = center(st.year_lay.next);
        click(&mut st, next);
        assert_eq!(st.year, 2027);
        assert_eq!(st.year_specials().len(), 4);
        // "mese corrente": torna al mese di oggi
        let t = center(st.year_lay.toggle);
        assert!(matches!(click(&mut st, t), Outcome::ViewChanged));
        assert_eq!((st.view, st.year, st.month, st.selected), (View::Month, 2026, 12, d(2026, 12, 8)));
    }

    #[test]
    fn clicking_a_month_in_year_view_opens_it() {
        let mut st = state();
        st.toggle();
        st.relayout(880.0, 1000.0);
        let m = center(st.year_lay.months[2]); // marzo
        assert!(matches!(click(&mut st, m), Outcome::ViewChanged));
        assert_eq!((st.view, st.year, st.month, st.selected), (View::Month, 2026, 3, d(2026, 3, 1)));
        // il mese corrente seleziona oggi
        st.toggle();
        st.relayout(880.0, 1000.0);
        let m = center(st.year_lay.months[11]);
        click(&mut st, m);
        assert_eq!(st.selected, d(2026, 12, 8));
    }

    #[test]
    fn wheel_steps_need_enough_movement() {
        let mut st = state();
        assert!(matches!(st.scroll_by(8.0), Outcome::None));
        assert!(matches!(st.scroll_by(8.0), Outcome::None));
        assert!(matches!(st.scroll_by(8.0), Outcome::Redraw));
        assert_eq!((st.year, st.month), (2027, 1));
        st.scroll_by(-30.0);
        assert_eq!((st.year, st.month), (2026, 12));
    }

    #[test]
    fn clock_ticks_and_midnight_updates_today() {
        let mut st = state();
        assert!(matches!(st.set_now(d(2026, 12, 8), (2, 47, 36)), Outcome::Redraw));
        assert_eq!(st.time, (2, 47, 36));
        st.set_now(d(2026, 12, 9), (0, 0, 0));
        assert_eq!(st.today, d(2026, 12, 9));
        // il giorno selezionato non cambia da solo
        assert_eq!(st.selected, d(2026, 12, 8));
        // cambio d'anno a mezzanotte: le ricorrenze del nuovo anno ci sono
        st.set_now(d(2027, 1, 1), (0, 0, 0));
        assert_eq!(st.specials(d(2027, 1, 1)).len(), 1);
    }

    #[test]
    fn hover_tracks_targets() {
        let mut st = state();
        let c = center(st.month_lay.mini.cells[9]);
        assert!(matches!(st.motion(c.0, c.1), Outcome::Redraw));
        assert_eq!(st.hover, Some(Target::Day(9)));
        assert!(matches!(st.motion(c.0 + 1.0, c.1), Outcome::None));
        assert!(matches!(st.leave(), Outcome::Redraw));
        assert_eq!(st.hover, None);
    }

    #[test]
    fn sunday_first_week() {
        let st = State::new(d(2026, 12, 8), (0, 0, 0), 7, rules(), 400, 880);
        assert_eq!(st.grid()[0], d(2026, 11, 29));
    }

    #[test]
    fn list_line_estimate_grows_with_text_and_shrinks_with_width() {
        let st = state();
        assert!(st.estimate_list_lines(880.0) >= 1);
        assert!(st.estimate_list_lines(300.0) > st.estimate_list_lines(900.0));
    }

    fn year_state() -> State {
        let mut st = state();
        st.toggle();
        st.relayout(880.0, 1000.0);
        st
    }

    fn type_year(st: &mut State, digits: &str) {
        st.text(digits);
    }

    #[test]
    fn clicking_the_year_lets_you_type_and_enter_goes_there() {
        let mut st = year_state();
        let t = center(st.year_lay.title);
        click(&mut st, t);
        assert_eq!(st.editing.as_deref(), Some(""));
        type_year(&mut st, "2030");
        assert_eq!(st.editing.as_deref(), Some("2030"));
        assert!(matches!(st.key(Key::Enter), Outcome::Redraw));
        assert_eq!((st.year, st.editing.clone()), (2030, None));
        assert!(st.year_specials().iter().all(|h| h.date.y == 2030));
        assert_eq!(st.year_specials().len(), 4);
    }

    #[test]
    fn year_field_limits_and_editing_keys() {
        let mut st = year_state();
        type_year(&mut st, "20x2a6789");
        assert_eq!(st.editing.as_deref(), Some("2026"), "solo cifre, al massimo quattro");
        st.key(Key::Backspace);
        st.key(Key::Backspace);
        assert_eq!(st.editing.as_deref(), Some("20"));
        // le frecce non cambiano anno mentre si scrive
        assert!(matches!(st.key(Key::Right), Outcome::None));
        assert_eq!(st.year, 2026);
    }

    #[test]
    fn escape_cancels_the_edit_without_closing() {
        let mut st = year_state();
        type_year(&mut st, "19");
        assert!(matches!(st.key(Key::Escape), Outcome::Redraw));
        assert_eq!((st.editing.clone(), st.year), (None, 2026));
        // senza campo attivo, Esc chiude come prima
        assert!(matches!(st.key(Key::Escape), Outcome::Close));
    }

    #[test]
    fn invalid_or_empty_year_is_ignored() {
        for typed in ["", "0", "0000"] {
            let mut st = year_state();
            let t = center(st.year_lay.title);
            click(&mut st, t);
            type_year(&mut st, typed);
            st.key(Key::Enter);
            assert_eq!((st.year, st.editing.clone()), (2026, None), "{typed:?}");
        }
        let mut st = year_state();
        type_year(&mut st, "9999");
        st.key(Key::Enter);
        assert_eq!(st.year, 9999);
        // anche ai margini niente panico
        st.key(Key::Right);
        assert_eq!(st.year, 9999);
        let mut st = year_state();
        type_year(&mut st, "1");
        st.key(Key::Enter);
        assert_eq!(st.year, 1);
        st.key(Key::Left);
        assert_eq!(st.year, 1);
    }

    #[test]
    fn clicking_elsewhere_cancels_the_edit() {
        let mut st = year_state();
        type_year(&mut st, "2031");
        let next = center(st.year_lay.next);
        click(&mut st, next);
        assert_eq!(st.editing, None);
        assert_eq!(st.year, 2027, "il clic su > fa il suo lavoro, senza prendere l'anno scritto");
    }

    #[test]
    fn digits_do_nothing_in_month_view() {
        let mut st = state();
        assert!(matches!(st.text("2030"), Outcome::None));
        assert_eq!(st.editing, None);
        assert!(matches!(st.key(Key::Enter), Outcome::None));
    }

    #[test]
    fn leaving_the_year_view_drops_the_edit() {
        let mut st = year_state();
        type_year(&mut st, "20");
        let t = center(st.year_lay.toggle);
        click(&mut st, t);
        assert_eq!((st.view, st.editing.clone()), (View::Month, None));
    }
}
