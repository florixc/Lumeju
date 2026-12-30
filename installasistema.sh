#!/bin/sh
# Installazione sistema Lumeju - sovrascrive sempre - serve sudo
set -e
cd "$(dirname "$0")"
sudo mkdir -p /usr/share/applications /usr/share/wallpapers /usr/local/bin /etc/lumeju/lang /etc/lumeju/calendars /usr/share/xsessions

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

sudo cp -f applications/*.desktop /usr/share/applications/
sudo cp -f wallpapers/lumeju-wallpaper.jpg /usr/share/wallpapers/
sudo cp -f config/lumeju/*.conf /etc/lumeju/ 2>/dev/null || true
sudo cp -f config/lumeju/lang/*.conf /etc/lumeju/lang/
sudo cp -f config/lumeju/calendars/*.conf /etc/lumeju/calendars/
sudo cp -f lumeju-screenshot /usr/local/bin/ 2>/dev/null || true
sudo chmod +x /usr/local/bin/lumeju-screenshot 2>/dev/null || true
sudo cp -f session/lumeju-session.sh /usr/bin/
sudo chmod +x /usr/bin/lumeju-session.sh
sudo cp -f session/lumeju-session.desktop /usr/share/xsessions/
echo "Installazione sistema fatta."
