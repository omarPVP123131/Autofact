#!/usr/bin/env python3
"""Real X11 world/present attribution using the frozen maps from profile_world_gl.py.
No modals, no GL completion waits; optional asynchronous queries. Uses only OS input.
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
import zlib

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts/tests'))
from native_pilot import Pilot
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('binary',type=Path);p.add_argument('fixtures',type=Path);p.add_argument('output',type=Path)
p.add_argument('--seconds',type=float,default=16);p.add_argument('--queries',action='store_true')
a=p.parse_args();binary=a.binary.resolve();fixtures=a.fixtures.resolve();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
assert not any(out.iterdir()) and a.seconds>=10
result={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'queries_enabled':a.queries,'cases':{},'limits':['X11/Mesa software, not physical GPU or FPS certification','Frozen factory, no simulation throughput claim','Native 1100x820/default camera differs from EGL 1280x720/zoom .59092224; do not merge timings','CPU stage CSV and QA remain enabled; p99 exploratory; present_ms is swap call wait, not scanout']}
def save_payload(path):
    raw=path.read_bytes();header,rest=raw.split(b'\n',1);f=header.split();end=b'\n# AUTOFACT_NATIVE_END\n'
    assert f[:3]==[b'#',b'AUTOFACT_NATIVE_INTEGRITY',b'1'] and rest.endswith(end)
    payload=rest[:-len(end)];assert int(f[3])==len(payload) and int(f[4],16)==zlib.crc32(payload)
    return payload

def observation(state):
    return {k:state[k] for k in ['frame','screen','paused','entities','camera','physical_viewport']}|{'world_signature_sha256':hashlib.sha256(state['world_signature'].encode()).hexdigest()}

def stats(v):
    s=sorted(v);return {f'p{k}':s[(len(s)-1)*k//100]for k in [50,95,99]}
for entities in [96,768,6144]:
    dest=out/str(entities);dest.mkdir();source=fixtures/f'entities{entities}-day.map';assert source.is_file()
    with tempfile.TemporaryDirectory(prefix='autofact-world-native-')as tmp:
        t=Path(tmp);data=t/'data';qa=t/'qa';env=dict(os.environ,LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa),AUTOFACT_RENDER_PROFILE=str(dest/'cpu-stages.csv'))
        for key in ['AUTOFACT_RENDER_PROFILE_SYNC','AUTOFACT_HUD_PROFILE','AUTOFACT_WORLD_PROFILE','AUTOFACT_R8_DEPTH_PREPASS','AUTOFACT_R8_PREPASS','AUTOFACT_AUDIT_SOURCE','AUTOFACT_HUD_AUDIT','AUTOFACT_WORLD_AUDIT','AUTOFACT_R8_EQUIVALENCE','AUTOFACT_R9_HUD_EQUIVALENCE']:env.pop(key,None)
        if a.queries:env['AUTOFACT_WORLD_PROFILE']=str(dest/'gl-stages.csv')
        imported=sp.run([str(binary),'--import-legacy',str(source)],env=env,cwd=t,capture_output=True,text=True);assert imported.returncode==0,(imported.stdout,imported.stderr)
        pilot=Pilot(qa,env)
        with (dest/'game.log').open('w')as log:
            proc=sp.Popen([str(binary)],env=env,cwd=t,stdout=log,stderr=log)
            try:
                pilot.wait(lambda s:s['screen']=='Start',timeout=60);pilot.focus();pilot.point(1090,800)
                pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused'])
                # Reload once already paused: remove simulation changes during startup/input latency.
                pilot.key('F9');pilot.wait(lambda s:s['paused']);pilot.key('F5')
                actual=save_payload(data/'autofact.map')
                if actual!=source.read_bytes():
                    (dest/'expected.map').write_bytes(source.read_bytes());(dest/'after-reload.map').write_bytes(actual)
                    (dest/'qa-after-reload.json').write_text(json.dumps(pilot.state(),ensure_ascii=False,indent=2))
                assert actual==source.read_bytes(),'Factory must exactly match canonical EGL fixture after paused reload'
                for light in ['day','night']:
                    solar=pilot.key('l');assert ('Sol Fijo' if light=='day' else 'Noche Fija') in solar['status']
                    pilot.move(500,700);time.sleep(4)
                    initial=pilot.state();start=len((dest/'cpu-stages.csv').read_text().splitlines())-1
                    time.sleep(a.seconds)
                    end=len((dest/'cpu-stages.csv').read_text().splitlines())-1;finish=pilot.state()
                    rows=list(csv.DictReader((dest/'cpu-stages.csv').open()))[start:end]
                    assert rows and all(r['paused']=='1' and r['width']=='1100' and r['height']=='820' for r in rows)
                    assert initial['world_signature']==finish['world_signature'] and initial['camera']==finish['camera']
                    stages={k:stats([float(r[k])for r in rows])for k in rows[0]if k.endswith('_ms')}
                    stages['frame_total_ms']=stats([sum(float(v)for k,v in r.items()if k.endswith('_ms'))for r in rows])
                    result['cases'][f'{entities}-{light}']={'rows':len(rows),'row_start':start,'row_end':end,'initial':observation(initial),'finish':observation(finish),'stages':stages,'source_sha256':hashlib.sha256(source.read_bytes()).hexdigest(),'exact_reloaded_save':True}
                    pilot.shot(dest/(light+'.png'))
                pilot.key('F5');assert save_payload(data/'autofact.map')==source.read_bytes()
                pilot.click('System');pilot.exit_click('Lifecycle(RequestExit)',proc)
                assert proc.wait(timeout=20)==0
                assert 'Renderer: OpenGL 3.3' in (dest/'game.log').read_text(),'CPU fallback invalidates GL measurement'
                (out/'SUMMARY.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
                print(entities,{light:result['cases'][f'{entities}-{light}']['stages']['frame_total_ms']for light in ['day','night']},flush=True)
            finally:
                if proc.poll()is None:proc.terminate();proc.wait(timeout=20)
print('WORLD_NATIVE_SIX_CASES_EXIT_ZERO_PASS')
