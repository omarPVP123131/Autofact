#!/usr/bin/env python3
"""Alpha.12 native OS pilot: buffered belt route, safe configuration and pinned flow."""
from pathlib import Path
import os,subprocess as sp,tempfile,shlex,time,json,hashlib,traceback
from PIL import Image
from native_pilot import Pilot
R=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',R/'pruebas-alpha12/construccion-linux')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',R/'target/release/autofact')).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];shots=[];p=None
with tempfile.TemporaryDirectory(prefix='autofact-construction-')as tmp:
 t=Path(tmp);data=t/'Partida José';qa=t/'observacion';env=dict(os.environ,DISPLAY=os.environ.get('DISPLAY',':99'),LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa))
 fixture=t/'fixture.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto ore 1 0 0 8 0\nSILO 11 4 0 0\nASSEMBLER 9 8 2 S gear 0 0 0 0 0 0\nASSEMBLER 14 8 1 E wire 0 0 0 0 0 0\nASSEMBLER 19 8 1 E wire 0 0 0 0 1 0\nBACKPACK 0 8 0 0 0 0 0 0 0\n')
 sp.run([*RUNNER,str(BIN),'--import-legacy','Z:'+fixture.as_posix()if RUNNER else str(fixture)],env=env,capture_output=True,text=True,check=True)
 pilot=Pilot(qa,env);log=(OUT/'game.log').open('w');trace=(OUT/'acciones.jsonl').open('w')
 def record(a,s=None):
  s=s or pilot.state();trace.write(json.dumps({'action':a,'state':s},ensure_ascii=False)+'\n');trace.flush();return s
 def key(k):return record('key '+k,pilot.key(k))
 def click(a):return record('click '+a,pilot.click(a))
 def check(n,v):assert v,n;checks.append(n)
 def shot(n):pilot.shot(OUT/(n+'.png'));shots.append(n+'.png');record('screenshot '+n)
 def resize(w,h):
  if RUNNER:pilot.cmd(*RUNNER,str(R/'target/x86_64-pc-windows-gnu/release/examples/native_window_resize.exe'),str(pilot.state()['pid']),str(w),str(h))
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
 def inspect(cell):
  # Cycle the actual input alert. It selects and centers the real machine without
  # relying on projection-specific pixel panning or camera-inertia timing.
  for _ in range(5):
   click('LocateIssue(Input)')
   title=pilot.state()['flow']['title']
   if title.startswith('Ensambladora ('+str(cell[0])+', '+str(cell[1])+')'):
    return record('inspect '+str(cell))
   key('Escape')
  raise AssertionError('input alert did not reach '+str(cell))
 try:
  launch();key('F5');save=data/'autofact.map';slot=save.read_bytes();world=pilot.state()['world_signature'];player=pilot.state()['player'];base_entities=pilot.state()['entities'];resize(1600,1200)
  click('System');click('Settings');click('UiScale(150)');key('Escape');click('LocateIssue(Output)');key('Escape');key('1');pilot.move(*probe((6,4)));pilot.refresh()
  if pilot.state()['build_mode']=='Sandbox':key('m');pilot.move(*probe((6,4)));pilot.refresh()
  # Ensure cost mode by explicit preview and eight starting plates.
  check('default_legacy_drag_preserved_until_opt_in',not pilot.state()['belt_route_mode']);click('BeltRouteMode');check('route_mode_opt_in',pilot.state()['belt_route_mode']);before=pilot.state()['world_signature'];s=drag_begin((2,6),(10,6));check('preview_does_not_place_while_held',s['world_signature']==before and s['entities']==base_entities);check('aggregate_budget_or_blocked_path_refuses_whole_route',s['belt_route']['blocked']==0 and 'TODO el tramo'in s['belt_route']['error']);shot('01-tramo-rechazado');release();check('rejected_route_does_not_partially_spend_or_build',pilot.state()['world_signature']==before and pilot.state()['entities']==base_entities)
  # Start real route, cross System UI while held, return to world and release.
  drag_begin((6,6),(10,6));r=next(h['rect']for h in pilot.state()['hits']if h['action']=='System');pilot.move(r[0]+r[2]//2,r[1]+r[3]//2);pilot.wait(lambda s:s['belt_route']is None);pilot.move(*probe((10,6)));pilot.refresh();release();check('crossing_ui_cancels_entire_held_gesture',pilot.state()['world_signature']==before and not any(h['action']=='Lifecycle(RequestExit)'for h in pilot.state()['hits']));shot('02-gesto-cancelado')
  s=drag_begin((6,6),(10,4));check('horizontal_first_elbow_has_exact_turn',s['belt_route']['cells'][4]==[10,6,'N']and s['belt_route']['cells'][-1]==[10,4,'E'] and s['world_signature']==before);key('Escape');release();check('escape_cancels_preview_without_mutation',pilot.state()['world_signature']==before);key('1')
  s=drag_begin((6,4),(10,4));check('five_cells_exact_cost_and_no_premature_build',len(s['belt_route']['cells'])==5 and s['belt_route']['cost'].startswith('5 Placa de Hierro') and s['world_signature']==before and s['belt_route']['error']is None);check('route_arrows_connect_each_next_cell',all(c[2]=='E'for c in s['belt_route']['cells']));shot('03-tramo-listo');im=Image.open(OUT/shots[-1]).convert('RGB');check('route_preview_has_real_cyan_pixels',sum(g>140 and b>120 and r<g*.8 for r,g,b in im.crop((300,350,1200,850)).getdata())>30);release();committed=pilot.wait(lambda s:s['entities']==base_entities+5);check('route_receipt_confirms_full_count',committed['receipt']is not None and committed['belt_action_feedback']['phase']=='Applied' and committed['belt_action_feedback']['kind']=='Build' and '5 cintas colocadas' in committed['receipt']['detail'] and 'Materiales cobrados: 5 Placa de Hierro' in committed['receipt']['detail']);key('F5');built=save.read_bytes();lines=built.decode().splitlines();back=next(x.split()for x in lines if x.startswith('BACKPACK '));check('commit_spends_exactly_five_plates',int(back[2])==3);shot('04-tramo-colocado')
  before=pilot.state()['world_signature'];s=drag_begin((6,4),(10,4));check('existing_belts_report_blocked_without_reorientation',s['belt_route']['blocked']==5 and 'Cinta existente'in s['belt_route']['error']);release();check('blocked_existing_route_changes_nothing',pilot.state()['world_signature']==before)
  key('Escape');inspect((9,8));check('source_recipe_and_direction_observed','Engranaje'in pilot.state()['selected_configuration']and pilot.state()['selected_configuration'].endswith('S'));button_scroll('CopyConfiguration');check('copy_is_read_only',pilot.state()['world_signature']==before and 'Engranaje'in pilot.state()['copied_configuration']);shot('05-ajustes-copiados');key('Escape')
  # Inspector from OS click, not dispatch. Copy target is deliberately empty.
  inspect((14,8));check('empty_target_compatible',pilot.state()['paste_reason']=='OK');button_scroll('PasteConfiguration');check('paste_applies_recipe_and_direction','Engranaje'in pilot.state()['selected_configuration']and pilot.state()['selected_configuration'].endswith('S'));check('paste_confirmation_visible_in_inspector','CONFIGURACIÓN APLICADA'in pilot.state()['configuration_result']);shot('06-ajustes-aplicados');key('Escape')
  inspect((19,8));before=pilot.state()['world_signature'];check('loaded_target_refuses_recipe_change','Vacía la máquina'in pilot.state()['paste_reason']);
  for _ in range(12):
   if any(h['action']=='PasteConfiguration'for h in pilot.state()['hits']):break
   pilot.move(800,600);pilot.cmd('xdotool','click','5');pilot.refresh()
  check('unsafe_paste_button_disabled',any(h['action']=='PasteConfiguration'and not h['enabled']for h in pilot.state()['hits']));shot('07-no-transfiere-inventario');key('Escape');check('refused_paste_does_not_mutate',pilot.state()['world_signature']==before)
  click('LocateIssue(Output)');button_scroll('ShowConnections');s=pilot.state();check('selected_connections_pin_without_modal',s['connections_pinned']and s['flow_visible']and s['flow']['title'].startswith('Horno (4, 4)'));pilot.move(900,350);pilot.refresh();check('pinned_flow_survives_pointer_moving',pilot.state()['flow']is not None and pilot.state()['flow']['outputs'][0]['accepts']is True);shot('08-conexiones-fijadas');resize(800,600);check('pinned_flow_survives_autofit',pilot.state()['effective_scale']==100 and pilot.state()['connections_pinned']);shot('09-conexiones-800');key('Escape');check('escape_clears_pinned_connections',not pilot.state()['connections_pinned']);resize(1600,1200)
  # Productive chain proof; eight plates travel over all five new belts.
  key('space');pilot.wait(lambda s:any(t['cell']==[11,4]and t['stored']==8 for t in s['world_targets']),timeout=90);key('space');key('F5');saved=save.read_bytes();(OUT/'cadena-guardada.map').write_bytes(saved);check('five_belt_chain_delivers_all_eight_plates',any(t['cell']==[11,4]and t['stored']==8 for t in pilot.state()['world_targets']));check('camera_and_configuration_never_teleport_player',pilot.state()['player']==player);shot('10-produccion-real');exit_clean();launch();check('save_survives_process_restart',save.read_bytes()==saved and any(t['cell']==[11,4]and t['stored']==8 for t in pilot.state()['world_targets']));check('temporary_tools_not_persisted',not pilot.state()['belt_route_mode']and pilot.state()['copied_configuration']is None and not pilot.state()['connections_pinned']);exit_clean();log.flush();check('expected_renderer',('Renderer: CPU diagnóstico 2D'if CPU else'Renderer: OpenGL 3.3;')in(OUT/'game.log').read_text())
  result={'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'platform':'Windows PE / Wine'if RUNNER else'Linux ELF','backend':'CPU diagnostic'if CPU else'OpenGL / Mesa software','checks':checks,'process_launches':2,'screenshots':shots,'limits':['not real Windows, physical GPU, DPI or performance certification','route max64 horizontal-first elbow; last output uses direction captured at press','existing belts rejected, never reoriented by planned route','copy only assembler recipe or smelter mode plus orientation; incompatible loaded recipe changes rejected','connections acceptance instantaneous, no reserved throughput']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
 except Exception:
  try:shot('FALLO')
  except Exception:pass
  (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
 finally:
  try:pilot.cmd('xdotool','mouseup','1')
  except Exception:pass
  if p is not None and p.poll()is None:p.terminate();p.wait(timeout=12)
  trace.close();log.close()
