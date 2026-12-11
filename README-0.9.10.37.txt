0.9.10.37 - default su inglese

- crates/lumeju-common/src/config.rs: LanguageSettings fallback it -> en
- locale resta auto (legge LANG/LC_TIME), se manca o e C/POSIX cade su en, non piu su it
- Feste e formato calendario: restano italiani per ora, non ancora
- Traduzioni es/fr gia incluse da 0.9.10.36

Scompatta in ~/Lumeju:
  cd ~/Lumeju
  unzip -o ~/Scaricati/Lumeju-V0-9-10-37-default-inglese.zip
  git add .
  git commit -m "Lumeju 0.9.10.37 - default inglese"
  git push
