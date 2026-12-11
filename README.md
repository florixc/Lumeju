# Lumeju

Desktop leggero in Rust, un processo per programma, su Wayland + labwc (poi compositore proprio con Smithay).

## Manuale - ricompila e riavvia

```bash
# 1. Chiudi la sessione vecchia - da TTY (Ctrl+Alt+F2) o SSH, non da dentro labwc
pkill labwc

# 2. Ricompila
cargo build --release --workspace

# 3. Installa
sudo sh ./installa.sh sistema
```

E poi, da `foot` in `labwc`:

```bash
lumeju-session
```

## Icone

Tema in `lumeju-common.conf`:
```toml
[icons]
theme = "Lumeju-icons"
```

- Start = `start-here-lumeju` -> `lumeju-start.svg` (tuo logo)
- Mostra desktop = `lumeju-show-desktop.svg`
- Tutto il resto = Papirus, perche Lumeju-icons eredita da Papirus.

Tema in `icons/Lumeju-icons/`.

## Git da Windows

Usa `.gitattributes` gia incluso: forza LF, cosi gli `.sh` non si rompono con CRLF.
Su GitHub Desktop Windows: File -> Options -> Git -> core.autocrlf = false
In VM dopo ogni pull: `chmod +x installa.sh`

## Pulizia GitHub

Se vedi doppioni `_1`, `_2`, `.lnk`, lancia:
```bash
sh pulisci-github.sh
```
Poi commit + push. Vedi `pulisci-github.sh`.

## Licenza

MIT.
