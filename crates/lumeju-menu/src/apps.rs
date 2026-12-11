//! Elenco delle applicazioni installate (cartelle `applications/` di XDG) e loro categorie.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::desktop::{self, DesktopEntry};

/// Categorie mostrate nell'albero (le "Main Categories" freedesktop, accorpate).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Accessories,
    Development,
    Education,
    Games,
    Graphics,
    Internet,
    Multimedia,
    Office,
    Science,
    Settings,
    System,
    Other,
}

impl Category {
    pub const ALL: [Category; 12] = [
        Category::Accessories,
        Category::Development,
        Category::Education,
        Category::Games,
        Category::Graphics,
        Category::Internet,
        Category::Multimedia,
        Category::Office,
        Category::Science,
        Category::Settings,
        Category::System,
        Category::Other,
    ];

    /// Parte finale dell'identificatore di traduzione (`menu-cat-<id>`).
    pub fn id(self) -> &'static str {
        match self {
            Category::Accessories => "accessories",
            Category::Development => "development",
            Category::Education => "education",
            Category::Games => "games",
            Category::Graphics => "graphics",
            Category::Internet => "internet",
            Category::Multimedia => "multimedia",
            Category::Office => "office",
            Category::Science => "science",
            Category::Settings => "settings",
            Category::System => "system",
            Category::Other => "other",
        }
    }

    /// Nome dell'icona del tema per la cartella.
    pub fn icon(self) -> &'static str {
        match self {
            Category::Accessories => "applications-accessories",
            Category::Development => "applications-development",
            Category::Education => "applications-education",
            Category::Games => "applications-games",
            Category::Graphics => "applications-graphics",
            Category::Internet => "applications-internet",
            Category::Multimedia => "applications-multimedia",
            Category::Office => "applications-office",
            Category::Science => "applications-science",
            Category::Settings => "preferences-system",
            Category::System => "applications-system",
            Category::Other => "applications-other",
        }
    }

    fn from_xdg(c: &str) -> Option<Category> {
        Some(match c {
            "Utility" => Category::Accessories,
            "Development" => Category::Development,
            "Education" => Category::Education,
            "Game" => Category::Games,
            "Graphics" => Category::Graphics,
            "Network" => Category::Internet,
            "AudioVideo" | "Audio" | "Video" => Category::Multimedia,
            "Office" => Category::Office,
            "Science" => Category::Science,
            "Settings" => Category::Settings,
            "System" => Category::System,
            _ => return None,
        })
    }

    /// Categoria di una voce: la prima, nell'ordine del file, che il menu conosce.
    pub fn of(entry: &DesktopEntry) -> Category {
        entry.categories.iter().find_map(|c| Category::from_xdg(c)).unwrap_or(Category::Other)
    }
}

#[derive(Clone, Debug)]
pub struct App {
    /// Identificatore del file desktop ("org.kde.konsole.desktop"; le sottocartelle diventano `-`).
    pub id: String,
    pub entry: DesktopEntry,
    pub category: Category,
}

/// Cartelle dati in ordine di priorità: XDG_DATA_HOME, poi XDG_DATA_DIRS.
pub fn data_dirs() -> Vec<PathBuf> {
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

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>, depth: u32) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            if depth < 4 {
                collect(root, &p, out, depth + 1);
            }
        } else if p.extension().is_some_and(|e| e == "desktop") {
            if let Ok(rel) = p.strip_prefix(root) {
                out.push((rel.to_string_lossy().replace('/', "-"), p.clone()));
            }
        }
    }
}

/// Legge tutte le applicazioni da `<dir>/applications` per ogni `dir`. A parità di id vince
/// la prima cartella (quindi quella dell'utente). Esclude le voci nascoste, quelle non
/// destinate a questo desktop e quelle con TryExec mancante. Ordine: per nome.
pub fn scan(dirs: &[PathBuf], locale: &str, current_desktop: &str) -> Vec<App> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for d in dirs {
        let root = d.join("applications");
        let mut files = Vec::new();
        collect(&root, &root, &mut files, 0);
        for (id, path) in files {
            // L'id si "prenota" anche se la voce poi è nascosta: un file dell'utente con
            // NoDisplay=true deve nascondere quello di sistema con lo stesso nome.
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some(entry) = desktop::parse_file(&path, locale) else { continue };
            if !entry.shown_in(current_desktop) || !entry.try_exec_ok() || entry.exec.trim().is_empty() {
                continue;
            }
            let category = Category::of(&entry);
            apps.push(App { id, entry, category });
        }
    }
    apps.sort_by_cached_key(|a| (a.entry.name.to_lowercase(), a.id.clone()));
    apps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, rel: &str, body: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lumeju-menu-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn app(name: &str, cat: &str) -> String {
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec=sh\nCategories={cat}\n")
    }

    #[test]
    fn category_mapping() {
        let mk = |c: &str| DesktopEntry { categories: c.split(';').map(String::from).collect(), ..Default::default() };
        assert_eq!(Category::of(&mk("Utility;TextEditor")), Category::Accessories);
        assert_eq!(Category::of(&mk("GTK;AudioVideo;Player")), Category::Multimedia);
        assert_eq!(Category::of(&mk("Network;WebBrowser")), Category::Internet);
        assert_eq!(Category::of(&mk("Qt;Foo")), Category::Other);
        assert_eq!(Category::of(&mk("")), Category::Other);
    }

    #[test]
    fn scan_priority_filters_and_sorting() {
        let user = tmp("user");
        let sys = tmp("sys");
        write(&sys, "applications/b.desktop", &app("Zeta", "Utility;"));
        write(&sys, "applications/a.desktop", &app("Alfa", "Network;"));
        write(&sys, "applications/hidden.desktop", &(app("Nascosta", "") + "NoDisplay=true\n"));
        write(&sys, "applications/sub/c.desktop", &app("Charlie", "Game;"));
        write(&sys, "applications/broken.desktop", &(app("Rotta", "") + "TryExec=non-esiste-xyz\n"));
        write(&sys, "applications/noexec.desktop", "[Desktop Entry]\nType=Application\nName=NoExec\n");
        write(&sys, "applications/notes.txt", "x");
        // la versione dell'utente prevale e può nascondere la voce di sistema
        write(&user, "applications/a.desktop", &app("Alfa utente", "Network;"));
        write(&user, "applications/b.desktop", &(app("Zeta", "") + "NoDisplay=true\n"));
        let apps = scan(&[user.clone(), sys.clone()], "", "Lumeju");
        let names: Vec<_> = apps.iter().map(|a| a.entry.name.as_str()).collect();
        assert_eq!(names, vec!["Alfa utente", "Charlie"]);
        assert_eq!(apps[1].id, "sub-c.desktop");
        assert_eq!(apps[1].category, Category::Games);
        let _ = std::fs::remove_dir_all(user);
        let _ = std::fs::remove_dir_all(sys);
    }

    #[test]
    fn category_ids_are_unique() {
        let ids: HashSet<_> = Category::ALL.iter().map(|c| c.id()).collect();
        assert_eq!(ids.len(), Category::ALL.len());
    }
}
