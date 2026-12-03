#!/usr/bin/env bash
# heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
#
# SPDX-License-Identifier: MIT
#
# Install the program and the part it loads at run time: the (heill config)
# settings language and the documentation.  The Rust library is built by the
# host from source.
set -euo pipefail
unset CDPATH

cd "$(dirname "${BASH_SOURCE[0]}")/.."
source_root=$PWD

usage() {
  cat <<'EOF'
Usage: scripts/install.sh [--prefix DIR] [--destdir DIR] [--binary PATH]
                          [--no-build]

  --prefix DIR   install prefix (default: /usr/local)
  --destdir DIR  staging root, as used by package recipes (or $DESTDIR)
  --binary PATH  install this heill instead of building one
  --no-build     install the target/release/heill already built
EOF
}

prefix=/usr/local
destdir=${DESTDIR:-}
binary=
build=1

while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      prefix=$2
      shift 2
      ;;
    --prefix=*)
      prefix=${1#--prefix=}
      shift
      ;;
    --destdir)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      destdir=$2
      shift 2
      ;;
    --destdir=*)
      destdir=${1#--destdir=}
      shift
      ;;
    --binary)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      binary=$2
      build=0
      shift 2
      ;;
    --binary=*)
      binary=${1#--binary=}
      build=0
      shift
      ;;
    --no-build)
      build=0
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      printf 'install: unknown option %s\n' "$1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ $build -eq 1 ]]; then
  cargo build --locked --release --bins --lib
fi

if [[ -n "$binary" ]]; then
  [[ $binary = /* ]] || binary=$source_root/$binary
else
  binary=$source_root/target/release/heill
fi

[[ -x "$binary" ]] || {
  printf 'install: %s is missing; run without --no-build first\n' "$binary" >&2
  exit 1
}

if [[ -n "$destdir" ]]; then
  root=$destdir${prefix}
else
  root=$prefix
fi

install -d "$root/bin" "$root/share/guile/site/3.0"
install -Dm755 "$binary" "$root/bin/heill"
# The settings language is a module of its own directory, so the whole
# directory is staged: a build installed beside another version's module would
# read the other version's idea of what a screen is.
cp -R "$source_root/scheme/heill" "$root/share/guile/site/3.0/heill"
install -Dm644 "$source_root/README.org" \
  "$root/share/doc/heill/README.org"
# The banner, the screenshot and the manual keep their paths, because the
# README names them relatively.
install -Dm644 "$source_root/docs/heill-banner.svg" \
  "$root/share/doc/heill/docs/heill-banner.svg"
install -Dm644 "$source_root/docs/screenshot.png" \
  "$root/share/doc/heill/docs/screenshot.png"
# The animated demonstration the README opens with keeps its path too.
install -Dm644 "$source_root/docs/demo.gif" \
  "$root/share/doc/heill/docs/demo.gif"
install -Dm644 "$source_root/docs/index.org" \
  "$root/share/doc/heill/docs/index.org"
install -Dm644 "$source_root/docs/configuration.org" \
  "$root/share/doc/heill/docs/configuration.org"
install -Dm644 "$source_root/docs/integration.org" \
  "$root/share/doc/heill/docs/integration.org"
install -Dm644 "$source_root/NEWS.org" \
  "$root/share/doc/heill/NEWS.org"
install -Dm644 "$source_root/LICENSE" \
  "$root/share/licenses/heill/LICENSE"

printf 'installed heill to %s/bin/heill\n' "$root"
printf 'installed (heill config) to %s/share/guile/site/3.0/heill\n' "$root"
