#!/usr/bin/env bash
set -euo pipefail
# Build a user-local quickphrase module with two changes:
#  - Enter selects the highlighted candidate instead of committing the
#    typed text;
#  - the spell provider is not queried, so candidates stay emoji-only.
# Installed to ~/.local/lib/fcitx5 and enabled through FCITX_ADDON_DIRS.

version=$(pkg-config --modversion Fcitx5Core)
libdir=$(pkg-config --variable=libdir Fcitx5Core)
system_addon="$libdir/fcitx5"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/emojipick"
src="$cache/fcitx5-$version"
assets="${EMOJIPICK_ASSETS:-$(cd "$(dirname "$0")/.." && pwd)}"
patch_file="$assets/patches/quickphrase-enter-emoji.patch"

[ -f "$patch_file" ] || { echo "missing patch: $patch_file" >&2; exit 1; }
mkdir -p "$cache"

if [ ! -f "$src/src/modules/quickphrase/quickphrase.cpp" ]; then
    rm -rf "$src" "$cache/fcitx5-$version.tar.gz"
    source_base="${FCITX5_SOURCE_BASE:-https://github.com/fcitx/fcitx5/archive/refs/tags}"
    tarball="${FCITX5_SOURCE_URL:-$source_base/$version.tar.gz}"
    if command -v curl >/dev/null 2>&1; then
        curl -fL --progress-bar -o "$cache/fcitx5-$version.tar.gz" "$tarball"
    elif command -v wget >/dev/null 2>&1; then
        wget -q --show-progress -O "$cache/fcitx5-$version.tar.gz" "$tarball"
    else
        git clone --depth 1 --branch "$version" https://github.com/fcitx/fcitx5.git "$src"
    fi
    if [ -s "$cache/fcitx5-$version.tar.gz" ]; then
        tar -xzf "$cache/fcitx5-$version.tar.gz" -C "$cache"
        rm -f "$cache/fcitx5-$version.tar.gz"
    fi
fi

[ -f "$src/src/modules/quickphrase/quickphrase.cpp" ] || {
    echo "could not fetch fcitx5 $version source" >&2
    exit 1
}

if grep -q "setCustomLabel" "$src/src/modules/quickphrase/quickphrasetempmode.cpp"; then
    echo "quickphrase source already patched"
else
    patch -d "$src" -p1 --forward < "$patch_file"
fi

mkdir -p "$HOME/.local/lib/fcitx5" "$HOME/.local/share/fcitx5/data/quickphrase.d"
# Emoji shortcodes only: no kaomoji, no LaTeX text candidates.
touch "$HOME/.local/share/fcitx5/data/quickphrase.d/emoji.mb.disable"
touch "$HOME/.local/share/fcitx5/data/quickphrase.d/latex.mb.disable"

spell_inc=()
for dir in \
    "/usr/include/Fcitx5/Module/fcitx-module/spell" \
    "$(pkg-config --variable=includedir Fcitx5Core)/Fcitx5/Module/fcitx-module/spell"; do
    [ -d "$dir" ] && spell_inc+=("-I$dir")
done

cd "$src/src/modules/quickphrase"
"${CXX:-g++}" -std=c++20 -O2 -fPIC -shared \
    "${spell_inc[@]}" \
    $(pkg-config --cflags Fcitx5Core Fcitx5Config Fcitx5Utils) \
    quickphrase.cpp quickphrasetempmode.cpp quickphraseprovider.cpp \
    $(pkg-config --libs Fcitx5Core Fcitx5Config Fcitx5Utils) \
    -o "$HOME/.local/lib/fcitx5/libquickphrase.so"

echo "installed patched quickphrase to ~/.local/lib/fcitx5"
echo "system addon dir: $system_addon"
