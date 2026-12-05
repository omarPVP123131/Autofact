#!/usr/bin/env python3
"""Synthetic screening tests; no GPU, network or benchmark run required."""
import importlib.util
from pathlib import Path
import unittest

MODULE=Path(__file__).resolve().parents[1]/'dev'/'profile_instance_mask_abba.py'
spec=importlib.util.spec_from_file_location('mask_abba',MODULE)
abba=importlib.util.module_from_spec(spec)
spec.loader.exec_module(abba)


def corpus():
    output={}
    for label,mode in abba.ORDER:
        cases={}
        for n in [96,768,6144]:
            for t in ['day','night']:
                cases[f'entities{n}-{t}']={'samples':48,'counts':{'instances':[2],'lights':[2]},
                    'rgba_sha256':'synthetic-rgba','save_sha256':'synthetic-map',
                    'completed_mean_frame_ms':100.0 if mode=='off' else 80.0}
        output[label]={'instance_mask_mode':mode,'world_view':'base','queries_enabled':False,
            'light_opportunity_enabled':False,'diagnostic_mode':'reference',
            'source_sha256':{'shader':'synthetic-source'},'cases':cases}
    return output


class MaskAbbaTests(unittest.TestCase):
    def test_historical_build_artifacts_are_isolated_from_shared_target(self):
        env=abba.build_environment(Path('/var/tmp/synthetic-abba'))
        self.assertEqual(env['CARGO_TARGET_DIR'],'/var/tmp/synthetic-abba/cargo-target')

    def test_consistent_reduction_only_qualifies_for_native_screen(self):
        result=abba.evaluate(corpus())
        self.assertTrue(result['eligible_for_native_screen'])
        self.assertFalse(result['performance_accepted'])
        self.assertFalse(result['runtime_activation'])

    def test_one_case_with_reversed_pair_blocks_whole_screen(self):
        data=corpus()
        data['B1']['cases']['entities96-day']['completed_mean_frame_ms']=101
        self.assertFalse(abba.evaluate(data)['eligible_for_native_screen'])

    def test_reference_drift_blocks_even_large_mean_reduction(self):
        data=corpus()
        data['A2']['cases']['entities96-day']['completed_mean_frame_ms']=106
        self.assertFalse(abba.evaluate(data)['eligible_for_native_screen'])

    def test_tiny_reduction_is_not_qualified(self):
        data=corpus()
        for label in ['B1','B2']:
            for case in data[label]['cases'].values():case['completed_mean_frame_ms']=99
        self.assertFalse(abba.evaluate(data)['eligible_for_native_screen'])

    def test_queries_or_source_changes_are_not_comparable(self):
        data=corpus();data['B2']['queries_enabled']=True
        with self.assertRaises(AssertionError):abba.evaluate(data)
        data=corpus();data['B2']['source_sha256']['shader']='changed'
        with self.assertRaises(AssertionError):abba.evaluate(data)

    def test_changed_pixels_or_wrong_sample_count_are_failures(self):
        data=corpus();data['B2']['cases']['entities96-day']['rgba_sha256']='changed'
        with self.assertRaises(AssertionError):abba.evaluate(data)
        data=corpus();data['A1']['cases']['entities96-day']['samples']=0
        with self.assertRaises(AssertionError):abba.evaluate(data)


if __name__=='__main__':unittest.main()
