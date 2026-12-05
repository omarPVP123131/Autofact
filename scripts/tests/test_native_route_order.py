#!/usr/bin/env python3
"""Alpha.13 actual OS pilot: both elbows, Shift preview, exact cost and productive L chains."""
from pathlib import Path
import os,subprocess as sp,tempfile,shlex,time,json,hashlib,traceback
from PIL import Image
from native_pilot import Pilot
R=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',R/'pruebas-alpha13/codos-linux')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',R/'target/release/autofact')).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];shots=[];p=None
with tempfile.TemporaryDirectory(prefix='autofact-construction-')as tmp:
 t=Path(tmp);data=t/'Partida José';qa=t/'observacion';env=dict(os.environ,DISPLAY=os.environ.get('DISPLAY',':99'),LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa))
 pilot=Pilot(qa,env);log=(OUT/'game.log').open('w');trace=(OUT/'acciones.jsonl').open('w')
 def record(a,s=None):
  s=s or pilot.state();trace.write(json.dumps({'action':a,'state':s},ensure_ascii=False)+'\n');trace.flush();return s
 def key(k):return record('key '+k,pilot.key(k))
 def click(a):return record('click '+a,pilot.click(a))
 def check(n,v):assert v,n;checks.append(n)
 def shot(n):pilot.shot(OUT/(n+'.png'));shots.append(n+'.png');record('screenshot '+n)
 def resize(w,h):
  if RUNNER:pilot.cmd(*RUNNER,os.environ.get('AUTOFACT_TEST_RESIZE_HELPER',str(R/'target/x86_64-pc-windows-gnu/release/examples/native_window_resize.exe')),str(pilot.state()['pid']),str(w),str(h))
  else:pilot.cmd('xdotool','windowsize',pilot.window(),str(w),str(h));pilot.cmd('xdotool','windowmove',pilot.window(),'0','0')
  pilot.wait(lambda s:s['physical_viewport']==[w,h]);return pilot.refresh()
 def probe(cell):return next(v['screen']for v in pilot.state()['construction_probes']if v['cell']==list(cell))
 def target(cell):return next(v['screen']for v in pilot.state()['world_targets']if v['cell']==list(cell))
 def launch():
  global p
  (qa/'state.json').unlink(missing_ok=True);p=sp.Popen([*RUNNER,str(BIN),*(['--cpu']if CPU else[])],env=env,cwd=t,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',timeout=40);pilot.cmd('xdotool','windowfocus',pilot.window());time.sleep(2);pilot.point(1090,800);pilot.refresh();key('F9');pilot.wait(lambda s:s['screen']=='Playing');key('space');pilot.wait(lambda s:s['paused'])
 def exit_clean():
  click('System');record('exit',pilot.click('Lifecycle(RequestExit)',settle=False));assert p.wait(timeout=20)==0
 def drag_begin(a,b):
  pilot.move(*probe(a));pilot.refresh();pilot.cmd('xdotool','mousedown','1');pilot.wait(lambda s:s['belt_route']is not None);pilot.move(*probe(b));pilot.refresh();return record('drag held '+str([a,b]))
 def release():pilot.cmd('xdotool','mouseup','1');return record('release',pilot.wait(lambda s:s['belt_route']is None))
 def button_scroll(action):
  for _ in range(16):
   h=next((h for h in pilot.state()['hits']if h['action']==action),None)
   if h and h['rect'][3]>=30:return click(action)
   pilot.move(pilot.state()['physical_viewport'][0]//2,pilot.state()['physical_viewport'][1]//2);pilot.cmd('xdotool','click','5');pilot.refresh()
  raise AssertionError('control unreachable '+action)
 try:
  for vertical in [False,True]:
   name='vertical'if vertical else'horizontal';data=t/('Partida José '+name);qa=t/('observacion-'+name);env.update(AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa));pilot=Pilot(qa,env)
   # One obstacle blocks only the other order, neither selected productive route.
   obstacle='8 4'if vertical else'6 5'
   fixture=t/(name+'.map');fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto ore 1 0 0 8 0\nSILO 10 7 0 0\nPOWER_POLE '+obstacle+'\nBACKPACK 0 8 0 0 0 0 0 0 0\n')
   sp.run([*RUNNER,str(BIN),'--import-legacy','Z:'+fixture.as_posix()if RUNNER else str(fixture)],env=env,capture_output=True,text=True,check=True)
   launch();player=pilot.state()['player'];base=pilot.state()['entities'];resize(1600,1200);click('System');click('Settings');click('UiScale(150)');key('Escape');click('LocateIssue(Output)');key('Escape');key('1')
   if pilot.state()['build_mode']=='Sandbox':key('m')
   before=pilot.state()['world_signature'];check(name+'_default_order_is_horizontal',not pilot.state()['belt_vertical_first']);click('BeltRouteMode')
   if vertical:click('BeltRouteOrder')
   check(name+'_order_button_selects_without_mutation',pilot.state()['belt_vertical_first']==vertical and pilot.state()['world_signature']==before)
   key('r');s=drag_begin((6,4),(10,6));cells=s['belt_route']['cells'];expected=[[6,4,'S'],[6,5,'S'],[6,6,'E'],[7,6,'E'],[8,6,'E'],[9,6,'E'],[10,6,'S']]if vertical else[[6,4,'E'],[7,4,'E'],[8,4,'E'],[9,4,'E'],[10,4,'S'],[10,5,'S'],[10,6,'S']]
   check(name+'_exact_seven_cells_and_turn',cells==expected);check(name+'_last_output_matches_displayed_exit',s['route_exit']==[10,7]and cells[-1][2]=='S');check(name+'_preview_cost_is_seven_available_eight',s['belt_route']['cost'].startswith('7 Placa de Hierro')and s['belt_route']['error']is None);check(name+'_no_build_before_release',s['world_signature']==before and s['entities']==base);shot(name+'-01-tramo-listo')
   im=Image.open(OUT/shots[-1]).convert('RGB');check(name+'_native_preview_has_cyan_pixels',sum(g>140 and b>120 and r<g*.8 for r,g,b in im.crop((300,350,1200,850)).getdata())>30)
   pilot.cmd('xdotool','keydown','Shift_L');s=pilot.wait(lambda s:s['route_vertical_first']!=vertical);record('hold Shift '+name,s);check(name+'_shift_inverts_only_preview',s['belt_vertical_first']==vertical and s['belt_route']['blocked']==1 and s['belt_route']['error']is not None);check(name+'_shift_keeps_exit_and_budget',s['route_exit']==[10,7]and len(s['belt_route']['cells'])==7 and s['world_signature']==before);shot(name+'-02-otro-codo-bloqueado');pilot.cmd('xdotool','keyup','Shift_L');s=pilot.wait(lambda s:s['route_vertical_first']==vertical);check(name+'_release_shift_restores_valid_preview',s['belt_route']['error']is None and s['belt_route']['cells']==expected)
   release();s=pilot.wait(lambda s:s['entities']==base+7);check(name+'_one_commit_confirms_entire_route',s['receipt']is not None and s['belt_action_feedback']['phase']=='Applied' and s['belt_action_feedback']['kind']=='Build' and '7 cintas colocadas' in s['receipt']['detail'] and 'Materiales cobrados: 7 Placa de Hierro' in s['receipt']['detail']);key('F5');save=data/'autofact.map';built=save.read_text();back=next(x.split()for x in built.splitlines()if x.startswith('BACKPACK '));check(name+'_commit_spends_exactly_seven_plates',int(back[2])==1)
   check(name+'_save_has_every_oriented_belt',all(('BELT '+str(x)+' '+str(y)+' '+d+' ')in built for x,y,d in expected));shot(name+'-03-codo-colocado');key('Escape');key('space');pilot.wait(lambda s:any(v['cell']==[10,7]and v['stored']==8 for v in s['world_targets']),timeout=90);key('space');key('F5');saved=save.read_bytes();(OUT/(name+'-cadena-guardada.map')).write_bytes(saved);check(name+'_seven_belt_chain_delivers_eight_plates',any(v['cell']==[10,7]and v['stored']==8 for v in pilot.state()['world_targets']));check(name+'_controls_do_not_teleport_engineer',pilot.state()['player']==player);shot(name+'-04-produccion-real');exit_clean();launch();check(name+'_productive_chain_survives_process_restart',save.read_bytes()==saved and any(v['cell']==[10,7]and v['stored']==8 for v in pilot.state()['world_targets']));check(name+'_temporary_order_and_route_not_serialized',not pilot.state()['belt_vertical_first']and not pilot.state()['belt_route_mode']);exit_clean()
  log.flush();check('expected_renderer',('Renderer: CPU diagnóstico 2D'if CPU else'Renderer: OpenGL 3.3;')in(OUT/'game.log').read_text())
  result={'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'platform':'Windows PE / Wine'if RUNNER else'Linux ELF','backend':'CPU diagnostic'if CPU else'OpenGL / Mesa software','checks':checks,'process_launches':4,'screenshots':shots,'limits':['not real Windows, physical GPU, DPI or performance certification','Shift changes preview while held, not persistent preference','not automatic pathfinding; both routes reject obstacles independently','last output captured before press; exit cell is location only, not guaranteed receiver capacity']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
 except Exception:
  try:shot('FALLO')
  except Exception:pass
  (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
 finally:
  try:pilot.cmd('xdotool','mouseup','1');pilot.cmd('xdotool','keyup','Shift_L')
  except Exception:pass
  if p is not None and p.poll()is None:p.terminate();p.wait(timeout=12)
  trace.close();log.close()
