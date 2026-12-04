#!/bin/sh
# Reproducible r6 audit gate. Requires disposable Rust/MinGW/Wine/Xvfb setup.
# Existing outputs must be archived first; never mix a partial native matrix.
set -eu
export PATH=/home/user/.cache/cargo/bin:$PATH CARGO_HOME=/home/user/.cache/cargo RUSTUP_HOME=/home/user/.cache/rustup DISPLAY=:99 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 WINEDEBUG=-all WINEPREFIX=/home/user/.cache/autofact-wine CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=/usr/lib/wine/wine64
T=${1:?Pass NEW evidence directory}
mkdir -p "$T"
cargo build -p autofact-game --release --locked > "$T/build-linux.log" 2>&1
printf '7adb58eaea573f03abb394c7003a7680917203c193ad2786008d91702d21db87  target/release/autofact\n' | sha256sum -c - > "$T/exact-r5-linux.log"
cargo test --workspace --locked -- --nocapture > "$T/tests-linux.log" 2>&1
cargo test --workspace --release --target x86_64-pc-windows-gnu --locked -- --nocapture > "$T/tests-wine.log" 2>&1
cargo check -p autofact-web --target wasm32-unknown-unknown --locked > "$T/check-wasm.log" 2>&1
AUTOFACT_DUMP_EGL=1 AUTOFACT_PORTAL_CAPTURE="$T/egl" cargo test -p autofact-render --release egl_headless_phase2b1_verify -- --nocapture > "$T/egl.log" 2>&1
python3 scripts/review_transport_r6.py target/release/autofact "$T/visuales-1080" > "$T/visuales-1080.log" 2>&1
echo R6_TRANSPORTE_VALIDADO
