#!/usr/bin/env python3
"""Real-process HUD smoke on an isolated X11 display, ELF or Windows PE/Wine.
Uses actual OS mouse/key events and redirected logs. Doesn't certify Windows OS.
"""
from pathlib import Path
import os,subprocess as sp,tempfile,time,json,shlex,hashlib
from PIL import ImageGrab,ImageChops
from native_pilot import Pilot
R=Path(__file__).resolve().parents[1]
OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',str(R/'pruebas-hud/hud-linux')));OUT.mkdir(parents=True,exist_ok=True)
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',str(R/'target/release/autofact')))
RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1'
with tempfile.TemporaryDirectory(prefix='autofact-hud-')as tmp:
 t=Path(tmp);data=t/'Datos José con espacios';env=dict(os.environ,LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data))
 qa=t/'qa';env['AUTOFACT_QA_DIR']=('Z:'+qa.as_posix())if RUNNER else str(qa);pilot=Pilot(qa,env)
 source=t/'fixture.map';source.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto ore 1 0 0 8 0\nSMELTER2 9 4 E auto ore 1 0 0 0 0\nLAB 4 9 E 0 0 1\nBACKPACK 0 24 0 8 0 0 0 0 0\n')
 cli=sp.run([*RUNNER,str(BIN),'--import-legacy',('Z:'+source.as_posix())if RUNNER else str(source)],env=env,capture_output=True,text=True);assert cli.returncode==0,(cli.stdout,cli.stderr)
 log=(OUT/'ventana.log').open('w');p=sp.Popen([*RUNNER,str(BIN),*(['--cpu']if CPU else[])],env=env,cwd=t,stdout=log,stderr=log)
 def cmd(*a):return sp.run(a,env=env,capture_output=True,text=True,check=True)
 def key(name):pilot.key(name)
 def click(x,y):
  exiting=x==70 and y==314
  pilot.point(x,y,settle=not exiting)
  if not exiting:pilot.refresh()
 def image(name=None):
  assert p.poll()is None,'native process exited'
  g=dict(line.split('=',1)for line in cmd('xdotool','getwindowgeometry','--shell',wid).stdout.splitlines()if'='in line)
  x,y=int(g['X']),int(g['Y']);im=ImageGrab.grab(xdisplay=env['DISPLAY']).crop((x,y,x+1100,y+820)).convert('RGB')
  if name:im.save(OUT/name)
  return im
 def differs(a,b,rect):return ImageChops.difference(a.crop(rect),b.crop(rect)).getbbox()is not None
 try:
  for _ in range(120):
   assert p.poll()is None
   r=sp.run(['xdotool','search','--onlyvisible','--name','^Autofact'],env=env,capture_output=True,text=True)
   if r.returncode==0 and r.stdout.strip():wid=r.stdout.splitlines()[0];break
   time.sleep(.15)
  else:raise AssertionError('window timeout')
  pilot.wait(lambda s:s['screen']=='Start',timeout=25);cmd('xdotool','windowfocus',wid);pilot.point(1090,800);pilot.refresh();assert pilot.state()['screen']=='Start';key('F9');key('space');key('m');key('F5');save=data/'autofact.map';baseline=save.read_bytes()
  a=image('01-hud.png');click(975,342);b=image('02-destino.png');assert differs(a,b,(15,111,525,167)),'destination banner did not render'
  click(912,299);follow=image('03-seguimiento.png');click(1040,114);free=image('04-camara-libre.png');assert differs(follow,free,(15,68,525,103)),'camera state did not change'
  # View Base must only move the camera, not open research or teleport the player.
  click(1028,299);view=image();assert not differs(a,view,(23,18,107,51)), 'View Base unexpectedly opened a modal'
  key('6');pilot.click('PinBuild');pinned=image('05-objetivo.png');assert not differs(a,pinned,(23,18,107,51)), 'Pin objective unexpectedly opened a modal'
  amber=sum(1 for r,g,b in pinned.crop((874,555,1078,575)).getdata()if r>150 and r>g*1.15 and b<g*.85)
  assert amber>25, 'Pinned objective title not visibly rendered'
  # First diagnostic group is the full furnace output. It opens the real inspector.
  click(972,408);inspector=image('06-causa-maquina.png');assert differs(pinned,inspector,(200,180,850,620)),'alert did not open inspector';assert inspector.getpixel((130,180))==(28,41,51),'Expected real machine status panel, not another screen'
  key('Escape');key('F5');assert save.read_bytes()==baseline,'HUD navigation changed the paused serialized world'
  continuity=None
  if os.environ.get('AUTOFACT_TEST_CONTINUITY')=='1':
   # Close via the actual System menu so preference publication is exercised.
   click(60,35);click(70,314);assert p.wait(timeout=12)==0
   prefs=data/'autofact-ui.cfg';assert b'HUD_NAV 1' in prefs.read_bytes()
   (qa/'state.json').unlink(missing_ok=True)
   p=sp.Popen([*RUNNER,str(BIN),*(['--cpu']if CPU else[])],env=env,cwd=t,stdout=log,stderr=log)
   for _ in range(120):
    assert p.poll()is None
    r=sp.run(['xdotool','search','--onlyvisible','--name','^Autofact'],env=env,capture_output=True,text=True)
    if r.returncode==0 and r.stdout.strip():wid=r.stdout.splitlines()[0];break
    time.sleep(.15)
   else:raise AssertionError('second window timeout')
   pilot.wait(lambda s:s['screen']=='Start',timeout=25);cmd('xdotool','windowfocus',wid);pilot.point(1090,800);pilot.refresh();assert pilot.state()['screen']=='Start';key('F9');key('space')
   restored=image('07-hud-restaurado.png')
   # Match the goal title and check the restored destination lane, not a generic screen change.
   amber=sum(1 for r,g,b in restored.crop((874,555,1078,575)).getdata()if r>150 and r>g*1.15 and b<g*.85)
   assert amber>25,'goal did not survive restart'
   cyan=sum(1 for r,g,b in restored.crop((25,117,475,139)).getdata()if g>130 and b>100 and g>r*1.1)
   assert cyan>25,'destination did not survive restart'
   # Deliberately modify a clear cell, save, and verify the prior slot's exact bytes became .bak.
   click(912,299);key('1');click(550,500);key('F5');assert save.read_bytes()!=baseline,'test placement did not change world'
   assert (data/'autofact.map.bak').read_bytes()==baseline,'previous valid save was not backed up exactly'
   before=(data/'autofact.map.bak').read_bytes();key('F5');assert (data/'autofact.map.bak').read_bytes()==before,'unchanged save rotated backup'
   click(60,35);click(70,314);assert p.wait(timeout=12)==0
   continuity={'restart_restores_goal_and_destination':True,'changed_save_copies_previous_bytes_to_bak':True,'unchanged_save_preserves_backup':True,'process_launches':2}
  log.flush();text=(OUT/'ventana.log').read_text();marker='Renderer: CPU diagnóstico 2D'if CPU else'Renderer: OpenGL 3.3;';assert marker in text
  report={'passed':True,'platform':'Windows PE under Wine'if RUNNER else'Linux ELF','binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'backend':'CPU diagnostic'if CPU else'OpenGL 3.3 software','cases':['destination_banner_rendered','follow_and_free_camera_feedback','pinned_build_goal_rendered','alert_opens_machine_inspector','navigation_preserves_paused_world'],'screenshots':7 if continuity else 6,'continuity':continuity,'limits':['Screenshot differences verify changed regions, not OCR or pixel-perfect appearance','Not real Windows, physical GPU, DPI or complete gameplay certification']}
  (OUT/'resultados.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report,ensure_ascii=False))
 finally:
  if p.poll()is None:p.terminate();p.wait(timeout=8)
  log.close()
