#!/usr/bin/env python3
"""Real native review of trees/ore/floor/merges plus operating furnace on-off-on.
Uses demo and a separate imported fixture; only OS input after startup.
"""
from pathlib import Path
import os,sys,json,time,tempfile,subprocess as sp,hashlib,shlex
from native_pilot import Pilot
BIN=Path(sys.argv[1]).resolve();OUT=Path(sys.argv[2]).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));ROOT=Path(__file__).resolve().parents[1]
checks=[];shots=[]
with tempfile.TemporaryDirectory(prefix='autofact-environment-')as tmp:
 t=Path(tmp)
 for case in ['demo','fire']:
  data=t/(case+' Datos José');qa=t/(case+'-qa');env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa));pilot=Pilot(qa,env)
  def check(name,v):
   assert v,name
   checks.append(case+'_'+name)
  def shot(name):
   pilot.move(800,1000);pilot.refresh();pilot.shot(OUT/(name+'.png'));shots.append({'name':name+'.png','state':pilot.state()})
  def target(cell):return next(v['screen']for v in pilot.state()['world_targets']if v['cell']==list(cell))
  def scroll_to_pause():
   for _ in range(16):
    if any(h['action']=='Command(36)'and h['rect'][3]>=30 for h in pilot.state()['hits']):return
    pilot.move(800,600);pilot.cmd('xdotool','click','5');pilot.refresh()
   raise AssertionError('machine pause control unreachable by scrolling')

  def resize():
   if RUNNER:pilot.cmd(*RUNNER,str(ROOT/'target/x86_64-pc-windows-gnu/debug/examples/native_window_resize.exe'),str(pilot.state()['pid']),'1600','1200')
   else:pilot.cmd('xdotool','windowsize',pilot.window(),'1600','1200');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0')
   pilot.wait(lambda s:s['physical_viewport']==[1600,1200])
  if case=='fire':
   fixture=t/'thermal.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 8 8 E auto ore 60 0 8 0 0\nCOAL_GEN 13 8 E 5 0\nBELT 7 14 E none 0\nBELT 8 14 E none 0\nBELT 8 13 S none 0\nBELT 8 15 N none 0\nBELT 9 14 E none 0\nSILO 10 14 0 0\n')
   sp.run([*RUNNER,str(BIN),'--import-legacy','Z:'+fixture.as_posix()if RUNNER else str(fixture)],cwd=t,env=env,capture_output=True,text=True,check=True)
  with (OUT/(case+'.log')).open('w')as log:
   p=sp.Popen([*RUNNER,str(BIN)],cwd=t,env=env,stdout=log,stderr=log)
   try:
    pilot.wait(lambda s:s['screen']=='Start',timeout=45);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800)
    if case=='demo':pilot.click('Lifecycle(Demo)')
    else:pilot.key('F9')
    pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused']);resize();pilot.click('Focus');pilot.key('L');check('fixed_day',pilot.state()['status'].startswith('Sol Fijo'))
    before=pilot.state()['world_signature'];player=pilot.state()['player']
    if case=='demo':
     shot('01-entorno-base')
     # Pan to west/north foreground and zoom via actual wheel for tree/ore silhouettes.
     pilot.move(550,430);pilot.cmd('xdotool','click','--repeat','4','--delay','220','4');time.sleep(1);pilot.refresh();shot('02-arboles-menas-piso')
     check('camera_preserves_world',pilot.state()['world_signature']==before);check('camera_preserves_player',pilot.state()['player']==player)
    else:
     # Zoom around controlled smelter/merge fixture.
     pilot.move(*target((8,8)));pilot.cmd('xdotool','click','--repeat','4','--delay','220','4');time.sleep(1);pilot.refresh()
     pilot.key('L');check('fixed_night',pilot.state()['status'].startswith('Noche Fija'));shot('03-horno-encendido')
     pilot.point(*target((8,8)));scroll_to_pause()
     pilot.click('Command(36)');pilot.key('Escape');check('manual_stop_changes_state',pilot.state()['world_signature']!=before);shot('04-horno-apagado')
     pilot.point(*target((8,8)));scroll_to_pause();pilot.click('Command(36)');pilot.key('Escape');check('restart_restores_exact_paused_world',pilot.state()['world_signature']==before);shot('05-horno-reencendido')
     pilot.click('Focus');pilot.move(*target((8,14)));pilot.cmd('xdotool','click','--repeat','6','--delay','220','4');time.sleep(1);pilot.refresh();shot('06-empalme-tres-entradas')
     pilot.key('space');time.sleep(4);pilot.refresh();pilot.key('space');check('production_runs',pilot.state()['world_signature']!=before);check('no_player_teleport',(pilot.state()['player']==player));pilot.key('F5');check('unicode_isolated_save',(data/'autofact.map').exists())
   finally:p.terminate();p.wait(timeout=15)
 (OUT/'observaciones.json').write_text(json.dumps({'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'checks':checks,'shots':shots,'limits':['Mesa llvmpipe Linux, not physical GPU','on/off/on is paused global simulation with machine manual stop toggled, tests instantaneous visual state not a thermal simulation','visual merge geometry only, does not track historical entry direction per item']},ensure_ascii=False,indent=2)+'\n')
