#!/usr/bin/env python3
"""Validate repeated read-only mask audits against frozen reference bytes.
Counts are geometric proxies, never measured GPU work or a speedup prediction.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path


def rows(path):
    with path.open() as f:
        return list(csv.DictReader(f))


def stats(values):
    s = sorted(values)
    assert len(s) == 128, 'Expected exactly 128 CPU samples per case'
    return {f'p{k}': s[(len(s)-1)*k//100] for k in [50, 95, 99]}


def summarize(reference, runs):
    expected_names = {f'entities{n}-{t}' for n in [96, 768, 6144] for t in ['day', 'night']}
    result = {'rendering_changed': False, 'no_fps_claim': True, 'runs': [], 'limits': [
        'Geometric opaque instance-light pairs, not fragments, GPU time or gain',
        'Index weights ignore projected area, occlusion, material early returns and overdraw',
        'CPU benchmark includes bounds, tests, mask append and draw OR; caches layout/envelopes',
        'CPU excludes scene parsing/cache construction, uploads, shaders, branching and presentation',
        '128 back-to-back samples; CPU cost is specific to this sandbox, not physical-PC certification',
        'RGBA equality confirms read-only audit, not correctness of a shader using the unused masks',
        'No A/B candidate, no ABBA/native validation, no production activation']}
    original = None
    for root in runs:
        cases = rows(root/'light-opportunity-cases.csv')
        assert len(cases) == 6 and {r['case'] for r in cases} == expected_names
        mesh = rows(root/'light-opportunity-meshes.csv')
        cpu = rows(root/'light-opportunity-cpu.csv')
        assert len(cpu) == 6*128
        if original is None:
            original = cases
        assert cases == original, 'Geometric counts differ across repeats'
        item = {'path': str(root), 'cases': {}}
        for r in cases:
            name = r['case']
            n = {k: int(v) for k, v in r.items() if k != 'case'}
            assert all(v >= 0 for v in n.values())
            assert 0 <= n['instance_kept_pairs'] <= n['draw_kept_pairs'] <= n['instance_pairs']
            assert n['instance_pairs'] == n['opaque_instances']*n['lights']
            assert n['bounds_fallbacks'] == 0, 'Frozen corpus unexpectedly fell back'
            ms = [m for m in mesh if m['case'] == name]
            assert len(ms) == n['mesh_draws'] and len({m['mesh'] for m in ms}) == len(ms)
            for key in ['instance_kept_pairs', 'draw_kept_pairs']:
                assert sum(int(m[key]) for m in ms) == n[key]
            assert sum(int(m['instances']) for m in ms) == n['opaque_instances']
            assert sum(int(m['draw_mask']) == 0 for m in ms) == n['zero_draw_masks']
            for key, value in [('index_pairs', n['lights']*sum(int(m['indices_per_instance'])*int(m['instances']) for m in ms)),
                               ('index_instance_kept_pairs', sum(int(m['indices_per_instance'])*int(m['instance_kept_pairs']) for m in ms)),
                               ('index_draw_kept_pairs', sum(int(m['indices_per_instance'])*int(m['draw_kept_pairs']) for m in ms))]:
                assert n[key] == value
            for m in ms:
                assert int(m['draw_kept_pairs']) == int(m['draw_mask']).bit_count()*int(m['instances'])
            samples = [c for c in cpu if c['case'] == name]
            assert {int(c['sample']) for c in samples} == set(range(128))
            counts = dict(n)
            counts['instance_pair_rejection_pct'] = 100*(1-n['instance_kept_pairs']/n['instance_pairs'])
            counts['draw_pair_rejection_pct'] = 100*(1-n['draw_kept_pairs']/n['instance_pairs'])
            savings = n['instance_pairs']-n['instance_kept_pairs']
            counts['instance_savings_lost_by_draw_union_pct'] = 100*(n['draw_kept_pairs']-n['instance_kept_pairs'])/savings if savings else 0
            counts['cpu_mask_ms'] = stats([float(c['mask_ms']) for c in samples])
            for ext in ['rgba', 'map']:
                data = (root/f'{name}.{ext}').read_bytes()
                assert data == (reference/f'{name}.{ext}').read_bytes(), f'{name}.{ext} differs'
                counts[f'{ext}_sha256'] = hashlib.sha256(data).hexdigest()
            item['cases'][name] = counts
        result['runs'].append(item)
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--reference', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('runs', nargs='+', type=Path)
    a = p.parse_args()
    assert len(a.runs) >= 2, 'Need at least two independent sequential executions'
    result = summarize(a.reference, a.runs)
    a.output.parent.mkdir(parents=True, exist_ok=True)
    a.output.write_text(json.dumps(result, indent=2)+'\n')
    print('LIGHT_OPPORTUNITY_SUMMARY_PASS runs=', len(a.runs))
    for name, case in result['runs'][0]['cases'].items():
        print(name, 'instance/drop %', round(case['instance_pair_rejection_pct'], 2),
              'draw/drop %', round(case['draw_pair_rejection_pct'], 2),
              'lost %', round(case['instance_savings_lost_by_draw_union_pct'], 2),
              'p50 ms', [r['cases'][name]['cpu_mask_ms']['p50'] for r in result['runs']])


if __name__ == '__main__':
    main()
