# lumeju

Shell in Rust per labwc (Wayland), in stile Breeze Dark / barra di Windows.

## Stato (v0.1)

`lumeju-panel`: barra in basso con wlr-layer-shell, disegnata con egui su wgpu.
- Legge `~/.config/lumeju/lumeju-common.conf` e poi `lumeju-panel.conf` (l'ultimo vince).
- Zone previste: Start | app aperte | tray+orologio | Mostra desktop.
- Vivi per ora: icona Start (senza menu) e un pulsante per ogni finestra aperta
  (nessun raggruppamento), con titolo, stato attiva e segmento verde.
- Non ancora: clic, icone vere, app fissate, tray, orologio, ricarica a caldo.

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
