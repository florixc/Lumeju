use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::palette::Palette;
use crate::quick::QuickSettings;

pub const DIR_NAME: &str = "lumeju";
pub const COMMON_CONF: &str = "lumeju-common.conf";
pub const PANEL_CONF: &str = "lumeju-panel.conf";
pub const DESKTOP_CONF: &str = "lumeju-desktop.conf";
pub const MENU_CONF: &str = "lumeju-menu.conf";
pub const CALENDAR_CONF: &str = "lumeju-calendar.conf";
pub const TRAY_CONF: &str = "lumeju-tray.conf";
pub const STARTUP_CONF: &str = "lumeju-common.conf";

/// ~/.config/lumeju (rispetta XDG_CONFIG_HOME).
pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(DIR_NAME)
}

/// Percorso del file di config comune: ~/.config/lumeju/lumeju-common.conf
pub fn config_path() -> PathBuf {
    config_dir().join(COMMON_CONF)
}

/// ~/.local/state/lumeju (rispetta XDG_STATE_HOME). Per i file scritti dai programmi.
pub fn state_dir() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(DIR_NAME)
}

/// Legge un file TOML. Se manca restituisce None senza errore; se è
/// illeggibile o non valido scrive un avviso su stderr e restituisce None.
fn read_table(path: &Path) -> Option<toml::Table> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            eprintln!("lumeju: non riesco a leggere {}: {e}", path.display());
            return None;
        }
    };
    match text.parse::<toml::Table>() {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("lumeju: {} non è valido, lo ignoro: {e}", path.display());
            None
        }
    }
}

/// Fusione "l'ultimo vince": i valori di `over` sostituiscono quelli di `base`;
/// le tabelle si fondono chiave per chiave.
fn merge(base: &mut toml::Table, over: toml::Table) {
    for (k, v) in over {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => merge(b, o),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Alignment {
    Left,
    Center,
    Right,
}

/// Modalita panel: task / icons / hybrid (default Hybrid).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelMode { Task, Icons, Hybrid }
impl Default for PanelMode { fn default() -> Self { PanelMode::Hybrid } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupWindows {
    Always,
    Never,
}

/// Espande "~/..." nella cartella home (le shell non lo fanno nei file .conf).
pub fn expand_tilde(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join(rest);
        }
    }
    PathBuf::from(p)
}

/// Sezione [icons], condivisa da tutti i programmi (sta in lumeju-common.conf).
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct IconSettings {
    /// Tema icone freedesktop; "hicolor" resta sempre il tema di riserva.
    pub theme: String,
    /// Cartelle in più dove cercare un'icona per nome (file `nome.svg` o `nome.png`).
    pub extra_dirs: Vec<String>,
}

impl Default for IconSettings {
    fn default() -> Self {
        IconSettings { theme: "Lumeju-icons".into(), extra_dirs: Vec::new() }
    }
}

/// Sezione [language], condivisa da tutti i programmi (sta in lumeju-common.conf).
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct LanguageSettings {
    /// "auto" legge LC_ALL / LC_MESSAGES / LANG; oppure "it", "en", "de-DE", ...
    pub locale: String,
    /// Lingua usata per i testi mancanti nella lingua scelta.
    pub fallback: String,
}

impl Default for LanguageSettings {
    fn default() -> Self {
        LanguageSettings { locale: "auto".into(), fallback: "en".into() }
    }
}

/// Sezione [menu]: il menu applicazioni è un programma esterno, scelto da qui.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct MenuSettings {
    /// Comando lanciato dal clic sinistro su Start (es. "lumeju-menu"). Vuoto = nessuna azione.
    pub command: String,
    /// Ogni quanti secondi il menu ricontrolla le app installate mentre e aperto. 0 = mai.
    pub rescan_secs: u64,
}

impl Default for MenuSettings {
    fn default() -> Self {
        MenuSettings { command: "lumeju-menu".into(), rescan_secs: 2 }
    }
}

/// Sezione [session]: azioni di sessione e finestra di conferma (lumeju-confirm).
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct SessionSettings {
    /// Secondi di attesa prima di eseguire da sola l'azione. 0 = esegue subito, senza finestra.
    pub confirm_seconds: u32,
    pub logout_command: String,
    pub reboot_command: String,
    pub shutdown_command: String,
}

impl Default for SessionSettings {
    fn default() -> Self {
        // `loginctl` esiste sia con systemd-logind sia con elogind.
        SessionSettings {
            confirm_seconds: 10,
            logout_command: "labwc --exit".into(),
            reboot_command: "loginctl reboot".into(),
            shutdown_command: "loginctl poweroff".into(),
        }
    }
}

/// Sezione [launcher]: il pulsante Start.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct LauncherSettings {
    /// Nome di un'icona (tema o extra_dirs) oppure percorso assoluto.
    pub icon: String,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        LauncherSettings { icon: "start-here-lumeju".into() }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct PanelSettings {
    /// Altezza in pixel logici.
    pub height: u32,
    pub alignment: Alignment,
    pub group_windows: GroupWindows,
    /// Modalita panel: task / icons / hybrid. Se manca nel .conf, vale Hybrid.
    #[serde(default)]
    pub mode: PanelMode,
    /// Numero massimo di puntini per un pulsante raggruppato.
    pub max_dots: u32,
    /// Mostra il pulsante Mostra desktop all'estrema destra.
    pub show_desktop: bool,
    pub show_desktop_icon: String,
}

impl Default for PanelSettings {
    fn default() -> Self {
        PanelSettings {
            height: 40,
            alignment: Alignment::Center,
            group_windows: GroupWindows::Always,
            mode: PanelMode::Hybrid,
            max_dots: 3,
            show_desktop: true,
            show_desktop_icon: "lumeju-show-desktop".into(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct PanelConfig {
    pub colors: Palette,
    pub icons: IconSettings,
    pub language: LanguageSettings,
    pub launcher: LauncherSettings,
    pub menu: MenuSettings,
    pub calendar: CalendarSettings,
    pub panel: PanelSettings,
    pub quick: QuickSettings,
}

/// Legge common e poi il file del programma, e li fonde (l'ultimo vince).
fn load_merged<T: serde::de::DeserializeOwned + Default>(dir: &Path, program_conf: &str) -> T {
    let mut merged = toml::Table::new();
    for name in [COMMON_CONF, program_conf] {
        if let Some(t) = read_table(&dir.join(name)) {
            merge(&mut merged, t);
        }
    }
    match merged.try_into::<T>() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("lumeju: configurazione non valida, uso i predefiniti: {e}");
            T::default()
        }
    }
}

/// Carica la configurazione del pannello: predefiniti, poi common, poi panel.
pub fn load_panel() -> PanelConfig {
    load_panel_from(&config_dir())
}

pub fn load_panel_from(dir: &Path) -> PanelConfig {
    load_merged(dir, PANEL_CONF)
}

/// Un'azione di sessione: sezioni `[logout]`, `[reboot]`, `[shutdown]`.
/// I campi mancanti valgono quelli (comuni) di `[session]`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ActionSettings {
    /// Il comando vero da lanciare.
    pub command: Option<String>,
    /// Secondi di conto alla rovescia per questa azione (0 = esegue subito, senza chiedere).
    pub seconds: Option<u32>,
}

/// Configurazione di lumeju-confirm: colori, lingua, valori comuni `[session]` e le tre azioni.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ConfirmConfig {
    pub colors: Palette,
    pub language: LanguageSettings,
    pub session: SessionSettings,
    pub logout: ActionSettings,
    pub reboot: ActionSettings,
    pub shutdown: ActionSettings,
}

impl ConfirmConfig {
    fn action(&self, name: &str) -> &ActionSettings {
        match name {
            "logout" => &self.logout,
            "reboot" => &self.reboot,
            _ => &self.shutdown,
        }
    }

    /// Comando dell'azione: `[<azione>] command`, altrimenti il valore di `[session]`.
    pub fn command_for(&self, name: &str) -> String {
        self.action(name).command.clone().unwrap_or_else(|| match name {
            "logout" => self.session.logout_command.clone(),
            "reboot" => self.session.reboot_command.clone(),
            _ => self.session.shutdown_command.clone(),
        })
    }

    /// Secondi dell'azione: `[<azione>] seconds`, altrimenti `[session] confirm_seconds`.
    pub fn seconds_for(&self, name: &str) -> u32 {
        self.action(name).seconds.unwrap_or(self.session.confirm_seconds)
    }
}

pub const CONFIRM_CONF: &str = "lumeju-confirm.conf";

pub fn load_confirm() -> ConfirmConfig {
    load_merged(&config_dir(), CONFIRM_CONF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> toml::Table {
        s.parse().unwrap()
    }

    #[test]
    fn the_last_file_wins() {
        let mut base = t("[panel]\nheight = 32\nmax_dots = 2\n");
        merge(&mut base, t("[panel]\nheight = 48\n"));
        let c: PanelConfig = base.try_into().unwrap();
        assert_eq!(c.panel.height, 48);
        assert_eq!(c.panel.max_dots, 2);
    }

    #[test]
    fn defaults_when_empty() {
        let c: PanelConfig = toml::Table::new().try_into().unwrap();
        assert_eq!(c.panel.height, 40);
        assert_eq!(c.colors.bar_bg.0, 0x13);
    }

    #[test]
    fn icons_and_launcher_sections() {
        let c: PanelConfig = t("[icons]\ntheme = \"Papirus-Dark\"\nextra_dirs = [\"~/x\"]\n[launcher]\nicon = \"foo\"\n[panel]\nshow_desktop = false\n")
            .try_into()
            .unwrap();
        assert_eq!(c.icons.theme, "Papirus-Dark");
        assert_eq!(c.icons.extra_dirs, vec!["~/x".to_string()]);
        assert_eq!(c.launcher.icon, "foo");
        assert!(!c.panel.show_desktop);
        assert!(c.menu.command.starts_with("fuzzel"));
        assert!(c.quick.show_unavailable);
        assert_eq!(c.panel.show_desktop_icon, "lumeju-show-desktop");
    }

    #[test]
    fn session_defaults() {
        let c: ConfirmConfig = toml::Table::new().try_into().unwrap();
        assert_eq!(c.session.confirm_seconds, 10);
        assert_eq!(c.session.shutdown_command, "loginctl poweroff");
        let c: ConfirmConfig = t("[session]\nconfirm_seconds = 3\n").try_into().unwrap();
        assert_eq!(c.session.confirm_seconds, 3);
        assert_eq!(c.session.logout_command, "labwc --exit");
    }

    #[test]
    fn each_action_has_its_own_seconds_and_command() {
        let c: ConfirmConfig = t(
            "[session]\nconfirm_seconds = 10\n[reboot]\nseconds = 5\n[shutdown]\nseconds = 20\ncommand = \"poweroff\"\n",
        )
        .try_into()
        .unwrap();
        assert_eq!(c.seconds_for("reboot"), 5);
        assert_eq!(c.seconds_for("shutdown"), 20);
        assert_eq!(c.seconds_for("logout"), 10); // senza valore proprio: quello comune
        assert_eq!(c.command_for("shutdown"), "poweroff");
        assert_eq!(c.command_for("reboot"), "loginctl reboot"); // predefinito
        assert_eq!(c.command_for("logout"), "labwc --exit");
    }

    #[test]
    fn colors_are_parsed() {
        let c: PanelConfig = t("[colors]\nbar_bg = \"#102030\"\n").try_into().unwrap();
        assert_eq!((c.colors.bar_bg.0, c.colors.bar_bg.1, c.colors.bar_bg.2), (0x10, 0x20, 0x30));
        assert_eq!(c.colors.indicator.1, 0xae);
    }
}

/// Sezione [grid] di lumeju-menu: la griglia dei preferiti.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct GridSettings {
    /// Colonne di quadratini (1-12).
    pub cols: u32,
    /// Righe di quadratini (1-20). L'altezza del menu dipende da questo numero.
    pub rows: u32,
    /// Lato di un quadratino (sono tutti quadrati e uguali), in pixel logici.
    pub tile: u32,
    pub gap: u32,
    /// Lato dell'icona dentro il quadratino.
    pub icon: u32,
}

impl Default for GridSettings {
    fn default() -> Self {
        GridSettings { cols: 5, rows: 7, tile: 80, gap: 8, icon: 40 }
    }
}

/// Una cella della griglia dei preferiti: (x, y) a partire da 0 in alto a sinistra.
/// Con `link` (file .desktop) è occupata; senza, è una cella vuota.
#[derive(Clone, Debug, Deserialize)]
pub struct FavoriteDef {
    pub x: u32,
    pub y: u32,
    #[serde(default)]
    pub link: Option<String>,
}

/// Sezione [window] di lumeju-menu.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct MenuWindowSettings {
    /// Larghezza della colonna di sinistra (albero e ricerca).
    pub left_width: u32,
    /// Distanza dal bordo sinistro e da quello basso dello schermo (la barra è già esclusa).
    pub margin_x: i32,
    pub margin_y: i32,
}

impl Default for MenuWindowSettings {
    fn default() -> Self {
        MenuWindowSettings { left_width: 320, margin_x: 0, margin_y: 0 }
    }
}

/// Sezione [launch] di lumeju-menu.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct LaunchSettings {
    /// Prefisso per le applicazioni con Terminal=true.
    pub terminal: String,
}

impl Default for LaunchSettings {
    fn default() -> Self {
        LaunchSettings { terminal: "foot -e".into() }
    }
}

/// Sezione [user] di lumeju-menu: l'intestazione con foto e nome.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    /// Immagine PNG o SVG. Vuoto = ~/.face, poi AccountsService, poi un cerchio con l'iniziale.
    pub avatar: String,
}

/// Configurazione di lumeju-menu: colori, icone, lingua e sezioni proprie.
/// I preferiti (`[[favorites]]`) hanno un valore di partenza in lumeju-common.conf; quando il
/// programma li modifica (trascinamento, menu contestuale) scrive TUTTE le celle in
/// lumeju-menu.conf, che da quel momento prevale (gli array si sostituiscono per intero).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MenuConfig {
    pub colors: Palette,
    pub icons: IconSettings,
    pub language: LanguageSettings,
    pub menu: MenuSettings,
    pub grid: GridSettings,
    pub window: MenuWindowSettings,
    pub launch: LaunchSettings,
    pub user: UserSettings,
    pub favorites: Vec<FavoriteDef>,
}

pub fn menu_conf_path() -> PathBuf {
    config_dir().join(MENU_CONF)
}

pub fn load_menu() -> MenuConfig {
    load_merged(&config_dir(), MENU_CONF)
}

/// Sezione [calendar]: valori di partenza in lumeju-common.conf, `lumeju-calendar.conf` vince.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct CalendarSettings {
    /// Nazione delle festività (codice ISO, "IT"): non dipende dalla lingua del sistema.
    pub country: String,
    /// Cartella con i file delle ricorrenze (`<codice>.conf`, es. `it.conf`). Si cerca qui per
    /// prima, poi in ~/.local/share/lumeju/calendars e in XDG_DATA_DIRS, poi tra quelli incorporati.
    pub dir: String,
    /// "monday" o "sunday".
    pub first_weekday: String,
    /// Larghezza della vista mensile, in pixel logici.
    pub month_width: u32,
    /// Larghezza della vista annuale (l'altezza è tutta quella disponibile).
    pub year_width: u32,
    /// Distanza dal bordo destro e da quello basso dello schermo (la barra è già esclusa).
    pub margin_x: i32,
    pub margin_y: i32,
    /// Icona (nome nel tema) del pulsante "Mostra anno completo". Se manca nel tema si provano
    /// alcune alternative (view-calendar-list, view-calendar) e infine un disegno semplice.
    pub icon_year: String,
    /// Icona del pulsante "Mostra mese corrente".
    pub icon_month: String,
    /// Comando lanciato dal clic sinistro sull'orologio (es. "lumeju-calendar --stay").
    /// `--stay` = resta aperto anche se perde il fuoco, si chiude con X / Esc / secondo clic.
    pub command: String,
}

impl Default for CalendarSettings {
    fn default() -> Self {
        CalendarSettings {
            country: "IT".into(),
            dir: "~/.config/lumeju/calendars".into(),
            first_weekday: "monday".into(),
            month_width: 400,
            year_width: 880,
            margin_x: 0,
            margin_y: 0,
            icon_year: "view-calendar-year".into(),
            icon_month: "view-calendar-month".into(),
            command: "lumeju-calendar --stay".into(),
        }
    }
}

/// Configurazione di lumeju-calendar.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CalendarConfig {
    pub colors: Palette,
    pub icons: IconSettings,
    pub language: LanguageSettings,
    pub calendar: CalendarSettings,
}


#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TrayItemSettings { pub icon: String, pub label: String, pub command: String, pub needs: Option<String>, }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TraySettings { pub items: Vec<String>, pub item: BTreeMap<String, TrayItemSettings>, }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TrayConfig { pub tray: TraySettings, }
#[derive(Clone, Debug)]
pub struct TrayResolved { pub id: String, pub icon: String, pub label: String, pub command: String, pub needs: Option<String>, }
pub fn tray_resolve(tray: &TraySettings) -> Vec<TrayResolved> {
    tray.items.iter().filter_map(|id| { let it = tray.item.get(id)?; Some(TrayResolved { id: id.clone(), icon: it.icon.clone(), label: if it.label.is_empty() { id.clone() } else { it.label.clone() }, command: it.command.clone(), needs: it.needs.clone() }) }).collect()
}
pub fn load_tray() -> TrayConfig { load_merged(&config_dir(), TRAY_CONF) }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct StartupItemSettings { pub command: String, pub delay_secs: u64, }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct StartupSettings { pub items: Vec<String>, pub item: BTreeMap<String, StartupItemSettings>, }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct StartupConfig { pub startup: StartupSettings, }
pub fn load_startup() -> StartupConfig { load_merged(&config_dir(), STARTUP_CONF) }


#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DesktopItem { pub x: u32, pub y: u32, pub link: String }
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct DesktopSettings {
    pub dir: String, pub icon: u32, pub tile: u32, pub gap: u32, pub columns: u32, pub wallpaper: String, pub wallpaper_color: String, pub label_color: String,
    pub items: Vec<DesktopItem>,
}
impl Default for DesktopSettings {
    fn default() -> Self { DesktopSettings { dir: String::new(), icon: 48, tile: 80, gap: 8, columns: 0, wallpaper: String::new(), wallpaper_color: String::new(), label_color: "auto".to_string(), items: Vec::new() } }
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct DesktopConfig { pub colors: Palette, pub icons: IconSettings, pub language: LanguageSettings, pub desktop: DesktopSettings }
pub fn load_desktop() -> DesktopConfig { load_merged(&config_dir(), DESKTOP_CONF) }
fn parse_user_dirs(text: &str, home: &Path) -> Option<PathBuf> {
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("XDG_DESKTOP_DIR=") else { continue };
        let rest = rest.trim().trim_matches('"');
        if rest.is_empty() { return None; }
        if let Some(r) = rest.strip_prefix("$HOME/") { return Some(home.join(r)); }
        if rest.starts_with('/') { return Some(PathBuf::from(rest)); }
        return None;
    }
    None
}
pub fn desktop_dir(cfg_dir: &str) -> PathBuf {
    if !cfg_dir.trim().is_empty() { return expand_tilde(cfg_dir.trim()); }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let conf = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
    if let Ok(t) = std::fs::read_to_string(conf.join("user-dirs.dirs")) {
        if let Some(p) = parse_user_dirs(&t, &home) { return p; }
    }
    home.join("Desktop")
}
/// Dove cercare un'immagine di sfondo scritta come solo nome (es. `mare.jpg`):
/// 1) ~/.local/share/lumeju/wallpapers/  2) ~/.local/share/backgrounds/
/// 3) ~/Immagini/  4) ~/.config/lumeju/wallpapers/
/// Percorso assoluto o ~/... = usato cosi` com'e`. Vuoto = nessuna immagine.
pub fn resolve_wallpaper(wallpaper: &str) -> Option<PathBuf> {
    let w = wallpaper.trim();
    if w.is_empty() { return None; }
    if w.starts_with('/') || w.starts_with("~/") { let p = expand_tilde(w); return p.is_file().then_some(p); }
    // UN SOLO POSTO per gli sfondi: ~/.local/share/wallpapers/
    // (rispetta XDG_DATA_HOME se impostato, altrimenti ~/.local/share).
    // Se vuoi un altro file, metti il percorso completo: wallpaper = "~/Immagini/mare.jpg"
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".local/share"));
    let p = data.join("wallpapers").join(w);
    if p.is_file() { return Some(p); }
    None
}

pub fn expand_desktop_link(link: &str) -> PathBuf {
    if let Some(rest) = link.strip_prefix("~/") {
        if let Some(h) = std::env::var_os("HOME") { return PathBuf::from(h).join(rest); }
    }
    PathBuf::from(link)
}
pub fn compact_desktop_link(path: &Path) -> String {
    if let Some(h) = std::env::var_os("HOME") {
        if let Ok(rest) = path.strip_prefix(&h) { return format!("~/{}", rest.to_string_lossy()); }
    }
    path.to_string_lossy().into_owned()
}
pub fn save_desktop_items(items: &[(u32, u32, String)]) {
    let path = config_dir().join(DESKTOP_CONF);
    let orig = std::fs::read_to_string(&path).unwrap_or_default();
    let mut kept: Vec<String> = Vec::new();
    let mut it = orig.lines().peekable();
    let mut skipping = false;
    while let Some(l) = it.next() {
        let tt = l.trim();
        if tt == "[[desktop.items]]" { skipping = true; continue; }
        if skipping {
            if tt.starts_with('[') { skipping = false; kept.push(l.to_string()); }
            continue;
        }
        kept.push(l.to_string());
    }
    let mut out = kept;
    if !out.is_empty() { out.push(String::new()); }
    for (x, y, link) in items {
        out.push("[[desktop.items]]".to_string());
        out.push(format!("x = {x}"));
        out.push(format!("y = {y}"));
        out.push(format!("link = \"{}\"", link.replace('\\', "\\\\").replace('"', "\\\"")));
        out.push(String::new());
    }
    let _ = std::fs::create_dir_all(config_dir());
    let _ = std::fs::write(&path, out.join("\n"));
}
pub fn load_calendar() -> CalendarConfig {
    load_merged(&config_dir(), CALENDAR_CONF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> toml::Table {
        s.parse().unwrap()
    }

    #[test]
    fn the_last_file_wins() {
        let mut base = t("[panel]\nheight = 32\nmax_dots = 2\n");
        merge(&mut base, t("[panel]\nheight = 48\n"));
        let c: PanelConfig = base.try_into().unwrap();
        assert_eq!(c.panel.height, 48);
        assert_eq!(c.panel.max_dots, 2);
    }

    #[test]
    fn defaults_when_empty() {
        let c: PanelConfig = toml::Table::new().try_into().unwrap();
        assert_eq!(c.panel.height, 40);
        assert_eq!(c.colors.bar_bg.0, 0x13);
    }

    #[test]
    fn icons_and_launcher_sections() {
        let c: PanelConfig = t("[icons]\ntheme = \"Papirus-Dark\"\nextra_dirs = [\"~/x\"]\n[launcher]\nicon = \"foo\"\n[panel]\nshow_desktop = false\n")
            .try_into()
            .unwrap();
        assert_eq!(c.icons.theme, "Papirus-Dark");
        assert_eq!(c.icons.extra_dirs, vec!["~/x".to_string()]);
        assert_eq!(c.launcher.icon, "foo");
        assert!(!c.panel.show_desktop);
        assert_eq!(c.menu.command, "lumeju-menu");
        assert!(c.quick.show_unavailable);
        assert_eq!(c.panel.show_desktop_icon, "lumeju-show-desktop");
    }

    #[test]
    fn session_defaults() {
        let c: ConfirmConfig = toml::Table::new().try_into().unwrap();
        assert_eq!(c.session.confirm_seconds, 10);
        assert_eq!(c.session.shutdown_command, "loginctl poweroff");
        let c: ConfirmConfig = t("[session]\nconfirm_seconds = 3\n").try_into().unwrap();
        assert_eq!(c.session.confirm_seconds, 3);
        assert_eq!(c.session.logout_command, "labwc --exit");
    }

    #[test]
    fn colors_are_parsed() {
        let c: PanelConfig = t("[colors]\nbar_bg = \"#102030\"\n").try_into().unwrap();
        assert_eq!((c.colors.bar_bg.0, c.colors.bar_bg.1, c.colors.bar_bg.2), (0x10, 0x20, 0x30));
        assert_eq!(c.colors.indicator.1, 0xae);
    }

    #[test]
    fn menu_config_defaults_and_favorites() {
        let c: MenuConfig = toml::Table::new().try_into().unwrap();
        assert_eq!((c.grid.cols, c.grid.rows, c.grid.tile), (5, 7, 80));
        assert!(c.favorites.is_empty());
        let c: MenuConfig = t("[grid]\ncols = 5\nrows = 3\n[[favorites]]\nx = 4\ny = 2\nlink = \"~/a.desktop\"\n[[favorites]]\nx = 0\ny = 0\n")
            .try_into()
            .unwrap();
        assert_eq!((c.grid.cols, c.grid.rows), (5, 3));
        assert_eq!(c.favorites.len(), 2);
        assert_eq!((c.favorites[0].x, c.favorites[0].y), (4, 2));
        assert_eq!(c.favorites[0].link.as_deref(), Some("~/a.desktop"));
        assert!(c.favorites[1].link.is_none());
    }

    #[test]
    fn menu_favorites_in_the_program_file_replace_the_common_ones() {
        let mut base = t("[[favorites]]\nx = 0\ny = 0\nlink = \"/a\"\n[[favorites]]\nx = 1\ny = 0\nlink = \"/b\"\n");
        merge(&mut base, t("[[favorites]]\nx = 1\ny = 1\nlink = \"/c\"\n"));
        let c: MenuConfig = base.try_into().unwrap();
        assert_eq!(c.favorites.len(), 1);
        assert_eq!(c.favorites[0].link.as_deref(), Some("/c"));
    }

    #[test]
    fn calendar_defaults_and_override() {
        let c: CalendarConfig = toml::Table::new().try_into().unwrap();
        assert_eq!(c.calendar.country, "IT");
        assert_eq!(c.calendar.first_weekday, "monday");
        assert_eq!(c.calendar.icon_year, "view-calendar-year");
        let mut base = t("[calendar]\ncountry = \"IT\"\nyear_width = 900\n");
        merge(&mut base, t("[calendar]\ncountry = \"DE\"\n"));
        let c: CalendarConfig = base.try_into().unwrap();
        assert_eq!(c.calendar.country, "DE");
        assert_eq!(c.calendar.year_width, 900);
        assert_eq!(c.calendar.month_width, 400);
    }
}
// Da accodare in fondo a crates/lumeju-common/src/config.rs.
// Segue lo stesso modello di PanelConfig / ConfirmConfig: predefiniti nel
// codice, poi lumeju-common.conf, poi lumeju-compositor.conf (l'ultimo vince).

pub const COMPOSITOR_CONF: &str = "lumeju-compositor.conf";

/// Sezione [compositor] di lumeju-compositor.conf: le cose proprie del compositor.
/// I predefiniti sono quelli già approvati e usati nel codice; si possono
/// sovrascrivere in lumeju-common.conf o in lumeju-compositor.conf.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct CompositorSettings {
    /// Altezza della barra titolo Lumeju, in pixel logici.
    pub titlebar_height: u32,
    /// Spessore del bordo della finestra, in pixel logici.
    pub border: u32,
    /// Anelli dell'ombra della finestra.
    pub shadow_rings: u32,
    /// Sfondo della barra titolo: il grigio scuro approvato.
    pub titlebar_bg: crate::palette::Rgb,
    /// Testo della barra titolo.
    pub titlebar_text: crate::palette::Rgb,
    /// Layout tastiera del seat (es. "it").
    pub keyboard_layout: String,
    /// Posizione della prima finestra (la barra sta sopra di lei).
    pub window_x: i32,
    pub window_y: i32,
    /// Backend video: "winit" dentro un altro compositor, "drm" diretto su TTY.
    pub backend: String,
}

impl Default for CompositorSettings {
    fn default() -> Self {
        CompositorSettings {
            titlebar_height: 28,
            border: 2,
            shadow_rings: 8,
            titlebar_bg: crate::palette::Rgb(0x29, 0x29, 0x33),
            titlebar_text: crate::palette::Rgb(0xef, 0xf0, 0xf1),
            keyboard_layout: "it".into(),
            window_x: 100,
            window_y: 100,
            backend: "winit".into(),
        }
    }
}

/// Configurazione del compositor: sezioni comuni (colori, icone, lingua)
/// + la sua sezione [compositor].
/// Sezione [decorations] di lumeju-common.conf: colori della barra titolo.
/// Option: se una chiave manca, il compositor tiene il suo valore.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct DecorationsSettings {
    pub titlebar_bg: Option<crate::palette::Rgb>,
    pub titlebar_bg_inactive: Option<crate::palette::Rgb>,
    pub titlebar_text: Option<crate::palette::Rgb>,
    pub titlebar_text_inactive: Option<crate::palette::Rgb>,
    pub button_bg: Option<crate::palette::Rgb>,
    pub button_highlight: Option<crate::palette::Rgb>,
    pub button_shadow: Option<crate::palette::Rgb>,
    pub button_hover_bg: Option<crate::palette::Rgb>,
    pub button_pressed_bg: Option<crate::palette::Rgb>,
    pub close_hover_bg: Option<crate::palette::Rgb>,
    pub close_pressed_bg: Option<crate::palette::Rgb>,
    pub minimize_hover_bg: Option<crate::palette::Rgb>,
    pub minimize_pressed_bg: Option<crate::palette::Rgb>,
    pub maximize_hover_bg: Option<crate::palette::Rgb>,
    pub maximize_pressed_bg: Option<crate::palette::Rgb>,
    pub border_width: Option<i32>,
    pub radius: Option<i32>,
    pub border_color: Option<crate::palette::Rgb>,
    pub border_color_active: Option<crate::palette::Rgb>,
    pub window_icon: Option<bool>,
}

/// Sezione [effects] di lumeju-common.conf: effetti del compositor.
/// Option: se una chiave manca, il compositor tiene il suo valore.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct EffectsSettings {
    pub animations_enabled: Option<bool>,
    pub icons_enabled: Option<bool>,
    pub transparency: Option<bool>,
    pub desktop_menu: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CompositorConfig {
    pub colors: Palette,
    pub icons: IconSettings,
    pub language: LanguageSettings,
    pub compositor: CompositorSettings,
    pub decorations: DecorationsSettings,
    pub effects: EffectsSettings,
    pub desktop: DesktopSettings,
}

/// Carica la configurazione del compositor: predefiniti, poi common, poi compositor.
pub fn load_compositor() -> CompositorConfig {
    load_compositor_from(&config_dir())
}

pub fn load_compositor_from(dir: &Path) -> CompositorConfig {
    load_merged(dir, COMPOSITOR_CONF)
}

#[cfg(test)]
mod compositor_config_tests {
    use super::*;

    #[test]
    fn compositor_defaults() {
        let c: CompositorConfig = toml::Table::new().try_into().unwrap();
        assert_eq!(c.compositor.titlebar_height, 28);
        assert_eq!(c.compositor.border, 2);
        assert_eq!(c.compositor.shadow_rings, 8);
        assert_eq!(c.compositor.titlebar_bg, crate::palette::Rgb(0x29, 0x29, 0x33));
        assert_eq!(c.compositor.keyboard_layout, "it");
        assert_eq!(c.compositor.backend, "winit");
    }

    #[test]
    fn compositor_override() {
        let c: CompositorConfig = "[compositor]\ntitlebar_height = 32\n[colors]\nbar_bg = \"#102030\"\n"
            .parse::<toml::Table>()
            .unwrap()
            .try_into()
            .unwrap();
        assert_eq!(c.compositor.titlebar_height, 32);
        assert_eq!(c.compositor.border, 2);
        assert_eq!((c.colors.bar_bg.0, c.colors.bar_bg.1, c.colors.bar_bg.2), (0x10, 0x20, 0x30));
    }
}

pub const DEFAULT_CONFIG: &str = include_str!("default_config.toml");

pub fn ensure_config_exists() -> std::io::Result<bool> {
    let path = config_path(); // ~/.config/lumeju/lumeju-common.conf
    if path.exists() { return Ok(false); }
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(&path, DEFAULT_CONFIG)?;
    Ok(true)
}

