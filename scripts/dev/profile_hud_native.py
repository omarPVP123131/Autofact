#!/usr/bin/env python3
"""Real X11 modal ABBA, CPU wall-time incl. present; no GL queries or glFinish.
Requires an isolated Xvfb display and built binary. Not physical GPU/FPS certification.
"""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts/tests'))
from native_pilot import Pilot
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('binary',type=Path);p.add_argument('output',type=Path)
p.add_argument('--seconds',type=float,default=16)
a=p.parse_args();binary=a.binary.resolve();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
assert not any(out.iterdir()),'Use an empty output directory'
assert a.seconds>=10

def stats(values):
    s=sorted(values);return {f'p{k}':s[(len(s)-1)*k//100] for k in [50,95,99]}

results={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'limits':['CPU clocked calls with presentation wait; no GPU busy-time claim','X11/Mesa software not physical hardware; p99 exploratory','Fixed small nonproducing fixture; not a production factory FPS claim','No GL queries or serialized glFinish; render CSV and read-only QA still perturb runtime'],'cases':{}}
for case in ['ref-A','opt-A','opt-B','ref-B']:
    dest=out/case;dest.mkdir()
    with tempfile.TemporaryDirectory(prefix='autofact-native-hud-') as tmp:
        t=Path(tmp);qa=t/'qa';data=t/'data'
        env=dict(os.environ,LIBGL_ALWAYS_SOFTWARE='1',LC_ALL='C.UTF-8',AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa),AUTOFACT_RENDER_PROFILE=str(dest/'stages.csv'),AUTOFACT_HUD_BLUR_REFERENCE='1' if case.startswith('ref') else '0')
        for key in ['AUTOFACT_HUD_PROFILE','AUTOFACT_RENDER_PROFILE_SYNC']:
            env.pop(key,None)
        fixture=t/'fixture.map'
        fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto ore 0 0 0 8 0\nSMELTER2 9 4 E auto ore 0 0 0 0 0\nLAB 4 9 E 0 0 1\nBACKPACK 0 24 0 8 0 0 0 0 0\n')
        imported=sp.run([str(binary),'--import-legacy',str(fixture)],env=env,cwd=t,capture_output=True,text=True)
        assert imported.returncode==0,(imported.stdout,imported.stderr)
        pilot=Pilot(qa,env)
        with (dest/'game.log').open('w') as log:
            proc=sp.Popen([str(binary)],env=env,cwd=t,stdout=log,stderr=log)
            try:
                pilot.wait(lambda s:s['screen']=='Start',timeout=60);pilot.focus();pilot.point(1090,800)
                pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused'])
                cases={}
                for modal in ['playing','inventory','settings']:
                    if modal=='inventory':pilot.key('i')
                    elif modal=='settings':pilot.key('Escape');pilot.click('System');pilot.click('Settings')
                    pilot.move(500,700);time.sleep(4)
                    first=pilot.state();start=len((dest/'stages.csv').read_text().splitlines())-1
                    time.sleep(a.seconds)
                    end=len((dest/'stages.csv').read_text().splitlines())-1;last=pilot.state()
                    rows=list(csv.DictReader((dest/'stages.csv').open()))[start:end]
                    assert rows and all(r['paused']=='1' and r['width']=='1100' and r['height']=='820' for r in rows)
                    assert first['world_signature']==last['world_signature'] and first['camera']==last['camera']
                    stages={k:stats([float(r[k]) for r in rows]) for k in rows[0] if k.endswith('_ms')}
                    stages['frame_total_ms']=stats([sum(float(v) for k,v in r.items() if k.endswith('_ms')) for r in rows])
                    cases[modal]={'row_start':start,'row_end':end,'rows':len(rows),'initial':first,'finish':last,'stages':stages}
                    pilot.shot(dest/(modal+'.png'))
                pilot.key('Escape');pilot.click('System');pilot.exit_click('Lifecycle(RequestExit)',proc)
                if proc.poll() is None:
                    pilot.wait(lambda s:any(h['action']=='Lifecycle(DiscardExit)' for h in s['hits']))
                    pilot.exit_click('Lifecycle(DiscardExit)',proc)
                assert proc.wait(timeout=20)==0
                assert 'Renderer: OpenGL 3.3' in (dest/'game.log').read_text(), 'CPU fallback is not a valid GL comparison'
                results['cases'][case]=cases
                (out/'comparison.json').write_text(json.dumps(results,ensure_ascii=False,indent=2)+'\n')
                print(case,{k:v['stages']['frame_total_ms'] for k,v in cases.items()},flush=True)
            finally:
                if proc.poll() is None:proc.terminate();proc.wait(timeout=20)
for modal in ['playing','inventory','settings']:
    states=[c[modal]['initial'] for c in results['cases'].values()]
    assert len({s['world_signature'] for s in states})==1,'Different factories across runs'
    assert len({s['camera'] for s in states})==1,'Different cameras across runs'
print('NATIVE_HUD_ABBA_PASS')
