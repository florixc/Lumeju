//! Regole delle ricorrenze di una nazione, lette da `<codice>.conf` (TOML).
//! La nazione IT è anche incorporata nel programma, così il calendario funziona subito.

use std::path::PathBuf;

use serde::Deserialize;

use crate::holidays::{parse_month_day, Kind, Rule, RuleDef};

/// Italia incorporata: è lo stesso file di esempio che l'installatore copia in ~/.config.
const BUILTIN_IT: &str = include_str!("../../../config/lumeju/calendars/it-IT.conf");

fn default_kind() -> String {
    "national".into()
}

#[derive(Deserialize)]
struct RawFixed {
    date: String,
    name: String,
    #[serde(rename = "type", default = "default_kind")]
    kind: String,
}

#[derive(Deserialize)]
struct RawEaster {
    days: i32,
    name: String,
    #[serde(rename = "type", default = "default_kind")]
    kind: String,
}

#[derive(Deserialize)]
struct RawNth {
    month: u32,
    weekday: u32,
    nth: i32,
    name: String,
    #[serde(rename = "type", default = "default_kind")]
    kind: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Raw {
    country: String,
    name: String,
    fixed: Vec<RawFixed>,
    easter_offset: Vec<RawEaster>,
    nth_weekday: Vec<RawNth>,
}

#[derive(Debug, Default)]
pub struct Country {
    pub code: String,
    pub name: String,
    pub rules: Vec<RuleDef>,
}

pub fn parse(text: &str) -> Result<Country, String> {
    let raw: Raw = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut rules = Vec::new();
    for f in raw.fixed {
        match parse_month_day(&f.date) {
            Some((m, d)) => rules.push(RuleDef { rule: Rule::Fixed { m, d }, name: f.name, kind: Kind::parse(&f.kind) }),
            None => eprintln!("lumeju-calendar: data non valida '{}' per '{}': la salto", f.date, f.name),
        }
    }
    for e in raw.easter_offset {
        rules.push(RuleDef { rule: Rule::EasterOffset(e.days), name: e.name, kind: Kind::parse(&e.kind) });
    }
    for n in raw.nth_weekday {
        if (1..=12).contains(&n.month) && (1..=7).contains(&n.weekday) && (n.nth == -1 || (1..=5).contains(&n.nth)) {
            rules.push(RuleDef {
                rule: Rule::NthWeekday { m: n.month, weekday: n.weekday, nth: n.nth },
                name: n.name,
                kind: Kind::parse(&n.kind),
            });
        } else {
            eprintln!("lumeju-calendar: regola nth_weekday non valida per '{}': la salto", n.name);
        }
    }
    Ok(Country { code: raw.country, name: raw.name, rules })
}

/// Cartelle in cui cercare i file delle nazioni, in ordine di priorità.
pub fn search_dirs(configured: &str) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if !configured.trim().is_empty() {
        v.push(lumeju_common::config::expand_tilde(configured.trim()));
    }
    let data_home = match std::env::var_os("XDG_DATA_HOME") {
        Some(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")),
    };
    v.extend(data_home.map(|d| d.join("lumeju/calendars")));
    let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let dirs = if dirs.is_empty() { "/usr/local/share:/usr/share".to_string() } else { dirs };
    v.extend(dirs.split(':').filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("lumeju/calendars")));
    v
}

/// Carica la nazione `code` ("IT"): il primo file `<codice>.conf` valido nelle cartelle date,
/// altrimenti, per IT, quello incorporato; altrimenti nessuna ricorrenza.
pub fn load(code: &str, dirs: &[PathBuf]) -> Country {
    let code = code.trim();
    let names = [format!("{}.conf", code.to_lowercase()), format!("{}.conf", code.to_uppercase())];
    for d in dirs {
        for n in &names {
            let p = d.join(n);
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            match parse(&text) {
                Ok(c) => return c,
                Err(e) => eprintln!("lumeju-calendar: {} non è valido ({e}): lo salto", p.display()),
            }
        }
    }
    if code.eq_ignore_ascii_case("it") {
        if let Ok(c) = parse(BUILTIN_IT) {
            return c;
        }
    }
    eprintln!("lumeju-calendar: nessun file di ricorrenze per '{code}' (cercato come {} in {} cartelle)", names[0], dirs.len());
    Country { code: code.to_string(), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_italy_has_all_rules() {
        let c = parse(BUILTIN_IT).unwrap();
        assert_eq!((c.code.as_str(), c.name.as_str()), ("IT", "Italia"));
        assert_eq!(c.rules.len(), 13);
        let grasso = c.rules.iter().find(|r| r.name == "Martedì Grasso").unwrap();
        assert_eq!((grasso.rule.clone(), grasso.kind), (Rule::EasterOffset(-47), Kind::Observance));
    }

    #[test]
    fn invalid_entries_are_skipped_not_fatal() {
        let c = parse("[[fixed]]\ndate = \"13-40\"\nname = \"x\"\n[[fixed]]\ndate = \"05-01\"\nname = \"y\"\n").unwrap();
        assert_eq!(c.rules.len(), 1);
        assert!(parse("questo non è toml [").is_err());
    }

    #[test]
    fn missing_type_means_national() {
        let c = parse("[[fixed]]\ndate = \"05-01\"\nname = \"y\"\n").unwrap();
        assert_eq!(c.rules[0].kind, Kind::National);
    }

    #[test]
    fn nth_weekday_rules_parse() {
        let c = parse("[[nth_weekday]]\nmonth = 11\nweekday = 4\nnth = 4\nname = \"Thanksgiving\"\n[[nth_weekday]]\nmonth = 11\nweekday = 9\nnth = 4\nname = \"Rotta\"\n").unwrap();
        assert_eq!(c.rules.len(), 1);
    }

    #[test]
    fn user_file_wins_over_the_builtin() {
        let dir = std::env::temp_dir().join(format!("lumeju-cal-country-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("it.conf"), "country = \"IT\"\n[[fixed]]\ndate = \"03-03\"\nname = \"Mia\"\n").unwrap();
        let c = load("IT", &[dir.clone()]);
        assert_eq!(c.rules.len(), 1);
        assert_eq!(load("IT", &[]).rules.len(), 13);
        assert!(load("ZZ", &[dir.clone()]).rules.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
