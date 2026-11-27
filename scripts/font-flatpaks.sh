#!/usr/bin/env bash
set -euo pipefail
# Flatpak apps do not read the host fontconfig. Give every installed app its
# own preference file so Apple Color Emoji is the emoji font there too.
if ! command -v flatpak >/dev/null 2>&1; then
    exit 0
fi

payload='<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>/run/host/fonts/truetype/apple-color-emoji</dir>
  <dir>/run/host/user-fonts</dir>
  <alias binding="same">
    <family>emoji</family>
    <prefer><family>Apple Color Emoji</family></prefer>
  </alias>
  <match target="pattern">
    <test name="family"><string>Noto Color Emoji</string></test>
    <edit name="family" mode="prepend" binding="strong"><string>Apple Color Emoji</string></edit>
  </match>
  <match target="pattern">
    <test name="lang" compare="contains"><string>und-zsye</string></test>
    <edit name="family" mode="prepend" binding="strong"><string>Apple Color Emoji</string></edit>
  </match>
</fontconfig>'

while IFS= read -r app; do
    [ -n "$app" ] || continue
    dir="$HOME/.var/app/$app/config/fontconfig/conf.d"
    mkdir -p "$dir"
    printf '%s\n' "$payload" > "$dir/60-apple-emoji.conf"
    echo "  apple emoji configured for $app"
done < <(flatpak list --app --columns=application 2>/dev/null || true)
