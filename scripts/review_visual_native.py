#!/usr/bin/env python3
"""Actual native visual review, isolated demo and starter; no game-side action injection."""
from pathlib import Path
import os,sys,json,subprocess as sp,tempfile,hashlib,time
from native_pilot import Pilot
BIN=Path(sys.argv[1]).resolve();OUT=Path(sys.argv[2]).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
with tempfile.TemporaryDirectory(prefix='autofact-visual-')as tmp:
 t=Path(tmp);env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR=str(t/'Datos José'),AUTOFACT_QA_DIR=str(t/'qa'));pilot=Pilot(t/'qa',env);states=[];shots=[]
 log=(OUT/'game.log').open('w');p=sp.Popen([str(BIN)],env=env,cwd=t,stdout=log,stderr=log)
 def shot(name):pilot.shot(OUT/(name+'.png'));shots.append(name+'.png');states.append({'name':name,'state':pilot.state()})
 try:
  pilot.wait(lambda s:s['screen']=='Start',timeout=40);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.click('Lifecycle(Demo)');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused']);pilot.cmd('xdotool','windowsize',pilot.window(),'1600','1200');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0');pilot.wait(lambda s:s['physical_viewport']==[1600,1200]);pilot.click('Focus');pilot.move(800,500);time.sleep(1);pilot.refresh();before=pilot.state()['world_signature'];pilot.key('F5');saved=(t/'Datos José/autofact.map').read_bytes();shot('01-demo-dia')
  pilot.key('L');pilot.refresh();assert pilot.state()['status'].startswith('Sol Fijo');shot('02-demo-mediodia');pilot.key('L');pilot.refresh();assert pilot.state()['status'].startswith('Noche Fija');shot('03-demo-noche');pilot.key('L');pilot.key('1');pilot.move(800,650);pilot.refresh();shot('04-colocacion');pilot.key('Escape')
  pilot.key('space');time.sleep(5);pilot.refresh();shot('05-demo-en-marcha');pilot.key('space')
 except Exception as e:
  # New-game confirmation may have a lifecycle-specific screen name: retain observation,
  # never blindly confirm a destructive dialog. Earlier screenshots remain evidence.
  states.append({'note':str(e),'state':pilot.state()});shot('05-estado-final')
 finally:
  if p.poll()is None:p.terminate();p.wait(timeout=15)
  log.close();(OUT/'observaciones.json').write_text(json.dumps({'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'screenshots':shots,'states':states,'limits':['visual review, not a complete gameplay certification','Mesa software OpenGL, not a physical GPU','paused demo and five seconds running; no player enjoyment measurement']},ensure_ascii=False,indent=2)+'\n')
