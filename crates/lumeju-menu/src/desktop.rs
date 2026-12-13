//! Lettura dei file .desktop (solo std): nome tradotto, icona, categorie, comando.
//! Segue la specifica freedesktop "Desktop Entry" per le parti che servono a un menu.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopEntry {
    /// Percorso del file da cui viene.
    pub path: PathBuf,
    pub name: String,
    pub generic_name: String,
    pub comment: String,
    pub icon: String,
    pub exec: String,
    pub try_exec: String,
    pub working_dir: String,
    pub terminal: bool,
    pub no_display: bool,
    pub hidden: bool,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
}

/// Valore con le sequenze di escape del formato (\s \n \t \r \\). `\;` si tratta altrove.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Elenco separato da `;` (con `\;` per un punto e virgola vero). Le voci vuote si scartano.
fn split_list(s: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' if it.peek() == Some(&';') => {
                cur.push(';');
                it.next();
            }
            ';' => {
                items.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    items.push(cur);
    items.into_iter().map(|x| unescape(x.trim())).filter(|x| !x.is_empty()).collect()
}

/// Chiavi di lingua da provare, dalla più specifica: "it_IT.UTF-8@euro" ->
/// ["it_IT@euro", "it_IT", "it@euro", "it"].
pub fn locale_keys(locale: &str) -> Vec<String> {
    let base = locale.split('.').next().unwrap_or("");
    let (lang_country, modifier) = match locale.split_once('@') {
        Some((_, m)) => (base.split('@').next().unwrap_or(""), Some(m)),
        None => (base, None),
    };
    let (lang, country) = match lang_country.split_once('_') {
        Some((l, c)) => (l, Some(c)),
        None => (lang_country, None),
    };
    let mut v = Vec::new();
    if lang.is_empty() || lang == "C" || lang == "POSIX" {
        return v;
    }
    if let (Some(c), Some(m)) = (country, modifier) {
        v.push(format!("{lang}_{c}@{m}"));
    }
    if let Some(c) = country {
        v.push(format!("{lang}_{c}"));
    }
    if let Some(m) = modifier {
        v.push(format!("{lang}@{m}"));
    }
    v.push(lang.to_string());
    v
}

/// Lingua dell'ambiente nel formato POSIX ("it_IT.UTF-8"): LC_ALL, LC_MESSAGES, LANG.
pub fn env_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find(|v| !v.is_empty())
        .unwrap_or_default()
}

/// Cerca `key` nella lingua più specifica disponibile, poi senza lingua.
fn localized(group: &[(String, String)], key: &str, keys: &[String]) -> Option<String> {
    for k in keys {
        let want = format!("{key}[{k}]");
        if let Some((_, v)) = group.iter().find(|(n, _)| *n == want) {
            return Some(v.clone());
        }
    }
    group.iter().find(|(n, _)| n == key).map(|(_, v)| v.clone())
}

/// Legge un file .desktop. `locale` è nel formato POSIX (vuoto = nessuna traduzione).
/// Restituisce None se non si legge, o se non è di tipo Application.
pub fn parse_file(path: &Path, locale: &str) -> Option<DesktopEntry> {
    let text = std::fs::read_to_string(path).ok()?;
    parse_str(&text, path, locale)
}

pub fn parse_str(text: &str, path: &Path, locale: &str) -> Option<DesktopEntry> {
    let mut group: Vec<(String, String)> = Vec::new();
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            // Solo [Desktop Entry]: le altre sezioni ([Desktop Action ...]) si ignorano.
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            group.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let keys = locale_keys(locale);
    let get = |k: &str| group.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    if get("Type") != Some("Application") {
        return None;
    }
    let flag = |k: &str| get(k) == Some("true");
    let loc = |k: &str| localized(&group, k, &keys).map(|v| unescape(&v)).unwrap_or_default();
    let list = |k: &str| get(k).map(split_list).unwrap_or_default();
    let kw = localized(&group, "Keywords", &keys).map(|v| split_list(&v)).unwrap_or_default();
    let mut name = loc("Name");
    if name.is_empty() {
        // Un menu senza nome non ha senso: si usa il nome del file.
        name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    }
    Some(DesktopEntry {
        path: path.to_path_buf(),
        name,
        generic_name: loc("GenericName"),
        comment: loc("Comment"),
        icon: get("Icon").map(unescape).unwrap_or_default(),
        exec: get("Exec").map(str::to_string).unwrap_or_default(),
        try_exec: get("TryExec").map(unescape).unwrap_or_default(),
        working_dir: get("Path").map(unescape).unwrap_or_default(),
        terminal: flag("Terminal"),
        no_display: flag("NoDisplay"),
        hidden: flag("Hidden"),
        categories: list("Categories"),
        keywords: kw,
        only_show_in: list("OnlyShowIn"),
        not_show_in: list("NotShowIn"),
    })
}

impl DesktopEntry {
    /// Il file dice che questa voce va mostrata nei menu del desktop `current`
    /// (XDG_CURRENT_DESKTOP, separato da `:`)?
    pub fn shown_in(&self, current: &str) -> bool {
        if self.no_display || self.hidden {
            return false;
        }
        let cur: Vec<&str> = current.split(':').filter(|s| !s.is_empty()).collect();
        if !self.only_show_in.is_empty() && !self.only_show_in.iter().any(|d| cur.contains(&d.as_str())) {
            return false;
        }
        !self.not_show_in.iter().any(|d| cur.contains(&d.as_str()))
    }

    /// TryExec (se c'è) deve trovarsi: percorso assoluto eseguibile, oppure in PATH.
    pub fn try_exec_ok(&self) -> bool {
        if self.try_exec.is_empty() {
            return true;
        }
        find_in_path(&self.try_exec).is_some()
    }

    /// Il programma del comando esiste? (Per le voci dei preferiti, che si mostrano spente se no.)
    pub fn runnable(&self) -> bool {
        if !self.try_exec_ok() {
            return false;
        }
        match exec_argv(&self.exec, self) {
            Some(argv) => find_in_path(&argv[0]).is_some(),
            None => false,
        }
    }
}

pub fn find_in_path(prog: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let is_exec = |p: &Path| p.metadata().map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false);
    if prog.contains('/') {
        let p = PathBuf::from(prog);
        return is_exec(&p).then_some(p);
    }
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/local/bin:/usr/bin:/bin".into());
    // Cartelle standard anche se la sessione grafica non le ha nel PATH:
    // su Debian i giochi sono in /usr/games, e il PATH di labwc via display
    // manager spesso non lo include. Senza queste, TryExec=xbill falliva
    // e il gioco spariva dal menu finché un nuovo login non sistemava il PATH.
    let mut dirs: Vec<String> = path.split(':').filter(|d| !d.is_empty()).map(|d| d.to_string()).collect();
    for d in ["/usr/local/sbin", "/usr/local/bin", "/usr/sbin", "/usr/bin", "/sbin", "/bin", "/usr/local/games", "/usr/games"] {
        if !dirs.iter().any(|x| x == d) { dirs.push(d.to_string()); }
    }
    dirs.iter().map(|d| Path::new(d).join(prog)).find(|p| is_exec(p))
}

/// Divide la riga Exec in argomenti, come dice la specifica: spazi, virgolette doppie con
/// `\"`, `\\`, `` \` `` e `\$` come escape. I codici campo si trattano dopo (`expand_field_codes`).
fn split_exec(s: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut have = false;
    let mut in_q = false;
    let mut in_s = false;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if !in_s => {
                in_q = !in_q;
                have = true;
            }
            '\'' if !in_q => {
                in_s = !in_s;
                have = true;
            }
            '\\' if in_q => match it.peek() {
                Some(&n) if matches!(n, '"' | '`' | '$' | '\\') => {
                    cur.push(n);
                    it.next();
                }
                _ => cur.push('\\'),
            },
            c if c.is_whitespace() && !in_q && !in_s => {
                if have {
                    args.push(std::mem::take(&mut cur));
                    have = false;
                }
            }
            c => {
                cur.push(c);
                have = true;
            }
        }
    }
    if have {
        args.push(cur);
    }
    args
}

/// Sostituisce i codici campo: %f %F %u %U (nessun file: spariscono), %i (icona), %c (nome),
/// %k (percorso del file), %% (un %), gli altri (%d %D %n %N %v %m, obsoleti) spariscono.
fn expand_field_codes(arg: &str, entry: &DesktopEntry) -> Option<Vec<String>> {
    if arg == "%i" {
        // "%i" è due argomenti: --icon <nome>
        return Some(if entry.icon.is_empty() { vec![] } else { vec!["--icon".into(), entry.icon.clone()] });
    }
    let mut out = String::new();
    let mut it = arg.chars();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('%') => out.push('%'),
            Some('c') => out.push_str(&entry.name),
            Some('k') => out.push_str(&entry.path.to_string_lossy()),
            Some(_) => {}
            None => return None, // '%' finale: riga malformata
        }
    }
    // Un argomento fatto solo di codici (es. "%U") sparisce del tutto.
    if out.is_empty() && arg.starts_with('%') && arg != "%%" {
        return Some(vec![]);
    }
    Some(vec![out])
}

/// Argomenti pronti per l'esecuzione (senza terminale). None se la riga è vuota o malformata.
pub fn exec_argv(exec: &str, entry: &DesktopEntry) -> Option<Vec<String>> {
    let mut argv = Vec::new();
    for a in split_exec(exec) {
        argv.extend(expand_field_codes(&a, entry)?);
    }
    (!argv.is_empty()).then_some(argv)
}

/// Comando completo da lanciare: se `Terminal=true` lo antepone `terminal` (es. "foot -e").
pub fn launch_argv(entry: &DesktopEntry, terminal: &str) -> Option<Vec<String>> {
    let argv = exec_argv(&entry.exec, entry)?;
    if !entry.terminal {
        return Some(argv);
    }
    let mut full = split_exec(terminal);
    if full.is_empty() {
        return Some(argv);
    }
    full.extend(argv);
    Some(full)
}

/// Lancia il programma in un processo separato (nuovo gruppo di processi, senza stdin/out/err),
/// che resta vivo anche quando il menu termina.
pub fn spawn(entry: &DesktopEntry, terminal: &str) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let argv = launch_argv(entry, terminal)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "riga Exec vuota o non valida"))?;
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    if !entry.working_dir.is_empty() && Path::new(&entry.working_dir).is_dir() {
        cmd.current_dir(&entry.working_dir);
    }
    // Il figlio non si aspetta: quando il menu esce, init lo adotta. Mentre il menu è
    // vivo resterebbe zombie, ma il menu esce subito dopo il lancio.
    cmd.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# commento\n[Desktop Entry]\nType=Application\nName=Terminal\nName[it]=Terminale\nName[it_IT]=Terminale di sistema\nName[de]=Konsole\nGenericName=Emulatore\nIcon=utilities-terminal\nExec=foot --title \"A \\\"b\\\"\" %U\nCategories=System;TerminalEmulator;\nKeywords=shell;cmd\\;x;\nTerminal=false\n[Desktop Action new]\nName=Nuova\nExec=foot --new\n";

    fn entry(locale: &str) -> DesktopEntry {
        parse_str(SAMPLE, Path::new("/x/foot.desktop"), locale).unwrap()
    }

    #[test]
    fn locale_key_order() {
        assert_eq!(locale_keys("it_IT.UTF-8@euro"), vec!["it_IT@euro", "it_IT", "it@euro", "it"]);
        assert_eq!(locale_keys("it_IT.UTF-8"), vec!["it_IT", "it"]);
        assert_eq!(locale_keys("en"), vec!["en"]);
        assert!(locale_keys("C").is_empty());
        assert!(locale_keys("").is_empty());
    }

    #[test]
    fn picks_the_best_translation() {
        assert_eq!(entry("it_IT.UTF-8").name, "Terminale di sistema");
        assert_eq!(entry("it_CH.UTF-8").name, "Terminale");
        assert_eq!(entry("fr_FR.UTF-8").name, "Terminal");
        assert_eq!(entry("").name, "Terminal");
    }

    #[test]
    fn reads_fields_and_ignores_action_groups() {
        let e = entry("");
        assert_eq!(e.icon, "utilities-terminal");
        assert_eq!(e.categories, vec!["System", "TerminalEmulator"]);
        assert_eq!(e.keywords, vec!["shell", "cmd;x"]);
        assert_eq!(e.generic_name, "Emulatore");
        assert!(e.exec.starts_with("foot --title"));
    }

    #[test]
    fn only_applications() {
        assert!(parse_str("[Desktop Entry]\nType=Link\nName=x\n", Path::new("a.desktop"), "").is_none());
        assert!(parse_str("[Other]\nType=Application\n", Path::new("a.desktop"), "").is_none());
    }

    #[test]
    fn name_falls_back_to_file_stem() {
        let e = parse_str("[Desktop Entry]\nType=Application\nExec=x\n", Path::new("/a/prova.desktop"), "").unwrap();
        assert_eq!(e.name, "prova");
    }

    #[test]
    fn show_in_rules() {
        let mut e = entry("");
        assert!(e.shown_in("Lumeju"));
        e.not_show_in = vec!["Lumeju".into()];
        assert!(!e.shown_in("Lumeju"));
        assert!(e.shown_in("KDE"));
        e.not_show_in.clear();
        e.only_show_in = vec!["KDE".into(), "GNOME".into()];
        assert!(!e.shown_in("Lumeju"));
        assert!(e.shown_in("X:KDE"));
        e.only_show_in.clear();
        e.no_display = true;
        assert!(!e.shown_in(""));
    }

    #[test]
    fn exec_quotes_and_field_codes() {
        let e = entry("");
        assert_eq!(exec_argv(&e.exec, &e).unwrap(), vec!["foot", "--title", "A \"b\""]);
        let e2 = DesktopEntry { name: "N".into(), icon: "ic".into(), path: "/p.desktop".into(), ..Default::default() };
        assert_eq!(
            exec_argv("app %f --x=%c %i 100%% %k", &e2).unwrap(),
            vec!["app", "--x=N", "--icon", "ic", "100%", "/p.desktop"]
        );
        assert!(exec_argv("   ", &e2).is_none());
        assert!(exec_argv("%U", &e2).is_none());
        assert!(exec_argv("app bad%", &e2).is_none());
    }

    #[test]
    fn terminal_wrapping() {
        let mut e = entry("");
        e.exec = "htop".into();
        e.terminal = true;
        assert_eq!(launch_argv(&e, "foot -e").unwrap(), vec!["foot", "-e", "htop"]);
        e.terminal = false;
        assert_eq!(launch_argv(&e, "foot -e").unwrap(), vec!["htop"]);
    }

    #[test]
    fn path_lookup() {
        assert!(find_in_path("sh").is_some());
        assert!(find_in_path("/bin/sh").is_some());
        assert!(find_in_path("questo-programma-non-esiste").is_none());
    }
}
