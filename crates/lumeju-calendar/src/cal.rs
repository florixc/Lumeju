//! Date del calendario gregoriano (solo std): giorno della settimana, mesi, griglia, Pasqua.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

impl Date {
    pub fn new(y: i32, m: u32, d: u32) -> Option<Date> {
        let ok = (1..=9999).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m);
        ok.then_some(Date { y, m, d })
    }

    /// Giorni dal 1970-01-01 (algoritmo di Howard Hinnant, valido per tutto il calendario gregoriano).
    pub fn to_days(self) -> i64 {
        let y = i64::from(self.y) - i64::from(self.m <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = (i64::from(self.m) + 9) % 12;
        let doy = (153 * mp + 2) / 5 + i64::from(self.d) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }

    pub fn from_days(z: i64) -> Date {
        let z = z + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        Date { y: (y + i64::from(m <= 2)) as i32, m, d }
    }

    /// 1 = lunedì ... 7 = domenica.
    pub fn weekday(self) -> u32 {
        (self.to_days() + 3).rem_euclid(7) as u32 + 1
    }

    pub fn add_days(self, n: i64) -> Date {
        Date::from_days(self.to_days() + n)
    }

    /// Stesso giorno nel mese `delta` mesi dopo (o prima), con il giorno ridotto se il mese è più corto.
    pub fn add_months(self, delta: i32) -> Date {
        let idx = self.y * 12 + self.m as i32 - 1 + delta;
        let (y, m) = (idx.div_euclid(12), idx.rem_euclid(12) as u32 + 1);
        Date { y, m, d: self.d.min(days_in_month(y, m)) }
    }
}

/// Il primo giorno della griglia di 6 settimane di un mese: la settimana comincia con
/// `first_weekday` (1 = lunedì, 7 = domenica). Sempre 42 giorni, così l'altezza non cambia.
pub fn month_grid(y: i32, m: u32, first_weekday: u32) -> Vec<Date> {
    let first = Date { y, m, d: 1 };
    let back = (first.weekday() + 7 - first_weekday) % 7;
    let start = first.to_days() - i64::from(back);
    (0..42).map(|i| Date::from_days(start + i)).collect()
}

/// Pasqua (calendario gregoriano, algoritmo di Meeus/Jones/Butcher).
pub fn easter(y: i32) -> Date {
    let a = y % 19;
    let b = y / 100;
    let c = y % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    Date { y, m: month as u32, d: day as u32 }
}

/// L'`nth`-esimo `weekday` (1 = lunedì) del mese; `nth` = -1 è l'ultimo. None se non esiste.
pub fn nth_weekday(y: i32, m: u32, weekday: u32, nth: i32) -> Option<Date> {
    if !(1..=7).contains(&weekday) || nth == 0 || nth < -1 || nth > 5 {
        return None;
    }
    let dim = days_in_month(y, m);
    if dim == 0 {
        return None;
    }
    if nth == -1 {
        let last = Date { y, m, d: dim };
        let back = (last.weekday() + 7 - weekday) % 7;
        return Some(last.add_days(-i64::from(back)));
    }
    let first = Date { y, m, d: 1 };
    let fwd = (weekday + 7 - first.weekday()) % 7;
    let d = 1 + fwd + 7 * (nth as u32 - 1);
    (d <= dim).then_some(Date { y, m, d })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, dd: u32) -> Date {
        Date { y, m, d: dd }
    }

    #[test]
    fn validation() {
        assert!(Date::new(2026, 12, 8).is_some());
        assert!(Date::new(2026, 2, 29).is_none());
        assert!(Date::new(2024, 2, 29).is_some());
        assert!(Date::new(2026, 13, 1).is_none());
        assert!(Date::new(2026, 4, 31).is_none());
        assert!(Date::new(2026, 4, 0).is_none());
    }

    #[test]
    fn days_roundtrip_and_known_points() {
        assert_eq!(d(1970, 1, 1).to_days(), 0);
        assert_eq!(d(2000, 3, 1).to_days(), 11017);
        for z in [-800_000i64, -1, 0, 1, 59, 60, 365, 11016, 20_000, 2_000_000] {
            assert_eq!(Date::from_days(z).to_days(), z);
        }
        assert_eq!(Date::from_days(0), d(1970, 1, 1));
        assert_eq!(d(2024, 2, 28).add_days(2), d(2024, 3, 1));
        assert_eq!(d(2026, 12, 31).add_days(1), d(2027, 1, 1));
    }

    #[test]
    fn weekdays() {
        assert_eq!(d(1970, 1, 1).weekday(), 4); // giovedì
        assert_eq!(d(2026, 12, 8).weekday(), 2); // martedì (come nello schermo)
        assert_eq!(d(2026, 12, 25).weekday(), 5); // venerdì
        assert_eq!(d(2026, 12, 6).weekday(), 7); // domenica
        assert_eq!(d(2000, 1, 1).weekday(), 6); // sabato
    }

    #[test]
    fn months() {
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(d(2026, 1, 31).add_months(1), d(2026, 2, 28));
        assert_eq!(d(2026, 1, 15).add_months(-1), d(2025, 12, 15));
        assert_eq!(d(2026, 12, 15).add_months(1), d(2027, 1, 15));
        assert_eq!(d(2026, 3, 31).add_months(-13), d(2025, 2, 28));
    }

    #[test]
    fn grid_for_december_2026() {
        let g = month_grid(2026, 12, 1);
        assert_eq!(g.len(), 42);
        // dicembre 2026 comincia di martedì: la griglia parte da lunedì 30 novembre
        assert_eq!(g[0], d(2026, 11, 30));
        assert_eq!(g[1], d(2026, 12, 1));
        assert_eq!(g[7], d(2026, 12, 7));
        assert_eq!(g[41], d(2027, 1, 10));
        // con la domenica come primo giorno parte da domenica 29 novembre
        let g = month_grid(2026, 12, 7);
        assert_eq!(g[0], d(2026, 11, 29));
        assert!(g.iter().step_by(7).all(|x| x.weekday() == 7));
        // il primo del mese di lunedì: nessun giorno prima
        assert_eq!(month_grid(2026, 6, 1)[0], d(2026, 6, 1));
    }

    #[test]
    fn easter_dates() {
        assert_eq!(easter(2026), d(2026, 4, 5)); // come nella schermata
        assert_eq!(easter(2025), d(2025, 4, 20));
        assert_eq!(easter(2024), d(2024, 3, 31));
        assert_eq!(easter(2038), d(2038, 4, 25));
        assert_eq!(easter(2000), d(2000, 4, 23));
        assert_eq!(easter(1818), d(1818, 3, 22)); // la più precoce possibile
        // Martedì Grasso = Pasqua - 47
        assert_eq!(easter(2026).add_days(-47), d(2026, 2, 17));
        assert_eq!(easter(2026).add_days(1), d(2026, 4, 6));
    }

    #[test]
    fn nth_weekdays() {
        // Thanksgiving USA 2026: quarto giovedì di novembre = 26
        assert_eq!(nth_weekday(2026, 11, 4, 4), Some(d(2026, 11, 26)));
        // ultimo lunedì di maggio 2026 (Memorial Day) = 25
        assert_eq!(nth_weekday(2026, 5, 1, -1), Some(d(2026, 5, 25)));
        assert_eq!(nth_weekday(2026, 5, 1, 1), Some(d(2026, 5, 4)));
        // il quinto lunedì di febbraio 2026 non esiste
        assert_eq!(nth_weekday(2026, 2, 1, 5), None);
        assert_eq!(nth_weekday(2026, 2, 8, 1), None);
        assert_eq!(nth_weekday(2026, 2, 1, 0), None);
    }
}
