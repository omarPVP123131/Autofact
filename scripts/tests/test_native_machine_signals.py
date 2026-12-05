#!/usr/bin/env python3
"""Native status lane, pause semantics and real lamp pixels, using OS input only."""
from pathlib import Path
import os,json,hashlib,subprocess as sp,tempfile,traceback
from PIL import Image
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/machine-signals')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve();CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];game=None

def check(name,value):
 assert value,name;checks.append(name)
 with (OUT/'checks.jsonl').open('a')as f:f.write(json.dumps({'check':name,'passed':True})+'\n')

with tempfile.TemporaryDirectory(prefix='autofact-signals-')as tmp:
 tmp=Path(tmp);data=tmp/'data';qa=tmp/'qa';env=dict(os.environ,AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa),LIBGL_ALWAYS_SOFTWARE='1')
 fixture=tmp/'fixture.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 6 4 E auto none 60 0 0 0 0\nSMELTER2 10 4 E auto ore 60 0 2 0 0\nSMELTER2 14 4 E auto ore 60 0 0 8 0\nSILO 7 7 0 0\n')
 sp.run([str(BIN),'--import-legacy',str(fixture)],env=env,check=True,capture_output=True);pilot=Pilot(qa,env)
 def probe(cell):return next(v['screen']for v in pilot.state()['construction_probes']+pilot.state()['world_targets']if v['cell']==list(cell))
 def hover(cell):pilot.move(*probe(cell));return pilot.wait(lambda s:s['hovered_machine_signal']is not None and s['hovered_machine_signal']['anchor']==list(cell))['hovered_machine_signal']
 def reveal(action):
  for _ in range(24):
   if any(h['action']==action and h['enabled']for h in pilot.state()['hits']):return
   pilot.move(500,400);pilot.cmd('xdotool','click','5');pilot.refresh()
  raise AssertionError(action)
 with (OUT/'game.log').open('w')as log:
  try:
   game=sp.Popen([str(BIN),*(['--cpu']if CPU else[])],env=env,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',60);pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused']);pilot.key('q')
   base=pilot.state()['world_signature'];player=pilot.state()['player'];inventory=pilot.state()['shared_inventory']
   empty=hover((6,4));check('input_reason_is_visible_without_opening_inspector',empty['label']=='Falta mineral de entrada'and empty['paused']and pilot.state()['inspector_selection']is None)
   ready=hover((10,4));check('globally_paused_ready_never_claims_producing',ready['label']=='Pausa global'and ready['color']!=empty['color'])
   full=hover((14,4));check('output_priority_and_color_differ_from_input',full['label']=='Salida llena'and full['color']!=empty['color']);pilot.shot(OUT/'01-world-signals.png')
   check('read_only_hover_keeps_world_player_inventory',pilot.state()['world_signature']==base and pilot.state()['player']==player and pilot.state()['shared_inventory']==inventory)
   if CPU:
    im=Image.open(OUT/'01-world-signals.png').convert('RGB');cell=(probe((8,4))[0]-probe((6,4))[0])/2;size=max(4,min(8,round(cell*.12)))
    for coord,signal in [((6,4),empty),((10,4),ready),((14,4),full)]:
     x,y=probe(coord);x=round(x-cell/2)+round(2*cell)-size-3;y=round(y-cell/2)+round(2*cell*.15);color=signal['color'];expected=((color>>16)&255,(color>>8)&255,color&255)
     pixels=list(im.crop((x-2,y-2,x+size+2,y+size+2)).getdata());check('cpu_lamp_pixels_match_'+str(coord),sum(all(abs(a-b)<3 for a,b in zip(p,expected))for p in pixels)>=size*size//2)
   pilot.move(50,30);pilot.refresh();check('hud_hover_never_shows_world_reason',pilot.state()['hovered_machine_signal']is None)
   pilot.key('1');pilot.move(*probe((6,4)));pilot.refresh();check('construction_never_gets_inspection_text',pilot.state()['hovered_machine_signal']is None);pilot.key('q')
   pilot.point(*probe((6,4)));pilot.wait(lambda s:s['inspector_selection']is not None);check('modal_owns_input_no_hover_caption',pilot.state()['hovered_machine_signal']is None);check('inspector_diagnosis_matches_world_reason',pilot.state()['production_diagnosis']['primary']==empty['label'])
   reveal('Command(36)');pilot.click('Command(36)');pilot.key('Escape');pilot.key('q');off=hover((6,4));check('manual_pause_is_distinct_from_input_and_global_pause',off['label']=='Pausada por ti'and off['color']not in [empty['color'],ready['color']]);pilot.shot(OUT/'02-manual-pause.png')
   pilot.key('F5');check('save_feedback_takes_priority_over_hover',pilot.state()['hovered_machine_signal']is None and bool(pilot.state()['status']));hover((6,4))
   check('hover_adds_no_clickable_panel',not any('Signal'in h['action']for h in pilot.state()['hits']))
   pilot.click('System');pilot.exit_click('Lifecycle(RequestExit)',game)
   if game.poll()is None:pilot.wait(lambda s:s['screen']=='ConfirmExit');pilot.exit_click('Lifecycle(DiscardExit)',game)
   check('clean_exit_zero',game.wait(20)==0)
   result={'passed':True,'checks':checks,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'backend':'CPU/Xvfb'if CPU else'OpenGL/Mesa/Xvfb','limits':['Linux OS input; not physical GPU/audio/Windows/macOS/FPS certification','ready is current prerequisites, not evidence of delivered output or throughput','new raster lamps only on CPU TopDown at readable zoom; GL retains existing 3D beacons']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
  except Exception:
   try:pilot.shot(OUT/'FALLO.png')
   except Exception:pass
   (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
  finally:
   if game is not None and game.poll()is None:game.terminate();game.wait(20)
