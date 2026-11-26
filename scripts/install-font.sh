#!/usr/bin/env bash
set -euo pipefail
repo=samuelngs/apple-emoji-ttf
cache="${XDG_CACHE_HOME:-$HOME/.cache}/emojipick"
mkdir -p "$cache"
url=$(curl -fsSL "https://api.github.com/repos/$repo/releases/latest" \
  | python3 -c 'import json,sys; print(next(a["browser_download_url"] for a in json.load(sys.stdin)["assets"] if a["name"].endswith(".rpm")))')
rpm="$cache/fonts-apple-color-emoji.rpm"
[ -s "$rpm" ] || curl -fL --progress-bar -o "$rpm" "$url"
sudo dnf install -y "$rpm"
install -Dm644 "$(dirname "$0")/apple-emoji.conf" "$HOME/.config/fontconfig/conf.d/60-apple-color-emoji.conf"
fc-cache -f
fc-match emoji
"$(dirname "$0")/font-flatpaks.sh"
"$(dirname "$0")/font-ghostty.sh"
