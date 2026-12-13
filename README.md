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

- `applications/` -> `~/.local/share/applications/` (locale) o `/usr/share/applications/` (sistema)
  - 9 .desktop universali, `Name` + `Name[it]`, `xdg-user-dir`
- `wallpapers/lumeju-wallpaper.jpg` -> `~/.local/share/wallpapers/` (locale) o `/usr/share/wallpapers/` (sistema, KDE)
- `esempi/lumeju/calendars/it-IT.conf` / `en-US.conf` -> lingua + paese uniti
  - locale: `~/.config/lumeju/calendars/`, sistema: `/etc/lumeju/calendars/`
- `esempi/lumeju/lang/it-IT.conf` / `en-US.conf` -> scritte UI panel, menù, ecc.
  - caricate a runtime da LANG, senza ricompilare, fallback en-US
- `site/img/` -> schermate per GitHub
- `target/` -> binari già compilati, scarica e usa

### Solo per altre architetture (non testate) - bisogna compilare

Se non sei su x86_64, i binari in `target/` potrebbero non funzionare.
In quel caso bisogna compilare:

```bash
sudo apt install -y build-essential pkg-config libwayland-dev libxkbcommon-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
cargo build --release
```

## Screenshot

Come Greenshot: `Stamp` -> tutto schermo, salva in `~/Immagini/` + copia in RAM per `Ctrl+V`.
Senza sudo, senza permessi. In futuro lo farà `lumeju-compositor`.
