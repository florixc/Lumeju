#!/bin/sh
# lumeju-start.sh — come startx, ma per Lumeju.
# Uso: dopo il login sul TTY (es. TTY3), lancia:
#   lumeju-start.sh            -> il tuo (lumeju-compositor)
#   lumeju-start.sh labwc      -> labwc
#   lumeju-start.sh kaze       -> lumeju-kaze-compositor
#   lumeju-start.sh <binario>  -> quel binario
# Oppure: LUMEJU_COMPOSITOR=labwc lumeju-start.sh
# Fa: compositor in background -> aspetta il socket -> lumeju-start (componenti)
#     -> aspetta il compositor. Quando il compositor esce, finisce la sessione.

set -u

# 1. Runtime dir (logind lo imposta gia' al login; se manca, lo ricreiamo)
: "${XDG_RUNTIME_DIR:=/run/user/$(id -u)}"
export XDG_RUNTIME_DIR
[ -d "$XDG_RUNTIME_DIR" ] || mkdir -p "$XDG_RUNTIME_DIR"

mkdir -p "$HOME/.config/lumeju" "$HOME/Immagini/Screenshot"

# 2. Quale compositor? Precedenza: argomento > LUMEJU_COMPOSITOR >
#    [startup.item.compositor] in lumeju-common.conf > lumeju-compositor > labwc.
#    L'argomento vince sempre: serve per provare labwc/kaze al volo.
compositor_da_config() {
    CONF="$HOME/.config/lumeju/lumeju-common.conf"
    [ -f "$CONF" ] || return 1
    sed -n '/^\[startup\.item\.compositor\]/,/^\[/p' "$CONF" \
        | sed -n 's/^command[ \t]*=[ \t]*"\([^"]*\)".*/\1/p' | head -n 1
}
case "${1:-}" in
    ""|"lumeju"|"mio")  SCELTA="" ;;
    "labwc")            SCELTA="labwc" ;;
    "kaze")             SCELTA="lumeju-kaze-compositor" ;;
    *)                  SCELTA="$1" ;;
esac
COMPOSITOR=""
[ -n "$SCELTA" ] && COMPOSITOR="$SCELTA"
[ -z "$COMPOSITOR" ] && [ -n "${LUMEJU_COMPOSITOR:-}" ] && COMPOSITOR="$LUMEJU_COMPOSITOR"
[ -z "$COMPOSITOR" ] && COMPOSITOR="$(compositor_da_config)"
[ -z "$COMPOSITOR" ] && COMPOSITOR="lumeju-compositor"
# Il comando puo' avere argomenti (es. "labwc -C ~/.config/lumeju/labwc"):
# il controllo di esistenza guarda solo la prima parola.
PRIMO="${COMPOSITOR%% *}"
if ! command -v "$PRIMO" >/dev/null 2>&1; then
    echo "lumeju-start.sh: '$COMPOSITOR' non trovato, provo labwc"
    COMPOSITOR="labwc"
fi

LOG="$XDG_RUNTIME_DIR/lumeju-start.log"
: > "$LOG"

# 3. Compositor in background. NON exec: lo script deve restare vivo,
#    come xinit resta vivo mentre gira il server X.
#    Il compositor deve scegliere un socket libero: se WAYLAND_DISPLAY fosse
#    gia' impostato (es. lanciato da dentro un'altra sessione), labwc proverebbe
#    a riusare quel nome e fallirebbe. Lo togliamo, poi lo rimettiamo sul socket nuovo.
unset WAYLAND_DISPLAY
# Socket gia' esistenti: il compositor ne creera' uno nuovo, e' quello il nostro.
PRIMA="$(ls "$XDG_RUNTIME_DIR"/wayland-* 2>/dev/null)"
# sh -c: riespande argomenti e ~ (il comando in config e' quello dell'utente).
# exec: lo sh diventa il compositor, cosi' COMPOSITOR_PID resta il suo pid.
sh -c "exec $COMPOSITOR" >>"$LOG" 2>&1 &
COMPOSITOR_PID=$!

# 4. Aspetta che appaia il socket nuovo in $XDG_RUNTIME_DIR.
#    Vale per labwc (che non stampa niente) e per il compositor Lumeju
#    (che invece lo stampa): il file socket lo creano tutti e due.
#    I socket morti di sessioni vecchie restano li' (wayland-1..6): vanno
#    saltati confrontando con la foto PRIMA, riga per riga (ls separa con
#    a capo, NON con spazi: il vecchio case con spazi non scattava mai).
#    I file .lock non sono socket: si saltano.
WAYLAND_DISPLAY=""
i=0
while [ $i -lt 100 ]; do
    for S in "$XDG_RUNTIME_DIR"/wayland-*; do
        [ -e "$S" ] || continue
        case "$S" in
            *.lock) continue ;;
        esac
        NUOVO=1
        for P in $PRIMA; do
            [ "$S" = "$P" ] && NUOVO=0 && break
        done
        if [ "$NUOVO" = 1 ]; then
            WAYLAND_DISPLAY="$(basename "$S")"
            break 2
        fi
    done
    kill -0 "$COMPOSITOR_PID" 2>/dev/null || { echo "lumeju-start.sh: il compositor e' uscito subito, vedi $LOG"; exit 1; }
    sleep 0.1
    i=$((i + 1))
done
[ -n "$WAYLAND_DISPLAY" ] || { echo "lumeju-start.sh: socket non apparso in 10s, vedi $LOG"; kill "$COMPOSITOR_PID"; exit 1; }
export WAYLAND_DISPLAY
echo "lumeju-start.sh: compositor su $WAYLAND_DISPLAY (pid $COMPOSITOR_PID)"

# 5. Componenti: la crate lumeju-start legge [startup] da lumeju-common.conf
#    Attenzione: il binario si chiama lumeju-start, lo script lumeju-start.sh:
#    il suffisso .sh e' quello che evita che lo script trovi se stesso.
if command -v lumeju-start >/dev/null 2>&1; then
    lumeju-start >>"$LOG" 2>&1 &
else
    echo "lumeju-start.sh: binario lumeju-start non trovato, nessun componente avviato"
fi

# 6. Come xinit: resta ad aspettare il compositor.
wait "$COMPOSITOR_PID"
STATUS=$?
echo "lumeju-start.sh: compositor uscito ($STATUS), chiudo la sessione"
exit "$STATUS"
