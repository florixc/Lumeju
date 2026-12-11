#!/bin/sh
# Cancella velocemente i file inutili da GitHub - lancia da ~/GitHub/lumeju, poi commit + push
set -x
rm -f "GitHub.lnk" "GitHub (2).lnk"
rm -f Cargo_1.toml Cargo_2.toml Cargo_3.toml
rm -f README_1.md
rm -f installa_1.sh installa_1_1.sh installa_2.sh installa_3.sh
# VERSION vecchi: tieni solo VERSION.txt, lo storico e' nei commit git
rm -f VERSION-0.9.10.*.txt VERSION-0.9.10.txt VERSION-0.9.8.txt
echo "Lumeju 0.9.10.35 - pulizia" > VERSION.txt
chmod +x installa.sh pulisci-github.sh
echo "Fatto. Ora su GitHub Desktop: Commit 'Pulizia doppioni' + Push origin"
