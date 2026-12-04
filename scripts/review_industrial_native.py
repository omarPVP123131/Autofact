#!/usr/bin/env python3
"""Native industrial material review. OS input only, isolated demo/save, asserted day/night.
Not a starter test, performance benchmark or certification of visual completeness.
"""
from pathlib import Path
import os, sys, json, subprocess as sp, tempfile, hashlib, time
from native_pilot import Pilot
BIN=Path(sys.argv[1]).resolve(); OUT=Path(sys.argv[2]).resolve()
OUT.mkdir(parents=True,exist_ok=True); assert not any(OUT.iterdir())
shots=[]; checks=[]; p=None
with tempfile.TemporaryDirectory(prefix='autofact-industrial-') as tmp:
 t=Path(tmp); env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR=str(t/'Datos José'),AUTOFACT_QA_DIR=str(t/'qa'))
 pilot=Pilot(t/'qa',env); log=(OUT/'game.log').open('w')
 def check(name, value):
  assert value,name
  checks.append(name)
 def shot(name):
  pilot.move(800,1000); pilot.refresh(); pilot.shot(OUT/(name+'.png'))
  shots.append({'name':name+'.png','state':pilot.state()})
 try:
  p=sp.Popen([str(BIN)],env=env,cwd=t,stdout=log,stderr=log)
  pilot.wait(lambda s:s['screen']=='Start',timeout=40)
  pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800)
  pilot.click('Lifecycle(Demo)');pilot.wait(lambda s:s['screen']=='Playing')
  pilot.key('space');pilot.wait(lambda s:s['paused'])
  pilot.cmd('xdotool','windowsize',pilot.window(),'1600','1200');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0');pilot.wait(lambda s:s['physical_viewport']==[1600,1200])
  pilot.click('Focus');pilot.move(800,650);pilot.refresh()
  before=pilot.state();signature=before['world_signature'];player=before['player']
  # Drag from world area, not HUD. Move factory away from the right-side orientation panel.
  pilot.move(1180,650);pilot.cmd('xdotool','mousedown','3');pilot.refresh();pilot.refresh()
  for x in [1080,980,880,780,680]:
   pilot.move(x,650);pilot.refresh()
  pilot.cmd('xdotool','mouseup','3');pilot.refresh();pilot.refresh()
  check('camera_drag_preserves_world',pilot.state()['world_signature']==signature)
  check('camera_drag_preserves_player',pilot.state()['player']==player)
  pilot.key('L');check('genuine_fixed_midday',pilot.state()['status'].startswith('Sol Fijo'));shot('01-fabrica-dia')
  pilot.key('L');check('genuine_fixed_night',pilot.state()['status'].startswith('Noche Fija'));shot('02-fabrica-noche')
  check('lighting_preserves_world',pilot.state()['world_signature']==signature)
  pilot.key('L');pilot.key('L');pilot.key('space');time.sleep(5);pilot.refresh();shot('03-fabrica-en-marcha');pilot.key('space')
  check('production_advances',pilot.state()['world_signature']!=signature)
  pilot.key('F5');check('unicode_isolated_save_exists',(t/'Datos José/autofact.map').is_file())
 finally:
  if p and p.poll() is None:p.terminate();p.wait(timeout=15)
  log.close()
  (OUT/'observaciones.json').write_text(json.dumps({'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'checks':checks,'shots':shots,'limits':['Mesa llvmpipe OpenGL on Linux, no physical GPU or Windows certification','isolated demo; no full progression or subjective enjoyment claim']},ensure_ascii=False,indent=2)+'\n')
