# lumeju

Shell in Rust per labwc (Wayland), in stile Breeze Dark / barra di Windows.

## Stato (v0.5)

`lumeju-panel`: barra in basso con wlr-layer-shell, disegnata con egui su wgpu.
- Legge `~/.config/lumeju/lumeju-common.conf` e poi `lumeju-panel.conf` (l'ultimo vince).
- Zone: Start | app aperte | orologio | Mostra desktop.
- Un pulsante per ogni finestra aperta (nessun raggruppamento), con icona vera,
  titolo e segmento verde.
- Clic sinistro su un pulsante: porta in primo piano / riduce a icona / ripristina.
- Clic destro su un pulsante: menu (Ripristina o Riduci a icona, Chiudi). Il menu è un
  popup xdg con grab: un clic fuori lo chiude.
- Clic su Mostra desktop: riduce tutte le finestre; un secondo clic le ripristina.
- Orologio su due righe, aggiornato all'inizio di ogni minuto.
- Testi tradotti (Fluent), vedi sotto.
- Clic sinistro su Start: lancia il programma scelto in `[menu] command` (es. `fuzzel`);
  un secondo clic lo chiude. Il menu è un processo esterno e separato dalla barra.
- Ricarica della configurazione: `pkill -USR1 lumeju-panel` (colori, altezza, allineamento,
  icone, lingua, comando del menu), senza riavviare la barra.
- Non ancora: menu speciale (tasto destro su Start), app fissate, raggruppamento, tray.

## Menu esterno (fuzzel) e azioni di sessione

    sudo apt install fuzzel
    mkdir -p ~/.config/fuzzel ~/.local/share/applications ~/bin
    cp esempi/fuzzel/fuzzel.ini ~/.config/fuzzel/
    cp esempi/applications/*.desktop ~/.local/share/applications/
    cp target/release/lumeju-confirm target/release/lumeju-panel ~/bin/

In `lumeju-panel.conf`: `[menu]` con `command = "fuzzel"`. Per cambiare menu basta cambiare
quella riga e inviare SIGUSR1.

Le voci Spegni / Riavvia / Termina sessione sono file `.desktop` che lanciano
`lumeju-confirm shutdown|reboot|logout`: una finestra al centro (senza GTK) con conto alla
rovescia. Invio o OK eseguono subito, Esc o Annulla escono senza fare nulla, allo scadere
del conto l'azione viene eseguita. Le impostazioni sono in `[session]` di
`lumeju-confirm.conf` (esempio in `esempi/`); i comandi usano `loginctl`, che vale sia
con systemd sia con elogind.

## labwc: Bloc Num sempre attivo

`esempi/labwc/rc.xml` contiene `<keyboard><numlock>on</numlock>` e `<dropShadows>no`.
Se hai già un `~/.config/labwc/rc.xml`, aggiungi solo quelle righe.

## Traduzioni

I testi stanno in file Fluent `<lingua>.ftl` (it, en incorporati nel programma).
Gli identificatori usano i trattini (`panel-window-close`), non i punti: in Fluent
i punti sono riservati agli attributi.

Ordine di ricerca: `~/.local/share/lumeju/lang/`, poi `$XDG_DATA_DIRS/lumeju/lang/`
(es. `/usr/share/lumeju/lang/`), poi i file incorporati. Un testo mancante si cerca nella
lingua di riserva; se manca anche lì compare l'identificatore. Per provare una lingua:

    mkdir -p ~/.local/share/lumeju/lang
    cp crates/lumeju-common/lang/en.ftl ~/.local/share/lumeju/lang/

Scelta della lingua: sezione `[language]` di `lumeju-common.conf`.

## Compilare (nella VM)

Serve Rust >= 1.95, quindi rustup (il cargo di Debian trixie è troppo vecchio):

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
    . "$HOME/.cargo/env"
    sudo apt install build-essential pkg-config libwayland-client0 libvulkan1 mesa-vulkan-drivers
    cargo build --release --workspace
    mkdir -p ~/bin && cp target/release/lumeju-panel ~/bin/

## Provare

Da `foot` dentro labwc (non da SSH):

    lumeju-panel

Config di esempio in `esempi/` (copiali in `~/.config/lumeju/`).

## Test

    cargo test -p lumeju-common      # 9 test: configurazione e traduzioni
