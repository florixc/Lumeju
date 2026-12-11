//! Pannello rapido: elenco di voci (interruttori, cursori, collegamenti) definite in
//! configurazione, con i comandi esterni che le accendono, le spengono e ne leggono lo stato.
//! Qui c'è solo la parte senza grafica: definizioni, voci predefinite e disposizione a griglia.

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    /// Si accende e si spegne (riquadro con sottolineatura verde quando è acceso).
    Toggle,
    /// Valore da 0 a 100 (volume, luminosità).
    Slider,
    /// Lancia un comando e basta (es. Impostazioni): mai "acceso".
    Link,
}

/// Definizione di una voce, come si scrive in `[quick.item.<nome>]`.
/// Tutti i campi sono facoltativi: quelli presenti sostituiscono la voce predefinita.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuickItemDef {
    pub kind: Option<ItemKind>,
    /// Identificatore della traduzione (es. "quick-wifi"); in alternativa `label`.
    pub label_id: Option<String>,
    pub label: Option<String>,
    /// Nome di un'icona (tema o extra_dirs) o percorso assoluto.
    pub icon: Option<String>,
    /// Larghezza e altezza in quadratini.
    pub cols: Option<u32>,
    pub rows: Option<u32>,
    /// Programma che deve esistere nel PATH: se manca la voce non viene mostrata
    /// (così non restano buchi nella griglia).
    pub needs: Option<String>,
    /// Interruttore: codice di uscita 0 = acceso. Cursore: stampa un numero da 0 a 100.
    pub get: Option<String>,
    pub on: Option<String>,
    pub off: Option<String>,
    /// Cursore: comando con `{}` al posto del valore.
    pub set: Option<String>,
    /// Collegamento: comando da lanciare.
    pub run: Option<String>,
    /// Facoltativo: stampa una riga di testo mostrata sotto il nome (es. il nome della rete).
    pub detail: Option<String>,
}

/// Sezione [quick] di lumeju-panel.conf.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct QuickSettings {
    /// Quadratini per riga.
    pub columns: u32,
    /// Righe al massimo (0 = quante servono).
    pub rows: u32,
    /// Lato di un quadratino, in pixel logici.
    pub tile: u32,
    pub gap: u32,
    pub padding: u32,
    /// true: una voce piccola riempie i buchi lasciati prima; false: ordine rigoroso.
    pub dense: bool,
    /// true: le voci il cui programma manca restano visibili, spente (colori `disabled_*`).
    pub show_unavailable: bool,
    /// Le voci da mostrare, nell'ordine.
    pub items: Vec<String>,
    /// Definizioni o modifiche: `[quick.item.nome]`.
    pub item: BTreeMap<String, QuickItemDef>,
}

impl Default for QuickSettings {
    fn default() -> Self {
        QuickSettings {
            columns: 4,
            rows: 0,
            tile: 56,
            gap: 8,
            padding: 12,
            dense: true,
            show_unavailable: true,
            items: ["wifi", "bluetooth", "volume", "brightness", "airplane", "settings"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            item: BTreeMap::new(),
        }
    }
}

/// Voce pronta all'uso, con i valori predefiniti già applicati.
#[derive(Clone, Debug)]
pub struct QuickItem {
    pub id: String,
    pub kind: ItemKind,
    pub label_id: Option<String>,
    pub label: Option<String>,
    pub icon: String,
    pub cols: u32,
    pub rows: u32,
    pub needs: Option<String>,
    pub get: Option<String>,
    pub on: Option<String>,
    pub off: Option<String>,
    pub set: Option<String>,
    pub run: Option<String>,
    pub detail: Option<String>,
}

fn s(x: &str) -> Option<String> {
    Some(x.to_string())
}

/// Voci predefinite. Usano programmi comuni da riga di comando; se un programma
/// manca la voce sparisce da sola, e si può sempre ridefinire in `[quick.item.nome]`.
pub fn builtin(id: &str) -> Option<QuickItemDef> {
    let d = QuickItemDef::default();
    Some(match id {
        "wifi" => QuickItemDef {
            kind: Some(ItemKind::Toggle),
            label_id: s("quick-wifi"),
            icon: s("network-wireless"),
            cols: Some(2),
            needs: s("nmcli"),
            get: s("nmcli radio wifi | grep -qx enabled"),
            on: s("nmcli radio wifi on"),
            off: s("nmcli radio wifi off"),
            detail: s("nmcli -t -f ACTIVE,SSID dev wifi 2>/dev/null | sed -n 's/^yes://p' | head -n1"),
            ..d
        },
        "bluetooth" => QuickItemDef {
            kind: Some(ItemKind::Toggle),
            label_id: s("quick-bluetooth"),
            icon: s("bluetooth"),
            cols: Some(2),
            needs: s("bluetoothctl"),
            get: s("bluetoothctl show | grep -q 'Powered: yes'"),
            on: s("bluetoothctl power on"),
            off: s("bluetoothctl power off"),
            ..d
        },
        "volume" => QuickItemDef {
            kind: Some(ItemKind::Slider),
            label_id: s("quick-volume"),
            icon: s("audio-volume-high"),
            needs: s("wpctl"),
            get: s("wpctl get-volume @DEFAULT_AUDIO_SINK@ | awk '{printf \"%d\", $2*100}'"),
            set: s("wpctl set-volume @DEFAULT_AUDIO_SINK@ {}%"),
            ..d
        },
        "brightness" => QuickItemDef {
            kind: Some(ItemKind::Slider),
            label_id: s("quick-brightness"),
            icon: s("display-brightness"),
            needs: s("brightnessctl"),
            get: s("brightnessctl -m | cut -d, -f4 | tr -d %"),
            set: s("brightnessctl set {}%"),
            ..d
        },
        "airplane" => QuickItemDef {
            kind: Some(ItemKind::Toggle),
            label_id: s("quick-airplane"),
            icon: s("airplane-mode"),
            needs: s("rfkill"),
            get: s("rfkill -n -o SOFT | grep -q . && ! rfkill -n -o SOFT | grep -qx unblocked"),
            on: s("rfkill block all"),
            off: s("rfkill unblock all"),
            ..d
        },
        "settings" => QuickItemDef {
            kind: Some(ItemKind::Link),
            label_id: s("quick-settings"),
            icon: s("preferences-system"),
            needs: s("lumeju-settings"),
            run: s("lumeju-settings"),
            ..d
        },
        _ => return None,
    })
}

/// Fonde i campi: quelli presenti in `over` sostituiscono quelli di `base`.
fn overlay(base: QuickItemDef, over: &QuickItemDef) -> QuickItemDef {
    macro_rules! pick {
        ($f:ident) => {
            over.$f.clone().or(base.$f)
        };
    }
    QuickItemDef {
        kind: pick!(kind),
        label_id: pick!(label_id),
        label: pick!(label),
        icon: pick!(icon),
        cols: pick!(cols),
        rows: pick!(rows),
        needs: pick!(needs),
        get: pick!(get),
        on: pick!(on),
        off: pick!(off),
        set: pick!(set),
        run: pick!(run),
        detail: pick!(detail),
    }
}

/// Trasforma l'elenco di nomi in voci complete. Un nome sconosciuto e senza definizione
/// viene saltato con un avviso.
pub fn resolve(settings: &QuickSettings) -> Vec<QuickItem> {
    let mut out = Vec::new();
    for id in &settings.items {
        let def = match (builtin(id), settings.item.get(id)) {
            (Some(b), Some(o)) => overlay(b, o),
            (Some(b), None) => b,
            (None, Some(o)) => o.clone(),
            (None, None) => {
                eprintln!("lumeju: voce del pannello rapido '{id}' sconosciuta: la salto");
                continue;
            }
        };
        let kind = def.kind.unwrap_or(if def.run.is_some() {
            ItemKind::Link
        } else if def.set.is_some() {
            ItemKind::Slider
        } else {
            ItemKind::Toggle
        });
        let default_cols = if kind == ItemKind::Slider { 2 } else { 1 };
        out.push(QuickItem {
            id: id.clone(),
            kind,
            label_id: def.label_id,
            label: def.label,
            icon: def.icon.unwrap_or_else(|| id.clone()),
            cols: def.cols.unwrap_or(default_cols).max(1),
            rows: def.rows.unwrap_or(1).max(1),
            needs: def.needs,
            get: def.get,
            on: def.on,
            off: def.off,
            set: def.set,
            run: def.run,
            detail: def.detail,
        });
    }
    out
}

/// Posizione di una voce nella griglia, in quadratini.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub index: usize,
    pub col: u32,
    pub row: u32,
    pub cols: u32,
    pub rows: u32,
}

/// Dispone le voci a griglia. Restituisce le posizioni e il numero di righe usate.
/// Una voce più larga della griglia viene ristretta; con `max_rows > 0` le voci che non
/// ci stanno più vengono scartate.
pub fn pack(sizes: &[(u32, u32)], columns: u32, max_rows: u32, dense: bool) -> (Vec<Placed>, u32) {
    let columns = columns.max(1);
    let mut busy: Vec<Vec<bool>> = Vec::new(); // busy[riga][colonna]
    let mut placed = Vec::new();
    let (mut cur_row, mut cur_col) = (0u32, 0u32);

    let free = |busy: &Vec<Vec<bool>>, r: u32, c: u32, w: u32, h: u32| {
        (r..r + h).all(|rr| (c..c + w).all(|cc| !busy.get(rr as usize).is_some_and(|row| row[cc as usize])))
    };

    for (index, &(w, h)) in sizes.iter().enumerate() {
        let (w, h) = (w.clamp(1, columns), h.max(1));
        let mut spot = None;
        let start_row = if dense { 0 } else { cur_row };
        'search: for r in start_row.. {
            if max_rows > 0 && r + h > max_rows {
                break;
            }
            let c0 = if !dense && r == cur_row { cur_col } else { 0 };
            for c in c0..=(columns - w) {
                if free(&busy, r, c, w, h) {
                    spot = Some((r, c));
                    break 'search;
                }
            }
        }
        let Some((r, c)) = spot else { continue };
        while busy.len() < (r + h) as usize {
            busy.push(vec![false; columns as usize]);
        }
        for rr in r..r + h {
            for cc in c..c + w {
                busy[rr as usize][cc as usize] = true;
            }
        }
        placed.push(Placed { index, col: c, row: r, cols: w, rows: h });
        cur_row = r;
        cur_col = c + w;
        if cur_col >= columns {
            cur_row = r + 1;
            cur_col = 0;
        }
    }
    (placed, busy.len() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_fills_holes_ordered_does_not() {
        // 4 colonne: largo(2) + largo(2), poi uno largo (2), un quadratino, un quadratino
        let sizes = [(3, 1), (2, 1), (1, 1)];
        let (p, rows) = pack(&sizes, 4, 0, true);
        // il quadratino (indice 2) riempie il buco accanto al primo
        assert_eq!(p[2], Placed { index: 2, col: 3, row: 0, cols: 1, rows: 1 });
        assert_eq!(rows, 2);
        let (p, rows) = pack(&sizes, 4, 0, false);
        assert_eq!(p[2].row, 1);
        assert_eq!(rows, 2);
    }

    #[test]
    fn wide_items_and_max_rows() {
        let sizes = [(2, 1), (2, 1), (2, 1), (2, 1)];
        let (p, rows) = pack(&sizes, 4, 0, true);
        assert_eq!((p.len(), rows), (4, 2));
        let (p, rows) = pack(&sizes, 4, 1, true);
        assert_eq!((p.len(), rows), (2, 1)); // le altre non ci stanno
        // una voce più larga della griglia viene ristretta
        let (p, _) = pack(&[(9, 1)], 4, 0, true);
        assert_eq!(p[0].cols, 4);
    }

    #[test]
    fn resolve_defaults_and_overrides() {
        let s = QuickSettings::default();
        let items = resolve(&s);
        assert_eq!(items.len(), 6);
        assert_eq!(items[0].id, "wifi");
        assert_eq!((items[0].cols, items[2].cols, items[4].cols), (2, 2, 1));
        assert_eq!(items[2].kind, ItemKind::Slider);
        assert_eq!(items[5].kind, ItemKind::Link);

        let t: QuickSettings = toml::from_str(
            "items = [\"wifi\", \"mio\", \"nope\"]\n[item.wifi]\nicon = \"x\"\n[item.mio]\nlabel = \"Mio\"\nget = \"true\"\non = \"a\"\noff = \"b\"\n",
        )
        .unwrap();
        let items = resolve(&t);
        assert_eq!(items.len(), 2); // "nope" saltata
        assert_eq!(items[0].icon, "x"); // modificata
        assert_eq!(items[0].needs.as_deref(), Some("nmcli")); // il resto resta predefinito
        assert_eq!(items[1].kind, ItemKind::Toggle);
        assert_eq!(items[1].icon, "mio");
    }
}
