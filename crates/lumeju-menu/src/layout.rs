//! Geometria del menu (solo std, pixel logici). Tutte le misure vengono da qui:
//! l'altezza totale dipende dal numero di righe e colonne dei preferiti.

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
    #[cfg(test)]
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
}

pub const PAD: f32 = 12.0;
pub const HEADER_H: f32 = 48.0;
pub const SEARCH_H: f32 = 34.0;
/// Altezza di una riga dell'albero o dei risultati.
pub const ROW_H: f32 = 32.0;
/// Rientro per livello dell'albero.
pub const INDENT: f32 = 22.0;

/// Misure scelte dall'utente, già limitate a valori sensati.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dims {
    pub cols: u32,
    pub rows: u32,
    pub tile: f32,
    pub gap: f32,
    pub left_w: f32,
}

impl Dims {
    pub fn new(cols: u32, rows: u32, tile: u32, gap: u32, left_w: u32) -> Dims {
        Dims {
            cols: cols.clamp(1, 12),
            rows: rows.clamp(1, 20),
            tile: tile.clamp(48, 300) as f32,
            gap: gap.min(40) as f32,
            left_w: left_w.clamp(200, 800) as f32,
        }
    }

    /// Dimensioni che il menu chiede al compositore.
    pub fn natural_size(&self) -> (u32, u32) {
        let right_x = PAD + self.left_w + PAD;
        let w = right_x + self.cols as f32 * self.tile + (self.cols - 1) as f32 * self.gap + PAD;
        let h = PAD + self.rows as f32 * self.tile + (self.rows - 1) as f32 * self.gap + PAD;
        (w.ceil() as u32, h.ceil() as u32)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub size: (f32, f32),
    pub header: R,
    pub list: R,
    pub search: R,
    /// Linea che separa le due colonne: x e tratto verticale.
    pub separator_x: f32,
    /// Celle della griglia, per righe (indice = y * cols + x).
    pub cells: Vec<R>,
    pub cols: u32,
    pub rows: u32,
}

impl Layout {
    /// `w` e `h` sono le dimensioni concesse dal compositore. Se l'altezza è minore di quella
    /// richiesta i quadratini si rimpiccioliscono tutti insieme (restano quadrati, minimo
    /// 40 px) per far stare tutte le righe.
    pub fn new(d: &Dims, w: f32, h: f32) -> Layout {
        let right_x = PAD + d.left_w + PAD;
        let y0 = PAD;
        let tile = ((h - 2.0 * PAD - (d.rows - 1) as f32 * d.gap) / d.rows as f32).clamp(40.0, d.tile);
        let header = R::new(PAD, PAD, d.left_w, HEADER_H);
        let search = R::new(PAD, h - PAD - SEARCH_H, d.left_w, SEARCH_H);
        let list_top = header.bottom() + 8.0;
        let list = R::new(PAD, list_top, d.left_w, search.y - 8.0 - list_top);
        let mut cells = Vec::with_capacity((d.cols * d.rows) as usize);
        for y in 0..d.rows {
            for x in 0..d.cols {
                cells.push(R::new(
                    right_x + x as f32 * (tile + d.gap),
                    y0 + y as f32 * (tile + d.gap),
                    tile,
                    tile,
                ));
            }
        }
        Layout { size: (w, h), header, list, search, separator_x: right_x - PAD / 2.0, cells, cols: d.cols, rows: d.rows }
    }

    pub fn cell(&self, x: u32, y: u32) -> Option<R> {
        if x < self.cols && y < self.rows { self.cells.get((y * self.cols + x) as usize).copied() } else { None }
    }

    pub fn cell_at(&self, px: f32, py: f32) -> Option<(u32, u32)> {
        let i = self.cells.iter().position(|c| c.contains(px, py))? as u32;
        Some((i % self.cols, i / self.cols))
    }
}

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

/// Spezza `text` in al massimo `max_lines` righe larghe al più `max_w`, andando a capo
/// tra le parole; l'ultima riga si accorcia con "…" se il testo non ci sta.
pub fn fit_lines(text: &str, max_w: f32, max_lines: usize, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut words = text.split_whitespace().peekable();
    while let Some(w) = words.next() {
        let cand = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if measure(&cand) <= max_w {
            cur = cand;
            continue;
        }
        if cur.is_empty() {
            // parola più larga della riga: si accorcia lei
            cur = w.to_string();
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = w.to_string();
        }
        if lines.len() + 1 == max_lines {
            // ultima riga: tutto il resto, accorciato
            for rest in words.by_ref() {
                cur.push(' ');
                cur.push_str(rest);
            }
            break;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    let n = lines.len();
    if n > 0 {
        let last = ellipsize(&lines[n - 1], max_w, measure);
        lines[n - 1] = last;
    }
    // una prima riga troppo larga (parola unica) si accorcia anch'essa
    for l in lines.iter_mut() {
        if measure(l) > max_w {
            *l = ellipsize(l, max_w, measure);
        }
    }
    lines.truncate(max_lines);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: &str) -> f32 {
        s.chars().count() as f32 * 7.0
    }

    #[test]
    fn size_grows_with_rows_and_cols() {
        let a = Dims::new(4, 7, 80, 8, 320).natural_size();
        let b = Dims::new(5, 3, 80, 8, 320).natural_size();
        assert!(a.1 > b.1 && b.0 > a.0);
        // 12 + 320 + 12 + 5*80 + 4*8 + 12 = 788;  12 + 7*80 + 6*8 + 12 = 632
        assert_eq!(Dims::new(5, 7, 80, 8, 320).natural_size(), (788, 632));
    }

    #[test]
    fn dims_are_clamped() {
        let d = Dims::new(0, 99, 5, 500, 1);
        assert_eq!((d.cols, d.rows), (1, 20));
        assert_eq!((d.tile, d.gap, d.left_w), (48.0, 40.0, 200.0));
    }

    #[test]
    fn layout_cells_and_hit_testing() {
        let d = Dims::new(4, 7, 104, 8, 320);
        let (w, h) = d.natural_size();
        let l = Layout::new(&d, w as f32, h as f32);
        assert_eq!(l.cells.len(), 28);
        assert!(l.cells.iter().all(|c| c.w == c.h), "tutti quadrati");
        let c = l.cell(2, 3).unwrap();
        assert_eq!(l.cell_at(c.x + 1.0, c.y + 1.0), Some((2, 3)));
        assert_eq!(l.cell_at(c.right() + 1.0, c.y + 1.0), None, "nello spazio tra due celle");
        assert!(l.cell(4, 0).is_none() && l.cell(0, 7).is_none());
        // tutto dentro la finestra
        assert!(l.cells.iter().all(|r| r.right() <= w as f32 && r.bottom() <= h as f32));
        assert!(l.list.h > 100.0 && l.list.bottom() < l.search.y);
    }

    #[test]
    fn short_window_shrinks_tiles() {
        let d = Dims::new(4, 7, 104, 8, 320);
        let (w, _) = d.natural_size();
        let l = Layout::new(&d, w as f32, 600.0);
        let last = l.cell(0, 6).unwrap();
        assert!(last.bottom() <= 600.0 - PAD + 0.01, "{}", last.bottom());
        assert!(last.h < 104.0 && last.h >= 40.0 && last.w == last.h, "sempre quadrati");
    }

    #[test]
    fn ellipsis() {
        assert_eq!(ellipsize("ciao", 100.0, &m), "ciao");
        let e = ellipsize("Gestione pacchetti", 70.0, &m);
        assert!(e.ends_with('…') && m(&e) <= 70.0, "{e}");
        assert_eq!(ellipsize("abc", 5.0, &m), "…");
    }

    #[test]
    fn line_fitting() {
        assert_eq!(fit_lines("Terminal", 80.0, 2, &m), vec!["Terminal"]);
        assert_eq!(fit_lines("File Manager", 70.0, 2, &m), vec!["File", "Manager"]);
        assert_eq!(fit_lines("Package Manager", 100.0, 2, &m), vec!["Package", "Manager"]);
        let l = fit_lines("Uno due tre quattro cinque sei sette", 70.0, 2, &m);
        assert_eq!(l.len(), 2);
        assert!(l[1].ends_with('…') && l.iter().all(|s| m(s) <= 70.0), "{l:?}");
        let l = fit_lines("Supercalifragilistichespiralidoso", 70.0, 2, &m);
        assert_eq!(l.len(), 1);
        assert!(m(&l[0]) <= 70.0);
        assert!(fit_lines("", 70.0, 2, &m).is_empty());
    }
}
