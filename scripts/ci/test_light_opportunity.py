#!/usr/bin/env python3
"""Synthetic validator regressions; no GPU, frozen artifact or network dependency."""
import csv
import importlib.util
from pathlib import Path
import tempfile
import unittest

MODULE = Path(__file__).resolve().parents[1]/'dev'/'summarize_light_opportunity.py'
spec = importlib.util.spec_from_file_location('light_summary', MODULE)
summary = importlib.util.module_from_spec(spec)
spec.loader.exec_module(summary)


def write_rows(path, data):
    with path.open('w', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=list(data[0]))
        writer.writeheader()
        writer.writerows(data)


class LightSummaryTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        base = Path(self.temp.name)
        self.ref = base/'reference'
        self.runs = [base/'run1', base/'run2']
        names = [f'entities{n}-{t}' for n in [96, 768, 6144] for t in ['day', 'night']]
        for root in [self.ref]+self.runs:
            root.mkdir()
            cases, meshes, cpu = [], [], []
            for name in names:
                for ext in ['rgba', 'map']:
                    (root/f'{name}.{ext}').write_bytes(b'reference fixture')
                cases.append(dict(case=name, opaque_instances=2, lights=2, instance_pairs=4,
                                  instance_kept_pairs=2, draw_kept_pairs=4, index_pairs=4,
                                  index_instance_kept_pairs=2, index_draw_kept_pairs=4,
                                  zero_instance_masks=0, mesh_draws=1, zero_draw_masks=0,
                                  bounds_fallbacks=0, instance_mask_bytes=8))
                meshes.append(dict(case=name, mesh=0, instances=2, indices_per_instance=1,
                                   instance_kept_pairs=2, draw_kept_pairs=4, draw_mask=3))
                cpu.extend(dict(case=name, sample=i, mask_ms=0.1) for i in range(128))
            write_rows(root/'light-opportunity-cases.csv', cases)
            write_rows(root/'light-opportunity-meshes.csv', meshes)
            write_rows(root/'light-opportunity-cpu.csv', cpu)

    def test_accepts_complete_repeated_exact_corpus(self):
        result = summary.summarize(self.ref, self.runs)
        self.assertEqual(len(result['runs']), 2)
        self.assertTrue(result['no_fps_claim'])
        case = result['runs'][0]['cases']['entities96-day']
        self.assertEqual(case['instance_pair_rejection_pct'], 50)
        self.assertEqual(case['draw_pair_rejection_pct'], 0)
        self.assertEqual(case['instance_savings_lost_by_draw_union_pct'], 100)

    def rejected(self):
        with self.assertRaises(AssertionError):
            summary.summarize(self.ref, self.runs)

    def test_rejects_changed_rgba(self):
        (self.runs[1]/'entities96-day.rgba').write_bytes(b'changed')
        self.rejected()

    def test_rejects_missing_or_duplicate_cpu_sample(self):
        p = self.runs[1]/'light-opportunity-cpu.csv'
        data = summary.rows(p)
        write_rows(p, data[:-1])
        self.rejected()
        write_rows(p, data[:-1]+[data[-2]])
        self.rejected()

    def test_rejects_divergent_geometric_counts(self):
        p = self.runs[1]/'light-opportunity-cases.csv'
        data = summary.rows(p)
        data[0]['instance_kept_pairs'] = '1'
        write_rows(p, data)
        self.rejected()


if __name__ == '__main__':
    unittest.main()
