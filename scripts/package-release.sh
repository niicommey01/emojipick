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

cargo build --release
name="emojipick-v${version}"
out="dist/${name}-linux-${arch}.tar.gz"
rm -rf "dist/${name}" "$out" dist/SHA256SUMS
mkdir -p "dist/${name}/prebuilt"

tar --exclude=.git --exclude=target --exclude=dist -cf - . |
    tar -C "dist/${name}" -xf -
cp target/release/emojipick "dist/${name}/prebuilt/emojipick"
command -v strip >/dev/null 2>&1 && strip "dist/${name}/prebuilt/emojipick" || true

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
