# Lumeju

Desktop leggero, semplice, un processo per programma.
Panel ibrido, menù, calendario, sfondi.

## Schermate

### Desktop
![Desktop](site/img/lumeju-desktop.png)

### Panel ibrido
![Panel](site/img/lumeju-panel.png)

### Menù
![Menù](site/img/lumeju-menu.png)

### Applications
![Applications](site/img/lumeju-applications.png)

### Calendar
![Calendar](site/img/lumeju-calendar.png)
![Calendar evento](site/img/lumeju-calendar-event.png)

## Installazione da Debian core

> Per gli altri: scarica tutto e usa.
> Non serve compilare, non serve Rust.
> Scarichi il repo, lanci gli script, e usi Lumeju.
>
> Nota: i binari già compilati in `target/` sono per x86_64.
> Non è garantita l'ultima versione compilata.
> Per le altre architetture (non testate) bisogna compilare da sorgente con Rust.

Da Debian minima (netinst core) a Lumeju funzionante, con i binari già compilati inclusi in `target/`.

```bash
git clone https://github.com/florixc/Lumeju.git
cd Lumeju
./installazionedadebiancore.sh
./installalocale.sh
```

### Comandi apt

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

Esclusi volutamente, non servono a Lumeju per partire:
- `fuzzel` - launcher opzionale
- `PCManFM-Qt` - file manager opzionale, i .desktop usano `xdg-open`

## Poi Lumeju

```bash
./installalocale.sh   # solo utente lumeju
# oppure
./installasistema.sh  # tutti gli utenti
```

## Struttura
applications/ -> ~/.local/share/applications/ (locale) o /usr/share/applications/ (sistema)
10 .desktop universali, Name + Name[it], xdg-user-dir
wallpapers/lumeju-wallpaper.jpg -> ~/.local/share/wallpapers/ (locale) o /usr/share/wallpapers/ (sistema)
session/lumeju-session.sh -> /usr/bin/lumeju-session.sh, session/lumeju-session.desktop -> /usr/share/xsessions/
site/img/ -> schermate per GitHub
target/ -> binari gia compilati, scarica e usa

### lumeju/ - configurazione a cascata
Si legge prima `lumeju-common.conf`, poi quello del programma. L'ultimo vince.

lumeju/lumeju-common.conf -> letto per primo da tutti i programmi, modificabile solo da lumeju-settings (futuro), non a mano, [language] locale auto fallback en, [startup]
lumeju/lumeju-panel.conf -> pannello
lumeju/lumeju-menu.conf -> menu
lumeju/lumeju-desktop.conf -> desktop / icone / sfondo
lumeju/lumeju-calendar.conf -> calendario
lumeju/lumeju-confirm.conf -> finestra di conferma Spegni / Riavvia / Esci
lumeju/lumeju-tray.conf -> tray
lumeju/lang/it-IT.conf / en-US.conf -> scritte UI panel, menu, ecc.
caricate a runtime da LANG, senza ricompilare, fallback en
lumeju/calendars/it-IT.conf / en-US.conf -> lingua + paese uniti
locale: ~/.config/lumeju/calendars/, sistema: /etc/lumeju/calendars/

## Screenshot

Come Greenshot: `Stamp` -> tutto schermo, salva in `~/Immagini/` + copia in RAM per `Ctrl+V`.
Senza sudo, senza permessi. In futuro lo farà `lumeju-compositor`.
