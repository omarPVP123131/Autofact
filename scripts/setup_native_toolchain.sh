#!/bin/sh
# Disposable toolchain, deliberately outside the source tree. No profile edits.
set -eu
export CARGO_HOME="${CARGO_HOME:-$HOME/.cache/cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.cache/rustup}"
export PATH="$CARGO_HOME/bin:$PATH"
VERSION="${AUTOFACT_RUST_VERSION:-1.100.1}"
if ! [ -x "$CARGO_HOME/bin/rustup" ]; then
    installer="$(mktemp)"
    trap 'rm -f "$installer"' EXIT HUP INT TERM
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o "$installer"
    sh "$installer" -y --no-modify-path --profile minimal --default-toolchain "$VERSION"
fi
rustup toolchain install "$VERSION" --profile minimal
rustup default "$VERSION"
rustup target add --toolchain "$VERSION" x86_64-pc-windows-gnu wasm32-unknown-unknown
printf '\nCARGO_HOME=%s\nRUSTUP_HOME=%s\nUse PATH="$CARGO_HOME/bin:$PATH" for builds.\n' "$CARGO_HOME" "$RUSTUP_HOME"
