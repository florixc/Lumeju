Lumeju 0.9.10.41b - installazione

Vecchio installa.sh rimosso. Due script separati, usa sempre lo stesso:

  Locale:  sh ./installalocale.sh          -> ~/bin
  Sistema: sudo sh ./installasistema.sh    -> /usr/local/bin

Ogni script PRIMA cancella TUTTE le copie, sia in ~/bin che in
/usr/local/bin, e POI installa solo nella sua posizione. Cosi' non resta
mai una copia vecchia che fa ombra all'altra (~/bin viene prima nel PATH).

Uso:
  cargo build --release
  sudo sh ./installasistema.sh   (oppure sh ./installalocale.sh)

Poi dalla VM: lumeju-session
