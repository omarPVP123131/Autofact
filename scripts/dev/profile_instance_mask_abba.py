#!/usr/bin/env python3
"""Sequential A/B/B/A with full mask CPU+upload cost; no GL timing queries.
Preregistered screening only: not production acceptance or physical FPS proof.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import time

ROOT=Path(__file__).resolve().parents[2]
ORDER=[('A1','off'),('B1','culled'),('B2','culled'),('A2','off')]
PROTOTYPE_COMMIT='0bc0e3bf770a0e4ca0b8e4dddd8914de1b21600a'
SCREEN={'minimum_mean_reduction_pct':2.0,'max_abs_drift_pct':5.0,
        'both_individual_pairs_must_improve':True,'all_six_cases_must_pass':True}


def evaluate(summaries):
    names={f'entities{n}-{t}' for n in [96,768,6144] for t in ['day','night']}
    assert set(summaries)=={x[0] for x in ORDER}
    sources=summaries['A1']['source_sha256']
    for label,mode in ORDER:
        s=summaries[label]
        assert set(s['cases'])==names
        assert s['instance_mask_mode']==mode and s['world_view']=='base'
        assert not s['queries_enabled'] and not s['light_opportunity_enabled']
        assert s['diagnostic_mode']=='reference' and s['source_sha256']==sources
    result={'screen':SCREEN,'cases':{},'eligible_for_native_screen':True,
            'performance_accepted':False,'runtime_activation':False,'limits':[
                'Software EGL; completed blocks include queue drain at boundaries, not GPU busy time',
                'Full candidate path: parsing/bounds/masks/buffer streaming/attribute binding/shader branch',
                'One ABBA, 48 frames per case/run; not statistical confidence or physical hardware proof',
                'No new per-frame waits, no temporal GL queries; CPU CSV instrumentation remains enabled',
                'Native presentation and more states/fallback validation required before activation']}
    for name in sorted(names):
        cases={label:s['cases'][name] for label,s in summaries.items()}
        a=cases['A1']
        for c in cases.values():
            assert c['samples']==48 and c['counts']==a['counts']
            assert c['rgba_sha256']==a['rgba_sha256'] and c['save_sha256']==a['save_sha256']
        ms={k:c['completed_mean_frame_ms'] for k,c in cases.items()}
        assert all(v>0 for v in ms.values())
        change=lambda x,y:100*(ms[x]/ms[y]-1)
        pair=[change('B1','A1'),change('B2','A2')]
        mean=100*((ms['B1']+ms['B2'])/(ms['A1']+ms['A2'])-1)
        drift={'reference':change('A2','A1'),'candidate':change('B2','B1')}
        passed=(mean<=-SCREEN['minimum_mean_reduction_pct'] and all(p<0 for p in pair)
                and all(abs(v)<=SCREEN['max_abs_drift_pct'] for v in drift.values()))
        result['cases'][name]={'completed_mean_ms':ms,'pair_change_pct':pair,'pair_mean_change_pct':mean,
                               'drift_pct':drift,'screen_pass':passed,'rgba_sha256':a['rgba_sha256'],
                               'save_sha256':a['save_sha256'],'counts':a['counts']}
        result['eligible_for_native_screen'] &= passed
    result['decision']='ELIGIBLE_FOR_NATIVE_SCREEN_ONLY' if result['eligible_for_native_screen'] else 'NOT_ACCEPTED_INCONSISTENT_OR_INSUFFICIENT_SCREEN'
    return result


def build_environment(out):
    # Never share revision-dependent Cargo artifacts with a red-control checkout.
    return dict(os.environ, CARGO_TARGET_DIR=str(out/'cargo-target'))


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('output',type=Path)
    p.add_argument('--source-root',type=Path,required=True,help='Clean historical checkout of '+PROTOTYPE_COMMIT+'; prototype retired from current render')
    a=p.parse_args();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
    assert not any(out.iterdir()),'Use empty external evidence directory'
    source=a.source_root.resolve()
    assert sp.check_output(['git','rev-parse','HEAD'],cwd=source,text=True).strip()==PROTOTYPE_COMMIT
    assert not sp.check_output(['git','status','--porcelain'],cwd=source), 'Historical source must be clean'
    assert (source/'crates/autofact-render/src/gpu_instance_light_masks.rs').is_file()
    plan={'order':ORDER,'samples':48,'queries':False,'screen':SCREEN,
          'commit':sp.check_output(['git','rev-parse','HEAD'],cwd=source,text=True).strip(),
          'dirty':bool(sp.check_output(['git','status','--porcelain'],cwd=source)),
          'started_unix':time.time()}
    (out/'PLAN.json').write_text(json.dumps(plan,indent=2)+'\n')
    summaries={}
    for label,mode in ORDER:
        print('START',label,mode,flush=True)
        sp.run([sys.executable,str(source/'scripts/dev/profile_world_gl.py'),str(out/label),
                '--samples','48','--no-queries','--instance-mask',mode],cwd=source,env=build_environment(out),check=True)
        summaries[label]=json.loads((out/label/'SUMMARY.json').read_text())
        print('DONE',label,flush=True)
    # Independently check actual bytes, not just the summary hashes.
    for file in (out/'A1').iterdir():
        if file.suffix in ['.rgba','.map']:
            original=file.read_bytes()
            for label,_ in ORDER:assert (out/label/file.name).read_bytes()==original
    result=evaluate(summaries);result['plan']=plan;result['ended_unix']=time.time()
    result['runner_sha256']=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    (out/'COMPARISON.json').write_text(json.dumps(result,indent=2)+'\n')
    for name,c in result['cases'].items():print(name,'mean %',round(c['pair_mean_change_pct'],3),'pairs',c['pair_change_pct'],'drift',c['drift_pct'],flush=True)
    print('ABBA_EXACT_RGBA_SAVES_PASS',result['decision'],flush=True)


if __name__=='__main__':main()
