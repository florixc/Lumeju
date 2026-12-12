#!/bin/sh
# Lumeju - installazione sistema (/usr/local/bin, serve sudo)
# Uso: sudo sh ./installasistema.sh
# Prima cancella TUTTE le copie, locali e globali, poi installa solo in /usr/local/bin.
set -e
cd "$(dirname "$0")"
DEST="/usr/local/bin"
BINS="lumeju-panel lumeju-confirm lumeju-menu lumeju-calendar lumeju-tray lumeju-start lumeju-desktop lumeju-session"
if [ "$(id -u)" -ne 0 ]; then echo "usa: sudo sh ./installasistema.sh"; exit 1; fi
U_HOME="${SUDO_USER:+/home/$SUDO_USER}"
[ -n "$U_HOME" ] || U_HOME="$HOME"
echo "pulizia: cancello tutte le copie vecchie (locale + sistema)"
for b in $BINS; do
    [ -e "$U_HOME/bin/$b" ] && rm -f "$U_HOME/bin/$b" && echo "rimosso: $U_HOME/bin/$b"
    [ -e "/usr/local/bin/$b" ] && rm -f "/usr/local/bin/$b" && echo "rimosso: /usr/local/bin/$b"
done
mkdir -p "$DEST"
for b in lumeju-panel lumeju-confirm lumeju-menu lumeju-calendar lumeju-tray lumeju-start lumeju-desktop; do
    src="target/release/$b"
    if [ -x "$src" ]; then cp "$src" "$DEST/$b"; chmod +x "$DEST/$b"; echo "installato: $DEST/$b";
    else echo "salto $b: non trovato in target/release (fai prima cargo build --release)"; fi
done
if [ -f "lumeju-session" ]; then cp "lumeju-session" "$DEST/lumeju-session"; chmod +x "$DEST/lumeju-session"; echo "installato: $DEST/lumeju-session"; fi
mkdir -p "$U_HOME/.config/lumeju"
if [ -d "esempi/lumeju" ]; then
    for f in lumeju-common.conf lumeju-panel.conf; do
        [ -f "esempi/lumeju/$f" ] && cp "esempi/lumeju/$f" "$U_HOME/.config/lumeju/$f" && echo "installato: $U_HOME/.config/lumeju/$f"
    done
fi
if [ -f "esempi/lumeju.desktop" ]; then
    for d in /usr/share/xsessions /usr/share/wayland-sessions; do mkdir -p "$d"; cp "esempi/lumeju.desktop" "$d/lumeju.desktop"; done
    echo "installata la sessione Lumeju: la trovi nella schermata di accesso."
fi
echo "--- verifica (le due somme devono essere uguali per i binari compilati) ---"
for b in lumeju-panel lumeju-tray lumeju-desktop; do [ -x "target/release/$b" ] && md5sum "target/release/$b" "$DEST/$b" || true; done
echo "installazione sistema finita. Usa sempre: sudo sh ./installasistema.sh"
