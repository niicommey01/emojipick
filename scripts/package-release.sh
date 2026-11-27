#!/usr/bin/env bash
set -euo pipefail
# Build and package a release without GitHub Actions.
# Upload the tarball, SHA256SUMS and install.sh to any static host, then
# point EMOJIPICK_RELEASE_BASE / EMOJIPICK_SOURCE_URL at it.

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
arch="$(uname -m)"
case "$arch" in
    x86_64|amd64) arch=x86_64 ;;
    aarch64|arm64) arch=aarch64 ;;
    *) echo "unsupported architecture: $arch" >&2; exit 1 ;;
esac

# The bundled libgtk4-layer-shell lives next to the binary after installation:
# ~/.local/bin/emojipick -> ~/.local/lib/emojipick/libgtk4-layer-shell.so.0
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-rpath,\$ORIGIN/../lib/emojipick"
cargo build --release
name="emojipick-v${version}"
out="dist/${name}-linux-${arch}.tar.gz"
rm -rf "dist/${name}" "$out" dist/SHA256SUMS
mkdir -p "dist/${name}/prebuilt"

tar --exclude=.git --exclude=target --exclude=dist -cf - . |
    tar -C "dist/${name}" -xf -
cp target/release/emojipick "dist/${name}/prebuilt/emojipick"
command -v strip >/dev/null 2>&1 && strip "dist/${name}/prebuilt/emojipick" || true

# Bundle the layer-shell library when the build host has it. Ubuntu 24.04
# does not package it, so this is what makes the prebuilt portable there.
layer_lib="$(ldd target/release/emojipick 2>/dev/null |
    awk '/libgtk4-layer-shell/ {print $3; exit}')"
if [ -n "$layer_lib" ] && [ -f "$layer_lib" ]; then
    cp -L "$layer_lib" "dist/${name}/prebuilt/libgtk4-layer-shell.so.0"
    echo "bundled libgtk4-layer-shell from $layer_lib"
fi

tar -C dist -czf "$out" "$name"

source_name="emojipick-v${version}-source"
source_out="dist/${source_name}.tar.gz"
rm -rf "dist/${source_name}" "$source_out"
mkdir -p "dist/${source_name}"
tar --exclude=.git --exclude=target --exclude=dist -cf - . |
    tar -C "dist/${source_name}" -xf -
tar -C dist -czf "$source_out" "$source_name"

(cd dist && sha256sum "$(basename "$out")" "$(basename "$source_out")" > SHA256SUMS)
echo "built $out"
echo "built $source_out"
echo "built dist/SHA256SUMS"
