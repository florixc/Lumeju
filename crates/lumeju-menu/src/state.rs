//! Stato e comportamento del menu, senza nulla di grafico né di Wayland: riceve tasti e
//! gesti del mouse, restituisce cosa fare (`Outcome`). Così si prova tutto con i test.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::apps::{App, Category};
use crate::desktop::{self, DesktopEntry};
use crate::favorites::{self, Favorites};
use crate::layout::{Dims, Layout, INDENT, ROW_H};
use crate::search;
use crate::shortcut;

/// Massimo di risultati mostrati dalla ricerca.
const MAX_RESULTS: usize = 200;
/// Spostamento minimo (pixel) perché un clic diventi un trascinamento.
const DRAG_THRESHOLD: f32 = 6.0;

pub const CTX_W: f32 = 210.0;
pub const CTX_ITEM_H: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    Up,
    Down,
    PageUp,
    PageDown,
    Backspace,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub enum Outcome {
    /// Niente da fare.
    None,
    /// Ridisegna.
    Redraw,
    /// Chiudi il menu.
    Close,
    /// Lancia questa applicazione (poi il menu si chiude).
    Launch(DesktopEntry),
}

/// Una riga della colonna di sinistra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Category(Category),
    App(usize),
}

/// Cosa c'è sotto il mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Row(usize),
    Cell(u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragFrom {
    Cell(u32, u32),
    Row,
}

#[derive(Clone, Debug)]
pub struct Drag {
    pub from: DragFrom,
    /// Percorso (come si scrive nei preferiti) del file .desktop trascinato.
    pub link: String,
    pub icon: String,
    pub start: (f32, f32),
    pub pos: (f32, f32),
    /// Vero dopo aver superato la soglia: prima è ancora un clic.
    pub active: bool,
    /// Il bersaglio sotto il mouse alla pressione, per riconoscere il clic al rilascio.
    pub press_target: Target,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtxItem {
    Launch,
    AddFavorite,
    RemoveFavorite,
    /// Per ora si limita a stamparlo: il pannello non ha ancora le app fissate.
    AddToPanel,
    /// Collegamento simbolico al .desktop nella cartella del desktop.
    AddToDesktop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Cell(u32, u32),
    App(usize),
}

#[derive(Clone, Debug)]
pub struct Ctx {
    pub x: f32,
    pub y: f32,
    pub items: Vec<CtxItem>,
    pub subject: Subject,
    pub hover: Option<usize>,
}

impl Ctx {
    pub fn height(&self) -> f32 {
        self.items.len() as f32 * CTX_ITEM_H + 8.0
    }
    pub fn item_at(&self, px: f32, py: f32) -> Option<usize> {
        if px < self.x + 4.0 || px >= self.x + CTX_W - 4.0 {
            return None;
        }
        let i = ((py - self.y - 4.0) / CTX_ITEM_H).floor();
        (i >= 0.0 && (i as usize) < self.items.len()).then_some(i as usize)
    }
}

pub struct State {
    pub apps: Vec<App>,
    /// Categorie non vuote, già nell'ordine di visualizzazione, con le loro applicazioni.
    pub groups: Vec<(Category, Vec<usize>)>,
    pub expanded: HashSet<Category>,
    pub query: String,
    /// Indici in `apps` dei risultati della ricerca.
    pub results: Vec<usize>,
    /// Riga evidenziata dalla tastiera (solo durante la ricerca).
    pub selected: usize,
    pub scroll: f32,
    pub favs: Favorites,
    /// File .desktop dei preferiti, letti una volta (None = file mancante o illeggibile).
    fav_entries: HashMap<String, Option<DesktopEntry>>,
    pub dims: Dims,
    pub lay: Layout,
    pub hover: Option<Target>,
    pub drag: Option<Drag>,
    pub ctx: Option<Ctx>,
    /// Cartella del desktop (dove va "Aggiungi al desktop"); None = non disponibile.
    pub desktop_dir: Option<PathBuf>,
    category_order: Vec<Category>,
    locale: String,
    conf_path: Option<PathBuf>,
}

impl State {
    /// `category_order`: le categorie nell'ordine in cui mostrarle (di norma per nome tradotto).
    pub fn new(
        apps: Vec<App>,
        category_order: &[Category],
        favs: Favorites,
        dims: Dims,
        locale: String,
        conf_path: Option<PathBuf>,
    ) -> State {
        let groups = category_order
            .iter()
            .filter_map(|&c| {
                let idx: Vec<usize> = apps.iter().enumerate().filter(|(_, a)| a.category == c).map(|(i, _)| i).collect();
                (!idx.is_empty()).then_some((c, idx))
            })
            .collect();
        let (w, h) = dims.natural_size();
        let lay = Layout::new(&dims, w as f32, h as f32);
        let category_order = category_order.to_vec();
        let mut st = State {
            apps,
            groups,
            expanded: HashSet::new(),
            query: String::new(),
            results: Vec::new(),
            selected: 0,
            scroll: 0.0,
            favs,
            fav_entries: HashMap::new(),
            dims,
            lay,
            hover: None,
            drag: None,
            ctx: None,
            desktop_dir: None,
            category_order,
            locale,
            conf_path,
        };
        st.refresh_fav_entries();
        st
    }

    pub fn replace_apps(&mut self, apps: Vec<App>) {
        if apps.iter().map(|a| a.id.clone()).collect::<Vec<_>>() == self.apps.iter().map(|a| a.id.clone()).collect::<Vec<_>>() { return; }
        self.apps = apps;
        self.groups = self.category_order.iter().filter_map(|&c| { let idx: Vec<usize> = self.apps.iter().enumerate().filter(|(_, a)| a.category == c).map(|(i, _)| i).collect(); (!idx.is_empty()).then_some((c, idx)) }).collect();
        if !self.query.trim().is_empty() { self.results = crate::search::search(&self.apps, &self.query, MAX_RESULTS); if self.selected >= self.results.len() { self.selected = 0; } }
    }

    /// Il compositore ha concesso queste dimensioni.
    pub fn relayout(&mut self, w: f32, h: f32) {
        self.lay = Layout::new(&self.dims, w, h);
        self.clamp_scroll();
    }

    // ---- preferiti ----

    fn refresh_fav_entries(&mut self) {
        for f in &self.favs.items {
            if !self.fav_entries.contains_key(&f.link) {
                let e = desktop::parse_file(&favorites::expand(&f.link), &self.locale);
                self.fav_entries.insert(f.link.clone(), e);
            }
        }
    }

    /// Il file .desktop del preferito in (x, y), se la cella è occupata. `Some(None)` = voce
    /// presente ma file mancante.
    pub fn fav_at(&self, x: u32, y: u32) -> Option<(&favorites::Fav, Option<&DesktopEntry>)> {
        let i = self.favs.at(x, y)?;
        let f = &self.favs.items[i];
        Some((f, self.fav_entries.get(&f.link).and_then(|e| e.as_ref())))
    }

    fn save_favorites(&self) {
        if let Some(p) = &self.conf_path {
            if let Err(e) = favorites::save(p, &self.favs) {
                eprintln!("lumeju-menu: non riesco a salvare i preferiti in {}: {e}", p.display());
            }
        }
    }

    fn favorites_changed(&mut self) {
        self.refresh_fav_entries();
        self.save_favorites();
    }

    // ---- colonna di sinistra ----

    /// Le righe da mostrare: i risultati se si sta cercando, altrimenti l'albero.
    pub fn rows(&self) -> Vec<Row> {
        if !self.query.trim().is_empty() {
            return self.results.iter().map(|&i| Row::App(i)).collect();
        }
        let mut v = Vec::new();
        for (c, idx) in &self.groups {
            v.push(Row::Category(*c));
            if self.expanded.contains(c) {
                v.extend(idx.iter().map(|&i| Row::App(i)));
            }
        }
        v
    }

    pub fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// Rientro (in pixel) di una riga.
    pub fn indent(&self, row: Row) -> f32 {
        match row {
            Row::Category(_) => 0.0,
            Row::App(_) => if self.searching() { 0.0 } else { INDENT },
        }
    }

    fn max_scroll(&self) -> f32 {
        (self.rows().len() as f32 * ROW_H - self.lay.list.h).max(0.0)
    }

    fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
    }

    fn ensure_visible(&mut self, row: usize) {
        let top = row as f32 * ROW_H;
        if top < self.scroll {
            self.scroll = top;
        } else if top + ROW_H > self.scroll + self.lay.list.h {
            self.scroll = top + ROW_H - self.lay.list.h;
        }
        self.clamp_scroll();
    }

    fn row_at(&self, px: f32, py: f32) -> Option<usize> {
        if !self.lay.list.contains(px, py) {
            return None;
        }
        let i = ((py - self.lay.list.y + self.scroll) / ROW_H).floor();
        (i >= 0.0 && (i as usize) < self.rows().len()).then_some(i as usize)
    }

    fn set_query(&mut self, q: String) {
        self.query = q;
        self.results = search::search(&self.apps, &self.query, MAX_RESULTS);
        self.selected = 0;
        self.scroll = 0.0;
        self.hover = None;
        self.ctx = None;
    }

    pub fn target_at(&self, px: f32, py: f32) -> Option<Target> {
        if let Some(i) = self.row_at(px, py) {
            return Some(Target::Row(i));
        }
        self.lay.cell_at(px, py).map(|(x, y)| Target::Cell(x, y))
    }

    // ---- tastiera ----

    /// Testo digitato: va nel campo di ricerca (i caratteri di controllo si scartano).
    pub fn text(&mut self, s: &str) -> Outcome {
        let add: String = s.chars().filter(|c| !c.is_control()).collect();
        if add.is_empty() {
            return Outcome::None;
        }
        // niente spazi all'inizio: "  " non deve aprire una ricerca vuota
        if self.query.is_empty() && add.trim().is_empty() {
            return Outcome::None;
        }
        let q = format!("{}{}", self.query, add);
        self.set_query(q);
        Outcome::Redraw
    }

    pub fn key(&mut self, key: Key) -> Outcome {
        if self.ctx.is_some() {
            if key == Key::Escape {
                self.ctx = None;
                return Outcome::Redraw;
            }
            self.ctx = None;
        }
        match key {
            Key::Escape => {
                if self.query.is_empty() {
                    Outcome::Close
                } else {
                    self.set_query(String::new());
                    Outcome::Redraw
                }
            }
            Key::Enter => match self.results.get(self.selected).filter(|_| self.searching()) {
                Some(&i) => Outcome::Launch(self.apps[i].entry.clone()),
                None => Outcome::None,
            },
            Key::Down | Key::Up | Key::PageDown | Key::PageUp => {
                if !self.searching() || self.results.is_empty() {
                    return Outcome::None;
                }
                let page = ((self.lay.list.h / ROW_H) as usize).max(1);
                let last = self.results.len() - 1;
                self.selected = match key {
                    Key::Down => (self.selected + 1).min(last),
                    Key::Up => self.selected.saturating_sub(1),
                    Key::PageDown => (self.selected + page).min(last),
                    _ => self.selected.saturating_sub(page),
                };
                self.ensure_visible(self.selected);
                Outcome::Redraw
            }
            Key::Backspace => {
                if self.query.is_empty() {
                    return Outcome::None;
                }
                let mut q = self.query.clone();
                q.pop();
                self.set_query(q);
                Outcome::Redraw
            }
            Key::Other => Outcome::None,
        }
    }

    // ---- mouse ----

    pub fn leave(&mut self) -> Outcome {
        let had = self.hover.take().is_some();
        if let Some(c) = &mut self.ctx {
            c.hover = None;
        }
        if had { Outcome::Redraw } else { Outcome::None }
    }

    pub fn motion(&mut self, px: f32, py: f32) -> Outcome {
        if let Some(c) = &mut self.ctx {
            let h = c.item_at(px, py);
            if h != c.hover {
                c.hover = h;
                return Outcome::Redraw;
            }
            return Outcome::None;
        }
        if let Some(d) = &mut self.drag {
            d.pos = (px, py);
            if !d.active && (px - d.start.0).hypot(py - d.start.1) >= DRAG_THRESHOLD {
                d.active = true;
            }
            if d.active {
                self.hover = self.lay.cell_at(px, py).map(|(x, y)| Target::Cell(x, y));
                return Outcome::Redraw;
            }
        }
        let t = self.target_at(px, py);
        if t != self.hover {
            self.hover = t;
            return Outcome::Redraw;
        }
        Outcome::None
    }

    pub fn scroll_by(&mut self, dy: f32) -> Outcome {
        let old = self.scroll;
        self.scroll += dy;
        self.clamp_scroll();
        if (self.scroll - old).abs() > f32::EPSILON { Outcome::Redraw } else { Outcome::None }
    }

    /// Nome dell'icona e percorso di ciò che si può trascinare da una riga.
    fn row_drag_info(&self, row: usize) -> Option<(String, String)> {
        match *self.rows().get(row)? {
            Row::App(i) => Some((favorites::compact(&self.apps[i].entry.path), self.apps[i].entry.icon.clone())),
            Row::Category(_) => None,
        }
    }

    pub fn press(&mut self, px: f32, py: f32, button: Button) -> Outcome {
        // Menu contestuale aperto: un clic lo sceglie o lo chiude.
        if let Some(c) = self.ctx.take() {
            if button == Button::Left {
                if let Some(i) = c.item_at(px, py) {
                    return self.run_ctx(c.items[i], c.subject);
                }
            }
            return Outcome::Redraw;
        }
        let Some(target) = self.target_at(px, py) else { return Outcome::None };
        match button {
            Button::Left => {
                let info = match target {
                    Target::Cell(x, y) => self.fav_at(x, y).map(|(f, e)| {
                        (DragFrom::Cell(x, y), f.link.clone(), e.map(|e| e.icon.clone()).unwrap_or_default())
                    }),
                    Target::Row(i) => self.row_drag_info(i).map(|(l, ic)| (DragFrom::Row, l, ic)),
                };
                self.drag = info.map(|(from, link, icon)| Drag {
                    from,
                    link,
                    icon,
                    start: (px, py),
                    pos: (px, py),
                    active: false,
                    press_target: target,
                });
                if self.drag.is_none() {
                    // categorie e celle vuote: il clic si completa al rilascio
                    self.drag = Some(Drag {
                        from: DragFrom::Row,
                        link: String::new(),
                        icon: String::new(),
                        start: (px, py),
                        pos: (px, py),
                        active: false,
                        press_target: target,
                    });
                }
                Outcome::None
            }
            Button::Right => {
                let subject = match target {
                    Target::Cell(x, y) if self.fav_at(x, y).is_some() => Some(Subject::Cell(x, y)),
                    Target::Row(i) => match self.rows()[i] {
                        Row::App(a) => Some(Subject::App(a)),
                        Row::Category(_) => None,
                    },
                    _ => None,
                };
                let Some(subject) = subject else { return Outcome::None };
                let items = match subject {
                    Subject::Cell(..) => vec![CtxItem::Launch, CtxItem::RemoveFavorite, CtxItem::AddToDesktop],
                    Subject::App(a) => {
                        let link = favorites::compact(&self.apps[a].entry.path);
                        let fav = if self.favs.contains(&link) { CtxItem::RemoveFavorite } else { CtxItem::AddFavorite };
                        vec![CtxItem::Launch, fav, CtxItem::AddToPanel, CtxItem::AddToDesktop]
                    }
                };
                let mut c = Ctx { x: px, y: py, items, subject, hover: None };
                // dentro la finestra
                c.x = c.x.min(self.lay.size.0 - CTX_W - 2.0).max(2.0);
                c.y = c.y.min(self.lay.size.1 - c.height() - 2.0).max(2.0);
                self.ctx = Some(c);
                Outcome::Redraw
            }
        }
    }

    fn entry_of(&self, subject: Subject) -> Option<DesktopEntry> {
        match subject {
            Subject::Cell(x, y) => self.fav_at(x, y).and_then(|(_, e)| e.cloned()),
            Subject::App(a) => Some(self.apps[a].entry.clone()),
        }
    }

    /// Percorso del file .desktop di una voce (anche di un preferito con il file mancante).
    fn path_of(&self, subject: Subject) -> Option<PathBuf> {
        match subject {
            Subject::App(a) => Some(self.apps[a].entry.path.clone()),
            Subject::Cell(x, y) => self.fav_at(x, y).map(|(f, _)| favorites::expand(&f.link)),
        }
    }

    fn run_ctx(&mut self, item: CtxItem, subject: Subject) -> Outcome {
        match item {
            CtxItem::AddToDesktop => {
                let (Some(src), Some(dir)) = (self.path_of(subject), self.desktop_dir.clone()) else {
                    eprintln!("lumeju-menu: cartella del desktop non disponibile");
                    return Outcome::Redraw;
                };
                match shortcut::add_to_desktop(&src, &dir) {
                    Ok(shortcut::Added::Created(p)) => println!("lumeju-menu: creato {}", p.display()),
                    Ok(shortcut::Added::AlreadyThere(p)) => println!("lumeju-menu: {} esiste già, non lo tocco", p.display()),
                    Err(e) => eprintln!("lumeju-menu: impossibile aggiungere {} al desktop: {e}", src.display()),
                }
                Outcome::Redraw
            }
            CtxItem::Launch => match self.entry_of(subject).filter(|e| e.runnable()) {
                Some(e) => Outcome::Launch(e),
                None => Outcome::Redraw,
            },
            CtxItem::AddFavorite => {
                if let Subject::App(a) = subject {
                    let link = favorites::compact(&self.apps[a].entry.path);
                    if self.favs.add(&link) {
                        self.favorites_changed();
                    }
                }
                Outcome::Redraw
            }
            CtxItem::AddToPanel => {
                // Da collegare a lumeju-panel quando avrà le app fissate.
                if let Subject::App(a) = subject {
                    println!("lumeju-menu: aggiungi al pannello: {}", favorites::compact(&self.apps[a].entry.path));
                }
                Outcome::Redraw
            }
            CtxItem::RemoveFavorite => {
                let cell = match subject {
                    Subject::Cell(x, y) => Some((x, y)),
                    Subject::App(a) => {
                        let link = favorites::compact(&self.apps[a].entry.path);
                        let e = favorites::expand(&link);
                        self.favs.items.iter().find(|f| favorites::expand(&f.link) == e).map(|f| (f.x, f.y))
                    }
                };
                if let Some((x, y)) = cell {
                    if self.favs.remove_at(x, y) {
                        self.favorites_changed();
                    }
                }
                Outcome::Redraw
            }
        }
    }

    pub fn release(&mut self, px: f32, py: f32, button: Button) -> Outcome {
        if button != Button::Left {
            return Outcome::None;
        }
        let Some(d) = self.drag.take() else { return Outcome::None };
        self.hover = self.target_at(px, py);
        if d.active {
            // trascinamento: si lascia su una cella della griglia, altrimenti si annulla
            if let Some((tx, ty)) = self.lay.cell_at(px, py) {
                let changed = match d.from {
                    DragFrom::Cell(sx, sy) => self.favs.move_cell(sx, sy, tx, ty),
                    DragFrom::Row => self.favs.drop_new(&d.link, tx, ty),
                };
                if changed {
                    self.favorites_changed();
                }
            }
            return Outcome::Redraw;
        }
        // clic: conta solo se si rilascia sul bersaglio della pressione
        match self.target_at(px, py) {
            Some(t) if t == d.press_target => self.activate(t),
            _ => Outcome::None,
        }
    }

    fn activate(&mut self, t: Target) -> Outcome {
        match t {
            Target::Row(i) => match self.rows()[i] {
                Row::Category(c) => {
                    if !self.expanded.remove(&c) {
                        self.expanded.insert(c);
                    }
                    self.clamp_scroll();
                    Outcome::Redraw
                }
                Row::App(a) => Outcome::Launch(self.apps[a].entry.clone()),
            },
            Target::Cell(x, y) => match self.fav_at(x, y).and_then(|(_, e)| e.cloned()).filter(|e| e.runnable()) {
                Some(e) => Outcome::Launch(e),
                None => Outcome::None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::favorites::Fav;
    use std::path::Path;

    fn entry(name: &str, cat: &str) -> DesktopEntry {
        DesktopEntry {
            path: Path::new("/nonexistent").join(format!("{name}.desktop")),
            name: name.into(),
            exec: "sh".into(),
            icon: name.to_lowercase(),
            categories: vec![cat.into()],
            ..Default::default()
        }
    }

    fn app(name: &str, cat: &str) -> App {
        let e = entry(name, cat);
        App { id: format!("{name}.desktop"), category: Category::of(&e), entry: e }
    }

    fn state() -> State {
        let apps = vec![
            app("Calculator", "Utility"),
            app("Editor", "Utility"),
            app("Browser", "Network"),
            app("Mail", "Network"),
        ];
        let favs = Favorites::new(4, 3, vec![Fav { x: 0, y: 0, link: "/nonexistent/Editor.desktop".into() }]);
        let dims = Dims::new(4, 3, 100, 8, 300);
        let mut st = State::new(
            apps,
            &[Category::Accessories, Category::Internet],
            favs,
            dims,
            String::new(),
            None,
        );
        let (w, h) = dims.natural_size();
        st.relayout(w as f32, h as f32);
        st
    }

    fn center(r: crate::layout::R) -> (f32, f32) {
        r.center()
    }

    fn row_center(st: &State, i: usize) -> (f32, f32) {
        (st.lay.list.x + 20.0, st.lay.list.y + i as f32 * ROW_H + ROW_H / 2.0 - st.scroll)
    }

    fn click(st: &mut State, p: (f32, f32)) -> Outcome {
        st.motion(p.0, p.1);
        st.press(p.0, p.1, Button::Left);
        st.release(p.0, p.1, Button::Left)
    }

    fn click_row(st: &mut State, i: usize) -> Outcome {
        let p = row_center(st, i);
        click(st, p)
    }

    #[test]
    fn tree_expands_and_collapses() {
        let mut st = state();
        assert_eq!(st.rows(), vec![Row::Category(Category::Accessories), Row::Category(Category::Internet)]);
        click_row(&mut st, 0);
        assert_eq!(st.rows().len(), 4);
        assert_eq!(st.rows()[1], Row::App(0));
        // clic su un'applicazione la lancia
        match click_row(&mut st, 1) {
            Outcome::Launch(e) => assert_eq!(e.name, "Calculator"),
            o => panic!("{o:?}"),
        }
        click_row(&mut st, 0);
        assert_eq!(st.rows().len(), 2);
    }

    #[test]
    fn typing_replaces_tree_with_results() {
        let mut st = state();
        st.text("mai");
        assert!(st.searching());
        assert_eq!(st.rows(), vec![Row::App(3)]);
        match st.key(Key::Enter) {
            Outcome::Launch(e) => assert_eq!(e.name, "Mail"),
            o => panic!("{o:?}"),
        }
        // Esc svuota la ricerca e riporta l'albero; un secondo Esc chiude
        assert!(matches!(st.key(Key::Escape), Outcome::Redraw));
        assert!(!st.searching() && st.rows().len() == 2);
        assert!(matches!(st.key(Key::Escape), Outcome::Close));
    }

    #[test]
    fn selection_moves_with_arrows_and_stays_in_range() {
        let mut st = state();
        st.text("e"); // Calculator, Editor, Browser(no? 'e' in "Browser" sì), Mail(no)
        let n = st.results.len();
        assert!(n >= 2);
        st.key(Key::Down);
        assert_eq!(st.selected, 1);
        for _ in 0..10 {
            st.key(Key::Down);
        }
        assert_eq!(st.selected, n - 1);
        st.key(Key::Up);
        assert_eq!(st.selected, n - 2);
        st.key(Key::Backspace);
        assert!(st.query.is_empty() && st.results.is_empty());
        assert!(matches!(st.key(Key::Enter), Outcome::None));
    }

    #[test]
    fn leading_spaces_do_not_start_a_search() {
        let mut st = state();
        assert!(matches!(st.text(" "), Outcome::None));
        assert!(st.query.is_empty());
        assert!(matches!(st.text("\u{7f}\n"), Outcome::None));
    }

    #[test]
    fn drag_from_tree_to_cell_adds_favorite() {
        let mut st = state();
        click_row(&mut st, 1); // apre Internet? indice 1 = Internet
        assert_eq!(st.rows().len(), 4);
        // Browser è alla riga 2
        let from = row_center(&st, 2);
        let to = center(st.lay.cell(2, 1).unwrap());
        st.motion(from.0, from.1);
        st.press(from.0, from.1, Button::Left);
        st.motion(from.0 + 30.0, from.1 + 30.0);
        assert!(st.drag.as_ref().unwrap().active);
        st.motion(to.0, to.1);
        assert_eq!(st.hover, Some(Target::Cell(2, 1)));
        st.release(to.0, to.1, Button::Left);
        assert!(st.drag.is_none());
        let (f, _) = st.fav_at(2, 1).unwrap();
        assert!(f.link.ends_with("Browser.desktop"));
    }

    #[test]
    fn drag_cell_to_cell_swaps_and_drop_outside_cancels() {
        let mut st = state();
        let a = center(st.lay.cell(0, 0).unwrap());
        let b = center(st.lay.cell(3, 2).unwrap());
        st.motion(a.0, a.1);
        st.press(a.0, a.1, Button::Left);
        st.motion(b.0, b.1);
        st.release(b.0, b.1, Button::Left);
        assert!(st.fav_at(0, 0).is_none() && st.fav_at(3, 2).is_some());
        // trascina fuori dalla griglia: resta dov'è
        st.motion(b.0, b.1);
        st.press(b.0, b.1, Button::Left);
        st.motion(40.0, 300.0);
        st.release(40.0, 300.0, Button::Left);
        assert!(st.fav_at(3, 2).is_some());
    }

    #[test]
    fn missing_favorite_file_is_not_launched() {
        let mut st = state();
        let a = center(st.lay.cell(0, 0).unwrap());
        // il file /nonexistent/Editor.desktop non esiste: nessun lancio
        assert!(matches!(click(&mut st, a), Outcome::None));
        assert!(st.fav_at(0, 0).unwrap().1.is_none());
    }

    #[test]
    fn context_menu_add_and_remove() {
        let mut st = state();
        click_row(&mut st, 0); // apre Accessori
        let p = row_center(&st, 1); // Calculator
        st.press(p.0, p.1, Button::Right);
        let c = st.ctx.clone().unwrap();
        assert_eq!(c.items, vec![CtxItem::Launch, CtxItem::AddFavorite, CtxItem::AddToPanel, CtxItem::AddToDesktop]);
        let item = (c.x + 20.0, c.y + 4.0 + CTX_ITEM_H * 1.5);
        st.motion(item.0, item.1);
        assert_eq!(st.ctx.as_ref().unwrap().hover, Some(1));
        st.press(item.0, item.1, Button::Left);
        assert!(st.ctx.is_none());
        assert!(st.fav_at(1, 0).unwrap().0.link.ends_with("Calculator.desktop"));
        // ora il menu offre "Rimuovi"
        st.press(p.0, p.1, Button::Right);
        assert_eq!(st.ctx.as_ref().unwrap().items[1], CtxItem::RemoveFavorite);
        let c = st.ctx.clone().unwrap();
        st.press(c.x + 20.0, c.y + 4.0 + CTX_ITEM_H * 1.5, Button::Left);
        assert!(st.fav_at(1, 0).is_none());
        // tasto destro su una categoria: nessun menu
        st.press(row_center(&st, 0).0, row_center(&st, 0).1, Button::Right);
        assert!(st.ctx.is_none());
    }

    #[test]
    fn context_menu_stays_inside_the_window() {
        let mut st = state();
        let (w, h) = st.lay.size;
        let c = st.lay.cell(0, 0).unwrap().center();
        st.press(c.0, c.1, Button::Right);
        let _ = (w, h);
        let c = st.ctx.as_ref().unwrap();
        assert!(c.x + CTX_W <= st.lay.size.0 && c.y + c.height() <= st.lay.size.1);
        // Esc chiude il menu contestuale e non il programma
        assert!(matches!(st.key(Key::Escape), Outcome::Redraw));
        assert!(st.ctx.is_none());
    }

    #[test]
    fn scrolling_is_clamped() {
        let mut st = state();
        assert!(matches!(st.scroll_by(100.0), Outcome::None), "tutto sta nella lista: niente scorrimento");
        for c in [Category::Accessories, Category::Internet] {
            st.expanded.insert(c);
        }
        st.relayout(st.lay.size.0, st.lay.size.1);
        assert_eq!(st.scroll, 0.0);
        st.lay.list.h = 2.0 * ROW_H;
        assert!(matches!(st.scroll_by(1000.0), Outcome::Redraw));
        assert_eq!(st.scroll, (st.rows().len() as f32 - 2.0) * ROW_H);
        st.scroll_by(-1e6);
        assert_eq!(st.scroll, 0.0);
    }

    #[test]
    fn add_to_desktop_from_tree_and_from_favorite() {
        let dir = std::env::temp_dir().join(format!("lumeju-state-desk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut st = state();
        st.desktop_dir = Some(dir.clone());
        click_row(&mut st, 0); // apre Accessori
        let p = row_center(&st, 1); // Calculator
        st.press(p.0, p.1, Button::Right);
        let c = st.ctx.clone().unwrap();
        assert_eq!(c.items[3], CtxItem::AddToDesktop);
        st.press(c.x + 20.0, c.y + 4.0 + CTX_ITEM_H * 3.5, Button::Left);
        // il .desktop dell'app di prova non esiste ma il collegamento si crea (anche rotto)
        assert!(dir.join("Calculator.desktop").symlink_metadata().is_ok());
        // dal preferito (0,0) = Editor, file mancante: stessa cosa
        let cell = st.lay.cell(0, 0).unwrap().center();
        st.press(cell.0, cell.1, Button::Right);
        let c = st.ctx.clone().unwrap();
        assert_eq!(c.items, vec![CtxItem::Launch, CtxItem::RemoveFavorite, CtxItem::AddToDesktop]);
        st.press(c.x + 20.0, c.y + 4.0 + CTX_ITEM_H * 2.5, Button::Left);
        assert!(dir.join("Editor.desktop").symlink_metadata().is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }
}
