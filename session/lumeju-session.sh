#!/bin/sh
# Avvia una sessione Lumeju: labwc con la configurazione di lumeju.
# labwc legge ~/.config/lumeju/labwc/autostart, che lancia solo: lumeju-start
# lumeju-start legge [startup] da lumeju-common.conf e avvia panel + tray + lumeju-desktop.
export XDG_SESSION_TYPE=wayland
export XDG_CURRENT_DESKTOP=Lumeju
export XDG_SESSION_DESKTOP=lumeju
export MOZ_ENABLE_WAYLAND=1
mkdir -p "$HOME/.cache"
# Se lo schermo resta nero togli il # alla riga seguente (rendering senza scheda grafica):
#export WLR_RENDERER=pixman
export LANG=it_IT.UTF-8
export LANGUAGE=it_IT:it
export LC_ALL=it_IT.UTF-8
exec dbus-run-session -- labwc -C "$HOME/.config/lumeju/labwc" >"$HOME/.cache/lumeju-session.log" 2>&1
