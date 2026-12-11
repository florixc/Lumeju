//! Traduzioni (formato Fluent, file `.ftl`).
//!
//! Ricerca di `<lingua>.ftl`, nell'ordine:
//!   1. ~/.local/share/lumeju/lang/        (modifiche dell'utente)
//!   2. <XDG_DATA_DIRS>/lumeju/lang/       (di norma /usr/local/share e /usr/share)
//!   3. file incorporati nel programma     (it, en), così funziona anche senza installazione
//!
//! Un messaggio mancante nella lingua scelta si cerca nella lingua di riserva;
//! se manca anche lì si mostra l'identificatore, così l'errore si vede subito.

use std::path::PathBuf;

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;

use crate::config::LanguageSettings;

const EMBEDDED: &[(&str, &str)] = &[
    ("it", include_str!("../lang/it.ftl")),
    ("en", include_str!("../lang/en.ftl")),
    ("es", include_str!("../lang/es.ftl")),
    ("fr", include_str!("../lang/fr.ftl")),
];

pub struct Translator {
    /// Prima la lingua scelta, poi quella di riserva.
    bundles: Vec<FluentBundle<FluentResource>>,
}

/// "it_IT.UTF-8@euro" -> "it-IT". "C" e "POSIX" non sono lingue: restituisce None.
pub fn parse_posix_locale(s: &str) -> Option<String> {
    let s = s.split(['.', '@']).next()?.trim();
    if s.is_empty() || s == "C" || s == "POSIX" {
        return None;
    }
    Some(s.replace('_', "-"))
}

/// Lingua dell'ambiente, con l'ordine standard POSIX: LC_ALL, LC_MESSAGES, LANG.
pub fn detect_locale(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| var(k))
        .filter(|v| !v.is_empty())
        .find_map(|v| parse_posix_locale(&v))
}

fn lang_dirs() -> Vec<PathBuf> {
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
    v.into_iter().map(|d| d.join("lumeju").join("lang")).collect()
}

/// Testo del file per una lingua ("it-IT" prova "it-IT" e poi "it").
fn find_source(tag: &str, dirs: &[PathBuf]) -> Option<(String, String)> {
    let mut candidates = vec![tag.to_string()];
    if let Some((primary, _)) = tag.split_once('-') {
        candidates.push(primary.to_string());
    }
    for c in candidates {
        for d in dirs {
            if let Ok(text) = std::fs::read_to_string(d.join(format!("{c}.ftl"))) {
                return Some((c, text));
            }
        }
        if let Some((_, text)) = EMBEDDED.iter().find(|(k, _)| *k == c) {
            return Some((c, text.to_string()));
        }
    }
    None
}

fn make_bundle(tag: &str, text: String) -> Option<FluentBundle<FluentResource>> {
    let id: LanguageIdentifier = tag.parse().ok()?;
    let res = FluentResource::try_new(text).unwrap_or_else(|(res, errs)| {
        eprintln!("lumeju: errori nel file di traduzione '{tag}': {errs:?}");
        res
    });
    let mut bundle = FluentBundle::new(vec![id]);
    // Senza questo Fluent circonda le variabili con caratteri invisibili di isolamento.
    bundle.set_use_isolating(false);
    bundle.add_resource_overriding(res);
    Some(bundle)
}

impl Translator {
    pub fn load(settings: &LanguageSettings) -> Translator {
        let env = |k: &str| std::env::var(k).ok();
        Self::load_with(settings, &lang_dirs(), env)
    }

    pub fn load_with(
        settings: &LanguageSettings,
        dirs: &[PathBuf],
        var: impl Fn(&str) -> Option<String>,
    ) -> Translator {
        let wanted = if settings.locale == "auto" {
            detect_locale(var)
        } else {
            Some(settings.locale.clone())
        };
        let mut bundles = Vec::new();
        for tag in wanted.iter().chain(std::iter::once(&settings.fallback)) {
            if let Some((found, text)) = find_source(tag, dirs) {
                if let Some(b) = make_bundle(&found, text) {
                    bundles.push(b);
                }
            }
        }
        Translator { bundles }
    }

    /// Per i test: costruisce un traduttore da testi già pronti.
    pub fn from_sources(sources: &[(&str, &str)]) -> Translator {
        let bundles = sources.iter().filter_map(|(t, s)| make_bundle(t, s.to_string())).collect();
        Translator { bundles }
    }

    pub fn tr(&self, id: &str) -> String {
        self.tr_args(id, None)
    }

    /// Testo con una sola variabile numerica (es. `{ $seconds }`).
    pub fn tr_num(&self, id: &str, name: &str, value: i64) -> String {
        let mut args = FluentArgs::new();
        args.set(name, value);
        self.tr_args(id, Some(&args))
    }

    /// Testo con variabili di testo (es. `{ $month } { $year }`). Anche i numeri si passano
    /// come stringhe: così Fluent non li formatta (niente separatore delle migliaia in "2026").
    pub fn tr_strs(&self, id: &str, vars: &[(&str, &str)]) -> String {
        let mut args = FluentArgs::new();
        for (k, v) in vars {
            args.set(*k, *v);
        }
        self.tr_args(id, Some(&args))
    }

    pub fn tr_args(&self, id: &str, args: Option<&FluentArgs>) -> String {
        for b in &self.bundles {
            if let Some(pattern) = b.get_message(id).and_then(|m| m.value()) {
                let mut errors = Vec::new();
                return b.format_pattern(pattern, args, &mut errors).into_owned();
            }
        }
        id.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posix_locale_parsing() {
        assert_eq!(parse_posix_locale("it_IT.UTF-8").as_deref(), Some("it-IT"));
        assert_eq!(parse_posix_locale("de_DE@euro").as_deref(), Some("de-DE"));
        assert_eq!(parse_posix_locale("C"), None);
        assert_eq!(parse_posix_locale("POSIX"), None);
        assert_eq!(parse_posix_locale(""), None);
    }

    #[test]
    fn locale_detection_order() {
        let env = |k: &str| match k {
            "LC_ALL" => Some(String::new()),
            "LC_MESSAGES" => Some("en_GB.UTF-8".into()),
            "LANG" => Some("it_IT.UTF-8".into()),
            _ => None,
        };
        assert_eq!(detect_locale(env).as_deref(), Some("en-GB"));
    }

    #[test]
    fn falls_back_and_shows_the_id_when_missing() {
        let t = Translator::from_sources(&[("en", "a = Hello\n"), ("it", "a = Ciao\nb = Solo italiano\n")]);
        assert_eq!(t.tr("a"), "Hello");
        assert_eq!(t.tr("b"), "Solo italiano");
        assert_eq!(t.tr("nope"), "nope");
    }

    #[test]
    fn variables_have_no_isolation_marks() {
        let t = Translator::from_sources(&[("it", "n = { $count } finestre\n")]);
        let mut args = FluentArgs::new();
        args.set("count", 3);
        assert_eq!(t.tr_args("n", Some(&args)), "3 finestre");
    }

    #[test]
    fn string_variables_are_not_number_formatted() {
        let t = Translator::from_sources(&[("it", "t = Festività { $year }\n")]);
        assert_eq!(t.tr_strs("t", &[("year", "2026")]), "Festività 2026");
    }

    #[test]
    fn embedded_files_are_valid_and_complete() {
        let it = Translator::from_sources(&[("it", EMBEDDED[0].1)]);
        let en = Translator::from_sources(&[("en", EMBEDDED[1].1)]);
        for id in ["panel-window-close", "panel-window-minimize", "panel-window-restore", "session-shutdown", "common-cancel"] {
            assert_ne!(it.tr(id), id, "manca in it: {id}");
            assert_ne!(en.tr(id), id, "manca in en: {id}");
        }
        assert_eq!(it.tr("panel-window-close"), "Chiudi");
        assert_eq!(en.tr("panel-window-close"), "Close");
    }
}
