0.9.10.38 - panel ibrido, prima il panel

- crates/lumeju-common/src/config.rs: fallback it -> en (finito), extra_dirs RIMOSSO, PanelMode Task/Icons/Hybrid default Hybrid
- crates/lumeju-panel/src/hybrid.rs: NUOVO - HashMap in memoria exe -> icon_file gia risolto + mode + windows
  dots() fino a 3, separate()/group(), should_draw_tasks()
  Si resetta al riavvio, come voluto.
- crates/lumeju-menu: RIMOSSO 'Aggiungi al pannello' (vedi README-RIMOSSO.txt)
  Nuovo: tasto destro su panel vuoto -> Aggiungi programma al pannello

Da fare dopo il panel (te lo ricordo io):
- fallback=it rimasto in altri file -> mettere en
- calendars/ in esempi/lumeju/calendars/ -> creare calendar/*.toml con lettura diretta /etc/localtime + LANG, senza systemd

Install:
  cd ~/Lumeju
  unzip -o ~/Scaricati/Lumeju-V0-9-10-38-panel-ibrido.zip
  git add . ; git commit -m "Lumeju 0.9.10.38 - panel ibrido" ; git push
