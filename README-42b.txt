Lumeju 0.9.10.42b - fix inizializzatori mancanti

Errore che hai visto:
  missing field `popup_for` in initializer of `App` (riga 128)
  missing field `titles` in initializer of `AppCache` (riga 283)

Uso:
  cd ~/Lumeju
  unzip -o ~/Scaricati/Lumeju-V0-9-10-42b-fix.zip
  python3 applica-42b.py
  cargo build --release
  sudo sh ./installasistema.sh

Se applica-42b.py dice "ANCORAGGIO NON TROVATO", mandami le righe:
  sed -n '125,145p' crates/lumeju-panel/src/main.rs
  sed -n '275,295p' crates/lumeju-panel/src/main.rs
