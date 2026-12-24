#!/usr/bin/env sh
set -eu
# Files and folders this script creates are never writable by other users,
# whatever umask the caller has.
umask 022

REPO="${SMART_EXPLORER_REPO:-b1ue-man/smart-explorer}"
REF="${SMART_EXPLORER_REF:-main}"
RELEASE_TAG="${SMART_EXPLORER_RELEASE_TAG:-latest}"
REQUIRE_RELEASE_ASSETS="${SMART_EXPLORER_REQUIRE_RELEASE_ASSETS:-0}"
# Raw Ed25519 public key (RFC 8032, 32 bytes) pinned to match the updater and
# native/publish-release-assets.ps1.
RELEASE_PUBLIC_KEY_HEX="1a3cc5ff345526a71e5624165b47cfc27f766af707093bfb6aed28cefba0cd6b"

is_world_traversable() {
  wt_cur="$1"
  while [ -n "$wt_cur" ]; do
    if [ -e "$wt_cur" ]; then
      wt_mode="$(stat -c '%a' "$wt_cur" 2>/dev/null || printf '')"
      case "$wt_mode" in
        ''|*[!0-7]*) return 1 ;;
      esac
      if [ $(( (0$wt_mode & 001) )) -eq 0 ]; then
        return 1
      fi
    fi
    if [ "$wt_cur" = "/" ]; then
      return 0
    fi
    wt_next="$(dirname -- "$wt_cur")"
    if [ "$wt_next" = "$wt_cur" ]; then
      return 0
    fi
    wt_cur="$wt_next"
  done
  return 0
}

is_clean_root_parent() {
  cr_cur="$1"
  [ -d "$cr_cur" ] || return 1
  while [ -n "$cr_cur" ]; do
    [ ! -L "$cr_cur" ] || return 1
    cr_uid="$(stat -c '%u' "$cr_cur" 2>/dev/null || printf '')"
    [ "$cr_uid" = 0 ] || return 1
    cr_mode="$(stat -c '%a' "$cr_cur" 2>/dev/null || printf '')"
    case "$cr_mode" in
      ''|*[!0-7]*) return 1 ;;
    esac
    if [ $(( (0$cr_mode & 022) )) -ne 0 ] || [ $(( (0$cr_mode & 001) )) -eq 0 ]; then
      return 1
    fi
    if [ "$cr_cur" = "/" ]; then
      return 0
    fi
    cr_next="$(dirname -- "$cr_cur")"
    if [ "$cr_next" = "$cr_cur" ]; then
      return 0
    fi
    cr_cur="$cr_next"
  done
  return 0
}

pick_root_install_dir() {
  for pr_parent in /usr/libexec /opt /usr/local/lib; do
    if is_clean_root_parent "$pr_parent"; then
      pr_target="$pr_parent/smart-explorer"
      if [ ! -e "$pr_target" ] && [ ! -L "$pr_target" ]; then
        printf '%s\n' "$pr_target"
        return 0
      fi
      if is_clean_root_parent "$pr_target"; then
        printf '%s\n' "$pr_target"
        return 0
      fi
    fi
  done
  printf '%s\n' "/usr/libexec/smart-explorer"
}

IS_ROOT=0
if [ "$(id -u 2>/dev/null || printf 1)" = 0 ]; then
  IS_ROOT=1
fi
ROOT_SYSTEM_DEFAULT=0
if [ -n "${SMART_EXPLORER_INSTALL_DIR:-}" ]; then
  INSTALL_DIR="$SMART_EXPLORER_INSTALL_DIR"
elif [ "$IS_ROOT" = 1 ] && { [ "${HOME:-}" = "/root" ] || ! is_world_traversable "${HOME:-/root}"; }; then
  INSTALL_DIR="$(pick_root_install_dir)"
  ROOT_SYSTEM_DEFAULT=1
else
  INSTALL_DIR="$HOME/.local/opt/smart-explorer"
fi
if [ -n "${SMART_EXPLORER_BIN_DIR:-}" ]; then
  BIN_DIR="$SMART_EXPLORER_BIN_DIR"
elif [ "$ROOT_SYSTEM_DEFAULT" = 1 ] && [ -d /usr/local/bin ]; then
  BIN_DIR="/usr/local/bin"
else
  BIN_DIR="$HOME/.local/bin"
fi
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="$DATA_HOME/applications"
ICON_DIR="$DATA_HOME/icons/hicolor/256x256/apps"
APP_BIN="$INSTALL_DIR/smart_explorer"
UPDATER_BIN="$INSTALL_DIR/smart_explorer_updater"
CLI_BIN="$INSTALL_DIR/se"
case "$RELEASE_TAG" in
  latest) BASE_URL="https://github.com/$REPO/releases/latest/download" ;;
  v[0-9]* )
    case "$RELEASE_TAG" in
      *[!0-9A-Za-z._-]*)
        echo "smart-explorer install: invalid release tag: $RELEASE_TAG" >&2
        exit 2
        ;;
    esac
    BASE_URL="https://github.com/$REPO/releases/download/$RELEASE_TAG"
    ;;
  *)
    echo "smart-explorer install: release tag must be 'latest' or begin with v: $RELEASE_TAG" >&2
    exit 2
    ;;
esac
case "$REQUIRE_RELEASE_ASSETS" in
  0|1) ;;
  *)
    echo "smart-explorer install: SMART_EXPLORER_REQUIRE_RELEASE_ASSETS must be 0 or 1" >&2
    exit 2
    ;;
esac
RAW_BASE_URL="https://raw.githubusercontent.com/$REPO/$REF"
SRC_ARCHIVE_URL="https://github.com/$REPO/archive/refs/heads/$REF.tar.gz"
if [ "$REF" = "main" ]; then
  UPDATE_SOURCE="https://github.com/$REPO"
else
  UPDATE_SOURCE="https://github.com/$REPO/tree/$REF"
fi
TMP_DIR=""
DRY_RUN=0
CLI_ONLY=0
NO_GUI_START=0
WITH_FUSE=0
WITH_DESKTOP=0
FROM_SOURCE=0
if SCRIPT_DIR="$(CDPATH='' cd -- "$(dirname -- "$0")" 2>/dev/null && pwd -P)"; then
  :
else
  SCRIPT_DIR="$(pwd -P)"
fi

usage() {
  echo "usage: $0 [--dry-run] [--cli-only] [--no-gui-start] [--with-fuse] [--with-desktop] [--from-source]"
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --dry-run) DRY_RUN=1 ;;
    --cli-only) CLI_ONLY=1 ;;
    --no-gui-start) NO_GUI_START=1 ;;
    --with-fuse) WITH_FUSE=1 ;;
    --with-desktop) WITH_DESKTOP=1 ;;
    --from-source) FROM_SOURCE=1 ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
  shift
done
if [ "$FROM_SOURCE" = 1 ] && [ "$REQUIRE_RELEASE_ASSETS" = 1 ]; then
  echo "smart-explorer install: --from-source cannot be combined with SMART_EXPLORER_REQUIRE_RELEASE_ASSETS=1" >&2
  exit 2
fi
if [ "$WITH_DESKTOP" = 1 ] && [ "$CLI_ONLY" = 1 ]; then
  echo "smart-explorer install: se Desktop braucht die Desktop-App (--with-desktop geht nicht zusammen mit --cli-only)" >&2
  exit 2
fi
if [ "$WITH_DESKTOP" = 1 ] && [ "$NO_GUI_START" = 1 ]; then
  echo "smart-explorer install: --with-desktop cannot enable/start the desktop with --no-gui-start" >&2
  exit 2
fi
if [ "$IS_ROOT" = 1 ] && [ "$CLI_ONLY" != 1 ] && ! is_world_traversable "$INSTALL_DIR"; then
  printf '%s\n' "WARNING: $INSTALL_DIR lies beneath a directory that non-root users cannot traverse (for example 0700 /root)." >&2
  printf '%s\n' "WARNING: When root streams the active seat0 desktop session, Smart Explorer drops privileges to that session's user and cannot execute $APP_BIN there." >&2
  printf '%s\n' "WARNING: Install into a root-owned 0755 system directory such as /usr/libexec/smart-explorer (SMART_EXPLORER_INSTALL_DIR=/usr/libexec/smart-explorer)." >&2
fi

cleanup() {
  if [ -n "$TMP_DIR" ]; then
    rm -rf "$TMP_DIR"
  fi
}
trap cleanup EXIT INT TERM

log() {
  printf '%s\n' "$*" >&2
}

run() {
  if [ "$DRY_RUN" = 1 ]; then
    log "dry-run: $*"
  else
    "$@"
  fi
}

need() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "smart-explorer install: missing required command: $1" >&2
    exit 1
  fi
}

have_cmd() {
  command -v "$1" >/dev/null 2>&1
}

as_root() {
  if [ "$DRY_RUN" = 1 ]; then
    log "dry-run: $*"
    return 0
  fi
  if [ "$(id -u 2>/dev/null || printf 1)" = 0 ]; then
    "$@"
  elif have_cmd sudo; then
    sudo "$@"
  elif have_cmd doas; then
    doas "$@"
  elif have_cmd su; then
    su -c 'exec "$@"' -- root sh "$@"
  else
    echo "smart-explorer install: need root privileges to install missing system packages; install sudo/doas or run as root" >&2
    exit 1
  fi
}

missing_pkg_config_libs() {
  if ! have_cmd pkg-config; then
    printf '%s\n' pkg-config
    return 0
  fi
  missing=0
  for lib in x11 xcb xkbcommon xkbcommon-x11 wayland-client egl gl fontconfig; do
    if ! pkg-config --exists "$lib" >/dev/null 2>&1; then
      printf '%s\n' "$lib"
      missing=1
    fi
  done
  return "$missing"
}

need_system_packages() {
  missing=""
  for cmd in install chmod mkdir mktemp sha256sum tar; do
    if ! have_cmd "$cmd"; then
      missing="$missing $cmd"
    fi
  done
  if ! have_cmd curl && ! have_cmd wget; then
    missing="$missing curl-or-wget"
  fi
  # This check runs only after verified release assets were unavailable. Cargo
  # and desktop libraries are therefore source-build prerequisites, not costs
  # imposed on the normal binary installation path.
  if ! have_cmd cargo; then
    missing="$missing cargo"
  fi
  libs="$(missing_pkg_config_libs || true)"
  if [ -n "$libs" ]; then
    missing="$missing $(printf '%s' "$libs" | tr '\n' ' ')"
  fi
  [ -z "$(printf '%s' "$missing" | tr -d ' ')" ] && return 1
  log "Missing installer/build prerequisites:$missing"
  return 0
}

install_system_packages() {
  if ! need_system_packages; then
    log "System prerequisites already present."
    return 0
  fi

  if have_cmd apt-get; then
    as_root apt-get update
    as_root apt-get install -y --no-install-recommends \
      ca-certificates curl wget tar coreutils findutils util-linux \
      build-essential cargo rustc pkg-config desktop-file-utils xdg-utils \
      libx11-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev \
      libwayland-dev libgl1-mesa-dev libegl1-mesa-dev libfontconfig1-dev
  elif have_cmd dnf; then
    as_root dnf install -y \
      ca-certificates curl wget tar coreutils findutils util-linux \
      gcc gcc-c++ make cargo rust pkgconf-pkg-config desktop-file-utils xdg-utils \
      libX11-devel libxcb-devel libxkbcommon-devel libxkbcommon-x11-devel \
      wayland-devel mesa-libGL-devel mesa-libEGL-devel fontconfig-devel
  elif have_cmd pacman; then
    as_root pacman -Sy --needed --noconfirm \
      ca-certificates curl wget tar coreutils findutils util-linux \
      base-devel rust pkgconf desktop-file-utils xdg-utils \
      libx11 libxcb libxkbcommon libxkbcommon-x11 wayland mesa fontconfig
  elif have_cmd zypper; then
    as_root zypper --non-interactive install \
      ca-certificates curl wget tar coreutils findutils util-linux \
      gcc gcc-c++ make cargo rust pkg-config desktop-file-utils xdg-utils \
      libX11-devel libxcb-devel libxkbcommon-devel libxkbcommon-x11-devel \
      wayland-devel Mesa-libGL-devel Mesa-libEGL-devel fontconfig-devel
  else
    cat >&2 <<'EOF'
smart-explorer install: unsupported Linux package manager.
Install these prerequisites, then re-run this script:
  curl or wget, tar, coreutils, findutils, util-linux, build tools, rust/cargo,
  pkg-config, desktop-file-utils, xdg-utils, and development packages for
  x11, xcb, xkbcommon, xkbcommon-x11, wayland-client, egl, gl, and fontconfig.
EOF
    exit 1
  fi

  if [ "$DRY_RUN" != 1 ] && need_system_packages; then
    echo "smart-explorer install: some prerequisites are still missing after package installation" >&2
    exit 1
  fi
}

fetch() {
  url="$1"
  dest="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fL --retry 3 --connect-timeout 15 -o "$dest" "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget -O "$dest" "$url"
  else
    echo "smart-explorer install: install curl or wget first" >&2
    exit 1
  fi
}

fetch_optional() {
  url="$1"
  dest="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fL --retry 1 --connect-timeout 15 -o "$dest" "$url" >/dev/null 2>&1
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$dest" "$url" >/dev/null 2>&1
  else
    echo "smart-explorer install: install curl or wget first" >&2
    exit 1
  fi
}

case "$(uname -s)" in
  Linux) ;;
  *) echo "smart-explorer install: this installer is for Linux desktops only" >&2; exit 1 ;;
esac

case "$(uname -m)" in
  x86_64|amd64) ;;
  *) echo "smart-explorer install: only x86_64 Linux desktops are supported by this installer right now" >&2; exit 1 ;;
esac

need awk
need chmod
need mkdir
need mktemp
need sha256sum
need install
need ln
need mv
need basename
need dirname
need tr
need wc
if ! have_cmd curl && ! have_cmd wget; then
  echo "smart-explorer install: install curl or wget first" >&2
  exit 1
fi
TMP_DIR="$(mktemp -d)"

release_assets_available() {
  log "Trying GitHub Release assets from $BASE_URL ..."
  if [ "$DRY_RUN" = 1 ]; then
    return 0
  fi
  fetch_optional "$BASE_URL/release-manifest" "$TMP_DIR/release-manifest" && \
  fetch_optional "$BASE_URL/release-manifest.sig" "$TMP_DIR/release-manifest.sig" && \
  fetch_optional "$BASE_URL/smart_explorer_updater" "$TMP_DIR/smart_explorer_updater" && \
  fetch_optional "$BASE_URL/smart_explorer_updater.sha256" "$TMP_DIR/smart_explorer_updater.sha256" && \
  fetch_optional "$BASE_URL/se" "$TMP_DIR/se" && \
  fetch_optional "$BASE_URL/se.sha256" "$TMP_DIR/se.sha256" && \
  fetch_optional "$BASE_URL/se-mcp-launcher" "$TMP_DIR/se-mcp-launcher" && \
  fetch_optional "$BASE_URL/se-mcp-launcher.sha256" "$TMP_DIR/se-mcp-launcher.sha256" || return 1
  if [ "$CLI_ONLY" != 1 ]; then
    fetch_optional "$BASE_URL/smart_explorer" "$TMP_DIR/smart_explorer" && \
    fetch_optional "$BASE_URL/smart_explorer.sha256" "$TMP_DIR/smart_explorer.sha256"
  elif [ -e "$APP_BIN" ] || [ -L "$APP_BIN" ]; then
    fetch_optional "$BASE_URL/version.txt" "$TMP_DIR/version.txt" && \
    fetch_optional "$BASE_URL/smart_explorer.sha256" "$TMP_DIR/smart_explorer.sha256"
  fi
}

hex_to_bin() {
  hb_hex="$1"
  hb_out="$2"
  hb_expected_bytes="$3"
  hb_fmt="$(SE_HEX="$hb_hex" LC_ALL=C awk '
    BEGIN {
      h = ENVIRON["SE_HEX"]
      n = length(h)
      if (n == 0 || (n % 2) != 0) exit 1
      for (i = 1; i <= n; i += 2) {
        c1 = index("0123456789abcdef", tolower(substr(h, i, 1))) - 1
        c2 = index("0123456789abcdef", tolower(substr(h, i + 1, 1))) - 1
        if (c1 < 0 || c2 < 0) exit 1
        printf "\\0%03o", c1 * 16 + c2
      }
    }
  ')" || return 1
  printf '%b' "$hb_fmt" > "$hb_out"
  hb_actual_bytes="$(wc -c < "$hb_out" | tr -d '[:space:]')"
  [ "$hb_actual_bytes" = "$hb_expected_bytes" ]
}

verify_release_manifest() {
  vrm_manifest="$TMP_DIR/release-manifest"
  vrm_sig="$TMP_DIR/release-manifest.sig"
  if [ ! -s "$vrm_manifest" ] || [ ! -s "$vrm_sig" ]; then
    echo "smart-explorer install: release-manifest or release-manifest.sig is missing" >&2
    return 1
  fi
  if ! have_cmd openssl; then
    echo "smart-explorer install: openssl is required to verify the Ed25519 signature of release-manifest" >&2
    return 1
  fi
  vrm_sig_size="$(wc -c < "$vrm_sig" | tr -d '[:space:]')"
  vrm_sig_lines="$(wc -l < "$vrm_sig" | tr -d '[:space:]')"
  vrm_sig_hex=""
  IFS= read -r vrm_sig_hex < "$vrm_sig" || true
  if [ "$vrm_sig_size" -ne 129 ] || [ "$vrm_sig_lines" -ne 1 ] || [ "${#vrm_sig_hex}" -ne 128 ]; then
    echo "smart-explorer install: invalid release-manifest.sig format (expected 128 lowercase hex digits + LF)" >&2
    return 1
  fi
  case "$vrm_sig_hex" in
    *[!0-9a-f]*)
      echo "smart-explorer install: invalid release-manifest.sig hex encoding" >&2
      return 1
      ;;
  esac
  if ! LC_ALL=C awk '
    /\r/ { exit 1 }
    NR == 1 {
      if ($0 != "smart-explorer-release-manifest 1") exit 1
      next
    }
    NR == 2 {
      if ($0 !~ /^version [0-9]+\.[0-9]+\.[0-9]+$/) exit 1
      next
    }
    {
      sp1 = index($0, " ")
      if (sp1 != 65) exit 1
      hash = substr($0, 1, 64)
      if (hash !~ /^[0-9a-f]+$/) exit 1
      rest = substr($0, 66)
      sp2 = index(rest, " ")
      if (sp2 < 2) exit 1
      size = substr(rest, 1, sp2 - 1)
      if (size !~ /^[0-9]+$/) exit 1
      name = substr(rest, sp2 + 1)
      if (length(name) == 0 || name !~ /^[!-~]([ -~]*[!-~])?$/) exit 1
      if (seen[name]++) exit 1
      count++
    }
    END {
      if (NR < 3 || count < 1) exit 1
    }
  ' "$vrm_manifest"; then
    echo "smart-explorer install: invalid release-manifest structure" >&2
    return 1
  fi
  vrm_pub_der="$TMP_DIR/.release-public.der"
  vrm_pub_pem="$TMP_DIR/.release-public.pem"
  vrm_sig_bin="$TMP_DIR/.release-manifest.sig.bin"
  hex_to_bin "302a300506032b6570032100$RELEASE_PUBLIC_KEY_HEX" "$vrm_pub_der" 44 || {
    echo "smart-explorer install: failed to encode pinned Ed25519 public key" >&2
    return 1
  }
  vrm_pub_b64="$(openssl base64 -A -in "$vrm_pub_der")" || {
    echo "smart-explorer install: openssl failed to base64-encode pinned Ed25519 public key" >&2
    return 1
  }
  printf '%s\n%s\n%s\n' \
    '-----BEGIN PUBLIC KEY-----' \
    "$vrm_pub_b64" \
    '-----END PUBLIC KEY-----' > "$vrm_pub_pem"
  hex_to_bin "$vrm_sig_hex" "$vrm_sig_bin" 64 || {
    echo "smart-explorer install: failed to decode release-manifest.sig" >&2
    return 1
  }
  if ! vrm_verify_err="$(openssl pkeyutl -verify -pubin -inkey "$vrm_pub_pem" -rawin -in "$vrm_manifest" -sigfile "$vrm_sig_bin" 2>&1)"; then
    echo "smart-explorer install: Ed25519 signature verification failed for release-manifest against pinned key $RELEASE_PUBLIC_KEY_HEX ($vrm_verify_err)" >&2
    return 1
  fi
  log "Verified Ed25519 signature of release-manifest against pinned public key."
}

verify_manifest_asset() {
  vma_file="$1"
  vma_name="$2"
  vma_entry="$(SE_ASSET_NAME="$vma_name" LC_ALL=C awk '
    NR <= 2 { next }
    {
      sp1 = index($0, " ")
      hash = substr($0, 1, sp1 - 1)
      rest = substr($0, sp1 + 1)
      sp2 = index(rest, " ")
      size = substr(rest, 1, sp2 - 1)
      name = substr(rest, sp2 + 1)
      if (name == ENVIRON["SE_ASSET_NAME"]) {
        print hash " " size
        found++
      }
    }
    END { if (found != 1) exit 1 }
  ' "$TMP_DIR/release-manifest")" || {
    echo "smart-explorer install: asset '$vma_name' missing from signed release-manifest" >&2
    return 1
  }
  vma_expected_hash="${vma_entry%% *}"
  vma_expected_size="${vma_entry#* }"
  vma_actual_size="$(wc -c < "$vma_file" | tr -d '[:space:]')"
  if [ "$vma_actual_size" != "$vma_expected_size" ]; then
    echo "smart-explorer install: size mismatch for $vma_name (got $vma_actual_size, signed release-manifest expects $vma_expected_size)" >&2
    return 1
  fi
  vma_actual_line="$(sha256sum "$vma_file")"
  vma_actual_hash="${vma_actual_line%% *}"
  if [ "$vma_actual_hash" != "$vma_expected_hash" ]; then
    echo "smart-explorer install: SHA-256 mismatch for $vma_name against signed release-manifest" >&2
    return 1
  fi
}

use_release_assets() {
  if [ "$DRY_RUN" = 1 ]; then
    log "dry-run: verify Ed25519 signature of release-manifest and match downloaded asset sizes/SHA-256 against it"
    return 0
  fi
  verify_release_manifest
  verify_manifest_asset "$TMP_DIR/smart_explorer_updater" "smart_explorer_updater"
  verify_manifest_asset "$TMP_DIR/smart_explorer_updater.sha256" "smart_explorer_updater.sha256"
  verify_manifest_asset "$TMP_DIR/se" "se"
  verify_manifest_asset "$TMP_DIR/se.sha256" "se.sha256"
  verify_manifest_asset "$TMP_DIR/se-mcp-launcher" "se-mcp-launcher"
  verify_manifest_asset "$TMP_DIR/se-mcp-launcher.sha256" "se-mcp-launcher.sha256"
  verify_payload_sha256 "$TMP_DIR/smart_explorer_updater" "$TMP_DIR/smart_explorer_updater.sha256"
  verify_payload_sha256 "$TMP_DIR/se" "$TMP_DIR/se.sha256"
  verify_payload_sha256 "$TMP_DIR/se-mcp-launcher" "$TMP_DIR/se-mcp-launcher.sha256"
  if [ "$CLI_ONLY" != 1 ]; then
    verify_manifest_asset "$TMP_DIR/smart_explorer" "smart_explorer"
    verify_manifest_asset "$TMP_DIR/smart_explorer.sha256" "smart_explorer.sha256"
    verify_payload_sha256 "$TMP_DIR/smart_explorer" "$TMP_DIR/smart_explorer.sha256"
  elif [ -e "$APP_BIN" ] || [ -L "$APP_BIN" ]; then
    verify_manifest_asset "$TMP_DIR/version.txt" "version.txt"
    verify_manifest_asset "$TMP_DIR/smart_explorer.sha256" "smart_explorer.sha256"
  fi
}

verify_payload_sha256() {
  verify_sidecar_line=""
  IFS= read -r verify_sidecar_line < "$2" || [ -n "$verify_sidecar_line" ] || {
    echo "smart-explorer install: empty SHA256 sidecar: $2" >&2
    return 1
  }
  verify_expected=${verify_sidecar_line%% *}
  verify_actual_line=$(sha256sum "$1")
  verify_actual=${verify_actual_line%% *}
  if [ "${#verify_expected}" -ne 64 ]; then
    echo "smart-explorer install: invalid SHA256 sidecar: $2" >&2
    return 1
  fi
  case "$verify_expected" in
    *[!0-9a-fA-F]*)
      echo "smart-explorer install: invalid SHA256 sidecar: $2" >&2
      return 1
      ;;
  esac
  if [ "$verify_expected" != "$verify_actual" ]; then
    echo "smart-explorer install: SHA256 mismatch for $1" >&2
    return 1
  fi
}

find_local_source() {
  if [ -f "$SCRIPT_DIR/native/Cargo.toml" ]; then
    printf '%s\n' "$SCRIPT_DIR"
    return 0
  fi
  if [ -f "$PWD/native/Cargo.toml" ]; then
    printf '%s\n' "$PWD"
    return 0
  fi
  return 1
}

prepare_source_build() {
  need cargo
  if src="$(find_local_source)"; then
    log "Using local source checkout: $src"
  else
    need tar
    log "Release assets are unavailable; downloading source from $SRC_ARCHIVE_URL ..."
    fetch "$SRC_ARCHIVE_URL" "$TMP_DIR/source.tar.gz"
    mkdir -p "$TMP_DIR/source"
    tar -xzf "$TMP_DIR/source.tar.gz" -C "$TMP_DIR/source" --strip-components=1
    src="$TMP_DIR/source"
  fi

  if [ "$DRY_RUN" = 1 ]; then
    if [ "$CLI_ONLY" = 1 ]; then
      log "dry-run: cargo build --release --bin se --bin smart_explorer_updater --bin se-mcp-launcher (in $src/native)"
    else
      log "dry-run: cargo build --release --bin smart_explorer --bin smart_explorer_updater --bin se --bin se-mcp-launcher (in $src/native)"
    fi
  elif [ "$CLI_ONLY" = 1 ]; then
    # One codegen job keeps fallback builds within modest workstation memory.
    (cd "$src/native" && CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}" cargo build --release --bin se --bin smart_explorer_updater --bin se-mcp-launcher)
  else
    # One codegen job keeps fallback builds within modest workstation memory.
    (cd "$src/native" && CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}" cargo build --release --bin smart_explorer --bin smart_explorer_updater --bin se --bin se-mcp-launcher)
  fi
  printf '%s\n' "$src/native/target/release"
}

desktop_exec_quote() {
  if [ -z "$1" ]; then
    echo "smart-explorer install: empty Exec path for desktop entry" >&2
    return 1
  fi
  SE_DESKTOP_EXEC_RAW="$1" LC_ALL=C awk '
    BEGIN {
      s = ENVIRON["SE_DESKTOP_EXEC_RAW"]
      if (s ~ /[\001-\037\177]/) {
        exit 1
      }
      out = "\""
      n = length(s)
      for (i = 1; i <= n; i++) {
        c = substr(s, i, 1)
        if (c == "%") {
          out = out "%%"
        } else if (c == "\\") {
          out = out "\\\\\\\\"
        } else if (c == "\"") {
          out = out "\\\\\""
        } else if (c == "`") {
          out = out "\\\\`"
        } else if (c == "$") {
          out = out "\\\\$"
        } else {
          out = out c
        }
      }
      out = out "\""
      printf "%s\n", out
    }
  '
}

install_files() {
  src_dir="$1"
  if [ "$CLI_ONLY" = 1 ]; then
    run mkdir -p "$INSTALL_DIR" "$BIN_DIR"
  else
    run mkdir -p "$INSTALL_DIR" "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
  fi
  install_verified_bundle "$src_dir"
  if [ -s "$INSTALL_DIR/update_source.txt" ] && [ -n "$(tr -d '[:space:]' < "$INSTALL_DIR/update_source.txt" 2>/dev/null || true)" ]; then
    # Keep an existing non-empty (possibly customized) update source in both
    # desktop and --cli-only modes (parity with native/installer.nsi).
    log "Keeping the existing update source: $INSTALL_DIR/update_source.txt"
  elif [ "$DRY_RUN" = 1 ]; then
    log "dry-run: write $INSTALL_DIR/update_source.txt"
  else
    # `se update` reads the feed from this file beside the installed binary.
    printf '%s\n' "$UPDATE_SOURCE" > "$INSTALL_DIR/update_source.txt"
  fi
  if [ "$CLI_ONLY" != 1 ]; then
    run ln -sf "$APP_BIN" "$BIN_DIR/smart_explorer"
  fi
  run ln -sf "$CLI_BIN" "$BIN_DIR/se"
  if [ "$CLI_ONLY" = 1 ]; then
    return 0
  fi
  if [ "$DRY_RUN" = 1 ]; then
    log "dry-run: fetch icon $RAW_BASE_URL/native/assets/smart-explorer-logo-256.png -> $ICON_DIR/smart-explorer.png"
  else
    fetch "$RAW_BASE_URL/native/assets/smart-explorer-logo-256.png" "$ICON_DIR/smart-explorer.png" >/dev/null 2>&1 || true
  fi

  case "$APP_BIN" in
    /*) desktop_app_bin="$APP_BIN" ;;
    *)
      if [ -d "$INSTALL_DIR" ]; then
        desktop_app_bin="$(CDPATH='' cd -- "$INSTALL_DIR" && pwd -P)/smart_explorer"
      else
        desktop_app_bin="$(pwd -P)/$APP_BIN"
      fi
      ;;
  esac
  desktop_exec="$(desktop_exec_quote "$desktop_app_bin")" || {
    echo "smart-explorer install: refusing to write desktop entry with control characters in APP_BIN" >&2
    exit 1
  }
  if [ "$DRY_RUN" = 1 ]; then
    log "dry-run: write $APP_DIR/smart-explorer.desktop"
  else
    # StartupWMClass is intentionally omitted until the effective installed X11
    # class is measured (L26).
    printf '%s\n' \
      '[Desktop Entry]' \
      'Type=Application' \
      'Name=Smart Explorer' \
      'Comment=Fast native file explorer with deep filtering' \
      "Exec=$desktop_exec" \
      'Icon=smart-explorer' \
      'Terminal=false' \
      'Categories=Utility;FileManager;' \
      'StartupNotify=true' \
      'X-KDE-Wayland-Interfaces=org_kde_plasma_window_management' \
      > "$APP_DIR/smart-explorer.desktop"
    chmod +x "$APP_DIR/smart-explorer.desktop"
  fi

  if command -v update-desktop-database >/dev/null 2>&1; then
    run update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
  fi
}

# The package command for fuse3 on this system (printed, never run here).
fuse_package_command() {
  if have_cmd apt-get; then
    printf '%s\n' "sudo apt-get install fuse3"
  elif have_cmd dnf; then
    printf '%s\n' "sudo dnf install fuse3"
  elif have_cmd pacman; then
    printf '%s\n' "sudo pacman -S fuse3"
  elif have_cmd zypper; then
    printf '%s\n' "sudo zypper install fuse3"
  else
    printf '%s\n' "install the package fuse3 with the package manager of this system"
  fi
}

# Installs fuse3 from the distribution's signed repositories (root only for
# this step). /etc/fuse.conf stays as it is.
install_fuse3() {
  if have_cmd apt-get; then
    as_root apt-get update && as_root apt-get install -y --no-install-recommends fuse3
  elif have_cmd dnf; then
    as_root dnf install -y fuse3
  elif have_cmd pacman; then
    as_root pacman -S --needed --noconfirm fuse3
  elif have_cmd zypper; then
    as_root zypper --non-interactive install fuse3
  else
    return 1
  fi
}

# Linux drives (se drive mount) need fusermount3 from fuse3: setuid root and
# /dev/fuse readable and writable for this user. Only --with-fuse installs
# the package; without it the script names the command.
check_fuse() {
  fusermount="$(command -v fusermount3 2>/dev/null || true)"
  if [ -z "$fusermount" ]; then
    if [ "$WITH_FUSE" != 1 ]; then
      log "fuse3: fusermount3 is missing; Linux drives (se drive mount) need the package fuse3: $(fuse_package_command) (or re-run with --with-fuse)"
      return 0
    fi
    log "fuse3: fusermount3 is missing; installing the package fuse3 (needs root for this step) ..."
    if ! install_fuse3; then
      echo "smart-explorer install: fuse3 could not be installed; Smart Explorer itself is installed. Install it with: $(fuse_package_command)" >&2
      exit 1
    fi
    if [ "$DRY_RUN" = 1 ]; then
      return 0
    fi
    fusermount="$(command -v fusermount3 2>/dev/null || true)"
    if [ -z "$fusermount" ]; then
      echo "smart-explorer install: fusermount3 is still missing after installing fuse3" >&2
      exit 1
    fi
  fi
  fuse_ok=1
  if [ ! -u "$fusermount" ]; then
    log "fuse3: WARNING: $fusermount is not setuid root; Linux drives cannot mount until the package fuse3 is repaired."
    fuse_ok=0
  fi
  if [ ! -r /dev/fuse ] || [ ! -w /dev/fuse ]; then
    log "fuse3: WARNING: /dev/fuse is not readable and writable for this user; Linux drives cannot mount here."
    fuse_ok=0
  fi
  if [ "$fuse_ok" = 1 ]; then
    log "fuse3: $fusermount is ready for Linux drives."
  fi
}

# Firewall (user orders 2026-11-25): while ufw, firewalld or an nftables or
# iptables service runs, se admits its own fixed ports there through its root
# step `se rdp host-setup --system firewall-peer` (here sudo, doas or su asks in
# this terminal). Without such a firewall nothing is asked. se checks again at
# every start and asks through the polkit dialog when a port is still missing.
firewall_step() {
  firewall_active=""
  if [ -r /etc/ufw/ufw.conf ] && grep -Eq '^[[:space:]]*ENABLED="?yes' /etc/ufw/ufw.conf; then
    firewall_active=" ufw"
  fi
  if have_cmd systemctl; then
    for firewall_unit in firewalld nftables iptables ip6tables netfilter-persistent; do
      if systemctl is-active --quiet "$firewall_unit" 2>/dev/null; then
        firewall_active="$firewall_active $firewall_unit"
      fi
    done
  fi
  if [ -z "$firewall_active" ]; then
    log "Firewall: no ufw, firewalld, nftables or iptables service is active; nothing to admit."
    return 0
  fi
  log "Firewall:$firewall_active active; se admits its ports (root rights for this step) ..."
  if [ "$DRY_RUN" = 1 ]; then
    log "dry-run: \"$CLI_BIN\" rdp host-setup --system firewall-peer (as root)"
    return 0
  fi
  if [ "$(id -u 2>/dev/null || printf 1)" != 0 ] && ! have_cmd sudo && ! have_cmd doas && ! have_cmd su; then
    log "WARNING: no sudo, doas or su; se asks through the polkit dialog at its next start."
    return 0
  fi
  if ! as_root "$CLI_BIN" rdp host-setup --system firewall-peer; then
    log "WARNING: the firewall step did not finish; se asks again at its next start."
  fi
}

# se Desktop (only with the desktop app): --with-desktop enables it, and every
# installation of the desktop app normally restarts it, so a running se Desktop runs
# the freshly installed programs. A failure is reported; the install stays.
desktop_steps() {
  if [ "$CLI_ONLY" = 1 ] || [ "$NO_GUI_START" = 1 ]; then
    return 0
  fi
  if [ "$WITH_DESKTOP" = 1 ]; then
    if [ "$DRY_RUN" = 1 ]; then
      log "dry-run: \"$CLI_BIN\" desktop enable"
    elif ! "$CLI_BIN" desktop enable; then
      log "WARNING: se Desktop could not be enabled; enable it later with: se desktop enable"
    fi
  fi
  if [ "$DRY_RUN" = 1 ]; then
    log "dry-run: \"$CLI_BIN\" desktop restart"
  elif ! "$CLI_BIN" desktop restart; then
    log "WARNING: se Desktop could not be restarted; restart it with: se desktop restart"
  fi
}

install_verified_bundle() {
  bundle_source="$1"
  if [ "$DRY_RUN" = 1 ]; then
    log "dry-run: verified helper installs CLI, updater and MCP generation into $INSTALL_DIR (cli-only=$CLI_ONLY)"
    return 0
  fi
  # Release sidecars were checked before this executable boundary. Human source
  # fallback binds the exact output bytes to the same installer transaction.
  chmod 755 "$bundle_source/se" "$bundle_source/smart_explorer_updater" "$bundle_source/se-mcp-launcher"
  bundle_version_line=$("$bundle_source/se" --version)
  case "$bundle_version_line" in
    'se '[0-9]*) bundle_version=${bundle_version_line#se } ;;
    *) echo "smart-explorer install: invalid verified CLI version" >&2; return 1 ;;
  esac
  bundle_cli_hash=$(sha256sum "$bundle_source/se")
  bundle_helper_hash=$(sha256sum "$bundle_source/smart_explorer_updater")
  bundle_launcher_hash=$(sha256sum "$bundle_source/se-mcp-launcher")
  set -- --install-bundle --root "$INSTALL_DIR" \
    --cli-staged "$bundle_source/se" --cli-sha256 "${bundle_cli_hash%% *}" \
    --launcher-staged "$bundle_source/se-mcp-launcher" --launcher-sha256 "${bundle_launcher_hash%% *}" \
    --helper-sha256 "${bundle_helper_hash%% *}" --version "$bundle_version" --no-gui-start
  if [ "$CLI_ONLY" = 1 ]; then
    set -- "$@" --cli-only
    if [ -e "$APP_BIN" ] || [ -L "$APP_BIN" ]; then
      # A CLI-only reinstall beside a desktop app is valid only for the same
      # release bytes. Do not infer compatibility from the filename or version.
      bundle_app_sidecar="$TMP_DIR/smart_explorer.sha256"
      bundle_feed_version_file="$TMP_DIR/version.txt"
      if [ ! -f "$bundle_app_sidecar" ]; then
        fetch "$BASE_URL/smart_explorer.sha256" "$bundle_app_sidecar"
      fi
      if [ ! -f "$bundle_feed_version_file" ]; then
        fetch "$BASE_URL/version.txt" "$bundle_feed_version_file"
      fi
      bundle_feed_version=""
      IFS= read -r bundle_feed_version < "$bundle_feed_version_file" || [ -n "$bundle_feed_version" ]
      if [ "$bundle_feed_version" != "$bundle_version" ]; then
        echo "smart-explorer install: CLI-only update beside the desktop app requires the matching release; use the complete desktop installer for a version change" >&2
        return 1
      fi
      verify_payload_sha256 "$APP_BIN" "$bundle_app_sidecar"
      set -- "$@" --app-sha256 "$verify_expected"
    fi
  else
    chmod 755 "$bundle_source/smart_explorer"
    bundle_app_hash=$(sha256sum "$bundle_source/smart_explorer")
    set -- "$@" --app-staged "$bundle_source/smart_explorer" --app-sha256 "${bundle_app_hash%% *}"
  fi
  "$bundle_source/smart_explorer_updater" "$@"
}

if [ "$FROM_SOURCE" = 1 ]; then
  log "Source build explicitly requested via --from-source."
  install_system_packages
  build_dir="$(prepare_source_build)"
  install_files "$build_dir"
else
  if ! release_assets_available; then
    echo "smart-explorer install: signed release assets are unavailable at $BASE_URL (pass --from-source to opt into building from source)" >&2
    exit 1
  fi
  use_release_assets
  install_files "$TMP_DIR"
fi

# Order (H9): programs and smart-explorer.desktop above, then the FUSE runtime
# check, the firewall step (before any se process starts again), then se Desktop.
check_fuse
firewall_step
desktop_steps

if [ "$DRY_RUN" = 1 ]; then
  if [ "$CLI_ONLY" = 1 ]; then
    log "dry-run: se install path would be: $CLI_BIN"
  else
    log "dry-run: Smart Explorer install path would be: $APP_BIN"
  fi
else
  "$CLI_BIN" --version >&2
  if [ "$CLI_ONLY" != 1 ]; then
    log "Smart Explorer installed: $APP_BIN"
    log "Run it from your app launcher or with: $BIN_DIR/smart_explorer"
  fi
  log "Terminal companion installed: $BIN_DIR/se"
  case ":${PATH:-}:" in
    *":$BIN_DIR:"*) ;;
    *)
      log "WARNING: $BIN_DIR is not in PATH. Add it with:"
      log "  export PATH=\"$BIN_DIR:\$PATH\""
      ;;
  esac
  resolved_se="$(command -v se 2>/dev/null || true)"
  if [ -n "$resolved_se" ] && [ "$resolved_se" != "$BIN_DIR/se" ]; then
    log "WARNING: 'se' currently resolves to $resolved_se, not the managed $BIN_DIR/se."
    log "Put $BIN_DIR first in PATH and run: hash -r"
  fi
fi
