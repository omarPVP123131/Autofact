#!/usr/bin/env bash
# Fail-closed reproducible local/CI gate. Does NOT start an unattended service.
set -euo pipefail
cd "$(dirname "$0")/.."
export LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1
root="${AUTOFACT_QA_OUTPUT:-pruebas-qa-$(date +%s)-$$}"
[[ ! -e "$root" ]] || { echo 'Choose a new output directory (stale evidence refused)' >&2; exit 2; }
mkdir -p "$root"
root="$(realpath "$root")"
trap 'echo "QA stopped; inspect evidence at $root"' ERR
cargo fmt --all -- --check > "$root/formato.txt" 2>&1
rustfmt --edition 2021 --check crates/autofact-render/src/desktop_{map,qa,navigation,preferences,lifecycle,accessibility,text_input,ports,machine,scaling,inventory_compact,guidance,diagnosis,construction}.rs >> "$root/formato.txt" 2>&1
cargo test --workspace --locked > "$root/tests.txt" 2>&1
cargo build --release -p autofact-game --locked > "$root/build.txt" 2>&1
xvfb-run -a --server-args="-screen 0 1920x1440x24" env AUTOFACT_TEST_OUTPUT="$root/route-order" /usr/bin/python3 scripts/test_native_route_order.py > "$root/route-order.txt" 2>&1
xvfb-run -a --server-args="-screen 0 1920x1440x24" env AUTOFACT_TEST_OUTPUT="$root/construction" /usr/bin/python3 scripts/test_native_construction.py > "$root/construction.txt" 2>&1
xvfb-run -a --server-args="-screen 0 1920x1440x24" env AUTOFACT_TEST_OUTPUT="$root/diagnosis" /usr/bin/python3 scripts/test_native_diagnosis.py > "$root/diagnosis.txt" 2>&1
xvfb-run -a --server-args="-screen 0 1920x1440x24" env AUTOFACT_TEST_OUTPUT="$root/guidance" /usr/bin/python3 scripts/test_native_guidance.py > "$root/guidance.txt" 2>&1
xvfb-run -a --server-args="-screen 0 1920x1440x24" env AUTOFACT_TEST_OUTPUT="$root/scaling" /usr/bin/python3 scripts/test_native_scaling.py > "$root/scaling.txt" 2>&1
xvfb-run -a env AUTOFACT_TEST_OUTPUT="$root/ports" /usr/bin/python3 scripts/test_native_ports.py > "$root/ports.txt" 2>&1
xvfb-run -a env AUTOFACT_TEST_OUTPUT="$root/accessibility" /usr/bin/python3 scripts/test_native_accessibility.py > "$root/accessibility.txt" 2>&1
xvfb-run -a env AUTOFACT_TEST_OUTPUT="$root/atlas" /usr/bin/python3 scripts/test_native_atlas.py > "$root/atlas.txt" 2>&1
xvfb-run -a env AUTOFACT_TEST_OUTPUT="$root/lifecycle" /usr/bin/python3 scripts/test_native_desktop.py > "$root/lifecycle.txt" 2>&1
xvfb-run -a env AUTOFACT_TEST_OUTPUT="$root/hud" AUTOFACT_TEST_CONTINUITY=1 /usr/bin/python3 scripts/test_native_hud.py > "$root/hud.txt" 2>&1
printf 'PASS: code/unit + real native UX/Unicode + atlas/play + lifecycle + HUD continuity. Evidence: %s\n' "$root" | tee "$root/PASS.txt"
