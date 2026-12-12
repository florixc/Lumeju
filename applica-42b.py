#!/usr/bin/env python3
"""Fix 0.9.10.42b: aggiunge i due inizializzatori mancanti.
- App { ... } -> popup_for: None
- AppCache { ... } -> titles: Vec::new()  (oppure titles: vec![] se manca windows)
Uso: python3 applica-42b.py
"""
import pathlib, re, sys
p = pathlib.Path("crates/lumeju-panel/src/main.rs")
if not p.exists():
    print("ERRORE: lancia da radice repo"); sys.exit(1)
t = p.read_text()
orig = t

# --- 1. App initializer: aggiungi popup_for: None ---
# Cerca "let mut app = App {" e il suo blocco fino a "};"
# Aggiungi popup_for se il blocco non lo ha gia'.
m = re.search(r"(let\s+mut\s+app\s*=\s*App\s*\{.*?)(^\s*\})", t, re.S | re.M)
if m:
    block = m.group(0)
    if "popup_for" not in block:
        # inserisci prima della chiusura del blocco
        t = t[:m.start()] + block[:-len(m.group(2))] + "        popup_for: None,\n" + m.group(2) + t[m.end():]
        print("inserito: popup_for: None in App { ... }")
    else:
        print("gia' presente: popup_for in App initializer")
else:
    print("ANCORAGGIO NON TROVATO: let mut app = App { ... }")
    # fallback: cerca qualsiasi "App {" senza popup_for
    # mostra le prime righe per debug
    for i, line in enumerate(t.splitlines()[:140], 1):
        if "App {" in line:
            print(f"  riga {i}: {line}")

# --- 2. AppCache initializer: aggiungi titles ---
# Cerca "AppCache {" e aggiungi titles: Vec::new() se manca
# Può essere su una riga o su più righe.
idx = t.find("AppCache {")
if idx == -1:
    print("ANCORAGGIO NON TROVATO: AppCache {")
else:
    # trova la chiusura del costruttore: cerca il primo "};" dopo idx, o la fine riga
    # Prendiamo 800 caratteri dopo idx per controllare
    snippet = t[idx:idx+800]
    if "titles" in snippet.split("};")[0].split("AppCache")[1][:500] if "};" in snippet else False:
        print("gia' presente: titles in AppCache initializer")
    else:
        # Caso 1: AppCache { ... } su una sola riga, finisce con }
        # Inserisci prima della } di chiusura del costruttore.
        # Troviamo la } che chiude AppCache: contiamo le graffe.
        depth = 0
        j = idx
        end = None
        while j < len(t):
            c = t[j]
            if c == '{': depth += 1
            elif c == '}':
                depth -= 1
                if depth == 0:
                    end = j
                    break
            j += 1
        if end is None:
            print("ANCORAGGIO NON TROVATO: chiusura AppCache {")
        else:
            inner = t[idx:end]
            if "titles" not in inner:
                # se finisce con virgola o no, aggiungiamo con virgola
                insert = " titles: Vec::new(),"
                # se l'ultimo carattere non-spazio prima di } non è virgola, mettiamo virgola prima
                stripped = inner.rstrip()
                if not stripped.endswith(","):
                    insert = "," + insert
                t = t[:end] + insert + t[end:]
                print("inserito: titles: Vec::new() in AppCache { ... }")
            else:
                print("gia' presente: titles in AppCache")

if t != orig:
    p.write_text(t)
    print("OK: main.rs aggiornato")
else:
    print("Nessuna modifica applicata.")

# --- verifica rapida: mostra le due zone ---
lines = p.read_text().splitlines()
for i, line in enumerate(lines, 1):
    if "popup_for: None" in line or "titles: Vec::new()" in line:
        print(f"  riga {i}: {line.strip()}")
