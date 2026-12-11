# lumeju

Shell in Rust per labwc (Wayland), in stile barra di Windows con colori Breeze Dark.
Programmi: `lumeju-panel` (barra, pannello rapido), `lumeju-confirm` (conferma con conto alla rovescia).
Librerie: `lumeju-common` (configurazione, traduzioni, palette), `lumeju-gfx` (disegno).

## Stato (v0.8)

- Barra in basso (wlr-layer-shell, egui su wgpu): Start | app aperte | orologio | Mostra desktop.
- Un pulsante per finestra aperta (nessun raggruppamento), icone vere, clic = porta in primo
  piano / riduce a icona / ripristina; tasto destro = menu (Ripristina o Riduci, Chiudi).
- Clic su Mostra desktop: riduce tutte le finestre; un secondo clic le ripristina.
- Menu applicazioni = programma esterno (`[menu] command`, in lumeju-common.conf, es. fuzzel).
  Il clic su Start crea uno scudo trasparente a tutto schermo e lancia il menu sopra di esso:
  un clic fuori dal menu (qualunque tasto, anche su Start) lo chiude.
- Pannello rapido: tasto destro su Mostra desktop, a filo del bordo destro. Griglia guidata da
  `[quick]`: interruttori, cursori, collegamenti, con comandi esterni. Le voci il cui programma
  manca restano visibili, spente (nero e testo grigio, colori `disabled_*`).
- `pkill -USR1 lumeju-panel` rilegge i file di configurazione senza riavviare la barra.
- `lumeju-confirm logout|reboot|shutdown`: finestra al centro con conto alla rovescia (Invio/OK subito,
  Esc/Annulla niente, allo scadere l'azione parte). Comando e secondi sono per azione, in
  `lumeju-confirm.conf`: sezioni `[logout]`, `[reboot]`, `[shutdown]` con `command` e `seconds`;
  se `seconds` manca vale `[session] confirm_seconds`. I file `azioni/*.desktop` (Lumeju Riavvio, ...)
  lo chiamano e hanno i testi tradotti (`Name[it]=`).
- Non ancora: menu speciale (tasto destro su Start), app fissate, raggruppamento, tray.

## Dove sta ogni cosa: ~/.config/lumeju/

    ~/.config/lumeju/
    ├── lumeju-common.conf      impostazioni condivise: lingua, menu, icone, colori
    ├── lumeju-panel.conf       barra e pannello rapido (vince su common)
    ├── lumeju-confirm.conf     comando e secondi di ogni azione di sessione
    ├── labwc/                  rc.xml, autostart, environment  (labwc -C)
    ├── fuzzel/fuzzel.ini       il menu provvisorio             (fuzzel --config)
    ├── pcmanfm-qt/             profilo "lumeju": sfondo e icone del desktop
    └── azioni/*.desktop        Termina sessione, Riavvia, Spegni (visibili nei menu)

- labwc legge la sua cartella con `-C`, fuzzel con `--config` (è nel comando di `[menu]`).
- pcmanfm-qt non ha un'opzione per la cartella, ma ha i profili: `--profile=lumeju` usa
  `~/.config/pcmanfm-qt/lumeju/`, che l'installatore collega a `~/.config/lumeju/pcmanfm-qt/`.
  (Non si sposta tutto con `XDG_CONFIG_HOME`: le app lanciate dal desktop lo erediterebbero.)
- `azioni/` va letta dal menu: l'installatore ne collega i file in `~/.local/share/applications/`.

## Compilare (nella VM)

Serve Rust >= 1.95 (rustup; il cargo di Debian trixie è troppo vecchio):

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- --profile minimal -y
    . "$HOME/.cargo/env"
    sudo apt install build-essential pkg-config libwayland-client0 libvulkan1 mesa-vulkan-drivers
    cargo build --release --workspace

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

## In pausa

Bloc Num sempre attivo all'avvio di labwc: rimandato.

## Test

    cargo test --workspace


## v0.9.7 — tray SNI (lumeju-tray)

- **Solo SNI, niente XEmbed.** Nuovo demone `lumeju-tray` (crate a se', zero dipendenze
  nuove: D-Bus in puro `std` su socket Unix). Fa da `StatusNotifierWatcher` /
  `StatusNotifierHost`: le app SNI (nm-applet, blueman-applet, Telegram, ...) si
  registrano da lui, lui tiene le icone aggiornate (nome tema o IconPixmap -> PNG).
- **Il panel non fa piu' il lavoro sporco.** Il demone scrive lo stato in
  `~/.local/state/lumeju/tray-items.txt` (una riga per icona); il panel legge solo
  quel file (ogni secondo, solo se cambia), disegna le icone a sinistra
  dell'orologio e inoltra i clic. Niente D-Bus SNI, niente menu D-Bus, niente
  pixmap nel panel.
- **Clic sinistro = apri il programma associato.** Le associazioni stanno in
  `[tray]` di `lumeju-common.conf` (poi `lumeju-tray.conf`, l'ultimo vince):
  wifi/rete -> `nm-connection-editor` (NetworkManager), bluetooth -> `blueman-manager`
  (Blueman), audio -> `pavucontrol` (il controllo volume piu' diffuso; alternativa
  PipeWire `pwvucontrol`, basta cambiare `command` in config). Se il programma
  manca nel PATH la voce non compare. Clic su un'icona SNI vera = `Activate`
  sull'Item (il suo programma si apre come farebbe con qualsiasi tray).
- **Audio:** per ora `pavucontrol`, come i piu' importanti; se vuoi `pwvucontrol`
  cambia una riga in `[tray.item.audio]`.
- **Notifiche e USB:** non ancora in questa versione. Il demone e' gia' il posto
  giusto: le notifiche `org.freedesktop.Notifications` e l'osservatore udev/USB
  andranno qui dentro, non nel panel.
- Avvio: la sessione / il panel lanciano `lumeju-tray` se il file di stato e' vecchio.
  Debug: `lumeju-tray --list`, clic manuale: `lumeju-tray --activate wifi`.

## Correzioni v0.9.6

- **Calendario nel pannello**: clic sinistro sull'orologio = apri/chiudi (toggle).
  Si lancia `lumeju-calendar --stay` (da `[calendar] command`): resta aperto anche se
  perde il fuoco, così l'orario resta sott'occhio mentre fai altro. Si chiude con
  secondo clic sull'orologio, X o Esc. Niente scudo: le altre finestre restano usabili.
  Senza `--stay` il comportamento resta quello vecchio (si chiude se perde il fuoco).
- **Ricerca del menu**: prima `fe` matchava `con-ferma` nei commenti (tutti i Lumeju),
  `reference`, `preferences`, ecc. Ora commenti/keyword/generico/eseguibile non contano
  più la sottostringa, solo inizio/esatta/inizio parola; per token <3 caratteri niente
  fuzzy nemmeno nel nome. `fe` trova solo FeatherPad.
- **Pannello rapido, icone**: `IconLoader` teneva una sola cache di texture egui, ma ogni
  popup ha il suo `Context`. Alla seconda apertura riusava handle del primo popup e le
  icone sparivano. Ora la cache è per-contesto.
- **Pannello rapido, processi**: `sh()` aspettava per sempre. `bluetoothctl show` in VM
  senza bluetooth si piantava e a ogni apertura si accumulavano `sh + bluetoothctl + grep`.
  Ora ogni comando esterno ha timeout 2 s (`timeout -k 1 2`): se scade, la voce resta
  spenta / senza valore invece di accumulare processi.


## Correzione v0.9.6 (icone pannello rapido, quella vera)

- Il fix v0.9.5 (cache per-contesto) non bastava: quando un popup viene distrutto,
  il `Context` nuovo riusa spesso lo stesso indirizzo di memoria del vecchio, e la
  cache credeva fosse lo stesso contesto, riusando un handle GPU morto.
- Ora `IconLoader` nel panel mette in cache solo l'immagine rasterizzata (CPU) e
  crea un `TextureHandle` fresco a ogni `texture()`, nel `Context` di quel Canvas.
  Le icone di bluetooth, wifi, volume, ecc. devono restare a ogni apertura.
  Costa un caricamento GPU in più a fotogramma, ma le icone sono piccole.
