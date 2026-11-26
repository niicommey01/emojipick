#!/usr/bin/env bash
set -euo pipefail
# Build a user-local quickphrase module with two changes:
#  - Enter selects the highlighted candidate instead of committing the
#    typed text;
#  - the spell provider is not queried, so candidates stay emoji-only.
# Installed to ~/.local/lib/fcitx5 and enabled through FCITX_ADDON_DIRS.
version=$(pkg-config --modversion Fcitx5Core)
cache="${XDG_CACHE_HOME:-$HOME/.cache}/emojipick"
src="$cache/fcitx5-$version"
repo_root=$(cd "$(dirname "$0")/.." && pwd)
patch_file="$repo_root/patches/quickphrase-enter-emoji.patch"

mkdir -p "$cache"
if [ ! -d "$src/.git" ]; then
    git clone --depth 1 --branch "$version" https://github.com/fcitx/fcitx5.git "$src"
fi
git -C "$src" checkout -- .
patch -d "$src" -p1 --forward < "$patch_file"

mkdir -p "$HOME/.local/lib/fcitx5" "$HOME/.local/share/fcitx5/data/quickphrase.d"
# Emoji shortcodes only: no kaomoji, no LaTeX text candidates.
touch "$HOME/.local/share/fcitx5/data/quickphrase.d/emoji.mb.disable"
touch "$HOME/.local/share/fcitx5/data/quickphrase.d/latex.mb.disable"

cd "$src/src/modules/quickphrase"
g++ -std=c++20 -fPIC -shared \
    -I/usr/include/Fcitx5/Module/fcitx-module/spell \
    $(pkg-config --cflags Fcitx5Core Fcitx5Config Fcitx5Utils) \
    quickphrase.cpp quickphrasetempmode.cpp quickphraseprovider.cpp \
    $(pkg-config --libs Fcitx5Core Fcitx5Config Fcitx5Utils) \
    -o "$HOME/.local/lib/fcitx5/libquickphrase.so"

echo "installed patched quickphrase to ~/.local/lib/fcitx5"
