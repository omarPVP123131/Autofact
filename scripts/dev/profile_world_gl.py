#!/usr/bin/env python3
"""Fixed-camera world GL attribution; no OS presentation or physical FPS claim.
Builds first, then profiles six frozen cases sequentially. Keep scratch outside workspace.
"""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import subprocess as sp

ROOT=Path(__file__).resolve().parents[2]
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('output',type=Path)
p.add_argument('--diagnostic',choices=['reference','materials_off','points_off','pcf_off'],default='reference',help='TEST ONLY destructive ablation; not an optimization or visual equivalence run')
p.add_argument('--samples',type=int,default=48)
p.add_argument('--world-view',choices=['base','rotated'],default='base')
p.add_argument('--instance-mask',choices=['off','all','culled','zero'],default='off',help='Linux TEST ONLY GPU attribute prototype; zero is destructive control')
p.add_argument('--light-opportunity',action='store_true',help='Read-only TEST CPU mask opportunity audit; no rendering changes; frame timings are not A/B results')
p.add_argument('--no-queries',action='store_true',help='completed block wall-time without timer queries')
a=p.parse_args();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
assert not any(out.iterdir()),'Use an empty output directory'
assert 12<=a.samples<=600
assert a.instance_mask=='off' or (a.diagnostic=='reference' and not a.light_opportunity)
cmd=['cargo','test','--release','-p','autofact-render','gpu_gl::tests::egl_headless_phase2b1_verify','--locked','--','--exact','--nocapture']
sp.run(cmd[:cmd.index('--')]+['--no-run'],cwd=ROOT,check=True)
env=dict(os.environ,LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DUMP_EGL='1',AUTOFACT_WORLD_AUDIT=str(out),AUTOFACT_WORLD_SAMPLES=str(a.samples),AUTOFACT_RENDER_PROFILE=str(out/'cpu-stages.csv'))
for key in ['AUTOFACT_HUD_PROFILE','AUTOFACT_RENDER_PROFILE_SYNC','AUTOFACT_HUD_AUDIT','AUTOFACT_HUD_EQ_1080','AUTOFACT_R8_EQUIVALENCE','AUTOFACT_R9_HUD_EQUIVALENCE','AUTOFACT_R8_DEPTH_PREPASS','AUTOFACT_R8_PREPASS','AUTOFACT_AUDIT_SOURCE','AUTOFACT_WORLD_PROFILE']:
    env.pop(key,None)
env.pop('AUTOFACT_LIGHT_OPPORTUNITY',None)
env['AUTOFACT_INSTANCE_MASK']=a.instance_mask
env['AUTOFACT_WORLD_VIEW']=a.world_view
if a.light_opportunity:env['AUTOFACT_LIGHT_OPPORTUNITY']='1'
env['AUTOFACT_WORLD_DIAGNOSTIC']=a.diagnostic
if not a.no_queries:env['AUTOFACT_WORLD_PROFILE']=str(out/'gl-stages.csv')
with (out/'run.log').open('w')as log:sp.run(cmd,cwd=ROOT,env=env,stdout=log,stderr=sp.STDOUT,check=True)
assert 'WORLD_GL_AUDIT_PASS cases=6' in (out/'run.log').read_text(),'EGL test did not execute'

def stats(v):
    s=sorted(v);return {f'p{k}':s[(len(s)-1)*k//100]for k in [50,95,99]}
frames=list(csv.DictReader((out/'cpu.csv').open()))
blocks=list(csv.DictReader((out/'cases.csv').open()))
gl=list(csv.DictReader((out/'gl-stages.csv').open()))if not a.no_queries else []
assert len(blocks)==6 and len(frames)==6*a.samples
result={'commit':sp.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'dirty':bool(sp.check_output(['git','status','--porcelain'],cwd=ROOT)),'queries_enabled':not a.no_queries,'world_view':a.world_view,'light_opportunity_enabled':a.light_opportunity,'diagnostic_mode':a.diagnostic,'instance_mask_mode':a.instance_mask,'reference_render':a.diagnostic=='reference' and a.instance_mask in ['off','all'],'destructive_intervention':a.diagnostic!='reference' or a.instance_mask=='zero','cases':{},'source_sha256':{},'limits':['Frozen factory frames are not simulation throughput','Visible instance/light/particle counts recorded; total entities are not visible complexity','Ordered GL intervals include CPU idle and queue stalls; not isolated GPU busy time','Offscreen: no window/compositor/VSync/present measurement','Small sample p99 exploratory; queries and CPU CSV perturb execution']}
for name in ['src/gpu_gl.rs','src/gpu_world_audit.rs','src/gpu_world_profile.rs','src/gpu_world_diagnostic.rs','src/hud_profile.rs','src/light_bounds_contract.rs','src/light_opportunity_audit.rs','src/gpu_instance_light_masks.rs','shaders/mesh3d.vert.glsl','shaders/mesh3d.frag.glsl']:
    result['source_sha256'][name]=hashlib.sha256((ROOT/'crates/autofact-render'/name).read_bytes()).hexdigest()
for block in blocks:
    name=block['case'];rows=[r for r in frames if r['case']==name];assert len(rows)==a.samples
    counts={k:sorted({int(r[k])for r in rows})for k in ['instances','lights','particles','entities']}
    assert all(len(v)==1 for v in counts.values())
    stages={}
    if gl:
        ids={int(r['frame'])for r in rows};sample=[r for r in gl if int(r['frame'])in ids]
        for stage in sorted({r['stage']for r in sample}):
            rs=[r for r in sample if r['stage']==stage];assert len(rs)==a.samples,(name,stage,len(rs))
            stages[stage]={k:stats([float(r[k])for r in rs])for k in ['cpu_call_ms','gl_interval_ms']}
        assert len(stages)==8
    result['cases'][name]={'cpu_frame_ms':stats([float(r['cpu_frame_ms'])for r in rows]),'completed_block_ms':float(block['completed_block_ms']),'completed_mean_frame_ms':float(block['completed_block_ms'])/a.samples,'counts':counts,'samples':len(rows),'stages':stages,'rgba_sha256':hashlib.sha256((out/(name+'.rgba')).read_bytes()).hexdigest(),'save_sha256':hashlib.sha256((out/(name+'.map')).read_bytes()).hexdigest()}
(out/'SUMMARY.json').write_text(json.dumps(result,indent=2)+'\n')
for name,r in result['cases'].items():
    print(name,'completed mean ms',round(r['completed_mean_frame_ms'],3),r['counts'])
    for stage,d in r['stages'].items():print(' ',stage,'CPU p50',round(d['cpu_call_ms']['p50'],3),'GL interval p50',round(d['gl_interval_ms']['p50'],3))
print('WORLD_GL_PROFILE_PASS')
