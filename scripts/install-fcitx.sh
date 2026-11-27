#!/usr/bin/env bash
set -euo pipefail
# Fcitx5 session wiring: environment, autostart, trigger, theme and the
# patched quickphrase module. Safe to rerun.
assets="${EMOJIPICK_ASSETS:-$(cd "$(dirname "$0")/.." && pwd)}"
conf_dir="$HOME/.config/fcitx5/conf"
libdir=$(pkg-config --variable=libdir Fcitx5Core)
system_addon="$libdir/fcitx5"
addon_dirs="$HOME/.local/lib/fcitx5:$system_addon"

mkdir -p "$HOME/.config/environment.d" "$HOME/.config/autostart" "$conf_dir"

cat > "$HOME/.config/environment.d/99-emojipick.conf" <<CONF
XMODIFIERS=@im=fcitx
GTK_IM_MODULE=fcitx
QT_IM_MODULE=fcitx
FCITX_ADDON_DIRS=$addon_dirs
CONF

if [ -f /usr/share/applications/org.fcitx.Fcitx5.desktop ] &&
   [ ! -f "$HOME/.config/autostart/org.fcitx.Fcitx5.desktop" ]; then
    cp /usr/share/applications/org.fcitx.Fcitx5.desktop "$HOME/.config/autostart/"
    touch "$HOME/.config/autostart/org.fcitx.Fcitx5.desktop.emojipick-created"
fi

# Preserve any other Quick Phrase settings; only replace [TriggerKey].
if [ ! -f "$conf_dir/quickphrase.conf" ]; then
    touch "$conf_dir/quickphrase.conf.emojipick-created"
fi
python3 - "$conf_dir/quickphrase.conf" <<'PY'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
path.parent.mkdir(parents=True, exist_ok=True)
if path.exists():
    path.with_suffix(path.suffix + ".backup-emojipick").write_text(path.read_text())
    lines = path.read_text().splitlines()
else:
    lines = []
out, in_trigger = [], False
for line in lines:
    stripped = line.strip()
    if stripped == "[TriggerKey]":
        in_trigger = True
        continue
    if stripped.startswith("[") and stripped.endswith("]"):
        in_trigger = False
        out.append(line)
        continue
    if not in_trigger:
        out.append(line)
while out and not out[-1].strip():
    out.pop()
out += ["", "[TriggerKey]", "0=Control+Alt+E", ""]
path.write_text("\n".join(out) + "\n")
PY

EMOJIPICK_ASSETS="$assets" "$assets/scripts/build-quickphrase.sh"

mkdir -p "$HOME/.local/share/fcitx5/data/quickphrase.d" "$HOME/.local/share/fcitx5/themes/emojipick"
install -Dm644 "$assets/data/emojipick.mb" "$HOME/.local/share/fcitx5/data/quickphrase.d/emojipick.mb"
install -m644 "$assets/fcitx/theme/"* "$HOME/.local/share/fcitx5/themes/emojipick/"
touch "$HOME/.local/share/fcitx5/data/quickphrase.d/emoji.mb.disable"
touch "$HOME/.local/share/fcitx5/data/quickphrase.d/latex.mb.disable"

if [ "${EMOJIPICK_NO_THEME:-0}" != "1" ]; then
    # Save the previous Classic UI settings before changing the global IME
    # theme. This is intentionally not the default of the app itself.
    if [ -f "$conf_dir/classicui.conf" ] &&
       [ ! -f "$conf_dir/classicui.conf.backup-emojipick" ]; then
        cp "$conf_dir/classicui.conf" "$conf_dir/classicui.conf.backup-emojipick"
    elif [ ! -f "$conf_dir/classicui.conf" ]; then
        touch "$conf_dir/classicui.conf.emojipick-created"
    fi
    python3 - "$conf_dir/classicui.conf" <<'PY'
import pathlib, re, sys
path = pathlib.Path(sys.argv[1])
lines = path.read_text().splitlines() if path.exists() else []
wanted = {
    "Theme": "emojipick",
    "DarkTheme": "emojipick",
    "UseDarkTheme": "False",
    "Vertical Candidate List": "False",
    "Font": '"Adwaita Sans 16"',
    "PerScreenDPI": "True",
}
remaining = dict(wanted)
out = []
for line in lines:
    key = line.split("=", 1)[0].lstrip("# ").strip()
    if key in wanted:
        out.append(f"{key}={remaining.pop(key)}")
    else:
        out.append(line)
for key, value in remaining.items():
    out.append(f"{key}={value}")
path.write_text("\n".join(out) + "\n")
PY
fi

if [ "${EMOJIPICK_NO_RESTART:-0}" != "1" ]; then
    if pgrep -x fcitx5 >/dev/null; then
        fcitx5-remote -e >/dev/null 2>&1 || true
        sleep 0.5
        FCITX_ADDON_DIRS="$addon_dirs" fcitx5 -d >/dev/null 2>&1 || true
    fi
    if [ "${EMOJIPICK_NO_THEME:-0}" != "1" ] && pgrep -x fcitx5 >/dev/null; then
        gdbus call --session --dest org.fcitx.Fcitx5 --object-path /controller \
            --method org.fcitx.Fcitx.Controller1.SetConfig "fcitx://config/addon/classicui" \
            "<{'Theme': <'emojipick'>, 'DarkTheme': <'emojipick'>, 'UseDarkTheme': <'False'>, 'Vertical Candidate List': <'False'>, 'Font': <'Adwaita Sans 16'>, 'PerScreenDPI': <'True'>}>" >/dev/null 2>&1 || true
    fi
    fcitx5-remote -r 2>/dev/null || true
    gdbus call --session --dest org.fcitx.Fcitx5 --object-path /controller \
        --method org.fcitx.Fcitx.Controller1.ReloadAddonConfig quickphrase >/dev/null 2>&1 || true
fi

echo "fcitx environment, autostart, theme and Ctrl+Alt+E trigger configured."
echo "Restart Chromium/Ardia (and log in again for environment.d) to pick it up."
