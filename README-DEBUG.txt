DEBUG 40d
  cd ~/Lumeju
  rm -f /tmp/lumeju-panel-debug.log
  unzip -o ~/Scaricati/Lumeju-V0-9-10-40d-debug.zip
  cargo build --release
  sudo sh ./installa.sh sistema
  pkill labwc ; lumeju-session
  # apri 3 Visualizzatore immagini, poi:
  cat /tmp/lumeju-panel-debug.log | tail -5
Mandami quelle righe.
