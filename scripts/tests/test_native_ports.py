#!/usr/bin/env python3
"""Actual native-window flow diagnosis -> repair -> run -> save/restart. No dispatch cheats."""
from pathlib import Path
import os,subprocess as sp,tempfile,shlex,time,json,hashlib,traceback
from PIL import Image
from native_pilot import Pilot
R=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',R/'pruebas-alpha8/puertos-linux')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir()),'Fresh evidence directory required'
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',R/'target/release/autofact')).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];shots=[];p=None
with tempfile.TemporaryDirectory(prefix='autofact-flow-')as tmp:
 t=Path(tmp);data=t/'Fábrica José';qa=t/'observacion';env=dict(os.environ,DISPLAY=os.environ.get('DISPLAY',':99'),LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa))
 fixture=t/'fixture.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto ore 1 0 0 8 0\nSILO 7 4 0 0\nASSEMBLER 9 8 2 E circuit 0 0 0 0 0 0\nBACKPACK 0 24 0 8 0 0 0 0 0\n')
 sp.run([*RUNNER,str(BIN),'--import-legacy','Z:'+fixture.as_posix()if RUNNER else str(fixture)],env=env,capture_output=True,text=True,check=True)
 pilot=Pilot(qa,env);log=(OUT/'game.log').open('w');trace=(OUT/'acciones.jsonl').open('w')
 def record(a,s=None):
  s=s or pilot.state();trace.write(json.dumps({'action':a,'state':s},ensure_ascii=False)+'\n');trace.flush();return s
 def key(k):return record('key '+k,pilot.key(k))
 def click(a):
  pilot.click(a);return record('click '+a,pilot.refresh())
 def check(n,v):assert v,n;checks.append(n)
 def shot(n):pilot.shot(OUT/(n+'.png'));shots.append(n+'.png');record('screenshot '+n)
 def hover(cell):
  target=next(x for x in pilot.state()['world_targets']if x['cell']==list(cell));pilot.move(*target['screen']);pilot.refresh();s=pilot.wait(lambda s:s['flow_visible']and s['flow']is not None);return record('hover '+str(cell),s)
 def launch():
  global p
  (qa/'state.json').unlink(missing_ok=True);p=sp.Popen([*RUNNER,str(BIN),*(['--cpu']if CPU else[])],env=env,cwd=t,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',timeout=25);pilot.cmd('xdotool','windowfocus',pilot.window());time.sleep(2);pilot.refresh();pilot.point(1090,800);pilot.refresh();assert pilot.state()['screen']=='Start';record('launch and actual background activation click');key('F9');pilot.wait(lambda s:s['screen']=='Playing');key('space');pilot.wait(lambda s:s['paused'])
 def exit_clean():
  click('System');pilot.wait(lambda s:any(h['action']=='Lifecycle(RequestExit)'for h in s['hits']));record('exit',pilot.click('Lifecycle(RequestExit)',settle=False));assert p.wait(timeout=15)==0
 try:
  launch();key('F5');save=data/'autofact.map';baseline=save.read_bytes();world=pilot.state()['world_signature'];player=pilot.state()['player']
  s=hover((4,4));d=s['flow'];check('two_exact_smelter_outputs', [x['cell']for x in d['outputs']]==[[6,4],[6,5]]);check('six_legal_input_cells_and_arm_exception',len(d['inputs'])==6 and 'cualquier cara'in d['input']);check('missing_receiver_reports_no_acceptance',all(x['accepts']is False for x in d['outputs']));shot('01-salida-sin-receptor')
  im=Image.open(OUT/shots[-1]).convert('RGB');colors=list(im.crop((20,540,720,710)).getdata());check('real_flow_card_pixels_visible',sum(g>100 and g>r*1.2 for r,g,b in colors)>20)
  out=d['outputs'][0]['screen'];target=next(x for x in s['world_targets']if x['cell']==[4,4]);pilot.point(*target['screen']);pilot.refresh();s=pilot.state();check('inspector_explains_ports_and_blockage',s['flow']is not None and 'Salida llena'in s['flow']['diagnosis']and not s['flow_visible']);shot('02-inspector-causa');key('Escape')
  hover((9,8));s=pilot.state();check('tier_two_has_three_outputs_and_nine_input_cells',len(s['flow']['outputs'])==3 and len(s['flow']['inputs'])==9);check('recipe_missing_quantities_are_specific','1 Engranaje'in s['flow']['diagnosis']and '2 Cable'in s['flow']['diagnosis']);target=next(t for t in s['world_targets']if t['cell']==[9,8]);pilot.point(*target['screen']);pilot.refresh();check('assembler_inspector_exposes_recipe_diagnostic',not pilot.state()['flow_visible']and 'Falta para un ciclo'in pilot.state()['flow']['diagnosis']);shot('03-receta-faltante');key('Escape')
  key('F4');check('atlas_suppresses_world_port_card',not pilot.state()['flow_visible']);key('F4');key('F5');check('inspection_changes_neither_world_player_nor_save',pilot.state()['world_signature']==world and pilot.state()['player']==player and save.read_bytes()==baseline)
  # Place the missing belt with actual mouse + construction key. Sandbox costs off only in this fixture.
  key('m');key('1');pilot.move(*out);pilot.refresh();check('repair_site_is_valid',pilot.state()['placement']=='OK');before=pilot.state()['entities'];pilot.point(*out);pilot.wait(lambda s:s['entities']==before+1);key('Escape');s=hover((4,4));check('new_belt_is_compatible_receiver',s['flow']['outputs'][0]['accepts']is True);shot('04-salida-reparada')
  # Deliberate simulation: the previously stuck eight plates must reach the real silo.
  key('space');pilot.wait(lambda s:any(t['cell']==[7,4] and t['stored']==8 for t in s['world_targets']),timeout=60);key('space');pilot.wait(lambda s:s['paused']);key('F5');saved=save.read_bytes();lines=saved.decode().splitlines();sm=next(x.split()for x in lines if x.startswith('SMELTER2 4 4 '));silo=next(x.split()for x in lines if x.startswith('SILO2 7 4 '));record('saved flow '+repr([sm,silo]));(OUT/'cadena-guardada.map').write_bytes(saved);check('running_chain_delivers_all_eight_plates',int(sm[9])==0 and int(silo[4])==8);check('repair_only_adds_one_entity',pilot.state()['entities']==before+1);shot('05-cadena-en-marcha')
  exit_clean();launch();s=hover((4,4));check('repaired_factory_survives_process_restart',s['entities']==before+1 and save.read_bytes()==saved and s['flow']['outputs'][0]['cell']==[6,4]);shot('06-reapertura');exit_clean();log.flush();check('expected_renderer',('Renderer: CPU diagnóstico 2D'if CPU else'Renderer: OpenGL 3.3;')in(OUT/'game.log').read_text())
  result={'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'platform':'Windows PE / Wine'if RUNNER else'Linux ELF','backend':'CPU'if CPU else'OpenGL / Mesa software','checks':checks,'process_launches':2,'screenshots':shots,'limits':['not real Windows/GPU/DPI','flow preview is instantaneous, not reserved capacity or throughput','unsupported receiver types return unknown, not incompatible','global UI scaling not implemented']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
 except Exception:
  try:shot('FALLO')
  except Exception:pass
  (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
 finally:
  if p is not None and p.poll()is None:p.terminate();p.wait(timeout=12)
  trace.close();log.close()
