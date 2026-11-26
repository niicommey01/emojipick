#!/usr/bin/env bash
set -euo pipefail
# Fcitx5 session wiring for niri: environment, autostart and the emoji search
# trigger. Safe to rerun.
mkdir -p "$HOME/.config/environment.d" "$HOME/.config/autostart" "$HOME/.config/fcitx5/conf"

cat > "$HOME/.config/environment.d/90-fcitx.conf" <<'CONF'
XMODIFIERS=@im=fcitx
GTK_IM_MODULE=fcitx
QT_IM_MODULE=fcitx
CONF

if [ -f /usr/share/applications/org.fcitx.Fcitx5.desktop ]; then
    cp -n /usr/share/applications/org.fcitx.Fcitx5.desktop "$HOME/.config/autostart/" 2>/dev/null || true
fi

cat > "$HOME/.config/fcitx5/conf/quickphrase.conf" <<'CONF'
[TriggerKey]
0=Control+Alt+E
CONF

fcitx5-remote -r 2>/dev/null || true
gdbus call --session --dest org.fcitx.Fcitx5 --object-path /controller \
    --method org.fcitx.Fcitx.Controller1.ReloadAddonConfig quickphrase >/dev/null 2>&1 || true
echo "fcitx environment, autostart and Ctrl+Alt+E trigger configured."
echo "Restart Chromium/Ardia (and log in again for environment.d) to pick it up."
