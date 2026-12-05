#!/usr/bin/env python3
"""Alternating real-window throughput samples. Not a GPU hardware benchmark.
Render throughput observed from read-only QA frame counters, while paused, fixed day,
same viewport/camera/UI/entity count. Warmup and startup excluded. No compilation
or other test must run concurrently. This does not prove zero regression on all PCs.
"""
from pathlib import Path
import os,sys,json,time,tempfile,subprocess as sp,hashlib,statistics
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests"))
from native_pilot import Pilot
BEFORE=Path(sys.argv[1]).resolve();AFTER=Path(sys.argv[2]).resolve();OUT=Path(sys.argv[3]).resolve();OUT.mkdir(parents=True,exist_ok=True)
LIVE=os.environ.get("AUTOFACT_BENCH_LIVE")=="1"
MEASURE=float(os.environ.get("AUTOFACT_BENCH_SECONDS","8"));assert MEASURE>=8
rows=[]
for name in ['before','after','after','before','before','after']:
 binary=BEFORE if name=='before' else AFTER
 with tempfile.TemporaryDirectory(prefix='autofact-bench-')as tmp:
  t=Path(tmp);env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR=str(t/'data'),AUTOFACT_QA_DIR=str(t/'qa'));pilot=Pilot(t/'qa',env)
  with (OUT/(str(len(rows))+'-'+name+'.log')).open('w')as log:
   p=sp.Popen([str(binary)],cwd=t,env=env,stdout=log,stderr=log)
   try:
    pilot.wait(lambda s:s['screen']=='Start',timeout=45);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.click('Lifecycle(Demo)');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused']);pilot.click('Focus');pilot.key('L');pilot.move(500,700);
    if LIVE:pilot.key('space')
    time.sleep(3)
    initial=pilot.state();start=time.monotonic();samples=[(start,initial['frame'])]
    while time.monotonic()-start<MEASURE:
     time.sleep(.1);s=pilot.state();samples.append((time.monotonic(),s['frame']))
    finish=pilot.state();fps=(samples[-1][1]-samples[0][1])/(samples[-1][0]-samples[0][0]);assert (LIVE or initial['world_signature']==finish['world_signature']);assert finish['paused']!=LIVE
    rows.append({'build':name,'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'observed_frames_per_second':fps,'camera':initial['camera'],'physical_viewport':initial['physical_viewport'],'entities':initial['entities'],'world_signature':initial['world_signature'],'world_signature_end':finish['world_signature'],'running':LIVE,'elapsed_seconds':samples[-1][0]-samples[0][0],'samples':samples})
    print(name,round(fps,2),flush=True)
   finally:p.terminate();p.wait(timeout=15)
assert len({(r['camera'],tuple(r['physical_viewport']),r['entities'])for r in rows})==1
medians={name:statistics.median(r['observed_frames_per_second']for r in rows if r['build']==name)for name in ['before','after']}
result={'method':('Running'if LIVE else'Paused')+f' fixed-day demo; 6 alternating real-window Mesa llvmpipe samples, 3s warmup + {MEASURE}s measured; same camera/viewport/entity count, Basic QA bridge enabled in both builds; optional detailed motion telemetry disabled. No GPU timings.','medians_observed_fps':medians,'relative_median_percent':(medians['after']/medians['before']-1)*100,'runs':rows,'limits':['not GPU timer-query or latency percentile measurement','not physical GPU/Windows or a guarantee of zero regressions','demo only; readiness/effects differ intentionally; worlds not byte-identical between startups; running samples exercise motion caches, paused samples do not']}
(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(medians)
