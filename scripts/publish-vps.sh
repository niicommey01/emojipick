#!/usr/bin/env bash
set -euo pipefail
# Publish the installer, release tarball and checksum to a VPS over SSH.
# This does not configure the web server; point Caddy/nginx at the remote dir.
#
#   scripts/publish-vps.sh [--source-only] user@host https://emojipick.example.com /srv/emojipick
#
# The third argument defaults to /srv/emojipick. The base URL must not end in /.
# --source-only bakes SOURCE_ONLY=1 into the published installer, so users
# build on their own machine instead of downloading the prebuilt binary.

source_only=0
args=()
for arg in "$@"; do
    case "$arg" in
        --source-only) source_only=1 ;;
        *) args+=("$arg") ;;
    esac
done
set -- "${args[@]}"
if [ $# -lt 2 ]; then
    echo "usage: $0 [--source-only] user@host https://your-domain[/path] [remote-dir]" >&2
    exit 1
fi
host="$1"
base="${2%/}"
remote="${3:-/srv/emojipick}"

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
arch="$(uname -m)"
case "$arch" in
    x86_64|amd64) arch=x86_64 ;;
    aarch64|arm64) arch=aarch64 ;;
    *) echo "unsupported architecture: $arch" >&2; exit 1 ;;
esac

"$root/scripts/package-release.sh"

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
python3 - "$base" "$source_only" install.sh "$tmp" <<'PY'
import pathlib, sys
base, source_only, source, dest = sys.argv[1:5]
lines = pathlib.Path(source).read_text().splitlines()
found_base = found_source = False
for index, line in enumerate(lines):
    if line.startswith("BASE_URL="):
        lines[index] = f'BASE_URL="{base}"'
        found_base = True
    elif line.startswith("SOURCE_ONLY="):
        if source_only == "1":
            lines[index] = 'SOURCE_ONLY=1'
        found_source = True
if not found_base:
    raise SystemExit("BASE_URL= line not found in install.sh")
if not found_source:
    raise SystemExit("SOURCE_ONLY= line not found in install.sh")
pathlib.Path(dest).write_text("\n".join(lines) + "\n")
PY

asset="emojipick-v${version}-linux-${arch}.tar.gz"
source_asset="emojipick-v${version}-source.tar.gz"
ssh "$host" "mkdir -p '$remote/v${version}'"
scp "$tmp" "$host:$remote/install.sh"
scp "dist/${asset}" "dist/${source_asset}" "dist/SHA256SUMS" "$host:$remote/v${version}/"
ssh "$host" "chmod 755 '$remote' '$remote/v${version}'; chmod 644 '$remote/install.sh' '$remote/v${version}/'*"

cat <<EOF

Published:
  $base/install.sh
  $base/v$version/$asset
  $base/v$version/$source_asset
  $base/v$version/SHA256SUMS

Users run:
  curl -fsSL $base/install.sh | bash
EOF
if [ "$source_only" = 1 ]; then
    echo
    echo "This installer is source-only; users compile on their machine."
fi
