#!/usr/bin/env bash
set -euo pipefail

# emojipick universal installer.
#
# Local use:
#   ./install.sh
#
# Published use (host the script anywhere with HTTPS):
#   curl -fsSL https://your-host/emojipick/install.sh | bash
#
# The script installs the binary, desktop hotkeys, Fcitx inline support and
# (optionally) the third-party Apple Color Emoji font. It never edits a config
# without a backup and it can remove what it installed with --uninstall.

# Change these defaults when you publish from a non-GitHub host. Setting
# BASE_URL is enough for a VPS/static host: install.sh, the tarball and
# SHA256SUMS are expected under https://<host>/v<version>/.
REPO="${EMOJIPICK_REPO:-niicommey01/emojipick}"
VERSION="${EMOJIPICK_VERSION:-0.1.4}"
ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64) ARCH=x86_64 ;;
    aarch64|arm64) ARCH=aarch64 ;;
    *) echo "unsupported architecture: $ARCH" >&2; exit 1 ;;
esac

BASE_URL="${EMOJIPICK_BASE_URL:-}"
if [ -n "$BASE_URL" ]; then
    RELEASE_BASE="${EMOJIPICK_RELEASE_BASE:-$BASE_URL/v$VERSION}"
    SOURCE_URL="${EMOJIPICK_SOURCE_URL:-$BASE_URL/v$VERSION/emojipick-v$VERSION-source.tar.gz}"
else
    RELEASE_BASE="${EMOJIPICK_RELEASE_BASE:-https://github.com/$REPO/releases/download/v$VERSION}"
    SOURCE_URL="${EMOJIPICK_SOURCE_URL:-https://github.com/$REPO/archive/refs/tags/v$VERSION.tar.gz}"
fi

SOURCE_ONLY="${EMOJIPICK_SOURCE_ONLY:-0}"
case "$SOURCE_ONLY" in
    1|yes|true) SOURCE_ONLY=1 ;;
    *) SOURCE_ONLY=0 ;;
esac

DRY_RUN=0
ASSUME_YES=0
DO_DEPS=1
DO_FCITX=no
DO_FONT=no
DO_QUICK=0
DO_DESKTOP=1
DO_RELOAD=1
UNINSTALL=0
FROM_SOURCE=0
SOURCE_DIR=""
FONT_FILE=""
KEEP_FCITX_THEME=0

say()  { printf '\n\033[1m%s\033[0m\n' "$*"; }
info() { printf '  %s\n' "$*"; }
warn() { printf '  \033[33mwarning:\033[0m %s\n' "$*" >&2; }
die()  { printf '  \033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }

run() {
    if [ "$DRY_RUN" = 1 ]; then
        printf '  +'; printf ' %q' "$@"; printf '\n'
    else
        "$@"
    fi
}

fetch() {
    local url="$1" out="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fL --progress-bar -o "$out" "$url"
    elif command -v wget >/dev/null 2>&1; then
        wget -q --show-progress -O "$out" "$url"
    else
        return 1
    fi
}

as_root() {
    if [ "$(id -u)" = 0 ]; then "$@"; else run sudo "$@"; fi
}

confirm() {
    [ "$ASSUME_YES" = 1 ] && return 0
    [ -r /dev/tty ] || return 0
    printf '  %s [Y/n] ' "$1"
    local answer=""
    read -r answer </dev/tty || true
    case "${answer:-y}" in
        y|Y|yes|YES) return 0 ;;
        *) return 1 ;;
    esac
}

usage() {
    cat <<'EOF'
usage: install.sh [options]

  --dry-run            print actions, change nothing
  --yes                accept the defaults without prompting
  --source DIR         use a local emojipick source tree
  --source-only        download the source and build; do not use a prebuilt binary
  --from-source        build the binary from source
  --no-deps            do not install distribution packages
  --fcitx              add Fcitx inline search (default: off)
  --no-fcitx           skip Fcitx inline setup
  --quick              add the Ctrl+Alt+Shift+E quick overlay (default: off)
  --no-quick           skip the quick overlay
  --font               alias for --font-lite
  --font-lite          add 48px Apple Color Emoji (14 MB, full glyph coverage)
  --font-full          add the full eight-strike Apple font (116 MB)
  --font-path FILE     use a local TTF instead of downloading
  --no-font            skip Apple Color Emoji (default)
  --all                quick + inline + lite font
  --no-desktop         skip niri/Sway/Hyprland/GNOME/KDE hotkey setup
  --desktop NAME       force niri|sway|hyprland|kde|gnome
  --no-reload          do not reload the running desktop
  --keep-fcitx-theme   do not change the global Fcitx Classic UI theme
  --uninstall          remove files and config entries installed by this script
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --dry-run) DRY_RUN=1 ;;
        --yes|-y) ASSUME_YES=1 ;;
        --source) shift; SOURCE_DIR="${1:-}"; [ -n "$SOURCE_DIR" ] || die "--source needs a directory" ;;
        --source-only) SOURCE_ONLY=1; FROM_SOURCE=1 ;;
        --from-source) FROM_SOURCE=1 ;;
        --no-deps) DO_DEPS=0 ;;
        --no-fcitx) DO_FCITX=no ;;
        --fcitx) DO_FCITX=yes ;;
        --quick) DO_QUICK=1 ;;
        --no-quick) DO_QUICK=0 ;;
        --all) DO_FCITX=yes; DO_FONT=lite; DO_QUICK=1 ;;
        --no-font) DO_FONT=no ;;
        --font|--font-lite) DO_FONT=lite ;;
        --font-full) DO_FONT=full ;;
        --font-path) shift; FONT_FILE="${1:-}"; [ -n "$FONT_FILE" ] || die "--font-path needs a file"; DO_FONT=lite ;;
        --no-desktop) DO_DESKTOP=0 ;;
        --desktop) shift; DESKTOP_OVERRIDE="${1:-}" ;;
        --no-reload) DO_RELOAD=0 ;;
        --keep-fcitx-theme) KEEP_FCITX_THEME=1 ;;
        --uninstall) UNINSTALL=1 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown option: $1 (see --help)" ;;
    esac
    shift
done

if [ "$SOURCE_ONLY" = 1 ]; then
    FROM_SOURCE=1
fi

HOME_DIR="${HOME:?HOME is not set}"
BIN_DIR="$HOME_DIR/.local/bin"
DATA_HOME="${XDG_DATA_HOME:-$HOME_DIR/.local/share}"
DATA_DIR="$DATA_HOME/emojipick"
STATE_HOME="${XDG_STATE_HOME:-$HOME_DIR/.local/state}"
STATE_DIR="$STATE_HOME/emojipick"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME_DIR/.config}"
MANIFEST="$STATE_DIR/install.tsv"
STAMP="$(date +%Y%m%d-%H%M%S)"
BACKUP_DIR="$STATE_DIR/backups/$STAMP"
BIN="$BIN_DIR/emojipick"

if [ "$(id -u)" = 0 ]; then
    die "run this as your normal user (it uses sudo only for packages)"
fi

if [ -n "${DESKTOP_OVERRIDE:-}" ]; then
    DESKTOP="$(printf '%s' "$DESKTOP_OVERRIDE" | tr '[:upper:]' '[:lower:]')"
else
    DESKTOP="$(printf '%s' "${XDG_CURRENT_DESKTOP:-}" | tr '[:upper:]' '[:lower:]')"
    if [ -z "$DESKTOP" ]; then
        case ":${XDG_SESSION_DESKTOP:-}:${SWAYSOCK:+sway}:${HYPRLAND_INSTANCE_SIGNATURE:+hyprland}:${NIRI_SOCKET:+niri}" in
            *gnome*) DESKTOP=gnome ;;
            *kde*|*plasma*) DESKTOP=kde ;;
            *sway*) DESKTOP=sway ;;
            *hyprland*) DESKTOP=hyprland ;;
            *niri*) DESKTOP=niri ;;
        esac
    fi
fi
case "$DESKTOP" in
    *gnome*) DESKTOP=gnome ;;
    *kde*|*plasma*) DESKTOP=kde ;;
    *sway*) DESKTOP=sway ;;
    *hyprland*) DESKTOP=hyprland ;;
    *niri*) DESKTOP=niri ;;
    *) [ -n "${DESKTOP_OVERRIDE:-}" ] || DESKTOP=unknown ;;
esac

is_wayland() {
    [ "${XDG_SESSION_TYPE:-}" = "wayland" ] || [ -n "${WAYLAND_DISPLAY:-}" ]
}

record_file() {
    [ "$DRY_RUN" = 1 ] && return 0
    mkdir -p "$STATE_DIR"
    printf 'file\t%s\n' "$1" >> "$MANIFEST"
}

record_backup() {
    [ "$DRY_RUN" = 1 ] && return 0
    mkdir -p "$STATE_DIR"
    printf 'backup\t%s\t%s\n' "$1" "$2" >> "$MANIFEST"
}

backup_file() {
    local path="$1"
    [ -f "$path" ] || return 0
    local dest="$BACKUP_DIR/${path#/}"
    if [ "$DRY_RUN" = 1 ]; then
        info "would back up $path"
        return 0
    fi
    mkdir -p "$(dirname "$dest")"
    cp -a "$path" "$dest"
    record_backup "$path" "$dest"
}

if [ "$UNINSTALL" = 1 ]; then
    say "Uninstalling emojipick"
    if [ "$DRY_RUN" = 0 ] && ! confirm "Remove emojipick and its config edits?"; then
        echo "Cancelled."
        exit 0
    fi
    if [ -f "$MANIFEST" ]; then
        while IFS=$'\t' read -r kind one two; do
            [ "$kind" = "file" ] || continue
            [ -e "$one" ] && run rm -f "$one"
        done < "$MANIFEST"
    else
        warn "no install manifest at $MANIFEST"
    fi

    # Remove only our marker blocks from compositor configs.
    if [ "$DRY_RUN" = 0 ]; then
        python3 - "$CONFIG_HOME" <<'PY'
import pathlib, re, sys
config = pathlib.Path(sys.argv[1])
for name in ["niri/config.kdl", "sway/config", "hypr/hyprland.conf"]:
    path = config / name
    if not path.exists():
        continue
    text = path.read_text()
    text = re.sub(r"\n?// emojipick:begin\n.*?// emojipick:end\n?", "\n", text, flags=re.S)
    text = re.sub(r"\n?# emojipick:begin\n.*?# emojipick:end\n?", "\n", text, flags=re.S)
    path.write_text(text)
PY
    fi

    # Fcitx: remove our theme/aliases/module and restore the two files the
    # install script backed up before touching them.
    run rm -rf "$HOME_DIR/.local/share/fcitx5/themes/emojipick"
    run rm -f "$HOME_DIR/.local/share/fcitx5/data/quickphrase.d/emojipick.mb"
    run rm -f "$HOME_DIR/.local/share/fcitx5/data/quickphrase.d/emoji.mb.disable"
    run rm -f "$HOME_DIR/.local/share/fcitx5/data/quickphrase.d/latex.mb.disable"
    run rm -f "$HOME_DIR/.local/lib/fcitx5/libquickphrase.so"
    run rm -f "$CONFIG_HOME/environment.d/99-emojipick.conf"
    autostart="$HOME_DIR/.config/autostart/org.fcitx.Fcitx5.desktop"
    if [ -f "$autostart.emojipick-created" ]; then
        run rm -f "$autostart" "$autostart.emojipick-created"
    fi
    for conf in quickphrase.conf classicui.conf; do
        base="$CONFIG_HOME/fcitx5/conf/$conf"
        backup="$base.backup-emojipick"
        if [ -f "$base.emojipick-created" ]; then
            run rm -f "$base" "$base.emojipick-created"
        elif [ -f "$backup" ]; then
            run cp -a "$backup" "$base"
            run rm -f "$backup"
        fi
    done

    run rm -rf "$DATA_DIR"
    run rm -rf "$HOME_DIR/.local/lib/emojipick"
    run rm -f "$BIN"
    run rm -f "$CONFIG_HOME/niri/emojipick.kdl"
    run rm -f "$CONFIG_HOME/sway/emojipick.conf"
    run rm -f "$CONFIG_HOME/hypr/emojipick.conf"
    run rm -f "$CONFIG_HOME/fontconfig/conf.d/60-apple-color-emoji.conf"
    if [ "$DRY_RUN" = 0 ] && command -v gnome-extensions >/dev/null 2>&1; then
        gnome-extensions disable emojipick@nii01 >/dev/null 2>&1 || true
    fi
    run rm -rf "$HOME_DIR/.local/share/gnome-shell/extensions/emojipick@nii01"
    run rm -f "$HOME_DIR/.local/share/applications/emojipick-grid.desktop"
    run rm -f "$HOME_DIR/.local/share/applications/emojipick-quick.desktop"
    if [ "$DRY_RUN" = 0 ] && [ -f "$CONFIG_HOME/kglobalshortcutsrc" ]; then
        python3 - "$CONFIG_HOME/kglobalshortcutsrc" <<'PY'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
skip = False
out = []
for line in path.read_text().splitlines():
    if line.startswith("["):
        skip = line in ("[services][emojipick-grid.desktop]",
                        "[services][emojipick-quick.desktop]")
    if not skip:
        out.append(line)
path.write_text("\n".join(out).rstrip() + "\n")
PY
    fi
    if [ "$DRY_RUN" = 0 ] && command -v flatpak >/dev/null 2>&1; then
        for dir in "$HOME_DIR"/.var/app/*/config/fontconfig/conf.d; do
            [ -d "$dir" ] && run rm -f "$dir/60-apple-emoji.conf"
        done
    fi
    if [ "$DRY_RUN" = 0 ] && [ -f "$CONFIG_HOME/ghostty/config" ]; then
        python3 - "$CONFIG_HOME/ghostty/config" <<'PY'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
lines = path.read_text().splitlines()
out = [line for line in lines
       if line.strip() != "font-family = Apple Color Emoji"
       and not line.strip().startswith("# Prefer Apple Color Emoji")]
path.write_text("\n".join(out) + "\n")
PY
    fi

    say "Removed installed files. Backups remain in $STATE_DIR/backups."
    if [ -f "$DATA_HOME/fonts/AppleColorEmoji.ttf" ]; then
        say "The downloaded font was left in $DATA_HOME/fonts/AppleColorEmoji.ttf."
    fi
    exit 0
fi

# ---------------------------------------------------------------- assets ----

SCRIPT_DIR=""
if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
    SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fi

ASSETS_ROOT=""
TMP_DIR=""
cleanup() { [ -n "$TMP_DIR" ] && rm -rf "$TMP_DIR"; }
trap cleanup EXIT

if [ -n "$SOURCE_DIR" ]; then
    ASSETS_ROOT="$(cd "$SOURCE_DIR" && pwd)"
elif [ -n "$SCRIPT_DIR" ] && [ -f "$SCRIPT_DIR/Cargo.toml" ] && [ -d "$SCRIPT_DIR/patches" ]; then
    ASSETS_ROOT="$SCRIPT_DIR"
fi

if [ -z "$ASSETS_ROOT" ]; then
    TMP_DIR="$(mktemp -d)"
    if [ "$SOURCE_ONLY" = 1 ]; then
        say "Downloading source"
        asset="emojipick-$VERSION-source.tar.gz"
        url="$SOURCE_URL"
        if [ "$DRY_RUN" = 1 ]; then
            info "would download $url"
        elif ! fetch "$url" "$TMP_DIR/$asset"; then
            die "could not download source from $url"
        elif [ -n "${EMOJIPICK_SOURCE_SHA256:-}" ]; then
            echo "$EMOJIPICK_SOURCE_SHA256  $TMP_DIR/$asset" | sha256sum -c - >/dev/null ||
                die "source checksum verification failed"
        fi
    else
        say "Downloading emojipick $VERSION"
        asset="emojipick-v$VERSION-linux-$ARCH.tar.gz"
        url="$RELEASE_BASE/$asset"
        if [ "$DRY_RUN" = 1 ]; then
            info "would download $url"
        elif ! fetch "$url" "$TMP_DIR/$asset"; then
            warn "release asset not found; falling back to the source archive"
            asset="emojipick-$VERSION.tar.gz"
            if ! fetch "$SOURCE_URL" "$TMP_DIR/$asset"; then
                die "could not download emojipick $VERSION from $SOURCE_URL"
            fi
        else
            if fetch "$RELEASE_BASE/SHA256SUMS" "$TMP_DIR/SHA256SUMS" 2>/dev/null; then
                (cd "$TMP_DIR" && sha256sum -c SHA256SUMS --ignore-missing >/dev/null) ||
                    die "checksum verification failed"
            else
                warn "SHA256SUMS not found; continuing without a checksum"
            fi
        fi
    fi
    if [ "$DRY_RUN" = 0 ]; then
        tar -xzf "$TMP_DIR/$asset" -C "$TMP_DIR"
        ASSETS_ROOT="$(find "$TMP_DIR" -mindepth 1 -maxdepth 1 -type d | head -1)"
    fi
fi

[ "$DRY_RUN" = 1 ] || [ -n "$ASSETS_ROOT" ] || die "could not locate emojipick assets"

say "emojipick installer"
info "desktop: ${DESKTOP:-unknown}"
info "wayland: $(is_wayland && echo yes || echo no)"
info "prefix:  $HOME_DIR/.local"
info "quick:   $DO_QUICK"
info "fcitx:   $DO_FCITX"
info "font:    $DO_FONT"
if [ "$DRY_RUN" = 1 ]; then
    info "mode:    dry run"
fi

if ! is_wayland; then
    warn "this is not a Wayland session; the picker will not run here"
fi

if ! confirm "Install emojipick now?"; then
    echo "Cancelled."
    exit 0
fi

# ------------------------------------------------------------ dependencies --

say "Dependencies"
PM=""
if command -v dnf >/dev/null 2>&1; then PM=dnf
elif command -v pacman >/dev/null 2>&1; then PM=pacman
elif command -v apt-get >/dev/null 2>&1; then PM=apt
elif command -v zypper >/dev/null 2>&1; then PM=zypper
fi

need_build=1
if [ "$FROM_SOURCE" = 0 ]; then
    if [ -n "$ASSETS_ROOT" ] && [ -x "$ASSETS_ROOT/target/release/emojipick" ]; then
        need_build=0
    elif [ -n "$ASSETS_ROOT" ] && [ -x "$ASSETS_ROOT/prebuilt/emojipick" ]; then
        need_build=0
    fi
fi

packages=()
if [ "$PM" = dnf ]; then
    packages=(gtk4 gtk4-layer-shell wtype wl-clipboard glib2 python3 curl tar patch)
    [ "$DO_FONT" = no ] && packages+=(google-noto-color-emoji-fonts)
    [ "$DO_FCITX" != no ] && packages+=(fcitx5 fcitx5-devel gcc-c++ pkgconf-pkg-config)
    if [ "$DESKTOP" = kde ]; then
        if [ "$DRY_RUN" = 1 ] || dnf list --available kdotool >/dev/null 2>&1; then
            packages+=(kdotool)
        else
            warn "kdotool is not available in the configured Fedora repositories"
        fi
    fi
    [ "$need_build" = 1 ] && packages+=(gtk4-devel gtk4-layer-shell-devel cargo rust pkgconf-pkg-config gcc gcc-c++)
elif [ "$PM" = pacman ]; then
    packages=(gtk4 gtk4-layer-shell wtype wl-clipboard glib2 python curl tar patch)
    [ "$DO_FONT" = no ] && packages+=(noto-fonts-emoji)
    [ "$DO_FCITX" != no ] && packages+=(fcitx5 gcc pkgconf patch)
    [ "$need_build" = 1 ] && packages+=(rust pkgconf gcc)
    if [ "$DESKTOP" = kde ] && ! pacman -Si kdotool >/dev/null 2>&1; then
        warn "kdotool is not in the configured Arch repositories; install it from the AUR"
    else
        [ "$DESKTOP" = kde ] && packages+=(kdotool)
    fi
elif [ "$PM" = apt ]; then
    packages=(libgtk-4-1 wtype wl-clipboard libglib2.0-bin python3 curl tar patch)
    [ "$DO_FONT" = no ] && packages+=(fonts-noto-color-emoji)
    if apt-cache show libgtk4-layer-shell0 >/dev/null 2>&1; then
        packages+=(libgtk4-layer-shell0)
    fi
    [ "$DO_FCITX" != no ] && packages+=(fcitx5 fcitx5-dev g++ pkg-config patch)
    [ "$need_build" = 1 ] && packages+=(libgtk-4-dev cargo pkg-config g++ build-essential)
    if [ "$need_build" = 1 ]; then
        if apt-cache show libgtk4-layer-shell-dev >/dev/null 2>&1; then
            packages+=(libgtk4-layer-shell-dev)
        else
            warn "source builds need gtk4-layer-shell-dev; this distro does not package it"
        fi
    fi
elif [ "$PM" = zypper ]; then
    packages=(gtk4 gtk4-layer-shell wtype wl-clipboard glib2-tools python3 curl tar patch)
    [ "$DO_FONT" = no ] && packages+=(noto-coloremoji-fonts)
    [ "$DO_FCITX" != no ] && packages+=(fcitx5 fcitx5-devel gcc-c++ pkg-config patch)
    [ "$need_build" = 1 ] && packages+=(gtk4-devel gtk4-layer-shell-devel cargo rust)
fi

if [ ${#packages[@]} -gt 0 ]; then
    mapfile -t packages < <(printf '%s\n' "${packages[@]}" | awk '!seen[$0]++')
fi

if [ "$DO_DEPS" = 0 ]; then
    info "skipping package installation (--no-deps)"
elif [ -z "$PM" ]; then
    warn "no supported package manager found; install the runtime dependencies manually"
elif [ "$DRY_RUN" = 1 ]; then
    case "$PM" in
        dnf) info "would install: ${packages[*]}" ;;
        pacman) info "would install: ${packages[*]}" ;;
        apt) info "would install: ${packages[*]}" ;;
        zypper) info "would install: ${packages[*]}" ;;
    esac
else
    info "installing: ${packages[*]}"
    case "$PM" in
        dnf) as_root dnf install -y "${packages[@]}" ;;
        pacman) as_root pacman -S --needed --noconfirm "${packages[@]}" ;;
        apt)
            if ! as_root apt-get install -y "${packages[@]}"; then
                as_root apt-get update
                as_root apt-get install -y "${packages[@]}"
            fi
            ;;
        zypper) as_root zypper --non-interactive install "${packages[@]}" ;;
    esac
fi

if [ "$DESKTOP" = kde ] && ! command -v kdotool >/dev/null 2>&1; then
    warn "KDE focus needs kdotool; install it or the picker will not insert."
fi

# --------------------------------------------------------------- binary ----

say "Installing the binary"
if [ "$DRY_RUN" = 1 ]; then
    info "would install $BIN"
else
    mkdir -p "$BIN_DIR" "$DATA_DIR/icons"
fi

if [ "$FROM_SOURCE" = 0 ] && [ -n "$ASSETS_ROOT" ] &&
   [ -x "$ASSETS_ROOT/target/release/emojipick" ]; then
    SOURCE_BINARY="$ASSETS_ROOT/target/release/emojipick"
elif [ "$FROM_SOURCE" = 0 ] && [ -n "$ASSETS_ROOT" ] &&
     [ -x "$ASSETS_ROOT/prebuilt/emojipick" ]; then
    SOURCE_BINARY="$ASSETS_ROOT/prebuilt/emojipick"
elif [ -n "$ASSETS_ROOT" ] && [ -f "$ASSETS_ROOT/Cargo.toml" ]; then
    if [ "$DRY_RUN" = 1 ]; then
        info "would run cargo build --release in $ASSETS_ROOT"
        SOURCE_BINARY="$BIN"
    else
        (cd "$ASSETS_ROOT" && cargo build --release)
        SOURCE_BINARY="$ASSETS_ROOT/target/release/emojipick"
    fi
elif [ "$DRY_RUN" = 1 ]; then
    info "would download a prebuilt binary"
    SOURCE_BINARY="$BIN"
else
    die "no prebuilt binary and no source tree to build from"
fi

if [ "$DRY_RUN" = 1 ]; then
    info "would copy icons to $DATA_DIR/icons"
else
    install -Dm755 "$SOURCE_BINARY" "$BIN"
    if [ -f "$ASSETS_ROOT/prebuilt/libgtk4-layer-shell.so.0" ]; then
        install -Dm644 "$ASSETS_ROOT/prebuilt/libgtk4-layer-shell.so.0" \
            "$HOME_DIR/.local/lib/emojipick/libgtk4-layer-shell.so.0"
        record_file "$HOME_DIR/.local/lib/emojipick/libgtk4-layer-shell.so.0"
    fi
    install -m644 "$ASSETS_ROOT/assets/icons/"* "$DATA_DIR/icons/"
fi
record_file "$BIN"
for icon in "$ASSETS_ROOT"/assets/icons/*.svg; do record_file "$DATA_DIR/icons/$(basename "$icon")"; done

# ----------------------------------------------------------------- fcitx ----

if [ "$DO_FCITX" != no ] && ! command -v fcitx5 >/dev/null 2>&1; then
    warn "fcitx5 is not installed; skipping inline setup"
    DO_FCITX=no
fi

if [ "$DO_FCITX" != no ]; then
    say "Fcitx inline search"
    fcitx_env=()
    [ "$KEEP_FCITX_THEME" = 1 ] && fcitx_env+=(EMOJIPICK_NO_THEME=1)
    [ "$DO_RELOAD" = 0 ] && fcitx_env+=(EMOJIPICK_NO_RESTART=1)
    if [ "$DRY_RUN" = 1 ]; then
        info "would configure Fcitx and build the patched quickphrase module"
    else
        if ! env EMOJIPICK_ASSETS="$ASSETS_ROOT" "${fcitx_env[@]}" \
            "$ASSETS_ROOT/scripts/install-fcitx.sh"; then
            warn "Fcitx inline setup failed; the grid picker is still installed"
            DO_FCITX=no
        fi
    fi
    if [ "$DO_FCITX" != no ]; then
        record_file "$CONFIG_HOME/environment.d/99-emojipick.conf"
        record_file "$HOME_DIR/.local/lib/fcitx5/libquickphrase.so"
        record_file "$HOME_DIR/.local/share/fcitx5/data/quickphrase.d/emojipick.mb"
        record_file "$HOME_DIR/.local/share/fcitx5/themes/emojipick/theme.conf"
        record_file "$HOME_DIR/.local/share/fcitx5/themes/emojipick/panel.svg"
        record_file "$HOME_DIR/.local/share/fcitx5/themes/emojipick/highlight.svg"
    fi
fi

# ------------------------------------------------------------------ font ----

if [ "$DO_FONT" != no ]; then
    say "Apple Color Emoji: $DO_FONT"
    font_env=(EMOJIPICK_FONT_VARIANT="$DO_FONT")
    had_font=0
    [ -s "$DATA_HOME/fonts/AppleColorEmoji.ttf" ] && had_font=1
    [ -n "$FONT_FILE" ] && font_env+=(EMOJIPICK_FONT_FILE="$FONT_FILE")
    if [ "$DRY_RUN" = 1 ]; then
        info "would install the third-party Apple Color Emoji font ($DO_FONT)"
    else
        if ! env EMOJIPICK_ASSETS="$ASSETS_ROOT" "${font_env[@]}" \
            "$ASSETS_ROOT/scripts/install-font.sh"; then
            warn "font setup failed; emoji fall back to Noto Color Emoji"
        fi
    fi
    record_file "$CONFIG_HOME/fontconfig/conf.d/60-apple-color-emoji.conf"
    if [ "$had_font" = 0 ] && [ -s "$DATA_HOME/fonts/AppleColorEmoji.ttf" ]; then
        record_file "$DATA_HOME/fonts/AppleColorEmoji.ttf"
    fi
fi

# --------------------------------------------------------------- desktop ----

write_block() {
    local file="$1" block="$2"
    [ -f "$file" ] || : > "$file"
    if grep -q "emojipick:begin" "$file"; then
        info "existing emojipick block in $file"
        return 0
    fi
    backup_file "$file"
    if [ "$DRY_RUN" = 1 ]; then
        info "would append emojipick block to $file"
    else
        printf '\n%s\n' "$block" >> "$file"
    fi
}

if [ "$DO_DESKTOP" = 1 ]; then
    say "Desktop integration: ${DESKTOP:-unknown}"
    case "$DESKTOP" in
        niri)
            niri_dir="$CONFIG_HOME/niri"
            niri_conf="$niri_dir/config.kdl"
            if [ "$DRY_RUN" = 0 ]; then
                mkdir -p "$niri_dir"
                sed "s|spawn \"emojipick\"|spawn \"$BIN\"|g" \
                    "$ASSETS_ROOT/niri/emojipick.kdl" > "$niri_dir/emojipick.kdl"
                if [ "$DO_QUICK" = 0 ]; then
                    sed -i '/Ctrl+Alt+Shift+E/d' "$niri_dir/emojipick.kdl"
                fi
            else
                info "would write $niri_dir/emojipick.kdl"
            fi
            if grep -q 'emojipick.kdl' "$niri_conf" 2>/dev/null; then
                info "existing emojipick include in $niri_conf"
            else
                write_block "$niri_conf" \
                    $'// emojipick:begin\ninclude optional=true "emojipick.kdl"\n// emojipick:end'
            fi
            record_file "$niri_dir/emojipick.kdl"
            if [ "$DRY_RUN" = 0 ] && command -v niri >/dev/null 2>&1; then
                if niri validate -c "$niri_conf"; then
                    [ "$DO_RELOAD" = 1 ] && niri msg action load-config-file >/dev/null 2>&1 || true
                else
                    warn "niri validation failed; restore the backup in $BACKUP_DIR"
                fi
            fi
            ;;
        sway)
            sway_dir="$CONFIG_HOME/sway"
            sway_conf="$sway_dir/config"
            sway_snippet="$sway_dir/emojipick.conf"
            if [ "$DRY_RUN" = 0 ]; then
                mkdir -p "$sway_dir"
                sed "s|emojipick grid|$BIN grid|; s|emojipick quick|$BIN quick|" \
                    "$ASSETS_ROOT/desktop/sway.conf" > "$sway_snippet"
                if [ "$DO_QUICK" = 0 ]; then
                    sed -i '/Ctrl+Alt+Shift+e/d' "$sway_snippet"
                fi
            else
                info "would write $sway_snippet"
            fi
            if grep -q 'emojipick.conf' "$sway_conf" 2>/dev/null; then
                info "existing emojipick include in $sway_conf"
            else
                write_block "$sway_conf" \
                    $'# emojipick:begin\ninclude '"$sway_snippet"$'\n# emojipick:end'
            fi
            record_file "$sway_snippet"
            if [ "$DO_RELOAD" = 1 ] && [ "$DRY_RUN" = 0 ] && [ -n "${SWAYSOCK:-}" ]; then
                swaymsg reload >/dev/null 2>&1 || true
            fi
            ;;
        hyprland)
            hypr_dir="$CONFIG_HOME/hypr"
            hypr_conf="$hypr_dir/hyprland.conf"
            hypr_snippet="$hypr_dir/emojipick.conf"
            if [ "$DRY_RUN" = 0 ]; then
                mkdir -p "$hypr_dir"
                sed "s|emojipick grid|$BIN grid|; s|emojipick quick|$BIN quick|" \
                    "$ASSETS_ROOT/desktop/hyprland.conf" > "$hypr_snippet"
                if [ "$DO_QUICK" = 0 ]; then
                    sed -i '/CTRL ALT SHIFT/d' "$hypr_snippet"
                fi
            else
                info "would write $hypr_snippet"
            fi
            if grep -q 'emojipick.conf' "$hypr_conf" 2>/dev/null; then
                info "existing emojipick source in $hypr_conf"
            else
                write_block "$hypr_conf" \
                    $'# emojipick:begin\nsource = '"$hypr_snippet"$'\n# emojipick:end'
            fi
            record_file "$hypr_snippet"
            if [ "$DO_RELOAD" = 1 ] && [ "$DRY_RUN" = 0 ] && command -v hyprctl >/dev/null 2>&1; then
                hyprctl reload >/dev/null 2>&1 || true
            fi
            ;;
        gnome)
            ext_src="$ASSETS_ROOT/gnome-extension/emojipick@nii01"
            ext_dir="$HOME_DIR/.local/share/gnome-shell/extensions/emojipick@nii01"
            if [ "$DRY_RUN" = 1 ]; then
                info "would install the GNOME extension to $ext_dir"
            else
                mkdir -p "$ext_dir/schemas"
                install -m644 "$ext_src/metadata.json" "$ext_dir/"
                install -m644 "$ext_src/extension.js" "$ext_dir/"
                install -m644 "$ext_src/schemas/"*.xml "$ext_dir/schemas/"
                glib-compile-schemas "$ext_dir/schemas"
                quick_value=false
                [ "$DO_QUICK" = 1 ] && quick_value=true
                gsettings --schemadir "$ext_dir/schemas" set \
                    org.gnome.shell.extensions.emojipick enable-quick "$quick_value" \
                    >/dev/null 2>&1 || warn "could not set GNOME quick-search preference"
                gnome-extensions disable emojipick@nii01 >/dev/null 2>&1 || true
                gnome-extensions enable emojipick@nii01 >/dev/null 2>&1 || \
                    warn "enable the extension after logging out: gnome-extensions enable emojipick@nii01"
            fi
            record_file "$ext_dir/metadata.json"
            record_file "$ext_dir/extension.js"
            record_file "$ext_dir/schemas/org.gnome.shell.extensions.emojipick.gschema.xml"
            if [ "$DO_QUICK" = 1 ]; then
                info "GNOME: log out and back in; Super+Period grid, Super+Shift+Period quick."
            else
                info "GNOME: log out and back in, then use Super+Period."
            fi
            ;;
        kde)
            apps="$HOME_DIR/.local/share/applications"
            if [ "$DRY_RUN" = 1 ]; then
                info "would add KDE custom shortcuts"
            else
                mkdir -p "$apps"
                cat > "$apps/emojipick-grid.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Emojipick grid
Exec=$BIN grid
StartupNotify=false
X-KDE-GlobalAccel-CommandShortcut=true
DESKTOP
                if [ "$DO_QUICK" = 1 ]; then
                    cat > "$apps/emojipick-quick.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Emojipick quick
Exec=$BIN quick
StartupNotify=false
X-KDE-GlobalAccel-CommandShortcut=true
DESKTOP
                else
                    rm -f "$apps/emojipick-quick.desktop"
                fi
                if command -v kwriteconfig6 >/dev/null 2>&1; then
                    kwriteconfig6 --file kglobalshortcutsrc \
                        --group services --group emojipick-grid.desktop --key _launch "Meta+Period" || true
                    if [ "$DO_QUICK" = 1 ]; then
                        kwriteconfig6 --file kglobalshortcutsrc \
                            --group services --group emojipick-quick.desktop --key _launch "Ctrl+Alt+Shift+E" || true
                    else
                        kwriteconfig6 --file kglobalshortcutsrc \
                            --group services --group emojipick-quick.desktop --key _launch "" || true
                    fi
                else
                    warn "kwriteconfig6 not found; add the shortcuts in System Settings"
                fi
            fi
            record_file "$apps/emojipick-grid.desktop"
            if [ "$DO_QUICK" = 1 ]; then
                record_file "$apps/emojipick-quick.desktop"
            fi
            info "KDE: a logout may be needed before the shortcuts take effect."
            ;;
        *)
            info "No automatic hotkey for this desktop. Run: $BIN grid"
            ;;
    esac
fi

# --------------------------------------------------------------- verify ----

say "Checking"
if [ "$DRY_RUN" = 1 ]; then
    info "dry run complete"
    exit 0
fi
"$BIN" --version || true
"$BIN" --search laugh --limit 1 || true
fc-match emoji || true

cat <<EOF

Installed:
  binary   $BIN
  data     $DATA_DIR
  state    $STATE_DIR

Next:
  - Log out and back in once for environment.d and the GNOME extension.
  - niri/Sway/Hyprland: Mod+. opens the grid.
  - GNOME: Super+Period opens the grid.
EOF

if [ "$DO_QUICK" = 1 ]; then
    echo "  - Quick overlay: Ctrl+Alt+Shift+E (GNOME: Super+Shift+Period)."
fi
if [ "$DO_FCITX" != no ]; then
    echo "  - Inline: Ctrl+Alt+E, then type a name; Enter inserts."
fi
if [ "$DO_FONT" = no ]; then
    echo "  - Using the system emoji font; add Apple artwork with --font-lite (14 MB)."
fi
cat <<EOF

Add-ons:
  --quick        quick overlay keybinding
  --fcitx        Fcitx inline search
  --font-lite    48px Apple Color Emoji (14 MB)
  --font-full    full eight-strike Apple font (116 MB)
  --all          quick + inline + lite font

Uninstall:
  ${SCRIPT_DIR:+$SCRIPT_DIR/}install.sh --uninstall
EOF
