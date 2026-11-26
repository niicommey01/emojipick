#!/usr/bin/env bash
set -euo pipefail
# Ghostty always uses Noto Emoji on Linux unless a fallback family containing
# emoji is configured. Add Apple Color Emoji once, with a backup.
conf="${XDG_CONFIG_HOME:-$HOME/.config}/ghostty/config"
[ -f "$conf" ] || exit 0
grep -qx 'font-family = Apple Color Emoji' "$conf" && exit 0
cp "$conf" "$conf.backup-emojipick-$(date +%s)"
printf '\n# Prefer Apple Color Emoji for emoji fallback (Ghostty defaults to Noto on Linux).\nfont-family = Apple Color Emoji\n' >> "$conf"
echo "  added Apple Color Emoji fallback to $conf (restart Ghostty)"
