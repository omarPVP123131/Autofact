#!/usr/bin/env python3
"""Alpha.11: actual OS input, native rendering, exact causes and safe diagnosis.
No game-side commands. Fixtures enter through the public legacy importer.
"""
from pathlib import Path
import os, subprocess as sp, tempfile, shlex, time, json, hashlib, traceback
from PIL import Image
from native_pilot import Pilot
R=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',R/'pruebas-alpha11/diagnostico-linux')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',R/'target/release/autofact')).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];shots=[];p=None;launches=0
with tempfile.TemporaryDirectory(prefix='autofact-diagnosis-')as tmp:
 t=Path(tmp);data=t/'Partida José';qa=t/'observacion';env=dict(os.environ,DISPLAY=os.environ.get('DISPLAY',':99'),LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa))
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
 def import_fixture(text):
  fixture=t/'fixture.map';fixture.write_text(text);sp.run([*RUNNER,str(BIN),'--import-legacy','Z:'+fixture.as_posix()if RUNNER else str(fixture)],env=env,capture_output=True,text=True,check=True)
 def launch():
  global p,launches
  (qa/'state.json').unlink(missing_ok=True);p=sp.Popen([*RUNNER,str(BIN),*(['--cpu']if CPU else[])],env=env,cwd=t,stdout=log,stderr=log);launches+=1;pilot.wait(lambda s:s['screen']=='Start',timeout=40);pilot.cmd('xdotool','windowfocus',pilot.window());time.sleep(2);pilot.point(1090,800);pilot.refresh();key('F9');pilot.wait(lambda s:s['screen']=='Playing');key('space');pilot.wait(lambda s:s['paused'])
 def exit_clean():
  click('System');record('exit request',pilot.click('Lifecycle(RequestExit)',settle=False));assert p.wait(timeout=20)==0
 def scroll_down():
  pilot.move(pilot.state()['physical_viewport'][0]//2,pilot.state()['physical_viewport'][1]//2)
  for _ in range(10):pilot.cmd('xdotool','click','5');pilot.refresh()
 def d():return pilot.state()['production_diagnosis']
 try:
  import_fixture('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto ore 1 0 0 8 0\nSILO 7 4 0 0\nASSEMBLER 9 8 2 E circuit 0 0 0 0 0 0\nASSEMBLER 15 4 1 E wire 0 1 0 0 0 0\nLAB 20 4 E 0 0 1\nBACKPACK 0 0 0 0 0 0 0 0 0\n')
  launch();key('F5');save=data/'autofact.map';slot=save.read_bytes();world=pilot.state()['world_signature'];player=pilot.state()['player'];resize(1600,1200)
  click('System');click('Settings');click('UiScale(150)');key('Escape')
  click('LocateIssue(Output)');s=pilot.state();check('alert_selects_real_full_furnace',s['flow']['title'].startswith('Horno (4, 4)') and d()['primary']=='Salida llena');check('full_output_exact_inventory_and_batch','Salida almacenada: 8/8 Placa de Hierro' in d()['explanation']and 'Próximo lote: 1'in d()['explanation']);check('missing_input_retained_as_secondary',any(n['item']=='Mineral de Hierro'and n['missing']==1 for n in d()['needs']));shot('01-salida-y-requisitos')
  out=s['flow']['outputs'][0]['screen'];key('Escape');pilot.move(*next(t['screen']for t in pilot.state()['world_targets']if t['cell']==[4,4]));pilot.refresh();pilot.refresh();s=pilot.state();badges=[h for h in s['hits']if h['action']=='InspectMachine(4, 4)'];check('distinct_output_badge_is_real_click_target',len(badges)==1 and badges[0]['label'].startswith('OUT'));shot('02-indicadores-en-mundo');r=badges[0]['rect'];im=Image.open(OUT/shots[-1]).convert('RGB');pixels=list(im.crop((r[0],r[1],r[0]+r[2],r[1]+r[3])).getdata());check('output_badge_matches_red_status_lamp',sum(red>170 and green<red*.5 and blue<green for red,green,blue in pixels)>25);click('InspectMachine(4, 4)');check('badge_opens_exact_diagnostic',d()['primary']=='Salida llena');key('Escape')
  click('LocateIssue(Input)');s=pilot.state();check('input_alert_locates_actual_recipe',s['flow']['title'].startswith('Ensambladora (9, 8)'));needs={n['item']:n for n in d()['needs']};check('recipe_counts_are_not_generic',needs['Engranaje']=={'item':'Engranaje','available':0,'required':1,'missing':1} and needs['Cable']['missing']==2 and needs['Cable']['required']==2);check('primary_precedes_secondary_details',d()['explanation'].startswith('PRIORIDAD: Faltan insumos de receta.'));shot('03-cantidades-por-receta');scroll_down();s=pilot.state();check('scrolled_inspector_retains_close_control',any(h['action']=='Close'and h['enabled']for h in s['hits']));shot('04-controles-tras-desplazar');click('Close');check('close_after_scroll_is_safe',pilot.state()['production_diagnosis']is None or pilot.state()['flow_visible'])
  # Pause/resume one actual machine using its inspector, not a QA mutation.
  click('LocateIssue(Input)');scroll_down();click('Command(36)');check('manual_pause_is_not_missing_material_alarm',d()['primary']=='Pausada por ti'and d()['issue']is None and any(n['missing']>0 for n in d()['needs']));shot('05-pausa-y-pendientes');click('Command(36)');key('Escape')
  # Healthy state only appears on hover, without promising motion while globally paused.
  click('LocateIssue(Project)');check('lab_reports_project_and_exact_chip_requirement',d()['issue']=='Project'and d()['needs'][0]['item']=='Chip'and d()['needs'][0]['missing']==1);shot('06-laboratorio');key('Escape')
  # Return to furnace and test compact, scrollable diagnostic at the auto-fit scale.
  click('LocateIssue(Output)');resize(800,600);check('small_inspector_keeps_effective_scale_and_primary',pilot.state()['effective_scale']==100 and d()['primary']=='Salida llena');shot('07-diagnostico-800');scroll_down();check('small_inspector_can_close_after_scroll',any(h['action']=='Close'for h in pilot.state()['hits']));click('Close');resize(1600,1200)
  # All explanation, alerts and focus must be observational; only manual toggle was roundtripped.
  key('F5');check('diagnosis_does_not_change_factory_save_or_player',save.read_bytes()==slot and pilot.state()['world_signature']==world and pilot.state()['player']==player)
  # Actual repair of full output and real eight-plate delivery, not just UI changes.
  click('LocateIssue(Output)');out=pilot.state()['flow']['outputs'][0]['screen'];key('Escape');key('1');pilot.move(*out);pilot.refresh();
  if 'insuficientes'in pilot.state()['placement']:key('m');pilot.move(*out);pilot.refresh()
  check('repair_site_valid',pilot.state()['placement']=='OK');pilot.point(*out);pilot.refresh();key('Escape');click('LocateIssue(Output)');check('new_receiver_accepts_without_claiming_throughput',pilot.state()['flow']['outputs'][0]['accepts']is True);key('Escape');key('space');pilot.wait(lambda s:any(t['cell']==[7,4]and t['stored']==8 for t in s['world_targets']),timeout=60);key('space');key('F5');saved=save.read_bytes();check('real_output_repair_delivers_all_eight_plates',any(t['cell']==[7,4]and t['stored']==8 for t in pilot.state()['world_targets']));shot('08-cadena-reparada');exit_clean()
  launch();check('repaired_factory_survives_restart',save.read_bytes()==saved and any(t['cell']==[7,4]and t['stored']==8 for t in pilot.state()['world_targets']));exit_clean()
  # A different save exercises simultaneous off-grid + full-output + missing inputs.
  (OUT/'cadena-reparada.map').write_bytes(saved)
  data=t/'Energía José';env['AUTOFACT_DATA_DIR']='Z:'+data.as_posix()if RUNNER else str(data);save=data/'autofact.map'
  import_fixture('# Autofact save v11\nCONFIG require_power 1\nCONFIG require_veins 0\nASSEMBLER 40 40 1 E circuit 0 0 1 0 10 0\nBACKPACK 0 0 0 0 0 0 0 0 0\n')
  launch();key('F5');power_slot=save.read_bytes();power_player=pilot.state()['player'];click('LocateIssue(Power)');check('power_primary_is_entity_specific',d()['primary']=='Fuera de la red'and pilot.state()['flow']['title'].startswith('Ensambladora (40, 40)'));check('power_does_not_hide_other_failures','Salida almacenada: 10/10 Chip'in d()['explanation']and any(n['missing']>0 for n in d()['needs']));check('partial_input_counts_are_exact',any(n['item']=='Cable'and n['available']==1 and n['missing']==1 for n in d()['needs']));shot('09-energia-y-bloqueos');scroll_down();click('Close');key('F5');check('offgrid_diagnosis_is_read_only',save.read_bytes()==power_slot and pilot.state()['player']==power_player);exit_clean()
  # Thermal source: real alert focus, wood-only repair, pause and read-only explanation.
  data=t/'Generador José';env['AUTOFACT_DATA_DIR']='Z:'+data.as_posix()if RUNNER else str(data);save=data/'autofact.map'
  import_fixture('# Autofact save v11\nCONFIG require_power 1\nCONFIG require_veins 0\nCOAL_GEN 40 40 E 0 0 0 4\nBACKPACK 0 0 0 0 0 0 0 0 4\n')
  launch();click('LocateIssue(Input)');check('generator_empty_fuel_is_actionable_input_alert',d()['primary']=='Sin combustible'and d()['issue']=='Input');check('generator_reports_or_fuel_not_and_inputs',not d()['needs']and 'Carbón 0/'in d()['explanation']and 'Xeno-Madera 0/'in d()['explanation']and 'Mochila: 0 Carbón / 4 Xeno-Madera'in d()['explanation']);shot('10-generador-sin-combustible')
  key('F5');generator_slot=save.read_bytes();generator_player=pilot.state()['player'];scroll_down();click('Command(36)');check('generator_manual_pause_suppresses_alarm_but_retains_missing_fuel',d()['primary']=='Pausada por ti'and d()['issue']is None and 'Carbón O Xeno-Madera'in d()['explanation']);click('Command(36)');key('F5');check('generator_inspection_and_pause_roundtrip_do_not_change_save',save.read_bytes()==generator_slot and pilot.state()['player']==generator_player)
  click('Command(37)');check('wood_only_repair_removes_no_coal_false_alarm',d()['primary']=='En espera de demanda'and d()['issue']is None and 'Xeno-Madera 4/'in d()['explanation']);check('generator_is_not_mistaken_for_offgrid_consumer','Fuera de la red'not in d()['explanation']and 'Red de ESTE generador (40, 40)'in d()['explanation']);check('global_pause_and_capacity_are_not_generation_claims','La pausa global detiene'in d()['explanation']and 'no potencia entregada medida'in d()['explanation']);
  for _ in range(10):pilot.cmd('xdotool','click','4');pilot.refresh()
  shot('11-generador-reparado-con-madera')
  key('F5');wood_slot=save.read_bytes();scroll_down();key('F5');check('fueled_generator_diagnosis_is_read_only',save.read_bytes()==wood_slot);key('Escape');exit_clean()
  log.flush();check('expected_renderer',('Renderer: CPU diagnóstico 2D'if CPU else'Renderer: OpenGL 3.3;')in(OUT/'game.log').read_text())
  result={'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'platform':'Windows PE / Wine'if RUNNER else'Linux ELF','backend':'CPU diagnostic'if CPU else'OpenGL / Mesa software','checks':checks,'process_launches':launches,'screenshots':shots,'limits':['not real Windows, physical GPU, DPI or performance certification','status reflects prerequisites, not guaranteed throughput','unknown receivers remain unknown','global pause stops simulation even if machine prerequisites ready']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
 except Exception:
  try:shot('FALLO')
  except Exception:pass
  (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
 finally:
  if p is not None and p.poll()is None:p.terminate();p.wait(timeout=12)
  trace.close();log.close()
