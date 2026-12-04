#!/bin/sh
# Isolated r5 gate. Never run other pilots/compiles alongside its measurements.
set -eu
export PATH=/home/user/.cache/cargo/bin:$PATH CARGO_HOME=/home/user/.cache/cargo RUSTUP_HOME=/home/user/.cache/rustup DISPLAY=:99 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 WINEDEBUG=-all WINEPREFIX=/home/user/.cache/autofact-wine CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=/usr/lib/wine/wine64
T=${1:?Pass evidence directory with saved autofact-r4 reference binary}
cargo test --workspace --locked > "$T/tests-linux.log" 2>&1
cargo build -p autofact-game --release --locked > "$T/build-linux.log" 2>&1
cargo test --workspace --release --target x86_64-pc-windows-gnu --locked > "$T/tests-wine.log" 2>&1
cargo build -p autofact-game --release --target x86_64-pc-windows-gnu --locked > "$T/build-windows.log" 2>&1
cargo build -p autofact-render --example native_window_resize --release --target x86_64-pc-windows-gnu > "$T/build-helper.log" 2>&1
AUTOFACT_DUMP_EGL=1 AUTOFACT_PORTAL_CAPTURE="$T/portales-gl" cargo test -p autofact-render --release egl_headless_phase2b1_verify -- --nocapture > "$T/portales-gl.log" 2>&1
python3 scripts/review_pause_continuity_r4.py target/release/autofact "$T/pausa-linux" > "$T/pausa-linux.log" 2>&1
AUTOFACT_TEST_RUNNER=/usr/lib/wine/wine64 python3 scripts/review_pause_continuity_r4.py target/x86_64-pc-windows-gnu/release/autofact.exe "$T/pausa-wine" > "$T/pausa-wine.log" 2>&1
python3 scripts/review_machine_states.py target/release/autofact "$T/estados-linux" > "$T/estados-linux.log" 2>&1
AUTOFACT_TEST_RUNNER=/usr/lib/wine/wine64 python3 scripts/review_machine_states.py target/x86_64-pc-windows-gnu/release/autofact.exe "$T/estados-wine" > "$T/estados-wine.log" 2>&1
python3 scripts/review_factory_flow.py target/release/autofact "$T/partida-linux" > "$T/partida-linux.log" 2>&1
AUTOFACT_TEST_RUNNER=/usr/lib/wine/wine64 python3 scripts/review_factory_flow.py target/x86_64-pc-windows-gnu/release/autofact.exe "$T/partida-wine" > "$T/partida-wine.log" 2>&1
cargo check -p autofact-web --target wasm32-unknown-unknown --locked > "$T/check-wasm.log" 2>&1
python3 scripts/review_physical_ports_r5.py target/release/autofact "$T/visuales-1080" > "$T/visuales-1080.log" 2>&1
python3 scripts/profile_render_native.py "$T/autofact-r4" "$T/perfil-antes" > "$T/perfil-antes.log" 2>&1
python3 scripts/profile_render_native.py target/release/autofact "$T/perfil-final" > "$T/perfil-final.log" 2>&1
AUTOFACT_BENCH_LIVE=1 AUTOFACT_BENCH_SECONDS=30 python3 scripts/benchmark_factory_flow.py "$T/autofact-r4" target/release/autofact "$T/benchmark-final" > "$T/benchmark-final.log" 2>&1
echo R5_VALIDACION_COMPLETA
