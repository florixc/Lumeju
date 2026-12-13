#!/bin/sh
# Installazione locale Lumeju - sovrascrive sempre
set -e
cd "$(dirname "$0")"
mkdir -p ~/.local/share/applications ~/.local/share/wallpapers ~/.local/bin ~/.config/lumeju
cp -f applications/*.desktop ~/.local/share/applications/
cp -f wallpapers/lumeju-wallpaper.jpg ~/.local/share/wallpapers/
cp -f lumeju/*.conf ~/.config/lumeju/ 2>/dev/null || true
mkdir -p ~/.config/lumeju/lang ~/.config/lumeju/calendars
cp -f lumeju/lang/*.conf ~/.config/lumeju/lang/
cp -f lumeju/calendars/*.conf ~/.config/lumeju/calendars/
cp -f lumeju-screenshot ~/.local/bin/ 2>/dev/null || true
chmod +x ~/.local/bin/lumeju-screenshot 2>/dev/null || true
# Pulisci vecchi .desktop italiani duplicati
rm -f ~/.local/share/applications/*ocumenti.desktop ~/.local/share/applications/*caricati.desktop ~/.local/share/applications/*usica.desktop ~/.local/share/applications/*mmagini.desktop ~/.local/share/applications/*estino.desktop 2>/dev/null || true
echo "Installazione locale fatta."
