//! Colori. I valori predefiniti sono quelli decisi per la barra; si possono
//! cambiare da lumeju-common.conf (sezione [colors]).

use serde::Deserialize;

/// Colore RGB 8 bit, scritto nei file come stringa "#rrggbb".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn parse(s: &str) -> Option<Rgb> {
        let h = s.trim().strip_prefix('#')?;
        if h.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(h, 16).ok()?;
        Some(Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgb::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("colore non valido: {s}")))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Palette {
    pub bar_bg: Rgb,
    /// Sfondo dei menu a comparsa.
    pub menu_bg: Rgb,
    pub button_open: Rgb,
    pub button_active: Rgb,
    pub button_hover: Rgb,
    pub indicator: Rgb,
    pub accent: Rgb,
    /// Riquadri non disponibili del pannello rapido (programma mancante).
    pub disabled_bg: Rgb,
    pub disabled_text: Rgb,
    pub text: Rgb,
    /// Festività nazionali e domeniche (numero del giorno) nel calendario.
    pub holiday: Rgb,
    /// Sfondo di un giorno festivo.
    pub holiday_bg: Rgb,
    /// Ricorrenze non festive (es. Martedì Grasso): barretta sotto il numero.
    pub observance: Rgb,
    /// Sfondo di una ricorrenza non festiva.
    pub observance_bg: Rgb,
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            bar_bg: Rgb(0x13, 0x13, 0x13),
            menu_bg: Rgb(0x1e, 0x1e, 0x1e),
            button_open: Rgb(0x26, 0x26, 0x26),
            button_active: Rgb(0x33, 0x33, 0x33),
            button_hover: Rgb(0x3d, 0x3d, 0x3d),
            indicator: Rgb(0x27, 0xae, 0x60),
            accent: Rgb(0x3d, 0xae, 0xe9),
            disabled_bg: Rgb(0x00, 0x00, 0x00),
            disabled_text: Rgb(0x6b, 0x6b, 0x6b),
            text: Rgb(0xef, 0xf0, 0xf1),
            holiday: Rgb(0xe8, 0x5d, 0x5d),
            holiday_bg: Rgb(0x35, 0x20, 0x20),
            observance: Rgb(0xd9, 0xa4, 0x41),
            observance_bg: Rgb(0x32, 0x2d, 0x1c),
        }
    }
}
