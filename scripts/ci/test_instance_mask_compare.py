#!/usr/bin/env python3
"""Synthetic regressions for the GPU mask comparison gate; no GPU required."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

MODULE=Path(__file__).resolve().parents[1]/'dev'/'compare_instance_masks.py'
spec=importlib.util.spec_from_file_location('mask_compare',MODULE)
compare=importlib.util.module_from_spec(spec)
spec.loader.exec_module(compare)


class InstanceMaskComparisonTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name)
        self.ref=self.root/'reference'
        self.ref.mkdir()
        names=[f'entities{n}-{t}' for n in [96,768,6144] for t in ['day','night']]
        for mode in ['off','all','culled','zero']:
            d=self.root/mode;d.mkdir()
            (d/'renderer.txt').write_text('Synthetic test, not GPU evidence')
            summary={'instance_mask_mode':mode,'diagnostic_mode':'reference','cases':{}}
            for name in names:
                (d/f'{name}.rgba').write_bytes(bytes([1 if mode=='zero' else 0,0,0,255]))
                (d/f'{name}.map').write_bytes(b'world')
                (self.ref/f'{name}.rgba').write_bytes(bytes([0,0,0,255]))
                (self.ref/f'{name}.map').write_bytes(b'world')
                summary['cases'][name]={'counts':{'instances':[2],'lights':[2]}}
                if mode!='off':
                    kept={'all':4,'culled':2,'zero':0}[mode]
                    (d/f'{name}.mask.txt').write_text(f'TEST_ONLY mode={mode} frames=1 instances=2 slots=2 kept_pairs={kept} scene_fallbacks=0')
            (d/'SUMMARY.json').write_text(json.dumps(summary))

    def test_complete_exact_and_active_negative_control_passes(self):
        result=compare.compare(self.root,self.ref)
        self.assertTrue(all(result[k] for k in ['all_rgba_exact','culled_rgba_exact','all_saves_exact','zero_changes_every_case']))
        self.assertFalse(result['performance_accepted'])

    def test_changed_candidate_cannot_pass(self):
        (self.root/'culled'/'entities96-day.rgba').write_bytes(bytes([7,0,0,255]))
        self.assertFalse(compare.compare(self.root,self.ref)['culled_rgba_exact'])

    def test_inactive_zero_path_cannot_pass(self):
        (self.root/'zero'/'entities96-day.rgba').write_bytes(bytes([0,0,0,255]))
        self.assertFalse(compare.compare(self.root,self.ref)['zero_changes_every_case'])

    def test_all_lights_disguised_as_culling_is_rejected(self):
        p=self.root/'culled'/'entities96-day.mask.txt'
        p.write_text(p.read_text().replace('kept_pairs=2','kept_pairs=4'))
        with self.assertRaises(AssertionError):compare.compare(self.root,self.ref)


if __name__=='__main__':unittest.main()
