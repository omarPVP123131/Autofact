#!/usr/bin/env python3
"""Narrow, enforceable action-layer boundary. Not a claim that all legacy Session is migrated."""
from pathlib import Path
import re
import sys
import tomllib
ROOT = Path(__file__).resolve().parents[2]
VIEW_SLICE = (
    'crates/autofact-render/src/desktop/construction.rs',
    'crates/autofact-render/src/desktop/belt_removal.rs',
    'crates/autofact-render/src/desktop/belt_feedback.rs',
    'crates/autofact-render/src/desktop/startup.rs',
    'crates/autofact-render/src/desktop/placement.rs',
    'crates/autofact-render/src/desktop/inspector_navigation.rs',
    'crates/autofact-render/src/desktop/inspector_collection.rs',
    'crates/autofact-render/src/desktop/machine_signal.rs',
    'crates/autofact-render/src/desktop/craft_queue.rs',
)

APPLICATION_SLICES = ('crates/autofact-render/src/action_feedback.rs', 'crates/autofact-render/src/startup_guide.rs', 'crates/autofact-render/src/placement_preview.rs', 'crates/autofact-render/src/machine_signal.rs')

def validate(root=ROOT):
    problems = []
    for name in ('autofact-core', 'autofact-net'):
        manifest = tomllib.loads((root / 'crates' / name / 'Cargo.toml').read_text())
        tables = [manifest.get('dependencies', {})]
        tables += [v.get('dependencies', {}) for v in manifest.get('target', {}).values()]
        if any(tables):
            problems.append(f'{name}: keep independent; no runtime dependencies in this contract')
        for p in (root / 'crates' / name / 'src').rglob('*.rs'):
            forbidden = r'\b(?:autofact_net|autofact_render)::' if name == 'autofact-core' else r'\b(?:autofact_core|autofact_render)::'
            if re.search(forbidden, p.read_text()):
                problems.append(f'{p.relative_to(root)}: reverse/cross dependency in independent layer')
    for name in VIEW_SLICE:
        text = (root / name).read_text()
        if re.search(r'\b(?:native_lan|autofact_net)::', text):
            problems.append(f'{name}: presentation must use the application contract, not transport')
    for name in APPLICATION_SLICES:
        if re.search(r'\b(?:native_lan|autofact_net|desktop_ui)::|std::net', (root / name).read_text()):
            problems.append(f'{name}: application observation must be independent of wire/transport/view')
    return problems

if __name__ == '__main__':
    errors = validate()
    if errors:
        print('\n'.join('FAIL: ' + e for e in errors));sys.exit(1)
    print('PASS: core/net dependency direction, belt/startup/placement view slices and application observation boundaries.')
