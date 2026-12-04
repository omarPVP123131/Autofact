#!/bin/sh
# Exact-bin r7 gate. Screen :99 for regressions, :100 for large native matrix.
# Run the measurements only after all compilation/capture processes have exited.
set -eu
export PATH=/home/user/.cache/cargo/bin:$PATH CARGO_HOME=/home/user/.cache/cargo RUSTUP_HOME=/home/user/.cache/rustup DISPLAY=:99 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 WINEDEBUG=-all WINEPREFIX=/home/user/.cache/autofact-wine CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=/usr/lib/wine/wine64
T=${1:?Pass evidence directory containing autofact-r6-exacto}
AUTOFACT_R7_AUDIT="$T/ensamblado-final.json" cargo test --workspace --locked -- --nocapture > "$T/tests-linux.log" 2>&1
cargo build -p autofact-game --release --locked > "$T/build-linux-final.log" 2>&1
echo R7_LINUX_LISTO
cargo test --workspace --release --target x86_64-pc-windows-gnu --locked -- --nocapture > "$T/tests-wine.log" 2>&1
cargo build -p autofact-game --release --target x86_64-pc-windows-gnu --locked > "$T/build-windows.log" 2>&1
cargo build -p autofact-render --example native_window_resize --release --target x86_64-pc-windows-gnu > "$T/build-helper.log" 2>&1
cargo check -p autofact-web --target wasm32-unknown-unknown --locked > "$T/check-wasm.log" 2>&1
AUTOFACT_DUMP_EGL=1 AUTOFACT_PORTAL_CAPTURE="$T/egl" cargo test -p autofact-render --release egl_headless_phase2b1_verify -- --nocapture > "$T/egl.log" 2>&1
for platform in linux wine; do
 B=target/release/autofact
 if [ "$platform" = wine ]; then B=target/x86_64-pc-windows-gnu/release/autofact.exe; export AUTOFACT_TEST_RUNNER=/usr/lib/wine/wine64; else unset AUTOFACT_TEST_RUNNER || true; fi
 python3 scripts/review_pause_continuity_r4.py "$B" "$T/pausa-$platform" > "$T/pausa-$platform.log" 2>&1
 python3 scripts/review_machine_states.py "$B" "$T/estados-$platform" > "$T/estados-$platform.log" 2>&1
 python3 scripts/review_factory_flow.py "$B" "$T/partida-$platform" > "$T/partida-$platform.log" 2>&1
done
unset AUTOFACT_TEST_RUNNER || true
sha256sum target/release/autofact target/x86_64-pc-windows-gnu/release/autofact.exe > "$T/binarios-finales.sha256"
echo R7_REGRESIONES_COMPLETAS
