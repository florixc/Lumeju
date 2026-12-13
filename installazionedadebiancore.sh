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

# Locali: senza questi, LANG=it_IT.UTF-8 non esiste e tutto torna in inglese
sudo apt-get install -y locales
sudo sed -i 's/^# *it_IT.UTF-8 UTF-8/it_IT.UTF-8 UTF-8/' /etc/locale.gen
sudo sed -i 's/^# *en_US.UTF-8 UTF-8/en_US.UTF-8 UTF-8/' /etc/locale.gen
sudo locale-gen it_IT.UTF-8 en_US.UTF-8
sudo update-locale LANG=it_IT.UTF-8 LANGUAGE=it_IT:it LC_ALL=it_IT.UTF-8 || true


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
