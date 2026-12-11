# lumeju

Shell in Rust per labwc (Wayland), in stile Breeze Dark / barra di Windows.

## Stato (v0.2)

`lumeju-panel`: barra in basso con wlr-layer-shell, disegnata con egui su wgpu.
- Legge `~/.config/lumeju/lumeju-common.conf` e poi `lumeju-panel.conf` (l'ultimo vince).
- Zone: Start | app aperte | orologio | Mostra desktop.
- Un pulsante per ogni finestra aperta (nessun raggruppamento), con icona vera
  (dal file .desktop o dal nome dell'app_id), titolo e segmento verde.
- Clic sinistro su un pulsante: porta in primo piano; se è già in primo piano la
  riduce a icona; se è ridotta la ripristina.
- Orologio su due righe (ora e data), aggiornato all'inizio di ogni minuto.
- Icone di Start e Mostra desktop cercate per nome: extra_dirs, poi tema, poi hicolor.
  Se non ci sono, compaiono dei segnaposto.
- Non ancora: menu Start (sinistro) e menu speciale (destro), Mostra desktop,
  app fissate, raggruppamento, tray, ricarica a caldo dei .conf.

## Compilare (nella VM)

Serve Rust >= 1.95, quindi rustup (il cargo di Debian trixie è troppo vecchio):

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
    . "$HOME/.cargo/env"
    sudo apt install build-essential pkg-config libwayland-client0 libvulkan1 mesa-vulkan-drivers
    cargo build --release -p lumeju-panel
    mkdir -p ~/bin && cp target/release/lumeju-panel ~/bin/

## Provare

Da `foot` dentro labwc (non da SSH):

    lumeju-panel

Config di esempio in `esempi/` (copiali in `~/.config/lumeju/`).

## Test

    cargo test -p lumeju-common
