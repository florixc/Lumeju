# lumeju

Shell in Rust per labwc (Wayland), in stile barra di Windows con colori Breeze Dark.
Programmi: `lumeju-panel` (barra, pannello rapido), `lumeju-menu` (menu applicazioni),
`lumeju-calendar` (calendario), `lumeju-confirm` (conferma con conto alla rovescia).
Librerie: `lumeju-common` (configurazione, traduzioni, palette), `lumeju-gfx` (disegno).

## Stato (v0.9.4 integrata: base v0.8 + menu/calendar v0.9.3)

- Barra in basso (wlr-layer-shell, egui su wgpu): Start | app aperte | orologio | Mostra desktop.
- Un pulsante per finestra aperta (nessun raggruppamento), icone vere, clic = porta in primo
  piano / riduce a icona / ripristina; tasto destro = menu (Ripristina o Riduci, Chiudi).
- Clic su Mostra desktop: riduce tutte le finestre; un secondo clic le ripristina.
- Menu applicazioni = programma esterno (`[menu] command`, in lumeju-common.conf: ora `lumeju-menu`).
  Il clic su Start crea uno scudo trasparente a tutto schermo e lancia il menu sopra di esso:
  un clic fuori dal menu (qualunque tasto, anche su Start) lo chiude.
- Pannello rapido: tasto destro su Mostra desktop, a filo del bordo destro. Griglia guidata da
  `[quick]`: interruttori, cursori, collegamenti, con comandi esterni. Le voci il cui programma
  manca restano visibili, spente (nero e testo grigio, colori `disabled_*`).
- `pkill -USR1 lumeju-panel` rilegge i file di configurazione senza riavviare la barra.
- Non ancora: menu speciale (tasto destro su Start), app fissate, raggruppamento, tray.

## Dove sta ogni cosa: ~/.config/lumeju/

    ~/.config/lumeju/
    ├── lumeju-common.conf      impostazioni condivise: lingua, menu, icone, colori
    ├── lumeju-panel.conf       barra e pannello rapido (vince su common)
    ├── labwc/                  rc.xml, autostart, environment  (labwc -C)
    ├── lumeju-menu.conf        menu applicazioni e preferiti (vince su common)
    ├── lumeju-confirm.conf     comando e secondi di ogni azione di sessione
    ├── fuzzel/fuzzel.ini       menu provvisorio alternativo (se [menu] command punta a fuzzel)
    ├── pcmanfm-qt/             profilo "lumeju": sfondo e icone del desktop
    └── azioni/*.desktop        Termina sessione, Riavvia, Spegni (visibili nei menu)

- labwc legge la sua cartella con `-C`.
- pcmanfm-qt non ha un'opzione per la cartella, ma ha i profili: `--profile=lumeju` usa
  `~/.config/pcmanfm-qt/lumeju/`, che l'installatore collega a `~/.config/lumeju/pcmanfm-qt/`.
  (Non si sposta tutto con `XDG_CONFIG_HOME`: le app lanciate dal desktop lo erediterebbero.)
- `azioni/` va letta dal menu: l'installatore ne collega i file in `~/.local/share/applications/`.

## Compilare (nella VM)

Serve Rust >= 1.95 (rustup; il cargo di Debian trixie è troppo vecchio):

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- --profile minimal -y
    . "$HOME/.cargo/env"
    sudo apt install build-essential pkg-config libwayland-client0 libvulkan1 mesa-vulkan-drivers libxkbcommon-dev
    cargo build --release --workspace

## lumeju-menu

Programma a sé (layer-shell, livello overlay), si lancia da solo: `lumeju-menu`.
Si chiude con Esc, scegliendo un'applicazione, o se perde il fuoco della tastiera.

- Colonna di sinistra: utente, albero delle categorie, campo di ricerca. Digitando, l'albero
  lascia il posto ai risultati (come fuzzel: frecce, Invio); Esc svuota la ricerca, e poi chiude.
- Colonna di destra: griglia dei preferiti, quadratini tutti uguali. Si trascinano su qualsiasi
  cella (una cella vuota resta vuota, niente ricompattamento; su una occupata si scambiano).
  Si può trascinare dalla colonna di sinistra alla griglia.
- Tasto destro: Avvia / Aggiungi o Rimuovi dai preferiti / Aggiungi al pannello (per ora stampa
  una riga su stdout e basta) / Aggiungi al desktop (collegamento simbolico al .desktop nella
  cartella del desktop: `XDG_DESKTOP_DIR` da `~/.config/user-dirs.dirs`, altrimenti `~/Desktop`;
  non sovrascrive mai un file esistente).
- Configurazione: valori di partenza in `lumeju-common.conf` (`[grid]`, `[[favorites]]`);
  `lumeju-menu.conf` li sovrascrive. Dopo la prima modifica il menu scrive in `lumeju-menu.conf`
  tutte le celle: con `link` se occupate, con le sole `x` e `y` se vuote.
- Le azioni di sessione sono normali `.desktop` (`azioni/`), quindi compaiono nell'albero
  (Sistema) e nella ricerca. Passano da `lumeju-confirm` (vedi sopra).
- Non ancora: ripetizione dei tasti (tenere premuto Backspace), foto utente in JPEG.

## lumeju-calendar

Programma a sé (layer-shell, overlay), si lancia da solo: `lumeju-calendar`. Si apre in basso a
destra, a filo del bordo, sopra la barra. Si chiude con Esc, con la X o se perde il fuoco.

- Vista mensile: orologio, data, mese con le settimane (domeniche e festività in rosso, oggi sul
  quadrato pieno, le ricorrenze evidenziate), le ricorrenze del giorno scelto, pulsante Oggi.
  Un clic su un giorno lo sceglie; su un giorno grigio porta a quel mese.
- Vista annuale: 12 mesi che si adattano allo spazio (le colonne si scelgono da sole, come in una
  pagina web) e l'elenco delle festività dell'anno. Un clic su un mese lo apre.
- Il passaggio mese/anno è un pulsante con icona del tema (`icon_year`, `icon_month`).
- Navigazione: frecce, rotellina, PagSu/PagGiù, Home = oggi. Nella vista annuale l'anno si può
  scrivere: clic sull'anno (o semplicemente digitando le cifre), Invio per andarci, Esc per annullare.
- Le ricorrenze si scelgono per nazione (`[calendar] country`, in lumeju-common.conf o in
  lumeju-calendar.conf), non per lingua. Ogni nazione è un file `<codice>.conf` in
  `~/.config/lumeju/calendars/` (poi `~/.local/share/lumeju/calendars/` e `XDG_DATA_DIRS`);
  l'Italia è anche incorporata. Regole: `[[fixed]]`, `[[easter_offset]]`, `[[nth_weekday]]`;
  `type = "national"` (numero rosso) oppure `"observance"` (numero normale, giorno evidenziato).
- Non ancora: il clic sull'orologio del pannello (oggi si lancia a mano).

## Installare

    ./installa.sh utente           # copia le configurazioni in ~/.config/lumeju (non sovrascrive)
    sudo ./installa.sh sistema     # binari in /usr/local/bin e voce "Lumeju" per l'accesso

Per portare i binari su un'altra macchina identica (x86_64, Debian 13): copia
`target/release/lumeju-panel` e rilancia `sudo ./installa.sh sistema` da una cartella che lo contiene.
La sessione si avvia con `labwc -C ~/.config/lumeju/labwc` (vedi `sessione/lumeju-session`).

## Traduzioni

Testi in file Fluent `<lingua>.ftl` (it, en, incorporati). Gli identificatori usano i trattini
(`panel-window-close`): in Fluent il punto è riservato agli attributi. Ricerca: 
`~/.local/share/lumeju/lang/`, poi `$XDG_DATA_DIRS/lumeju/lang/`, poi i file incorporati.
Lingua in `[language]` di lumeju-common.conf.

## lumeju-confirm

`lumeju-confirm logout|reboot|shutdown`: finestra al centro con conto alla rovescia (Invio/OK subito,
Esc/Annulla niente, allo scadere l'azione parte). Comando e secondi sono per azione, in
`lumeju-confirm.conf`: sezioni `[logout]`, `[reboot]`, `[shutdown]` con `command` e `seconds`;
se `seconds` manca vale `[session] confirm_seconds`. I file `azioni/*.desktop` lo chiamano
e hanno i testi tradotti (`Name[it]=`).

## In pausa

Bloc Num sempre attivo all'avvio di labwc: rimandato.

## Test

    cargo test --workspace
