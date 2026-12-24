#!/usr/bin/env bash
set -euo pipefail

# Pacchetta Lumeju-icons per OpenDesktop
# Uso:
#   /home/lumeju/Lumeju/PacchettaLumejuIcons.sh          -> versione automatica, incrementa patch
#   /home/lumeju/Lumeju/PacchettaLumejuIcons.sh 0.2      -> versione scelta da te

TEMA="/home/lumeju/Lumeju/icons/Lumeju-icons"
DEST="/home/lumeju/Lumeju/dist"
FILE_VERSIONE="/home/lumeju/Lumeju/icons/.lumeju-icons-version"
LAVORO="$(mktemp -d /tmp/lumeju-icons.XXXXXX)"
trap 'rm -rf "$LAVORO"' EXIT

if [ ! -f "$TEMA/index.theme" ]; then
    echo "ERRORE: non trovo $TEMA/index.theme" >&2
    exit 1
fi

# Versione: argomento, oppure automatica incrementando l'ultima
if [ $# -ge 1 ]; then
    VERSIONE="$1"
else
    if [ -f "$FILE_VERSIONE" ]; then
        ULTIMA="$(cat "$FILE_VERSIONE")"
        IFS=. read -r MA MI PA <<< "$ULTIMA"
        PA="${PA:-0}"
        VERSIONE="$MA.$MI.$((PA + 1))"
    else
        VERSIONE="0.1.0"
    fi
fi
echo "$VERSIONE" > "$FILE_VERSIONE"

echo "Lumeju-icons versione $VERSIONE"

# Copia di lavoro, link conservati come link
mkdir -p "$DEST" "$LAVORO/Lumeju-icons"
cp -a "$TEMA/." "$LAVORO/Lumeju-icons/"

# Via la spazzatura
find "$LAVORO/Lumeju-icons" -name '.DS_Store' -delete
find "$LAVORO/Lumeju-icons" -name 'Thumbs.db' -delete
find "$LAVORO/Lumeju-icons" -name '*~' -delete

# Inherits: icone mancanti cadono su Papirus, poi hicolor
if grep -q '^Inherits=' "$LAVORO/Lumeju-icons/index.theme"; then
    sed -i 's/^Inherits=.*/Inherits=Papirus,hicolor/' "$LAVORO/Lumeju-icons/index.theme"
else
    sed -i '/^\[Icon Theme\]/a Inherits=Papirus,hicolor' "$LAVORO/Lumeju-icons/index.theme"
fi

# README e CREDITS
cat > "$LAVORO/Lumeju-icons/README.md" <<EOF
# Lumeju-icons $VERSIONE

Icon theme for the Lumeju desktop, derived from the Papirus icon theme.

Every icon is redrawn on a square tile with a darkened, repeated
"cementina" background and a light border. Panel and tray icons are
kept in their original white form, since they sit on a dark panel.

## Install

Extract the archive into ~/.local/share/icons/ (or /usr/share/icons/
for all users), then select Lumeju-icons in your desktop settings.
Missing icons fall back to Papirus, then hicolor.

## Credits and license

Original artwork: Papirus Development Team
https://github.com/PapirusDevelopmentTeam/papirus-icon-theme

Transformation, tile background and Lumeju logo: Floriano Calcagnile

Licensed under the GNU General Public License v3.0, same as Papirus.
See the LICENSE file.
EOF

cat > "$LAVORO/Lumeju-icons/CREDITS" <<EOF
Lumeju-icons $VERSIONE
Derived from Papirus icon theme by Papirus Development Team
https://github.com/PapirusDevelopmentTeam/papirus-icon-theme
Transformation and Lumeju artwork: Floriano Calcagnile
License: GPL-3.0
EOF

# LICENSE: cerca il testo GPL-3.0 sul sistema
LICENZA=""
for candidato in \
    /home/lumeju/Lumeju/icons/Lumeju-icons/LICENSE \
    /usr/share/common-licenses/GPL-3 \
    /usr/share/icons/Papirus/LICENSE \
    /usr/share/licenses/common/GPL3/license.txt \
    /usr/share/licenses/spdx/GPL-3.0-or-later.txt; do
    if [ -f "$candidato" ]; then
        LICENZA="$candidato"
        break
    fi
done

if [ -n "$LICENZA" ]; then
    cp "$LICENZA" "$LAVORO/Lumeju-icons/LICENSE"
    echo "LICENSE presa da $LICENZA"
else
    echo "ATTENZIONE: testo GPL-3.0 non trovato sul sistema, LICENSE non inclusa." >&2
    echo "Scaricala da https://www.gnu.org/licenses/gpl-3.0.txt e mettila in $TEMA/LICENSE" >&2
    if [ -f "$TEMA/LICENSE" ]; then
        cp "$TEMA/LICENSE" "$LAVORO/Lumeju-icons/LICENSE"
    fi
fi

# Compresso finale
ARCHIVIO="$DEST/Lumeju-icons-$VERSIONE.tar.xz"
tar -cJf "$ARCHIVIO" -C "$LAVORO" Lumeju-icons
sha256sum "$ARCHIVIO" > "$ARCHIVIO.sha256"

echo
ls -lh "$ARCHIVIO" "$ARCHIVIO.sha256"
echo "Pronto per OpenDesktop: $ARCHIVIO"
