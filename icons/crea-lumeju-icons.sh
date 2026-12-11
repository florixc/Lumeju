#!/bin/sh
# Crea ~/.local/share/icons/Lumeju-icons dai tuoi file veri in scalable/apps
set -e
SRC="$HOME/.local/share/icons/scalable/apps"
DST="$HOME/.local/share/icons/Lumeju-icons"
mkdir -p "$DST/scalable/apps" "$DST/48x48/apps"
cp "$(dirname "$0")/Lumeju-icons/index.theme" "$DST/index.theme"
for f in lumeju-start.svg lumeju-show-desktop.svg; do
  cp "$SRC/$f" "$DST/scalable/apps/"
  cp "$SRC/$f" "$DST/48x48/apps/"
done
# start-here-lumeju = copia di lumeju-start, per il fallback del codice
cp "$DST/scalable/apps/lumeju-start.svg" "$DST/scalable/apps/start-here-lumeju.svg"
cp "$DST/48x48/apps/lumeju-start.svg" "$DST/48x48/apps/start-here-lumeju.svg"
rm -rf "$HOME/.local/share/icons/scalable"
ls -R "$DST"
