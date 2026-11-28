#!/usr/bin/env bash
set -euo pipefail
# Install the third-party Apple Color Emoji TTF for the current user.
# No sudo: the font lives in ~/.local/share/fonts and is picked up by
# fontconfig; Flatpak apps get their own preference file.
#
# EMOJIPICK_FONT_VARIANT=lite (48px, ~14 MB) or full (8 strikes, ~116 MB).
assets="${EMOJIPICK_ASSETS:-$(cd "$(dirname "$0")/.." && pwd)}"
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
font_dir="$data_home/fonts"
font="$font_dir/AppleColorEmoji.ttf"
conf_dir="${XDG_CONFIG_HOME:-$HOME/.config}/fontconfig/conf.d"
variant="${EMOJIPICK_FONT_VARIANT:-lite}"

case "$variant" in
    lite)
        url="${EMOJIPICK_FONT_URL:-https://emojipick.niicommey.me/fonts/AppleColorEmoji-48.ttf}"
        sha256="${EMOJIPICK_FONT_SHA256:-c9d33ac15865a9ea8560f2d87648e58d96fc657c0aa7fc0960c5b1016ddab232}"
        label="48px lite (14 MB)"
        ;;
    full)
        tag="macos-26-20260722-484daf4e"
        url="${EMOJIPICK_FONT_URL:-https://github.com/samuelngs/apple-emoji-ttf/releases/download/$tag/AppleColorEmoji-Linux.ttf}"
        sha256="${EMOJIPICK_FONT_SHA256:-e37c7af6265ac4a0af6d57bc65e86109a776d9966e8343334557f63da482516f}"
        label="full eight-strike font (116 MB)"
        ;;
    *)
        echo "unknown font variant: $variant (use lite or full)" >&2
        exit 1
        ;;
esac

mkdir -p "$font_dir" "$conf_dir"

have_system_font=0
if [ ! -s "$font" ] && fc-list 2>/dev/null | grep -qi "Apple Color Emoji"; then
    have_system_font=1
fi

skip_download=0
if [ "${EMOJIPICK_FONT_FORCE:-0}" != "1" ] && [ -s "$font" ] && [ -n "$sha256" ]; then
    current_sha="$(sha256sum "$font" | awk '{print $1}')"
    if [ "$current_sha" = "$sha256" ]; then
        skip_download=1
        echo "The requested Apple Color Emoji variant is already installed."
    fi
elif [ "${EMOJIPICK_FONT_FORCE:-0}" != "1" ] && [ "$have_system_font" = 1 ]; then
    skip_download=1
    echo "Apple Color Emoji is already installed system-wide; keeping it."
fi

if [ -n "${EMOJIPICK_FONT_FILE:-}" ]; then
    install -m644 "$EMOJIPICK_FONT_FILE" "$font"
elif [ "$skip_download" = 0 ]; then
    tmp="$font.tmp"
    echo "Downloading Apple Color Emoji: $label"
    if command -v curl >/dev/null 2>&1; then
        curl -fL --progress-bar -o "$tmp" "$url"
    elif command -v wget >/dev/null 2>&1; then
        wget -q --show-progress -O "$tmp" "$url"
    else
        echo "curl or wget is required to download the font" >&2
        exit 1
    fi
    if [ -n "$sha256" ]; then
        echo "$sha256  $tmp" | sha256sum -c - >/dev/null
    fi
    mv "$tmp" "$font"
fi

if [ "$have_system_font" = 0 ] && [ ! -s "$font" ]; then
    echo "font file is missing: $font" >&2
    exit 1
fi

install -m644 "$assets/scripts/apple-emoji.conf" \
    "$conf_dir/60-apple-color-emoji.conf"
fc-cache -f >/dev/null 2>&1 || true

if [ "${EMOJIPICK_NO_FLATPAK:-0}" != "1" ]; then
    "$assets/scripts/font-flatpaks.sh"
fi
if [ "${EMOJIPICK_NO_GHOSTTY:-0}" != "1" ]; then
    "$assets/scripts/font-ghostty.sh" || true
fi

if [ -s "$font" ]; then
    echo "Apple Color Emoji ($variant) installed at $font"
else
    echo "Using the existing system Apple Color Emoji font"
fi
fc-match emoji || true
