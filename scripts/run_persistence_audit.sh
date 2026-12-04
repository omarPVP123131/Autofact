#!/usr/bin/env bash
# Run from project root; requires Rust, Node and Playwright.
set -euo pipefail
mkdir -p auditoria-persistencia/logs
python3 scripts/persistence_cases.py
cargo test --workspace --lib > auditoria-persistencia/logs/pruebas-rust.txt 2>&1
cargo run -p autofact-render --example functional_audit -- auditoria-persistencia > auditoria-persistencia/logs/native.txt 2>&1
node scripts/audit_functional_browser.cjs auditoria-persistencia > auditoria-persistencia/logs/web.txt 2>&1
node scripts/test_browser_storage.cjs > auditoria-persistencia/logs/browser-storage.txt 2>&1
AUTOFACT_DUMP_EGL=1 AUTOFACT_AUDIT_SOURCE="$PWD/auditoria/web" AUTOFACT_AUDIT_OUTPUT="$HOME/.cache/persistence-visual-check" LIBGL_ALWAYS_SOFTWARE=1 cargo test -p autofact-render egl_headless_phase2b1_verify -- --nocapture > auditoria-persistencia/logs/egl.txt 2>&1
python3 - <<'PY'
from pathlib import Path
import json,hashlib
v=json.loads(Path('auditoria-persistencia/regresion-visual.json').read_text())
for c in v['checks']:
 p=Path.home()/'.cache/persistence-visual-check'/(c['scene']+'.ppm')
 assert hashlib.sha256(p.read_bytes()).hexdigest()==c['sha256'],c['scene']
print('Six native control scenes preserved; no HTML parity claim.')
PY
python3 scripts/build_persistence_audit.py
