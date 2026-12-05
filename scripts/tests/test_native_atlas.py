#!/usr/bin/env python3
"""Autonomous alpha.6 playtest; isolated paths, real window/input, state + pixel + disk oracles.
Retains action trace, state snapshots, screenshots and a failure screenshot on ANY exception.
Run sequentially on an isolated DISPLAY; never against a player's data directory.
"""
from pathlib import Path
import os,sys,tempfile,subprocess as sp,shlex,time,json,hashlib,traceback
from native_pilot import Pilot
from PIL import Image
R=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',str(R/'pruebas-alpha6/atlas-linux'))).resolve();OUT.mkdir(parents=True,exist_ok=True)
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',str(R/'target/release/autofact'))).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1'
assert not any(OUT.iterdir()),'Use an EMPTY evidence directory; never accept stale PASS reports'
checks=[];shots=[];p=None
with tempfile.TemporaryDirectory(prefix='autofact-pilot-')as tmp:
 t=Path(tmp);data=t/'Partida José QA';qa=t/'observacion';env=dict(os.environ,DISPLAY=os.environ.get('DISPLAY',':99'),LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR=('Z:'+data.as_posix()if RUNNER else str(data)),AUTOFACT_QA_DIR=('Z:'+qa.as_posix()if RUNNER else str(qa)))
 pilot=Pilot(qa,env);log=(OUT/'game.log').open('w');trace=(OUT/'acciones.jsonl').open('w')
 def record(action,state=None):
  s=state or pilot.state();trace.write(json.dumps({'action':action,'state':s},ensure_ascii=False)+'\n');trace.flush();return s
 def key(k):return record('key '+k,pilot.key(k))
 def click(a):return record('click '+a,pilot.click(a))
 def wait(f):return pilot.wait(f)
 def shot(name):
  pilot.shot(OUT/(name+'.png'));shots.append(name+'.png');record('screenshot '+name)
 def check(name,condition):assert condition,name;checks.append(name)
 def launch():
  global p
  (qa/'state.json').unlink(missing_ok=True);p=sp.Popen([*RUNNER,str(BIN),*(['--cpu']if CPU else[])],env=env,cwd=t,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',timeout=25);pilot.cmd('xdotool','windowfocus',pilot.window());time.sleep(2);pilot.refresh();record('launch')
 def exit_clean():
  click('System');record('request exit',pilot.click('Lifecycle(RequestExit)',settle=False));time.sleep(1)
  if p.poll()is None:
   wait(lambda s:s['screen']=='ConfirmExit');record('save and exit',pilot.click('Lifecycle(SaveExit)',settle=False))
  assert p.wait(timeout=12)==0
 try:
  launch();click('Lifecycle(Demo)')
  if pilot.state()['screen']=='Start':record('activation click consumed; retry Demo',pilot.click('Lifecycle(Demo)'))
  wait(lambda s:s['screen']=='Playing');key('space');wait(lambda s:s['paused']);key('F5');time.sleep(.3)
  baseline=pilot.state()['world_signature'];player=pilot.state()['player'];save=data/'autofact.map';assert save.is_file()
  key('F4');wait(lambda s:s['atlas_open']);pilot.point(420,290);pilot.refresh();click('MarkerAdd');wait(lambda s:len(s['markers'])==1)
  click('MarkerRename');wait(lambda s:s['editing_marker']);
  for _ in range(len(pilot.state()['marker_draft'])):key('BackSpace')
  record('OS text mineria norte',pilot.text('mineria norte'))
  key('Return');s=wait(lambda s:not s['editing_marker']);check('marker_named_via_real_keyboard',s['markers'][0]['name']=='mineria norte')
  click('MapZoom(true)');click('MapZoom(false)');click('MapCenter(true)');click('MapPan(1, 0)');shot('01-mapa-marcador')
  # Pixel oracle independent of the telemetry assertions: the rendered atlas is nonblank,
  # has marker amber and cyan player/base highlights. Not an OCR claim.
  im=Image.open(OUT/'01-mapa-marcador.png').convert('RGB');pixels=list(im.crop((32,100,760,664)).getdata());check('map_has_visible_marker_and_nonblank_render',len(set(pixels))>25 and sum(r>140 and r>g*1.15 and b<g for r,g,b in pixels)>25)
  click('MarkerGuide');wait(lambda s:not s['atlas_open']);s=pilot.state();check('map_does_not_mutate_world_or_teleport',s['world_signature']==baseline and s['player']==player);check('marker_sets_navigation_destination',s['destination']=='mineria norte');shot('02-guia')
  key('F5');exit_clean();launch();click('Lifecycle(Continue)');wait(lambda s:s['screen']=='Playing');key('space');s=wait(lambda s:s['paused']);check('marker_and_destination_survive_process_restart',len(s['markers'])==1 and s['markers'][0]['name']=='mineria norte'and s['destination']=='mineria norte')
  key('F4');shot('03-mapa-restaurado');click('MarkerSelect(0)');click('MarkerRename');key('x');key('Escape');check('escape_cancels_rename',pilot.state()['markers'][0]['name']=='mineria norte');click('MarkerDelete');check('marker_delete_updates_list',not pilot.state()['markers']);key('F4')
  # Exercise play, not just menus: engineer movement, pause/resume, building and invalid placement.
  key('space');wait(lambda s:not s['paused']);pilot.cmd('xdotool','keydown','d');time.sleep(.6);pilot.cmd('xdotool','keyup','d');key('space');s=wait(lambda s:s['paused']);check('engineer_can_walk_via_real_input',s['player']!=player)
  click('FollowEngineer');key('m');key('6')
  target=None
  for xy in [(x,y)for y in [480,400,560,300,240]for x in [350,450,550,650,750]]:
   pilot.move(*xy);s=pilot.refresh()
   if s['placement']=='OK':target=xy;break
  assert target is not None,'No free construction site found by actual pointer probes'
  record('probe free construction site '+str(target));shot('04-construccion-valida');old=s['entities'];pilot.point(*target);wait(lambda s:s['entities']>old);s=wait(lambda s:s['placement']!='OK');shot('05-construccion-bloqueada');world=s['world_signature'];pilot.point(*target);check('invalid_placement_preserves_world',pilot.state()['world_signature']==world);key('Escape');key('1');pilot.move(620,480);shot('06-entrada-salida');key('Escape')
  # N must not replace the dirty world without confirmation.
  before=pilot.state()['world_signature'];key('n');s=wait(lambda s:s['screen']=='ConfirmExit');check('keyboard_new_opens_confirmation_without_replacement',s['world_signature']==before);shot('07-confirmacion');click('Lifecycle(CancelExit)');wait(lambda s:s['screen']=='Playing');check('cancel_preserves_factory',pilot.state()['world_signature']==before)
  click('System');click('Demo');wait(lambda s:s['screen']=='ConfirmExit');click('Lifecycle(CancelExit)');wait(lambda s:s['screen']=='Playing');check('demo_also_requires_confirmation',pilot.state()['world_signature']==before)
  # Force genuine filesystem failure, not a fake SaveStorage. Backup directory blocks publication.
  bak=data/'autofact.map.bak';assert not bak.exists();bak.mkdir();slot=save.read_bytes();key('n');wait(lambda s:s['screen']=='ConfirmExit');click('Lifecycle(SaveExit)');s=wait(lambda s:bool(s.get('lifecycle_error')));check('save_failure_keeps_confirmation_world_and_slot',pilot.state()['screen']=='ConfirmExit'and pilot.state()['world_signature']==before and save.read_bytes()==slot);shot('08-error-guardar');bak.rmdir();click('Lifecycle(SaveExit)');s=wait(lambda s:s['screen']=='Playing');check('successful_save_then_new_preserves_previous_factory',save.read_bytes()!=slot and bak.read_bytes()==slot and s['world_signature']!=before and not s['markers']);shot('09-nueva-partida')
  # Load another valid map must not resurrect old markers. Explicitly discard new world first.
  click('System');click('Demo');wait(lambda s:s['screen']=='ConfirmExit');click('Lifecycle(DiscardExit)');wait(lambda s:s['screen']=='Playing');check('discard_then_demo_does_not_overwrite_disk',save.read_bytes()!=slot and not pilot.state()['markers'])
  key('F5');exit_clean();log.flush();text=(OUT/'game.log').read_text();check('expected_native_renderer_used',('Renderer: CPU diagnóstico 2D'if CPU else'Renderer: OpenGL 3.3;')in text)
  report={'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'platform':'Windows PE / Wine'if RUNNER else'Linux ELF','backend':'CPU'if CPU else'OpenGL / Mesa software','checks':checks,'process_launches':2,'screenshots':shots,'limits':['not real Windows / physical GPU / DPI','semantic state plus pixel samples, not OCR nor full visual parity','scripted bounded playtest, not a substitute for every human exploration path']};(OUT/'resultados.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report,ensure_ascii=False))
 except Exception:
  try:shot('FALLO')
  except Exception:pass
  (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
 finally:
  if p is not None and p.poll()is None:p.terminate();p.wait(timeout=12)
  trace.close();log.close()
