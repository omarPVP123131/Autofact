#!/bin/sh
# Research gate: no new release/candidate is promoted by this audit.
set -eu
export CARGO_HOME=/home/user/.cache/cargo RUSTUP_HOME=/home/user/.cache/rustup PATH=/home/user/.cache/cargo/bin:$PATH DISPLAY=:99 LIBGL_ALWAYS_SOFTWARE=1 LC_ALL=C.UTF-8 WINEDEBUG=-all WINEPREFIX=/home/user/.cache/autofact-wine CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=/usr/lib/wine/wine64
T=${1:?Pass r8 evidence directory}
unset AUTOFACT_R8_PREPASS AUTOFACT_R8_NO_PREPASS AUTOFACT_R8_EQ_SMOKE || true
cargo test --workspace --locked -- --nocapture > "$T/tests-linux.log" 2>&1
cargo test --workspace --release --target x86_64-pc-windows-gnu --locked -- --nocapture > "$T/tests-wine.log" 2>&1
cargo build -p autofact-game --release --locked > "$T/build-final.log" 2>&1
cargo check -p autofact-web --target wasm32-unknown-unknown --locked > "$T/check-wasm.log" 2>&1
AUTOFACT_DUMP_EGL=1 AUTOFACT_R8_EQUIVALENCE="$T/equivalencia-final" cargo test -p autofact-render --release egl_headless_phase2b1_verify -- --nocapture > "$T/equivalencia-final.log" 2>&1
AUTOFACT_DUMP_EGL=1 AUTOFACT_PORTAL_CAPTURE="$T/egl-portales" cargo test -p autofact-render --release egl_headless_phase2b1_verify -- --nocapture > "$T/egl-portales.log" 2>&1
python3 scripts/review_pause_continuity_r4.py target/release/autofact "$T/pausa-linux" > "$T/pausa-linux.log" 2>&1
python3 scripts/review_machine_states.py target/release/autofact "$T/estados-linux" > "$T/estados-linux.log" 2>&1
AUTOFACT_R7_DISPLAY=:99 AUTOFACT_R7_CASES=smelter-1-E-flow,assembler-3-E-flow python3 scripts/review_assembled_r7.py target/release/autofact "$T/visuales" > "$T/visuales.log" 2>&1
sha256sum target/release/autofact > "$T/binario-final.sha256"
echo R8_GATE_COMPLETO
