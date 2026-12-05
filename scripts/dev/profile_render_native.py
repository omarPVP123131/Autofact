#!/usr/bin/env python3
"""Real running native demo. Opt-in CPU-submit and serialized glFinish diagnostics.
No compilation or other pilots may run concurrently. This is NOT GPU timer-query
profiling and serialized mode deliberately changes pipeline overlap.
"""
from pathlib import Path
import csv,hashlib,io,json,os,statistics,subprocess as sp,sys,tempfile,time
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests"))
from native_pilot import Pilot
binary=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();out.mkdir(parents=True,exist_ok=True);assert not any(out.iterdir())
results={}
for mode in ['cpu_submit','serialized_finish']:
 with tempfile.TemporaryDirectory(prefix='autofact-profile-')as tmp:
  t=Path(tmp);csvpath=out/(mode+'.csv');env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR=str(t/'data'),AUTOFACT_QA_DIR=str(t/'qa'),AUTOFACT_RENDER_PROFILE=str(csvpath),AUTOFACT_RENDER_PROFILE_SYNC='1'if mode=='serialized_finish'else'0');pilot=Pilot(t/'qa',env)
  with (out/(mode+'.log')).open('w')as log:
   p=sp.Popen([str(binary)],cwd=t,env=env,stdout=log,stderr=log)
   try:
    pilot.wait(lambda s:s['screen']=='Start',timeout=60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.click('Lifecycle(Demo)');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused']);pilot.click('Focus');pilot.key('L');pilot.move(500,700);pilot.key('space');pilot.wait(lambda s:not s['paused']);time.sleep(4)
    start=len(csvpath.read_text().splitlines())-1;initial=pilot.state();time.sleep(float(os.environ.get('AUTOFACT_PROFILE_SECONDS','16')));finish=pilot.state();end=len(csvpath.read_text().splitlines())-1
    rows=list(csv.DictReader(csvpath.open()))[start:end];assert rows and all(r['paused']=='0'for r in rows)
    stats={k:{'median':statistics.median(float(r[k])for r in rows),'p95':sorted(float(r[k])for r in rows)[int(.95*(len(rows)-1))]}for k in rows[0]if k.endswith('_ms')}
    results[mode]={'method':'CPU submission only'if mode=='cpu_submit'else'CPU+GL completion wall-time per stage, glFinish at every boundary; changes overlap; not GPU timestamps','rows':len(rows),'row_start':start,'row_end':end,'stages_ms':stats,'initial':initial,'finish':finish}
    pilot.shot(out/(mode+'.png'));print(mode,stats,flush=True)
   finally:p.terminate();p.wait(timeout=20)
(out/'resultados.json').write_text(json.dumps({'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'modes':results,'limits':['Mesa software, not hardware GPU certification','Serialized glFinish changes pipelining; stage wall-times are not pure GPU time','No profiling is enabled for normal throughput comparisons']},ensure_ascii=False,indent=2)+'\n')
