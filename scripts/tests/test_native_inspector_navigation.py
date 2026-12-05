#!/usr/bin/env python3
"""Navigate real native inspectors using OS input; selection never configures by itself."""
from pathlib import Path
import os,json,hashlib,subprocess as sp,tempfile,traceback
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2]
OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/inspector-navigation')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve();CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];game=None

def check(name,value):
 assert value,name;checks.append(name)
 with (OUT/'checks.jsonl').open('a')as f:f.write(json.dumps({'check':name,'passed':True})+'\n')

with tempfile.TemporaryDirectory(prefix='autofact-inspectors-')as tmp:
 tmp=Path(tmp);data=tmp/'data';qa=tmp/'qa';env=dict(os.environ,AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa),LIBGL_ALWAYS_SOFTWARE='1')
 fixture=tmp/'fixture.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 6 4 E auto none 0 0 0 0 0\nSMELTER2 10 4 W iron none 0 0 0 0 0\nASSEMBLER 6 8 1 E wire 0 0 0 0 0 0\nASSEMBLER 10 8 1 S gear 0 0 0 0 0 0\nASSEMBLER 14 8 1 N gear 0 0 0 0 1 0\nSILO 7 7 0 0\n')
 sp.run([str(BIN),'--import-legacy',str(fixture)],env=env,check=True,capture_output=True);pilot=Pilot(qa,env)
 def inspect(cell):
  s=pilot.state();p=next(v['screen']for v in s['world_targets']if v['cell']==list(cell));pilot.point(*p);pilot.wait(lambda s:s['inspector_selection']==list(cell))
 def top():
  pilot.move(500,180);pilot.cmd('xdotool','click','--repeat','24','--delay','15','4');pilot.refresh();pilot.refresh()
 def button(action):
  for _ in range(18):
   hits=[h for h in pilot.state()['hits']if h['action']==action and h['enabled']]
   if hits:pilot.click(action);return
   pilot.move(500,400);pilot.cmd('xdotool','click','5');pilot.refresh()
  raise AssertionError('No visible '+action)
 def nav(next,cell):
  top();pilot.click('InspectorNeighbor('+str(next).lower()+')');pilot.wait(lambda s:s['inspector_selection']==list(cell))
 with (OUT/'game.log').open('w')as log:
  try:
   game=sp.Popen([str(BIN),*(['--cpu']if CPU else[])],env=env,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',60);pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused']);pilot.key('q')
   initial=pilot.state();base=initial['world_signature'];camera=initial['camera'];player=initial['player'];inventory=initial['shared_inventory']
   inspect((6,8));button('CopyConfiguration');clip=pilot.state()['copied_configuration'];check('copy_keeps_source_inspector_open',pilot.state()['inspector_selection']==[6,8] and clip is not None)
   nav(True,(10,8));check('next_same_kind_without_closing_inspector',pilot.state()['selected_configuration']!=clip);check('clipboard_survives_target_change',pilot.state()['copied_configuration']==clip);pilot.shot(OUT/'01-switch-assembler.png')
   nav(True,(14,8));check('loaded_machine_does_not_get_automatic_paste',pilot.state()['world_signature']==base and pilot.state()['paste_reason']!='OK')
   nav(True,(6,8));nav(False,(14,8));check('next_wraps_and_previous_returns_to_last',pilot.state()['inspector_selection']==[14,8]);nav(False,(10,8));check('navigation_excludes_other_machine_types',pilot.state()['inspector_selection']==[10,8])
   check('selection_only_never_changes_factory_camera_player_or_inventory',pilot.state()['world_signature']==base and pilot.state()['camera']==camera and pilot.state()['player']==player and pilot.state()['shared_inventory']==inventory)
   button('PasteConfiguration');pilot.wait(lambda s:s['selected_configuration']==clip);check('paste_remains_explicit_and_targets_new_selection',pilot.state()['selected_configuration']==clip and pilot.state()['world_signature']!=base);pilot.key('Escape');pilot.key('F5');saved=(data/'autofact.map').read_text();check('only_new_target_is_configured_in_saved_world','ASSEMBLER 10 8 1 E wire' in saved and 'ASSEMBLER 14 8 1 N gear'in saved)
   inspect((6,4));nav(True,(10,4));check('generic_smelter_inspector_supports_same_navigation',pilot.state()['inspector_selection']==[10,4]);pilot.shot(OUT/'02-switch-smelter.png');nav(True,(6,4));pilot.key('Escape')
   inspect((7,7));check('singleton_has_no_useless_navigation_buttons',not any('InspectorNeighbor' in h['action']for h in pilot.state()['hits']));pilot.key('Escape')
   pilot.click('System');pilot.exit_click('Lifecycle(RequestExit)',game)
   if game.poll()is None:pilot.wait(lambda s:s['screen']=='ConfirmExit');pilot.exit_click('Lifecycle(DiscardExit)',game)
   check('clean_exit_zero',game.wait(20)==0)
   result={'passed':True,'checks':checks,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'backend':'CPU/Xvfb'if CPU else'OpenGL/Mesa/Xvfb','limits':['Linux OS input, not physical GPU/Windows/macOS/audio/FPS certification','same-kind selection in installed world, local camera/engineer unchanged; no command on switching']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
  except Exception:
   try:pilot.shot(OUT/'FALLO.png')
   except Exception:pass
   (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
  finally:
   if game is not None and game.poll()is None:game.terminate();game.wait(20)
