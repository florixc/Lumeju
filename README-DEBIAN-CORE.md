# Lumeju - Installazione da Debian core

Da Debian minima (netinst core) a Lumeju funzionante.

## Comandi apt

```bash
sudo apt update

# 1. Base Wayland
sudo apt install -y labwc wayland xwayland foot

# 2. Per Lumeju - panel, menu, sfondi, screenshot
sudo apt install -y grim wl-clipboard xdg-utils xdg-user-dirs polkitd

# 3. Aspetto - icone, font
sudo apt install -y papirus-icon-theme fonts-noto

# 4. Audio / extra
sudo apt install -y pipewire wireplumber brightnessctl
```

## Poi Lumeju

```bash
./installalocale.sh   # solo utente lumeju
# oppure
./installasistema.sh  # tutti gli utenti
```

## Nota

Esclusi volutamente, non servono a Lumeju per partire:
- `fuzzel` - launcher opzionale
- `PCManFM-Qt` - file manager opzionale, i .desktop usano `xdg-open`
