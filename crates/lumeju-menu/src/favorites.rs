//! Preferiti: la griglia di collegamenti (x, y, file .desktop) e il suo salvataggio dentro
//! `lumeju-menu.conf`, riscrivendo soltanto i blocchi `[[favorites]]` e lasciando il resto
//! del file (commenti compresi) com'è. Il file contiene TUTTE le celle della griglia: quelle
//! occupate hanno `link`, quelle vuote solo `x` e `y`.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fav {
    pub x: u32,
    pub y: u32,
    /// Come l'ha scritto l'utente (può avere "~/"): si riscrive uguale.
    pub link: String,
}

#[derive(Clone, Debug, Default)]
pub struct Favorites {
    pub items: Vec<Fav>,
    pub cols: u32,
    pub rows: u32,
}

/// "~/x" -> "$HOME/x". Gli altri percorsi restano uguali.
pub fn expand(link: &str) -> PathBuf {
    if let Some(rest) = link.strip_prefix("~/") {
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join(rest);
        }
    }
    PathBuf::from(link)
}

/// Come scrivere un percorso nel file: sotto la home diventa "~/...".
pub fn compact(path: &Path) -> String {
    if let Some(h) = std::env::var_os("HOME") {
        if let Ok(rest) = path.strip_prefix(&h) {
            return format!("~/{}", rest.to_string_lossy());
        }
    }
    path.to_string_lossy().into_owned()
}

impl Favorites {
    pub fn new(cols: u32, rows: u32, items: Vec<Fav>) -> Favorites {
        // Voci con la stessa cella: vale la prima. Quelle fuori griglia restano nell'elenco
        // (non si vedono, ma si riscrivono: ridurre la griglia non cancella nulla).
        let mut out: Vec<Fav> = Vec::new();
        for f in items {
            if out.iter().any(|o| o.x == f.x && o.y == f.y) {
                eprintln!("lumeju-menu: due preferiti nella cella ({}, {}): tengo il primo", f.x, f.y);
                continue;
            }
            out.push(f);
        }
        Favorites { items: out, cols, rows }
    }

    pub fn inside(&self, x: u32, y: u32) -> bool {
        x < self.cols && y < self.rows
    }

    pub fn at(&self, x: u32, y: u32) -> Option<usize> {
        self.items.iter().position(|f| f.x == x && f.y == y)
    }

    pub fn contains(&self, link: &str) -> bool {
        let e = expand(link);
        self.items.iter().any(|f| expand(&f.link) == e)
    }

    /// Prima cella libera della griglia, per righe dall'alto a sinistra.
    pub fn first_free(&self) -> Option<(u32, u32)> {
        (0..self.rows).flat_map(|y| (0..self.cols).map(move |x| (x, y))).find(|&(x, y)| self.at(x, y).is_none())
    }

    /// Aggiunge nella prima cella libera. False se la griglia è piena o c'è già.
    pub fn add(&mut self, link: &str) -> bool {
        if self.contains(link) {
            return false;
        }
        match self.first_free() {
            Some((x, y)) => {
                self.items.push(Fav { x, y, link: link.to_string() });
                true
            }
            None => false,
        }
    }

    /// Mette `link` nella cella (x, y), trascinato da fuori (albero, ricerca).
    /// Se la cella è occupata il vecchio occupante va nella prima cella libera; se non ce
    /// n'è, non si fa nulla. Se `link` era già nei preferiti si sposta, non si duplica.
    pub fn drop_new(&mut self, link: &str, x: u32, y: u32) -> bool {
        if !self.inside(x, y) {
            return false;
        }
        if let Some(i) = self.items.iter().position(|f| expand(&f.link) == expand(link)) {
            let (sx, sy) = (self.items[i].x, self.items[i].y);
            return self.move_cell(sx, sy, x, y);
        }
        if let Some(i) = self.at(x, y) {
            let Some((fx, fy)) = self.first_free() else { return false };
            self.items[i].x = fx;
            self.items[i].y = fy;
        }
        self.items.push(Fav { x, y, link: link.to_string() });
        true
    }

    /// Sposta la voce della cella (sx, sy) in (tx, ty); se è occupata le scambia.
    pub fn move_cell(&mut self, sx: u32, sy: u32, tx: u32, ty: u32) -> bool {
        if !self.inside(tx, ty) || (sx, sy) == (tx, ty) {
            return false;
        }
        let Some(a) = self.at(sx, sy) else { return false };
        if let Some(b) = self.at(tx, ty) {
            self.items[b].x = sx;
            self.items[b].y = sy;
        }
        self.items[a].x = tx;
        self.items[a].y = ty;
        true
    }

    /// Tutte le celle da scrivere nel file: ogni cella della griglia per righe (con `link` se
    /// occupata, senza se vuota), poi le voci rimaste fuori griglia (con il loro `link`).
    pub fn cells(&self) -> Vec<(u32, u32, Option<String>)> {
        let mut v = Vec::new();
        for y in 0..self.rows {
            for x in 0..self.cols {
                v.push((x, y, self.at(x, y).map(|i| self.items[i].link.clone())));
            }
        }
        for f in self.items.iter().filter(|f| !self.inside(f.x, f.y)) {
            v.push((f.x, f.y, Some(f.link.clone())));
        }
        v
    }

    pub fn remove_at(&mut self, x: u32, y: u32) -> bool {
        match self.at(x, y) {
            Some(i) => {
                self.items.remove(i);
                true
            }
            None => false,
        }
    }
}

fn toml_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Il testo del file con i blocchi `[[favorites]]` sostituiti da quelli di `cells`.
/// Err se i preferiti sono scritti in una forma che non si può riscrivere in sicurezza
/// (`favorites = [ ... ]`).
pub fn render_conf(original: &str, cells: &[(u32, u32, Option<String>)]) -> Result<String, String> {
    let mut kept: Vec<&str> = Vec::new();
    let mut in_block = false;
    for line in original.lines() {
        let t = line.trim();
        if t.starts_with("[[") && t.trim_end_matches(|c: char| c.is_whitespace()).starts_with("[[favorites]]") {
            in_block = true;
            continue;
        }
        if t.starts_with('[') {
            in_block = false;
        } else if !in_block {
            let key = t.split('=').next().unwrap_or("").trim();
            if key == "favorites" && t.contains('=') {
                return Err("'favorites' è scritto come elenco in linea: usa i blocchi [[favorites]]".into());
            }
        }
        if in_block {
            // dentro un blocco si buttano chiavi e righe vuote, si tengono i commenti
            if t.starts_with('#') {
                kept.push(line);
            }
            continue;
        }
        kept.push(line);
    }
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    if !cells.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        let blocks: Vec<String> = cells
            .iter()
            .map(|(x, y, link)| match link {
                Some(l) => format!("[[favorites]]\nx = {x}\ny = {y}\nlink = {}\n", toml_string(l)),
                None => format!("[[favorites]]\nx = {x}\ny = {y}\n"),
            })
            .collect();
        out.push_str(&blocks.join("\n"));
    }
    Ok(out)
}

/// Salva i preferiti in `path` (di solito ~/.config/lumeju/lumeju-menu.conf), in modo atomico.
pub fn save(path: &Path, favs: &Favorites) -> std::io::Result<()> {
    // Se il file è un collegamento simbolico si scrive nel file vero.
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let original = match std::fs::read_to_string(&target) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let text = render_conf(&original, &favs.cells()).map_err(|m| std::io::Error::new(std::io::ErrorKind::InvalidData, m))?;
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = target.clone().into_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fav(x: u32, y: u32, l: &str) -> Fav {
        Fav { x, y, link: l.into() }
    }

    fn grid() -> Favorites {
        Favorites::new(3, 2, vec![fav(0, 0, "/a.desktop"), fav(2, 1, "/b.desktop")])
    }

    #[test]
    fn duplicate_cells_keep_the_first() {
        let f = Favorites::new(3, 2, vec![fav(0, 0, "/a"), fav(0, 0, "/b")]);
        assert_eq!(f.items.len(), 1);
        assert_eq!(f.items[0].link, "/a");
    }

    #[test]
    fn add_fills_first_free_cell_and_refuses_duplicates() {
        let mut f = grid();
        assert!(f.add("/c.desktop"));
        assert_eq!(f.items.last().unwrap(), &fav(1, 0, "/c.desktop"));
        assert!(!f.add("/c.desktop"));
        assert!(f.add("/d.desktop") && f.add("/e.desktop") && f.add("/f.desktop"));
        assert_eq!(f.first_free(), None);
        assert!(!f.add("/g.desktop"));
    }

    #[test]
    fn move_swaps_when_occupied() {
        let mut f = grid();
        assert!(f.move_cell(0, 0, 2, 1));
        assert_eq!(f.items[f.at(2, 1).unwrap()].link, "/a.desktop");
        assert_eq!(f.items[f.at(0, 0).unwrap()].link, "/b.desktop");
        assert!(f.move_cell(2, 1, 1, 1));
        assert!(f.at(2, 1).is_none());
        assert!(!f.move_cell(1, 1, 9, 9));
        assert!(!f.move_cell(1, 0, 0, 0), "cella di partenza vuota");
    }

    #[test]
    fn drop_new_displaces_to_free_cell() {
        let mut f = grid();
        assert!(f.drop_new("/n.desktop", 0, 0));
        assert_eq!(f.items[f.at(0, 0).unwrap()].link, "/n.desktop");
        assert_eq!(f.items[f.at(1, 0).unwrap()].link, "/a.desktop");
        // già presente: si sposta senza duplicare
        assert!(f.drop_new("/b.desktop", 1, 1));
        assert_eq!(f.items.iter().filter(|i| i.link == "/b.desktop").count(), 1);
        assert!(f.at(1, 1).is_some() && f.at(2, 1).is_none());
        assert!(!f.drop_new("/z.desktop", 5, 5));
    }

    #[test]
    fn drop_new_on_full_grid_changes_nothing() {
        let mut f = Favorites::new(1, 1, vec![fav(0, 0, "/a")]);
        assert!(!f.drop_new("/b", 0, 0));
        assert_eq!(f.items, vec![fav(0, 0, "/a")]);
    }

    #[test]
    fn out_of_grid_items_survive() {
        let mut f = Favorites::new(2, 1, vec![fav(5, 5, "/fuori")]);
        assert!(f.add("/a"));
        assert!(f.items.iter().any(|i| i.link == "/fuori"));
    }

    #[test]
    fn remove() {
        let mut f = grid();
        assert!(f.remove_at(0, 0));
        assert!(!f.remove_at(0, 0));
        assert_eq!(f.items.len(), 1);
    }

    const CONF: &str = "# Override\n[grid]\ncols = 5   # larghezza\nrows = 3\n\n# Stato dinamico\n[[favorites]]\nx = 0\ny = 0\nlink = \"/old.desktop\"\n\n[[favorites]]\nx = 1\ny = 0\nlink = \"/old2.desktop\"\n\n[window]\nmargin_x = 4\n";

    fn cells(v: &[Fav]) -> Vec<(u32, u32, Option<String>)> {
        v.iter().map(|f| (f.x, f.y, Some(f.link.clone()))).collect()
    }

    #[test]
    fn cells_cover_the_whole_grid() {
        let c = grid().cells();
        assert_eq!(c.len(), 6);
        assert_eq!(c[0], (0, 0, Some("/a.desktop".into())));
        assert_eq!(c[1], (1, 0, None));
        assert_eq!(c[5], (2, 1, Some("/b.desktop".into())));
        // le voci fuori griglia si conservano in coda
        let f = Favorites::new(1, 1, vec![fav(0, 0, "/a"), fav(7, 7, "/fuori")]);
        assert_eq!(f.cells(), vec![(0, 0, Some("/a".into())), (7, 7, Some("/fuori".into()))]);
    }

    #[test]
    fn empty_cells_are_written_with_coordinates_only() {
        let out = render_conf("", &grid().cells()).unwrap();
        assert!(out.starts_with("[[favorites]]\nx = 0\ny = 0\nlink = \"/a.desktop\"\n\n[[favorites]]\nx = 1\ny = 0\n\n[[favorites]]\nx = 2\ny = 0\n"));
        assert_eq!(out.matches("[[favorites]]").count(), 6);
        assert_eq!(out.matches("link").count(), 2);
    }

    #[test]
    fn rewrite_keeps_everything_else() {
        let out = render_conf(CONF, &cells(&[fav(3, 1, "~/a \"b\".desktop")])).unwrap();
        assert!(out.starts_with("# Override\n[grid]\ncols = 5   # larghezza\nrows = 3\n\n# Stato dinamico\n"));
        assert!(out.contains("[window]\nmargin_x = 4\n"));
        assert!(!out.contains("old"));
        assert!(out.ends_with("[[favorites]]\nx = 3\ny = 1\nlink = \"~/a \\\"b\\\".desktop\"\n"));
        assert_eq!(out.matches("[[favorites]]").count(), 1);
    }

    #[test]
    fn rewrite_is_stable() {
        let favs = cells(&[fav(0, 0, "/a"), fav(1, 0, "/b")]);
        let once = render_conf(CONF, &favs).unwrap();
        let twice = render_conf(&once, &favs).unwrap();
        assert_eq!(once, twice);
    }

    #[test]
    fn rewrite_from_empty_and_to_empty() {
        let out = render_conf("", &cells(&[fav(0, 0, "/a")])).unwrap();
        assert_eq!(out, "[[favorites]]\nx = 0\ny = 0\nlink = \"/a\"\n");
        let none = render_conf(CONF, &[]).unwrap();
        assert!(!none.contains("favorites") && none.contains("[window]"));
        assert_eq!(render_conf("", &[]).unwrap(), "");
    }

    #[test]
    fn inline_favorites_are_refused() {
        assert!(render_conf("favorites = [ {x=0,y=0,link=\"/a\"} ]\n", &[]).is_err());
    }

    #[test]
    fn save_roundtrip_on_disk() {
        let dir = std::env::temp_dir().join(format!("lumeju-fav-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("sub/lumeju-menu.conf");
        save(&p, &Favorites::new(1, 1, vec![fav(0, 0, "/a")])).unwrap();
        save(&p, &Favorites::new(2, 1, vec![fav(1, 0, "/b")])).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert_eq!(t, "[[favorites]]\nx = 0\ny = 0\n\n[[favorites]]\nx = 1\ny = 0\nlink = \"/b\"\n");
        assert!(!dir.join("sub/lumeju-menu.conf.tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
