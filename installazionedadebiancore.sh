#!/bin/bash
# Lumeju - installazionedadebiancore.sh
# Da Debian core (netinst minima) a Lumeju funzionante
# Esclude fuzzel e PCManFM-Qt (opzionali, non servono a Lumeju)
# Poi lancia installalocale.sh o installasistema.sh
set -e

echo "== Lumeju - installazione da Debian core =="

sudo apt update

# 1. Base Wayland
sudo apt install -y labwc wayland xwayland foot

# 2. Per Lumeju - panel, menu, sfondi, screenshot
sudo apt install -y grim wl-clipboard xdg-utils xdg-user-dirs polkitd

# 3. Aspetto - icone, font
sudo apt install -y papirus-icon-theme fonts-noto

# 4. Audio / extra
sudo apt install -y pipewire wireplumber brightnessctl

echo ""
echo "Base installata. Ora lancia:"
echo "  ./installalocale.sh   # solo utente lumeju"
echo "  ./installasistema.sh  # tutti gli utenti"
echo "Fatto da Debian core."
