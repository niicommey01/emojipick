#!/usr/bin/env bash
set -euo pipefail
# Fcitx5 session wiring for niri: environment, autostart and the emoji search
# trigger. Safe to rerun.
mkdir -p "$HOME/.config/environment.d" "$HOME/.config/autostart" "$HOME/.config/fcitx5/conf"

cat > "$HOME/.config/environment.d/90-fcitx.conf" <<CONF
XMODIFIERS=@im=fcitx
GTK_IM_MODULE=fcitx
QT_IM_MODULE=fcitx
FCITX_ADDON_DIRS=$HOME/.local/lib/fcitx5:/usr/lib64/fcitx5
CONF

if [ -f /usr/share/applications/org.fcitx.Fcitx5.desktop ]; then
    cp -n /usr/share/applications/org.fcitx.Fcitx5.desktop "$HOME/.config/autostart/" 2>/dev/null || true
fi

cat > "$HOME/.config/fcitx5/conf/quickphrase.conf" <<'CONF'
[TriggerKey]
0=Control+Alt+E
CONF

repo_root=$(cd "$(dirname "$0")/.." && pwd)
"$repo_root/scripts/build-quickphrase.sh"

mkdir -p "$HOME/.local/share/fcitx5/data/quickphrase.d" "$HOME/.local/share/fcitx5/themes/emojipick"
install -Dm644 "$repo_root/data/emojipick.mb" "$HOME/.local/share/fcitx5/data/quickphrase.d/emojipick.mb"
install -m644 "$repo_root/fcitx/theme/"* "$HOME/.local/share/fcitx5/themes/emojipick/"
touch "$HOME/.local/share/fcitx5/data/quickphrase.d/emoji.mb.disable"
touch "$HOME/.local/share/fcitx5/data/quickphrase.d/latex.mb.disable"

if pgrep -x fcitx5 >/dev/null; then
    fcitx5-remote -e >/dev/null 2>&1 || true
    sleep 0.5
    FCITX_ADDON_DIRS="$HOME/.local/lib/fcitx5:/usr/lib64/fcitx5" fcitx5 -d >/dev/null 2>&1 || true
fi

gdbus call --session --dest org.fcitx.Fcitx5 --object-path /controller \
    --method org.fcitx.Fcitx.Controller1.SetConfig "fcitx://config/addon/classicui" \
    "<{'Theme': <'emojipick'>, 'DarkTheme': <'emojipick'>, 'UseDarkTheme': <'False'>, 'Vertical Candidate List': <'False'>, 'Font': <'Adwaita Sans 16'>, 'PerScreenDPI': <'True'>}>" >/dev/null 2>&1 || true

fcitx5-remote -r 2>/dev/null || true
gdbus call --session --dest org.fcitx.Fcitx5 --object-path /controller \
    --method org.fcitx.Fcitx.Controller1.ReloadAddonConfig quickphrase >/dev/null 2>&1 || true
echo "fcitx environment, autostart and Ctrl+Alt+E trigger configured."
echo "Restart Chromium/Ardia (and log in again for environment.d) to pick it up."
