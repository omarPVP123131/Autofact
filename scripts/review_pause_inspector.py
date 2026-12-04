#!/usr/bin/env python3
"""Native screenshot evidence of the global-pause inspector caption on exact binary."""
from pathlib import Path
import os,sys,subprocess as sp,tempfile,json,hashlib
from native_pilot import Pilot
binary=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();out.mkdir(parents=True,exist_ok=True);assert not any(out.iterdir())
with tempfile.TemporaryDirectory(prefix='autofact-pause-hud-')as tmp:
 t=Path(tmp);env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR=str(t/'data'),AUTOFACT_QA_DIR=str(t/'qa'));pilot=Pilot(t/'qa',env)
 f=t/'fixture.map';f.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 8 8 E auto ore 60 0 20 0 0\n')
 sp.run([str(binary),'--import-legacy',str(f)],env=env,cwd=t,check=True,capture_output=True)
 with(out/'game.log').open('w')as log:
  p=sp.Popen([str(binary)],env=env,cwd=t,stdout=log,stderr=log)
  try:
   pilot.wait(lambda s:s['screen']=='Start',timeout=60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused']);pilot.cmd('xdotool','windowsize',pilot.window(),'1600','1200');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0');pilot.wait(lambda s:s['physical_viewport']==[1600,1200]);pilot.click('Focus')
   signature=pilot.state()['world_signature'];target=next(v for v in pilot.state()['world_targets']if v['cell']==[8,8]);pilot.point(*target['screen']);pilot.move(800,1000);pilot.refresh();assert pilot.state()['paused'];assert pilot.state()['world_signature']==signature;pilot.shot(out/'inspector-pausa-global.png')
   (out/'resultados.json').write_text(json.dumps(dict(binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),checks=['native_pause_inspector_open_preserves_world'],state=pilot.state(),limits=['Caption legibility requires screenshot review; state assertions alone do not prove displayed text','Isolated imported fixture, not progression']),ensure_ascii=False,indent=2)+'\n')
  finally:p.terminate();p.wait(timeout=20)
