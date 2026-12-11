//! Ricerca tra le applicazioni, in stile fuzzel: ogni parola scritta deve comparire da
//! qualche parte; il nome conta più del resto, l'inizio parola più di un pezzo in mezzo.

use crate::apps::App;

/// Minuscolo e senza accenti più comuni, così "caffe" trova "Caffè".
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// Punteggio di una parola `q` in un testo `t` (entrambi già "fold"). 0 = assente.
fn field_score(t: &str, q: &str, fuzzy: bool) -> u32 {
    if t.is_empty() || q.is_empty() {
        return 0;
    }
    if t == q {
        return 100;
    }
    if t.starts_with(q) {
        return 80;
    }
    if t.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(q)) {
        return 60;
    }
    if t.contains(q) {
        return 40;
    }
    if fuzzy && q.chars().count() >= 3 {
        // lettere nell'ordine giusto, anche non attaccate ("ffx" -> "firefox")
        let mut it = t.chars();
        if q.chars().all(|qc| it.any(|tc| tc == qc)) {
            return 15;
        }
    }
    0
}

/// Come `field_score`, ma senza il punteggio per sottostringa (40): serve per
/// commenti, keyword, generico ed eseguibile, dove `contains` è quasi sempre rumore
/// (es. `fe` in `conferma`, `reference`, `preferences`). Nel nome invece la
/// sottostringa resta valida (`pad` in `FeatherPad`).
fn field_score_strict(t: &str, q: &str) -> u32 {
    let s = field_score(t, q, false);
    if s == 40 { 0 } else { s }
}

fn exec_name(exec: &str) -> String {
    let first = exec.split_whitespace().next().unwrap_or("");
    first.rsplit('/').next().unwrap_or("").to_string()
}

/// Punteggio di un'applicazione per la ricerca; None se qualche parola non c'è.
pub fn score(tokens: &[String], app: &App) -> Option<u32> {
    let e = &app.entry;
    let name = fold(&e.name);
    let generic = fold(&e.generic_name);
    let comment = fold(&e.comment);
    let exec = fold(&exec_name(&e.exec));
    let keywords: Vec<String> = e.keywords.iter().map(|k| fold(k)).collect();
    let mut total = 0;
    for q in tokens {
        // Per token corti (<3 caratteri) niente fuzzy e niente sottostringa nemmeno
        // nel nome: `fe` deve matchare solo inizio nome / inizio parola.
        let name_score = if q.chars().count() < 3 { field_score_strict(&name, q) } else { field_score(&name, q, true) };
        let mut best = name_score * 10;
        best = best.max(field_score_strict(&generic, q) * 6);
        best = best.max(keywords.iter().map(|k| field_score_strict(k, q)).max().unwrap_or(0) * 5);
        best = best.max(field_score_strict(&exec, q) * 4);
        best = best.max(field_score_strict(&comment, q) * 2);
        if best == 0 {
            return None;
        }
        total += best;
    }
    Some(total)
}

/// Indici in `apps` delle applicazioni trovate, dalla migliore. Query vuota = nessun risultato.
pub fn search(apps: &[App], query: &str, limit: usize) -> Vec<usize> {
    let tokens: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u32, usize)> =
        apps.iter().enumerate().filter_map(|(i, a)| score(&tokens, a).map(|s| (s, i))).collect();
    // A parità di punteggio: nome più corto, poi l'ordine alfabetico già dato da `scan`.
    hits.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(apps[a.1].entry.name.chars().count().cmp(&apps[b.1].entry.name.chars().count()))
            .then(a.1.cmp(&b.1))
    });
    hits.into_iter().take(limit).map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::Category;
    use crate::desktop::DesktopEntry;

    fn app(name: &str, generic: &str, exec: &str, kw: &[&str], comment: &str) -> App {
        App {
            id: format!("{name}.desktop"),
            category: Category::Other,
            entry: DesktopEntry {
                name: name.into(),
                generic_name: generic.into(),
                exec: exec.into(),
                comment: comment.into(),
                keywords: kw.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            },
        }
    }

    fn sample() -> Vec<App> {
        vec![
            app("Calculator", "Calcolatrice", "gnome-calculator", &[], "Esegue calcoli"),
            app("Firefox", "Web Browser", "/usr/bin/firefox %u", &["internet"], ""),
            app("File Manager", "", "pcmanfm-qt", &["files", "cartelle"], ""),
            app("Caffè", "", "caffe", &[], ""),
            app("Text Editor", "", "kate", &[], "Modifica file di testo"),
        ]
    }

    fn names(apps: &[App], q: &str) -> Vec<String> {
        search(apps, q, 10).into_iter().map(|i| apps[i].entry.name.clone()).collect()
    }

    #[test]
    fn empty_query_gives_nothing() {
        assert!(names(&sample(), "").is_empty());
        assert!(names(&sample(), "   ").is_empty());
    }

    #[test]
    fn prefix_beats_substring_and_name_beats_comment() {
        // "file": "File Manager" (inizio nome) prima di "Text Editor" (solo commento)
        assert_eq!(names(&sample(), "file"), vec!["File Manager", "Text Editor"]);
    }

    #[test]
    fn all_words_must_match() {
        assert_eq!(names(&sample(), "text file"), vec!["Text Editor"]);
        assert!(names(&sample(), "text zzz").is_empty());
    }

    #[test]
    fn accents_and_case_are_ignored() {
        assert_eq!(names(&sample(), "CAFFE"), vec!["Caffè"]);
    }

    #[test]
    fn matches_exec_keywords_and_generic_name() {
        assert_eq!(names(&sample(), "pcmanfm"), vec!["File Manager"]);
        assert_eq!(names(&sample(), "cartelle"), vec!["File Manager"]);
        assert_eq!(names(&sample(), "browser"), vec!["Firefox"]);
    }

    #[test]
    fn fuzzy_subsequence_only_on_name() {
        assert_eq!(names(&sample(), "ffx"), vec!["Firefox"]);
        assert!(names(&sample(), "xx").is_empty());
    }

    #[test]
    fn short_query_does_not_match_comment_substring() {
        // Regressione: `fe` matchava `conferma` nei commenti di Lumeju Riavvio/Spegnimento,
        // e ogni commento con `fe` dentro. Ora solo nome/generico in inizio parola.
        let apps = vec![
            app("FeatherPad", "", "featherpad", &[], ""),
            app("Lumeju Riavvio", "", "lumeju-confirm reboot", &[], "Riavvia (con conferma)"),
            app("Lumeju Spegnimento", "", "lumeju-confirm shutdown", &[], "Spegne (con conferma)"),
            app("Scrivania", "", "pcmanfm-qt", &[], "Mostra la scrivania"),
        ];
        assert_eq!(names(&apps, "fe"), vec!["FeatherPad"]);
    }

    #[test]
    fn limit_is_respected() {
        assert_eq!(search(&sample(), "e", 2).len(), 2);
    }
}
