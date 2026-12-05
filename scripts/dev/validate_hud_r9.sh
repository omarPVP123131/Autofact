#!/bin/sh
# Reproducible isolated source-candidate gate. Requires Rust with wasm target and Mesa/EGL.
# Use an EMPTY evidence destination. Never run other benchmarks/compiles alongside this.
set -eu
T=${1:?Usage: scripts/dev/validate_hud_r9.sh /absolute/empty/evidence-directory}
mkdir -p "$T"
T=$(cd "$T" && pwd)
[ -z "$(ls -A "$T")" ] || { echo 'Evidence destination must be empty' >&2; exit 1; }
rustc -Vv > "$T/toolchain.txt"
uname -sm > "$T/host.txt"
cargo test --workspace --release --locked > "$T/workspace.log" 2>&1
cargo check -p autofact-web --target wasm32-unknown-unknown --locked > "$T/wasm.log" 2>&1
cargo test -p autofact-render --release --locked minimap_profile_tests -- --nocapture > "$T/direct.log" 2>&1
cargo test -p autofact-render --release --locked full_ui_layers_pixels_hits_and_state_match_reference -- --nocapture > "$T/ui-layers.log" 2>&1
for i in 1 2; do
    cargo test -p autofact-render --release --locked benchmark_hud_minimap_abba -- --ignored --nocapture --test-threads=1 > "$T/benchmark-$i.log" 2>&1
done
AUTOFACT_DUMP_EGL=1 LIBGL_ALWAYS_SOFTWARE=1 AUTOFACT_R9_HUD_EQUIVALENCE="$T/gl-720" cargo test -p autofact-render --release --locked egl_headless_phase2b1_verify -- --nocapture > "$T/gl-720.log" 2>&1
AUTOFACT_DUMP_EGL=1 LIBGL_ALWAYS_SOFTWARE=1 AUTOFACT_HUD_EQ_1080=1 AUTOFACT_R9_HUD_EQUIVALENCE="$T/gl-1080" cargo test -p autofact-render --release --locked egl_headless_phase2b1_verify -- --nocapture > "$T/gl-1080.log" 2>&1
echo 'R9_SOURCE_GATE_COMPLETE — CPU/Linux/Mesa only; not physical Windows acceptance'
