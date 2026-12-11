# Lumeju-icons

Tema icone Lumeju: solo Start + Mostra desktop, tutto il resto eredita da Papirus.

```
Lumeju-icons/
  index.theme
  scalable/apps/
    lumeju-start.svg         <- tuo logo colorato, Start
    start-here-lumeju.svg    <- copia di lumeju-start.svg, per il fallback
    lumeju-show-desktop.svg  <- Mostra desktop
  48x48/apps/ (stessi 3 file)
```

Installa:
```bash
mkdir -p ~/.local/share/icons
cp -r Lumeju-icons ~/.local/share/icons/
```

In lumeju-common.conf:
```toml
[icons]
theme = "Lumeju-icons"
```
