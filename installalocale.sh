#!/bin/sh
# Lumeju - installazione locale (~/bin)
# Uso: sh ./installalocale.sh
# Prima cancella TUTTE le copie, locali e globali, poi installa solo in ~/bin.
set -e
cd "$(dirname "$0")"
DEST="$HOME/bin"
BINS="lumeju-panel lumeju-confirm lumeju-menu lumeju-calendar lumeju-tray lumeju-start lumeju-desktop lumeju-session"
echo "pulizia: cancello tutte le copie vecchie (locale + sistema)"
for b in $BINS; do
    [ -e "$HOME/bin/$b" ] && rm -f "$HOME/bin/$b" && echo "rimosso: $HOME/bin/$b"
    if [ -e "/usr/local/bin/$b" ]; then
        echo "rimuovo: /usr/local/bin/$b"
        sudo rm -f "/usr/local/bin/$b" || echo "non sono riuscito a rimuovere /usr/local/bin/$b (serve sudo)"
    fi
done
mkdir -p "$DEST"
for b in lumeju-panel lumeju-confirm lumeju-menu lumeju-calendar lumeju-tray lumeju-start lumeju-desktop; do
    src="target/release/$b"
    if [ -x "$src" ]; then cp "$src" "$DEST/$b"; chmod +x "$DEST/$b"; echo "installato: $DEST/$b";
    else echo "salto $b: non trovato in target/release (fai prima cargo build --release)"; fi
done
if [ -f "lumeju-session" ]; then cp "lumeju-session" "$DEST/lumeju-session"; chmod +x "$DEST/lumeju-session"; echo "installato: $DEST/lumeju-session"; fi
mkdir -p "$HOME/.config/lumeju"
if [ -d "esempi/lumeju" ]; then
    for f in lumeju-common.conf lumeju-panel.conf; do
        [ -f "esempi/lumeju/$f" ] && cp "esempi/lumeju/$f" "$HOME/.config/lumeju/$f" && echo "installato: $HOME/.config/lumeju/$f"
    done
fi
echo "--- verifica ---"
for b in lumeju-panel lumeju-tray lumeju-desktop; do [ -x "target/release/$b" ] && md5sum "target/release/$b" "$DEST/$b" || true; done
echo "installazione locale finita. Usa sempre: sh ./installalocale.sh"
