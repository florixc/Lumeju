//! "Aggiungi al desktop": un collegamento simbolico al file .desktop nella cartella del
//! desktop (quella che mostra pcmanfm-qt). Solo std.

use std::path::{Path, PathBuf};

/// Valore di `XDG_DESKTOP_DIR` in un file `user-dirs.dirs`, con `$HOME` espanso.
fn parse_user_dirs(text: &str, home: &Path) -> Option<PathBuf> {
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("XDG_DESKTOP_DIR=") else { continue };
        let v = rest.trim().trim_matches('"');
        if v.is_empty() {
            return None;
        }
        let p = match v.strip_prefix("$HOME") {
            Some(tail) => PathBuf::from(format!("{}{}", home.display(), tail)),
            None => PathBuf::from(v),
        };
        return p.is_absolute().then_some(p);
    }
    None
}

/// Cartella del desktop: `XDG_DESKTOP_DIR` da ~/.config/user-dirs.dirs, altrimenti ~/Desktop.
pub fn desktop_dir() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let conf = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let from_file = std::fs::read_to_string(conf.join("user-dirs.dirs")).ok().and_then(|t| parse_user_dirs(&t, &home));
    Some(from_file.unwrap_or_else(|| home.join("Desktop")))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Added {
    /// Collegamento creato in questo percorso.
    Created(PathBuf),
    /// Nella cartella c'era già un file con quel nome: non si tocca.
    AlreadyThere(PathBuf),
}

/// Crea `<dir>/<nome del file>` come collegamento simbolico a `src` (percorso assoluto).
/// Crea la cartella se manca. Non sovrascrive mai nulla.
pub fn add_to_desktop(src: &Path, dir: &Path) -> std::io::Result<Added> {
    let name = src
        .file_name()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "percorso senza nome di file"))?;
    let src = if src.is_absolute() { src.to_path_buf() } else { std::env::current_dir()?.join(src) };
    std::fs::create_dir_all(dir)?;
    let target = dir.join(name);
    // symlink_metadata: vede anche un collegamento rotto, che `exists()` direbbe assente
    if target.symlink_metadata().is_ok() {
        return Ok(Added::AlreadyThere(target));
    }
    std::os::unix::fs::symlink(&src, &target)?;
    Ok(Added::Created(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lumeju-shortcut-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn user_dirs_parsing() {
        let home = Path::new("/home/u");
        let t = "# c\nXDG_DOWNLOAD_DIR=\"$HOME/Download\"\nXDG_DESKTOP_DIR=\"$HOME/Scrivania\"\n";
        assert_eq!(parse_user_dirs(t, home), Some(PathBuf::from("/home/u/Scrivania")));
        assert_eq!(parse_user_dirs("XDG_DESKTOP_DIR=\"/data/desk\"\n", home), Some(PathBuf::from("/data/desk")));
        assert_eq!(parse_user_dirs("XDG_DESKTOP_DIR=\"\"\n", home), None);
        assert_eq!(parse_user_dirs("XDG_DESKTOP_DIR=\"relativo\"\n", home), None);
        assert_eq!(parse_user_dirs("niente\n", home), None);
    }

    #[test]
    fn creates_a_symlink_and_never_overwrites() {
        let base = tmp("a");
        let src = base.join("app.desktop");
        std::fs::write(&src, "[Desktop Entry]\n").unwrap();
        let desk = base.join("nuova/Desktop");
        let r = add_to_desktop(&src, &desk).unwrap();
        assert_eq!(r, Added::Created(desk.join("app.desktop")));
        assert_eq!(std::fs::read_link(desk.join("app.desktop")).unwrap(), src);
        assert_eq!(add_to_desktop(&src, &desk).unwrap(), Added::AlreadyThere(desk.join("app.desktop")));
        // un file vero con lo stesso nome resta intatto
        let other = base.join("altro/app2.desktop");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::write(&other, "x").unwrap();
        std::fs::write(desk.join("app2.desktop"), "mio").unwrap();
        assert!(matches!(add_to_desktop(&other, &desk).unwrap(), Added::AlreadyThere(_)));
        assert_eq!(std::fs::read_to_string(desk.join("app2.desktop")).unwrap(), "mio");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn broken_symlink_counts_as_present() {
        let base = tmp("b");
        let desk = base.join("d");
        std::fs::create_dir_all(&desk).unwrap();
        std::os::unix::fs::symlink("/non/esiste", desk.join("x.desktop")).unwrap();
        assert!(matches!(add_to_desktop(Path::new("/usr/share/x.desktop"), &desk).unwrap(), Added::AlreadyThere(_)));
        let _ = std::fs::remove_dir_all(base);
    }
}
