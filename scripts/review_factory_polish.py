#!/usr/bin/env python3
"""Native OS-input review: actual base framing, UI scale, day/night, materials.
Runner accepts Wine; uses isolated Unicode save. No in-game action injection.
"""
from pathlib import Path
import os,sys,json,subprocess as sp,tempfile,hashlib,time,shlex
from native_pilot import Pilot
R=Path(__file__).resolve().parents[1];BIN=Path(sys.argv[1]).resolve();OUT=Path(sys.argv[2]).resolve()
RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''))
OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
shots=[];checks=[];p=None
with tempfile.TemporaryDirectory(prefix='autofact-factory-polish-')as tmp:
 t=Path(tmp);data=t/'Datos José';qa=t/'qa'
 env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa))
 pilot=Pilot(qa,env);log=(OUT/'game.log').open('w')
 def check(name,value):
  assert value,name
  checks.append(name)
 def shot(name):
  pilot.move(700,1000);pilot.refresh();pilot.shot(OUT/(name+'.png'));shots.append({'name':name+'.png','state':pilot.state()})
 def resize(w,h):
  if RUNNER:pilot.cmd(*RUNNER,str(R/'target/x86_64-pc-windows-gnu/debug/examples/native_window_resize.exe'),str(pilot.state()['pid']),str(w),str(h))
  else:pilot.cmd('xdotool','windowsize',pilot.window(),str(w),str(h));pilot.cmd('xdotool','windowmove',pilot.window(),'0','0')
  pilot.wait(lambda s:s['physical_viewport']==[w,h]);pilot.refresh()
 try:
  p=sp.Popen([*RUNNER,str(BIN)],env=env,cwd=t,stdout=log,stderr=log)
  pilot.wait(lambda s:s['screen']=='Start',timeout=60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800)
  pilot.click('Lifecycle(Demo)');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused']);resize(1600,1200)
  signature=pilot.state()['world_signature'];player=pilot.state()['player']
  for scale in [100,150]:
   if scale!=100:
    pilot.click('System');pilot.click('Settings');pilot.click('UiScale(150)');pilot.key('Escape')
   pilot.click('Focus');pilot.refresh();check(str(scale)+'_focus_preserves_simulation',pilot.state()['world_signature']==signature);check(str(scale)+'_focus_preserves_player',pilot.state()['player']==player)
   check(str(scale)+'_focus_no_selection',pilot.state()['selected_configuration'] is None)
   # Auto -> day -> night -> Auto.
   pilot.key('L');check(str(scale)+'_genuine_fixed_day',pilot.state()['status'].startswith('Sol Fijo'));shot('0'+str(1 if scale==100 else 3)+'-base-dia-'+str(scale))
   pilot.key('L');check(str(scale)+'_genuine_fixed_night',pilot.state()['status'].startswith('Noche Fija'));shot('0'+str(2 if scale==100 else 4)+'-base-noche-'+str(scale));pilot.key('L')
  check('overview_and_light_preserve_world',pilot.state()['world_signature']==signature)
  # Closer material check with existing zoom control; overview button is already reviewed above.
  pilot.click('System');pilot.click('Settings');pilot.click('UiScale(100)');pilot.key('Escape');pilot.click('Focus')
  # Mouse wheel zoom at visible left production chain (never builds or demolishes).
  pilot.move(600,570);pilot.cmd('xdotool','click','--repeat','3','--delay','250','4');pilot.refresh();time.sleep(1);pilot.refresh()
  pilot.key('L');check('detail_fixed_day',pilot.state()['status'].startswith('Sol Fijo'));shot('05-detalle-maquinas')
  pilot.key('space');time.sleep(5);pilot.refresh();pilot.key('space');check('production_advances',pilot.state()['world_signature']!=signature);shot('06-produccion')
  pilot.key('F5');check('isolated_unicode_save_written',(data/'autofact.map').is_file())
 finally:
  if p and p.poll()is None:p.terminate();p.wait(timeout=20)
  log.close();(OUT/'observaciones.json').write_text(json.dumps({'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'checks':checks,'shots':shots,'platform':'Wine Windows GNU'if RUNNER else'Linux','limits':['Mesa software OpenGL; no physical GPU/Windows certification','demo and five seconds production, not complete progression','base overview frames initial EV07 area, not all remote factories']},ensure_ascii=False,indent=2)+'\n')
