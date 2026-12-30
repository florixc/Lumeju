# Lumeju

## Installazione da Debian core
Per gli altri: scarica tutto e usa. Non serve compilare, non serve Rust. Scarichi il repo, lanci gli script, e usi Lumeju.

Nota: i binari gia compilati in target/ sono per x86_64. Non e garantita l'ultima versione compilata. Per le altre architetture (non testate) bisogna compilare da sorgente con Rust.

Da Debian minima (netinst core) a Lumeju funzionante, con i binari gia compilati inclusi in target/.

```sh
git clone https://github.com/florixc/Lumeju.git
cd Lumeju
./installazionedadebiancore.sh
./installalocale.sh
```

### Comandi apt

```sh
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
```

Esclusi volutamente, non servono a Lumeju per partire:

- `fuzzel` - launcher opzionale
- `PCManFM-Qt` - file manager opzionale, i .desktop usano xdg-open

### Poi Lumeju

```sh
./installalocale.sh   # solo utente lumeju
# oppure
./installasistema.sh  # tutti gli utenti
```

## Struttura

- `applications/` -> `~/.local/share/applications/` (locale) o `/usr/share/applications/` (sistema)
- 10 `.desktop` universali, Name + Name[it], xdg-user-dir
- `wallpapers/lumeju-wallpaper.jpg` -> `~/.local/share/wallpapers/` (locale) o `/usr/share/wallpapers/` (sistema)
- `session/lumeju-session.sh` -> `/usr/bin/lumeju-session.sh`, `session/lumeju-session.desktop` -> `/usr/share/xsessions/`
- `site/img/` -> schermate per GitHub
- `target/` -> binari gia compilati, scarica e usa

### config/lumeju/ - configurazione a cascata

Si legge prima `lumeju-common.conf`, poi quello del programma. L'ultimo vince.

- `config/lumeju/lumeju-common.conf` -> letto per primo da tutti i programmi, modificabile solo da lumeju-settings (futuro), non a mano, [language] locale auto fallback en, [startup]
- `config/lumeju/lumeju-panel.conf` -> pannello
- `config/lumeju/lumeju-menu.conf` -> menu
- `config/lumeju/lumeju-desktop.conf` -> desktop / icone / sfondo
- `config/lumeju/lumeju-calendar.conf` -> calendario
- `config/lumeju/lumeju-confirm.conf` -> finestra di conferma Spegni / Riavvia / Esci
- `config/lumeju/lumeju-tray.conf` -> tray
- `config/lumeju/lang/it-IT.conf` / `en-US.conf` -> scritte UI panel, menu, ecc. caricate a runtime da LANG, senza ricompilare, fallback en
- `config/lumeju/calendars/it-IT.conf` / `en-US.conf` -> lingua + paese uniti, locale: `~/.config/lumeju/calendars/`, sistema: `/etc/lumeju/calendars/`

## Screenshot

Come Greenshot: Stamp -> tutto schermo, salva in `~/Immagini/` + copia in RAM per Ctrl+V. Senza sudo, senza permessi. In futuro lo fara lumeju-compositor.

## Schermate

Vedi le schermate in [site/](https://github.com/florixc/Lumeju/tree/main/site)

