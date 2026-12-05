#!/usr/bin/env python3
"""Exact GPU test comparison, including all-bits transport and destructive zero control.
This is an equivalence gate, never a performance acceptance or physical GPU claim.
"""
import argparse
import hashlib
import json
from pathlib import Path


def compare(root, reference):
    modes = ['off', 'all', 'culled', 'zero']
    summaries = {m: json.loads((root/m/'SUMMARY.json').read_text()) for m in modes}
    names = {f'entities{n}-{t}' for n in [96, 768, 6144] for t in ['day', 'night']}
    for mode, summary in summaries.items():
        assert set(summary['cases']) == names
        assert summary['instance_mask_mode'] == mode
        assert summary['diagnostic_mode'] == 'reference'
    result = {'cases': {}, 'all_rgba_exact': True, 'culled_rgba_exact': True,
              'all_saves_exact': True, 'zero_changes_every_case': True,
              'test_only': True, 'performance_accepted': False,
              'renderer': (root/'culled'/'renderer.txt').read_text(),
              'limits': ['Only frozen scenes and recorded camera state',
                         'llvmpipe is not physical GPU certification',
                         'No ABBA/native presentation validation',
                         'Zero control deliberately changes lighting; never a candidate']}
    for name in sorted(names):
        data = {m: (root/m/f'{name}.rgba').read_bytes() for m in modes}
        assert all(len(x) == len(data['off']) for x in data.values())
        assert len(data['off']) % 4 == 0
        assert data['off'] == (reference/f'{name}.rgba').read_bytes(), name+' baseline drift'
        detail = {'rgba_sha256': {m: hashlib.sha256(x).hexdigest() for m, x in data.items()}}
        result['all_rgba_exact'] &= data['all'] == data['off']
        result['culled_rgba_exact'] &= data['culled'] == data['off']
        detail['zero_changed_pixels'] = sum(data['zero'][i:i+4] != data['off'][i:i+4] for i in range(0, len(data['off']), 4))
        result['zero_changes_every_case'] &= detail['zero_changed_pixels'] > 0
        base_map = (reference/f'{name}.map').read_bytes()
        for mode in modes:
            result['all_saves_exact'] &= (root/mode/f'{name}.map').read_bytes() == base_map
            assert summaries[mode]['cases'][name]['counts'] == summaries['off']['cases'][name]['counts']
            if mode != 'off':
                text = (root/mode/f'{name}.mask.txt').read_text()
                fields = dict(word.split('=', 1) for word in text.split() if '=' in word)
                assert fields['mode'] == mode and int(fields['frames']) > 0
                assert int(fields['scene_fallbacks']) == 0
                detail[mode] = fields
        total = int(detail['all']['instances'])*int(detail['all']['slots'])
        assert int(detail['all']['kept_pairs']) == total
        assert 0 < int(detail['culled']['kept_pairs']) < total, 'Must exercise actual culling'
        assert int(detail['zero']['kept_pairs']) == 0
        result['cases'][name] = detail
    return result


def compare_rotated(root):
    base=json.loads((root/'off'/'SUMMARY.json').read_text())
    candidate=json.loads((root/'culled'/'SUMMARY.json').read_text())
    assert base['world_view']==candidate['world_view']=='rotated'
    assert base['instance_mask_mode']=='off' and candidate['instance_mask_mode']=='culled'
    names={f'entities{n}-{t}' for n in [96,768,6144] for t in ['day','night']}
    assert set(base['cases'])==set(candidate['cases'])==names
    result={}
    for name in sorted(names):
        assert base['cases'][name]['counts']==candidate['cases'][name]['counts']
        result[name]={}
        for ext in ['rgba','map']:
            a=(root/'off'/f'{name}.{ext}').read_bytes()
            b=(root/'culled'/f'{name}.{ext}').read_bytes()
            assert a==b, name+' rotated '+ext+' differs'
            result[name][ext+'_sha256']=hashlib.sha256(a).hexdigest()
        fields=dict(w.split('=',1) for w in (root/'culled'/f'{name}.mask.txt').read_text().split() if '='in w)
        assert fields['mode']=='culled' and int(fields['frames'])>0 and int(fields['scene_fallbacks'])==0
        assert 0<int(fields['kept_pairs'])<int(fields['instances'])*int(fields['slots'])
        result[name]['mask']=fields
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    p.add_argument('--reference', type=Path, required=True)
    p.add_argument('--rotated', type=Path)
    p.add_argument('--output', type=Path, required=True)
    a = p.parse_args()
    result = compare(a.root, a.reference)
    if a.rotated: result['rotated_six_cases_exact'] = compare_rotated(a.rotated)
    a.output.parent.mkdir(parents=True, exist_ok=True)
    a.output.write_text(json.dumps(result, indent=2)+'\n')
    for key in ['all_rgba_exact', 'culled_rgba_exact', 'all_saves_exact', 'zero_changes_every_case']:
        assert result[key], 'GPU comparison failed: '+key
    print('INSTANCE_MASK_EQUIVALENCE_PASS cases=6; zero control active; NOT performance acceptance')


if __name__ == '__main__':
    main()
