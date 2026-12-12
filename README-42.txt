Lumeju 0.9.10.42 - lista titoli + Separa/Raggruppa (hybrid)

Cosa fa:
- Clic icona con 1 finestra -> attiva / minimizza (come ora)
- Clic icona con 2-3 finestre -> lista titoli, uno sotto l'altro, niente anteprime.
  Clic su un titolo -> attiva quella finestra.
- Tasto destro icona -> "Separa in compiti" / "Raggruppa in icona"
  Tasto destro compito -> l'inverso.
  Scelta per-app, in HybridState (HashMap keyed by exe), si azzera al riavvio
  del desktop, come richiesto. Nessuna scrittura su disco, nessun cambio a
  lumeju-panel.conf da parte del menu/panel.

File:
- crates/lumeju-panel/src/hybrid.rs (completo, sostituisce il vecchio)
- crates/lumeju-panel/src/popup_titles.rs (helper titoli)
- applica-42.py (patch automatico per main.rs, non riscrive il file)

Uso:
  cd ~/Lumeju
  unzip -o ~/Scaricati/Lumeju-V0-9-10-42-lista-titoli.zip
  python3 applica-42.py
  cargo build --release
  sudo sh ./installasistema.sh
  # dalla VM: lumeju-session

Nota: applica-42.py aggiunge solo campo popup_for + helper titles_for_app.
Il cablaggio del clic/tasto destro usa il tuo sistema di menu esistente
(redraw_menu / click). Se il tuo click gia' chiama redraw_menu, aggiungi li':
  - se n titoli >= 2 -> mostra lista titoli
  - se tasto destro -> mostra voce Separa/Raggruppa da hybrid.context_action()
Se il patch segnala "ANCORAGGIO NON TROVATO", mandami le righe del click
e te lo cablo esatto, senza indovinare.
