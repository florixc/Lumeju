use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::palette::Palette;
use crate::quick::QuickSettings;

pub const DIR_NAME: &str = "lumeju";
pub const COMMON_CONF: &str = "lumeju-common.conf";
pub const PANEL_CONF: &str = "lumeju-panel.conf";
pub const DESKTOP_CONF: &str = "lumeju-desktop.conf";

/// ~/.config/lumeju (rispetta XDG_CONFIG_HOME).
pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(DIR_NAME)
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
        IconSettings { theme: "Papirus".into(), extra_dirs: Vec::new() }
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
        LanguageSettings { locale: "auto".into(), fallback: "it".into() }
    }
}

/// Sezione [menu]: il menu applicazioni è un programma esterno, scelto da qui.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct MenuSettings {
    /// Comando lanciato dal clic sinistro su Start (es. "fuzzel"). Vuoto = nessuna azione.
    pub command: String,
}

impl Default for MenuSettings {
    fn default() -> Self {
        MenuSettings { command: "fuzzel --config=$HOME/.config/lumeju/fuzzel/fuzzel.ini".into() }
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
        LauncherSettings { icon: "lumeju-start".into() }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct PanelSettings {
    /// Altezza in pixel logici.
    pub height: u32,
    pub alignment: Alignment,
    pub group_windows: GroupWindows,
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
