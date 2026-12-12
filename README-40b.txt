40b - fix layout raggruppato
- main.rs: grouped_count() -> se Hybrid/Icons conta 1 per app_id, non 1 per finestra. layout() usa grouped_count().
- Prima layout() contava sempre visible().len() = 4 finestre, quindi riservava 4 slot anche se views era 1 gruppo.

Install OBBLIGATORIO:
  cd ~/Lumeju
  unzip -o ~/Scaricati/Lumeju-V0-9-10-40b-panel-layout-fix.zip
  cargo build --release
  sudo sh ./installa.sh sistema
  ls -l target/release/lumeju-panel /usr/local/bin/lumeju-panel  # le date devono essere uguali
  pkill labwc
  lumeju-session
