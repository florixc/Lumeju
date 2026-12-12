#!/usr/bin/env python3
"""Applica 0.9.10.42 al main.rs esistente, senza riscriverlo.
- Aggiunge `mod popup_titles;` se manca
- Aggiunge campo `popup_for: Option<String>` ad App se manca (lista titoli aperta)
- Non tocca il resto: se un ancoraggio non si trova, lo segnala e continua.
Uso: python3 applica-42.py
Poi: cargo build --release && sudo sh ./installasistema.sh
"""
import pathlib, sys
p = pathlib.Path("crates/lumeju-panel/src/main.rs")
if not p.exists():
    print("ERRORE: non trovo crates/lumeju-panel/src/main.rs, lancia da radice repo"); sys.exit(1)
t = p.read_text()
orig = t
def ins_once(anchor, snippet, label):
    global t
    if snippet.strip() in t:
        print(f"gia' presente: {label}"); return
    if anchor not in t:
        print(f"ANCORAGGIO NON TROVATO, salto: {label} (cerca: {anchor[:60]!r})"); return
    t = t.replace(anchor, snippet + anchor, 1)
    print(f"inserito: {label}")

# 1. mod popup_titles
if "mod popup_titles" not in t:
    # dopo mod hybrid o mod layout
    for a in ["mod hybrid;", "mod layout;", "mod bar;"]:
        if a in t:
            t = t.replace(a, a + "\nmod popup_titles;", 1); print("inserito: mod popup_titles"); break
    else:
        print("ANCORAGGIO NON TROVATO: mod hybrid/layout/bar per popup_titles")
else:
    print("gia' presente: mod popup_titles")

# 2. campo popup_for in struct App (dopo hybrid:)
if "popup_for" not in t:
    ins_once("    hybrid: HybridState,", "    popup_for: Option<String>,\n", "campo popup_for")
else:
    print("gia' presente: campo popup_for")

# 3. inizializzazione popup_for: None vicino a HybridState::new
if "popup_for:" not in t:
    # cerca riga con hybrid: HybridState::new
    import re
    m = re.search(r"hybrid:\s*HybridState::new\([^)]*\),", t)
    if m:
        t = t[:m.end()] + "\n            popup_for: None," + t[m.end():]
        print("inserito: popup_for: None")
    else:
        print("ANCORAGGIO NON TROVATO: HybridState::new per popup_for: None")

# 4. Helper: titoli per app_id (se non esiste)
if "fn titles_for_app" not in t:
    helper = """
    /// Titoli delle finestre di un app_id (per lista 2-3 finestre).
    fn titles_for_app(&self, app_id: &str) -> Vec<String> {
        self.windows.iter().filter(|w| w.app_id.eq_ignore_ascii_case(app_id)).map(|w| w.title.clone()).collect()
    }
    /// Azione tasto destro per app_id: (etichetta, azione)
    fn context_action_for(&self, app_id: &str) -> (&'static str, &'static str) {
        let exe = app_id.to_string();
        self.hybrid.context_action(&exe)
    }
"""
    # inserisci prima di grouped_count
    if "fn grouped_count" in t:
        t = t.replace("    fn grouped_count", helper + "\n    fn grouped_count", 1)
        print("inserito: helper titles_for_app + context_action_for")
    else:
        print("ANCORAGGIO NON TROVATO: grouped_count per helper")

if t != orig:
    p.write_text(t)
    print("OK: main.rs aggiornato. Ora fai cargo build --release")
else:
    print("Nessuna modifica applicata.")
print()
print("NOTA comportamento da cablare nel click (se il tuo click non lo fa gia'):")
print("- clic icona, 1 finestra -> attiva/minimizza (come ora)")
print("- clic icona, 2-3 finestre -> popup_for = Some(app_id), redraw() mostra lista titoli")
print("- clic su riga titolo -> attiva quella finestra, popup_for = None")
print("- tasto destro icona -> menu con Separa in compiti / Raggruppa in icona (usa hybrid.separate/group)")
print("- tasto destro compito -> menu inverso")
