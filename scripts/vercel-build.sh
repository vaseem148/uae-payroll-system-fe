#!/usr/bin/env bash
# The build on Vercel (and in CI): its image has Node but no Rust. Installs the Rust toolchain with the WebAssembly
# target, the wasm-bindgen CLI of the exact version Cargo.lock pins (it must match the library), and Trunk, then builds
# the release into dist/. Tailwind runs as Trunk's pre-build hook from node_modules (npm ci runs first).
set -euo pipefail

TRUNK_VERSION="${TRUNK_VERSION:-0.22.3}"
TOOLS="${TOOLS:-$HOME/.ratib-tools}"
mkdir -p "$TOOLS"

if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi
rustup target add wasm32-unknown-unknown

WB_VERSION="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)"
if [ -z "$WB_VERSION" ]; then
  echo "wasm-bindgen is not in Cargo.lock" >&2
  exit 1
fi
if ! command -v wasm-bindgen >/dev/null 2>&1 || [ "$(wasm-bindgen --version | cut -d' ' -f2)" != "$WB_VERSION" ]; then
  curl -sSfL "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/${WB_VERSION}/wasm-bindgen-${WB_VERSION}-x86_64-unknown-linux-musl.tar.gz" \
    | tar xz -C "$TOOLS"
  export PATH="$TOOLS/wasm-bindgen-${WB_VERSION}-x86_64-unknown-linux-musl:$PATH"
fi

# The musl build runs everywhere; the gnu one wants a newer glibc (2.39) than the image of Vercel has (2.34).
if ! command -v trunk >/dev/null 2>&1; then
  curl -sSfL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-musl.tar.gz" \
    | tar xz -C "$TOOLS"
  export PATH="$TOOLS:$PATH"
fi

trunk build --release
