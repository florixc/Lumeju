#!/bin/sh
# Installazione sistema Lumeju - sovrascrive sempre - serve sudo
set -e
cd "$(dirname "$0")"
sudo mkdir -p /usr/share/applications /usr/share/wallpapers /usr/local/bin /etc/lumeju/lang /etc/lumeju/calendars /usr/share/xsessions
sudo cp -f applications/*.desktop /usr/share/applications/
sudo cp -f wallpapers/lumeju-wallpaper.jpg /usr/share/wallpapers/
sudo cp -f lumeju/*.conf /etc/lumeju/ 2>/dev/null || true
sudo cp -f lumeju/lang/*.conf /etc/lumeju/lang/
sudo cp -f lumeju/calendars/*.conf /etc/lumeju/calendars/
sudo cp -f lumeju-screenshot /usr/local/bin/ 2>/dev/null || true
sudo chmod +x /usr/local/bin/lumeju-screenshot 2>/dev/null || true
sudo cp -f session/lumeju-session.sh /usr/bin/
sudo chmod +x /usr/bin/lumeju-session.sh
sudo cp -f session/lumeju-session.desktop /usr/share/xsessions/
echo "Installazione sistema fatta."
