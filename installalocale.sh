#!/bin/sh
# Installazione locale Lumeju - sovrascrive sempre
set -e
cd "$(dirname "$0")"
mkdir -p ~/.local/share/applications ~/.local/share/wallpapers ~/.local/bin ~/.config/lumeju

# Cartelle utente: se user-dirs.dirs manca o e vuoto, crealo con i nomi italiani
# Altrimenti xdg-user-dir torna $HOME per tutto e Home/Documenti/Scaricati aprono tutti Home
if [ ! -s "$HOME/.config/user-dirs.dirs" ]; then
  mkdir -p "$HOME/.config" "$HOME/Desktop" "$HOME/Documenti" "$HOME/Scaricati" "$HOME/Musica" "$HOME/Immagini" "$HOME/Pubblici" "$HOME/Modelli" "$HOME/Video"
  cat > "$HOME/.config/user-dirs.dirs" <<'EOF'
XDG_DESKTOP_DIR="$HOME/Desktop"
XDG_DOCUMENTS_DIR="$HOME/Documenti"
XDG_DOWNLOAD_DIR="$HOME/Scaricati"
XDG_MUSIC_DIR="$HOME/Musica"
XDG_PICTURES_DIR="$HOME/Immagini"
XDG_PUBLICSHARE_DIR="$HOME/Pubblici"
XDG_TEMPLATES_DIR="$HOME/Modelli"
XDG_VIDEOS_DIR="$HOME/Video"
EOF
fi
command -v xdg-user-dirs-update >/dev/null 2>&1 && xdg-user-dirs-update || true

cp -f applications/*.desktop ~/.local/share/applications/
cp -f wallpapers/lumeju-wallpaper.jpg ~/.local/share/wallpapers/
cp -f config/lumeju/*.conf ~/.config/lumeju/ 2>/dev/null || true
mkdir -p ~/.config/lumeju/lang ~/.config/lumeju/calendars
cp -f config/lumeju/lang/*.conf ~/.config/lumeju/lang/
cp -f config/lumeju/calendars/*.conf ~/.config/lumeju/calendars/
cp -f lumeju-screenshot ~/.local/bin/ 2>/dev/null || true
chmod +x ~/.local/bin/lumeju-screenshot 2>/dev/null || true
# Pulisci vecchi .desktop italiani duplicati
rm -f ~/.local/share/applications/*ocumenti.desktop ~/.local/share/applications/*caricati.desktop ~/.local/share/applications/*usica.desktop ~/.local/share/applications/*mmagini.desktop ~/.local/share/applications/*estino.desktop 2>/dev/null || true
echo "Installazione locale fatta."
