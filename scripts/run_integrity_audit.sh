#!/usr/bin/env bash
# From project root. Requires Rust, Node/Playwright, and prior baseline evidence.
set -euo pipefail
mkdir -p auditoria-integridad/logs
rm -f auditoria-integridad/web-export.map auditoria-integridad/roundtrip-ok.txt
cargo test --workspace --lib > auditoria-integridad/logs/pruebas-rust.txt 2>&1
cargo run -p autofact-render --example integrity_audit -- auditoria-integridad --seed > auditoria-integridad/logs/seed.txt 2>&1
python3 scripts/integrity_cases.py
cargo run -p autofact-render --example integrity_audit -- auditoria-integridad > auditoria-integridad/logs/native.txt 2>&1
node scripts/audit_integrity_browser.cjs > auditoria-integridad/logs/web.txt 2>&1
cargo run -p autofact-render --example integrity_audit -- auditoria-integridad >> auditoria-integridad/logs/native.txt 2>&1
cargo build --release -p autofact-game > auditoria-integridad/logs/release.txt 2>&1
cargo check -p autofact-web --target wasm32-unknown-unknown > auditoria-integridad/logs/wasm.txt 2>&1
python3 scripts/build_integrity_audit.py
node scripts/test_integrity_report.cjs
