//! Ricorrenze di un anno a partire dalle regole di una nazione (solo std).
//! Tre tipi di regola: data fissa, distanza dalla Pasqua, n-esimo giorno della settimana.

use crate::cal::{self, Date};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Festività: numero rosso, giorno evidenziato.
    National,
    /// Ricorrenza non festiva (es. Martedì Grasso): numero normale, giorno evidenziato.
    Observance,
}

impl Kind {
    /// "national" -> festività; qualunque altro valore -> ricorrenza non festiva.
    pub fn parse(s: &str) -> Kind {
        if s.trim().eq_ignore_ascii_case("national") { Kind::National } else { Kind::Observance }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    Fixed { m: u32, d: u32 },
    /// Giorni rispetto alla Pasqua (negativi = prima).
    EasterOffset(i32),
    /// `weekday`: 1 = lunedì ... 7 = domenica. `nth`: 1..5, oppure -1 per l'ultimo del mese.
    NthWeekday { m: u32, weekday: u32, nth: i32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleDef {
    pub rule: Rule,
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holiday {
    pub date: Date,
    pub name: String,
    pub kind: Kind,
}

/// "MM-DD" -> (mese, giorno). Accetta anche "M-D". Non controlla che il giorno esista.
pub fn parse_month_day(s: &str) -> Option<(u32, u32)> {
    let (m, d) = s.trim().split_once('-')?;
    let (m, d): (u32, u32) = (m.trim().parse().ok()?, d.trim().parse().ok()?);
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some((m, d))
}

/// Le ricorrenze dell'anno `y`, in ordine di data (e di nome a parità). Una regola che quell'anno
/// non produce niente (29 febbraio in un anno non bisestile, quinto lunedì che non c'è) si salta.
pub fn for_year(defs: &[RuleDef], y: i32) -> Vec<Holiday> {
    let mut v: Vec<Holiday> = defs
        .iter()
        .filter_map(|r| {
            let date = match r.rule {
                Rule::Fixed { m, d } => Date::new(y, m, d),
                Rule::EasterOffset(n) => Some(cal::easter(y).add_days(i64::from(n))),
                Rule::NthWeekday { m, weekday, nth } => cal::nth_weekday(y, m, weekday, nth),
            }?;
            Some(Holiday { date, name: r.name.clone(), kind: r.kind })
        })
        .collect();
    v.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.name.cmp(&b.name)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(rule: Rule, name: &str, kind: Kind) -> RuleDef {
        RuleDef { rule, name: name.into(), kind }
    }

    fn italy() -> Vec<RuleDef> {
        vec![
            def(Rule::Fixed { m: 12, d: 25 }, "Natale", Kind::National),
            def(Rule::Fixed { m: 1, d: 1 }, "Capodanno", Kind::National),
            def(Rule::EasterOffset(-47), "Martedì Grasso", Kind::Observance),
            def(Rule::EasterOffset(0), "Pasqua", Kind::National),
            def(Rule::EasterOffset(1), "Pasquetta", Kind::National),
        ]
    }

    #[test]
    fn italy_2026_is_sorted_and_correct() {
        let h = for_year(&italy(), 2026);
        let got: Vec<(u32, u32, &str)> = h.iter().map(|x| (x.date.m, x.date.d, x.name.as_str())).collect();
        assert_eq!(
            got,
            vec![(1, 1, "Capodanno"), (2, 17, "Martedì Grasso"), (4, 5, "Pasqua"), (4, 6, "Pasquetta"), (12, 25, "Natale")]
        );
        assert_eq!(h[1].kind, Kind::Observance);
        assert_eq!(h[0].kind, Kind::National);
    }

    #[test]
    fn easter_moves_with_the_year() {
        let h = for_year(&italy(), 2025);
        let pasqua = h.iter().find(|x| x.name == "Pasqua").unwrap();
        assert_eq!((pasqua.date.m, pasqua.date.d), (4, 20));
    }

    #[test]
    fn rules_that_do_not_exist_that_year_are_skipped() {
        let defs = vec![def(Rule::Fixed { m: 2, d: 29 }, "Bisestile", Kind::Observance)];
        assert!(for_year(&defs, 2026).is_empty());
        assert_eq!(for_year(&defs, 2024).len(), 1);
        let defs = vec![def(Rule::NthWeekday { m: 2, weekday: 1, nth: 5 }, "x", Kind::National)];
        assert!(for_year(&defs, 2026).is_empty());
    }

    #[test]
    fn nth_weekday_rules() {
        let defs = vec![
            def(Rule::NthWeekday { m: 11, weekday: 4, nth: 4 }, "Thanksgiving", Kind::National),
            def(Rule::NthWeekday { m: 5, weekday: 1, nth: -1 }, "Memorial Day", Kind::National),
        ];
        let h = for_year(&defs, 2026);
        assert_eq!((h[0].date.m, h[0].date.d, h[0].name.as_str()), (5, 25, "Memorial Day"));
        assert_eq!((h[1].date.m, h[1].date.d), (11, 26));
    }

    #[test]
    fn same_day_orders_by_name() {
        let defs = vec![
            def(Rule::Fixed { m: 5, d: 1 }, "B", Kind::National),
            def(Rule::Fixed { m: 5, d: 1 }, "A", Kind::Observance),
        ];
        let h = for_year(&defs, 2026);
        assert_eq!(h[0].name, "A");
    }

    #[test]
    fn parsing_helpers() {
        assert_eq!(parse_month_day("01-06"), Some((1, 6)));
        assert_eq!(parse_month_day(" 12-25 "), Some((12, 25)));
        assert_eq!(parse_month_day("1-6"), Some((1, 6)));
        assert_eq!(parse_month_day("13-01"), None);
        assert_eq!(parse_month_day("00-10"), None);
        assert_eq!(parse_month_day("12-32"), None);
        assert_eq!(parse_month_day("natale"), None);
        assert_eq!(Kind::parse("national"), Kind::National);
        assert_eq!(Kind::parse("National"), Kind::National);
        assert_eq!(Kind::parse("observance"), Kind::Observance);
        assert_eq!(Kind::parse("boh"), Kind::Observance);
    }
}
