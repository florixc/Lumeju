# lumeju

Shell in Rust per labwc (Wayland), in stile Breeze Dark / barra di Windows.

## Stato (v0.6)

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
- Pannello rapido: tasto destro su Mostra desktop. Griglia guidata da `[quick]` in
  `lumeju-panel.conf`: elenco di voci (interruttori, cursori, collegamenti), ciascuna con i
  comandi esterni che ne leggono e cambiano lo stato. I comandi girano in thread a parte.
- Non ancora: menu speciale (tasto destro su Start), app fissate, raggruppamento, tray.

## Menu esterno (fuzzel)

    sudo apt install fuzzel
    mkdir -p ~/.config/fuzzel ~/bin
    cp esempi/fuzzel/fuzzel.ini ~/.config/fuzzel/
    cp target/release/lumeju-panel ~/bin/

In `lumeju-panel.conf`: `[menu]` con `command = "fuzzel"`. Per cambiare menu basta cambiare
quella riga e inviare SIGUSR1.

## In pausa

`lumeju-confirm` (finestra di conferma con conto alla rovescia per spegni/riavvia/termina
sessione) è compilato ma messo da parte; i file di esempio sono in `esempi/in-pausa/`.
Anche il Bloc Num sempre attivo all'avvio di labwc è rimandato.

## labwc

`esempi/labwc/rc.xml` contiene `<dropShadows>no`. Se hai già un `~/.config/labwc/rc.xml`,
aggiungi solo quella riga.
