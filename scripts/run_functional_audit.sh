#!/usr/bin/env bash
# Run from the Autofact project root with Rust, Python and Node/Playwright installed.
set -euo pipefail
mkdir -p auditoria-funcional/logs
python3 scripts/functional_cases.py
cargo test --workspace --lib > auditoria-funcional/logs/pruebas-rust.txt 2>&1
cargo run -p autofact-render --example functional_audit -- auditoria-funcional > auditoria-funcional/logs/interfaz-nativa.txt 2>&1
node scripts/audit_functional_browser.cjs > auditoria-funcional/logs/interfaz-web-completa.txt 2>&1
cargo run -p autofact-render --example parity_trace -- auditoria-funcional/core-trace > auditoria-funcional/logs/traza-core-nativa.txt 2>&1
node scripts/verify_native_web_trace.cjs auditoria-funcional/core-trace > auditoria-funcional/logs/traza-core-wasm.txt 2>&1
node scripts/verify_v08.cjs > auditoria-funcional/logs/regresion-wasm-v08.txt 2>&1
node scripts/verify_v09.cjs > auditoria-funcional/logs/regresion-wasm-v09.txt 2>&1
python3 scripts/build_functional_audit.py
# Expected exit 0 for the covered battery; future divergences or coverage changes must fail.
python3 scripts/build_functional_audit.py --check
