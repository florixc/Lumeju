#!/bin/sh
# Uso:
#   ./installa.sh utente           copia le configurazioni in ~/.config/lumeju (senza sovrascrivere)
#   sudo ./installa.sh sistema     installa i programmi e la voce "Lumeju" per la schermata di accesso
set -e
cd "$(dirname "$0")"

case "$1" in
utente)
    dest="$HOME/.config/lumeju"
    mkdir -p "$dest"
    # copia ogni file solo se non esiste già
    (cd esempi/lumeju && find . -type f) | while read -r f; do
        if [ -e "$dest/$f" ]; then
            echo "già presente, lo lascio: $dest/$f"
        else
            mkdir -p "$(dirname "$dest/$f")"
            cp "esempi/lumeju/$f" "$dest/$f"
            echo "copiato: $dest/$f"
        fi
    done
    # profilo di pcmanfm-qt dentro lumeju, visibile a pcmanfm-qt con un collegamento
    mkdir -p "$dest/pcmanfm-qt" "$HOME/.config/pcmanfm-qt"
    if [ -e "$HOME/.config/pcmanfm-qt/lumeju" ] && [ ! -L "$HOME/.config/pcmanfm-qt/lumeju" ]; then
        echo "ATTENZIONE: $HOME/.config/pcmanfm-qt/lumeju esiste ed è una cartella vera: non la tocco"
    else
        ln -sfn "$dest/pcmanfm-qt" "$HOME/.config/pcmanfm-qt/lumeju"
        echo "collegato: ~/.config/pcmanfm-qt/lumeju -> $dest/pcmanfm-qt"
    fi
    # azioni di sessione: visibili nei menu come qualsiasi applicazione
    mkdir -p "$HOME/.local/share/applications"
    for f in "$dest"/azioni/*.desktop; do
        [ -e "$f" ] && ln -sf "$f" "$HOME/.local/share/applications/$(basename "$f")"
    done
    echo "fatto. Se ci sono dei tuoi file già presenti, confrontali con esempi/lumeju/."
    ;;
sistema)
    [ "$(id -u)" = 0 ] || { echo "serve sudo"; exit 1; }
    for b in lumeju-panel lumeju-confirm lumeju-menu lumeju-calendar lumeju-tray lumeju-start lumeju-desktop; do
        src="target/release/$b"; [ -x "$src" ] || src="./$b"
        if [ ! -x "$src" ]; then echo "SALTO $b: non trovo $src (compila con: cargo build --release --workspace)"; continue; fi
        install -m 755 "$src" /usr/local/bin/
        echo "installato: /usr/local/bin/$b"
    done
    echo "--- verifica (le due somme devono essere uguali per i binari compilati) ---"
    for b in lumeju-panel lumeju-tray lumeju-desktop; do
        [ -x "target/release/$b" ] && md5sum "target/release/$b" "/usr/local/bin/$b" || true
    done
    install -m 755 sessione/lumeju-session /usr/local/bin/lumeju-session
    install -m 644 sessione/lumeju.desktop /usr/share/wayland-sessions/lumeju.desktop
    echo "installata la sessione Lumeju: la trovi nella schermata di accesso."
    ;;
*)
    echo "uso: ./installa.sh utente   |   sudo ./installa.sh sistema"; exit 1 ;;
esac
