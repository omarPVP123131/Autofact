#!/usr/bin/env python3
"""Alpha.10: get lost/return, plan/rotate/place/remove and save/reopen with real OS input."""
from pathlib import Path
import os,subprocess as sp,tempfile,shlex,time,json,hashlib,traceback
from PIL import Image
from native_pilot import Pilot
R=Path(__file__).resolve().parents[1];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',R/'pruebas-alpha10/guia-linux')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir()),'Empty evidence directory required'
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',R/'target/release/autofact')).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];shots=[];p=None
with tempfile.TemporaryDirectory(prefix='autofact-guide-')as tmp:
 t=Path(tmp);data=t/'Partida José';qa=t/'observacion';env=dict(os.environ,DISPLAY=os.environ.get('DISPLAY',':99'),LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa))
 fixture=t/'fixture.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto ore 1 0 0 8 0\nSILO 7 4 0 0\nASSEMBLER 9 8 2 E circuit 0 0 0 0 0 0\nBACKPACK 0 0 0 0 0 0 0 0 0\n')
 sp.run([*RUNNER,str(BIN),'--import-legacy','Z:'+fixture.as_posix()if RUNNER else str(fixture)],env=env,capture_output=True,text=True,check=True)
 pilot=Pilot(qa,env);log=(OUT/'game.log').open('w');trace=(OUT/'acciones.jsonl').open('w')
 def record(a,s=None):
  s=s or pilot.state();trace.write(json.dumps({'action':a,'state':s},ensure_ascii=False)+'\n');trace.flush();return s
 def key(k):return record('key '+k,pilot.key(k))
 def click(a):
  if a=='FollowEngineer':
   hits=[h for h in pilot.state()['hits']if h['action']==a and h['label']=='Seguirme'];assert len(hits)==1;r=hits[0]['rect'];return record('click radar Seguirme',pilot.point(r[0]+r[2]//2,r[1]+r[3]//2))
  return record('click '+a,pilot.click(a))
 def check(n,v):assert v,n;checks.append(n)
 def shot(n):pilot.shot(OUT/(n+'.png'));shots.append(n+'.png');record('screenshot '+n)
 def resize(w,h):
  if RUNNER:pilot.cmd(*RUNNER,str(R/'target/x86_64-pc-windows-gnu/release/examples/native_window_resize.exe'),str(pilot.state()['pid']),str(w),str(h))
  else:
   pilot.cmd('xdotool','windowsize',pilot.window(),str(w),str(h));pilot.cmd('xdotool','windowmove',pilot.window(),'0','0')
  pilot.wait(lambda s:s['physical_viewport']==[w,h]);pilot.refresh();return record('resize '+str([w,h]))
 def receipt(title):return pilot.wait(lambda s:s['receipt']is not None and s['receipt']['title']==title and s['receipt']['visible'])
 def launch():
  global p
  (qa/'state.json').unlink(missing_ok=True);p=sp.Popen([*RUNNER,str(BIN),*(['--cpu']if CPU else[])],env=env,cwd=t,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',timeout=35);pilot.cmd('xdotool','windowfocus',pilot.window());time.sleep(2);pilot.point(1090,800);pilot.refresh();key('F9');pilot.wait(lambda s:s['screen']=='Playing');key('space');pilot.wait(lambda s:s['paused'])
 def exit_clean():
  click('System');record('exit request',pilot.click('Lifecycle(RequestExit)',settle=False));assert p.wait(timeout=20)==0
 def planned():return pilot.wait(lambda s:s['planned_build']is not None)['planned_build']
 try:
  launch();key('F5');save=data/'autofact.map';slot=save.read_bytes();world=pilot.state()['world_signature'];player=pilot.state()['player'];entities=pilot.state()['entities'];resize(1600,1200)
  click('System');click('Settings');click('UiScale(150)');key('Escape');check('global_scale_retained_in_guidance',pilot.state()['effective_scale']==150)
  # Independent atlas camera creates a far destination without walking or teleporting.
  key('F4')
  for _ in range(3):click('MapZoom(false)')
  click('MapPan(1, 0)');s=pilot.state();r=next(h['rect']for h in s['hits']if h['action']=='MapSurface');pilot.point(r[0]+r[2]//2,r[1]+r[3]//2);pilot.refresh();click('MarkerAdd');click('MarkerGuide');click('FollowEngineer');s=pilot.wait(lambda s:s['beacon']is not None and s['beacon']['offscreen']);distance=s['beacon']['distance'];check('offscreen_destination_has_arrow_distance_and_click_target',distance>20 and any(h['action']=='FocusDestination'for h in s['hits']));shot('01-destino-fuera-de-vista');im=Image.open(OUT/shots[-1]).convert('RGB');x,y=map(int,s['beacon']['screen']);pixels=list(im.crop((x-24,y-24,x+24,y+24)).getdata());check('arrow_has_real_cyan_pixels',sum(g>140 and b>140 and r<g*.85 for r,g,b in pixels)>12)
  before_arrow=s['beacon']['arrow']
  if CPU:
   pilot.move(800,540);pilot.cmd('xdotool','click','4');pilot.refresh();pilot.refresh();s=pilot.state();check('beacon_survives_cpu_camera_zoom',s['beacon']is not None and abs(s['beacon']['distance']-distance)<.01)
  else:
   key('u');s=pilot.state();check('arrow_tracks_camera_orbit',s['beacon']is not None and sum(abs(a-b)for a,b in zip(before_arrow,s['beacon']['arrow']))>.01)
  shot('02-camara-y-destino')
  before_camera=s['camera'];click('FocusDestination');s=pilot.state();check('beacon_click_focuses_destination_without_teleport',s['camera']!=before_camera and s['player']==player and s['beacon']is not None and abs(s['beacon']['distance']-distance)<.01);click('FollowEngineer');check('return_to_engineer_preserves_factory',pilot.state()['world_signature']==world and pilot.state()['player']==player)
  resize(800,600);s=pilot.state();b=s['beacon'];check('beacon_stays_inside_small_window',b is not None and b['rect'][0]>=0 and b['rect'][1]>=0 and b['rect'][0]+b['rect'][2]<=800 and b['rect'][1]+b['rect'][3]<=600);shot('03-guia-compacta');resize(1600,1200)
  # An actual production alert re-queries the machine, selects it and explains the cause.
  click('LocateIssue(Output)');s=pilot.state();check('alert_opens_exact_machine_diagnosis',s['flow']is not None and s['flow']['title'].startswith('Horno (4, 4)') and 'Salida llena'in s['flow']['diagnosis']);out=s['flow']['outputs'][0]['screen'];key('Escape');key('1');pilot.move(*out);pilot.refresh();d=planned();check('preview_matches_missing_belt_cell',d['anchor']==[6,4]and d['valid']);check('belt_previews_real_next_cell_without_inventing_material',d['outputs'][0]['cell']==[7,4]and d['outputs'][0]['accepts']is None and 'material por evaluar'in d['connections']);shot('04-vista-previa-este')
  key('r');d=planned();s=receipt('ORIENTACIÓN ACTUALIZADA');check('rotation_updates_preview_before_placing',d['outputs'][0]['cell']==[6,5]and s['entities']==entities);shot('05-giro-confirmado')
  for _ in range(3):key('r')
  pilot.move(*out);pilot.refresh();d=planned();check('four_turns_restore_output_geometry',d['outputs'][0]['cell']==[7,4]);pilot.cmd('xdotool','mousedown','1')
  try:pilot.wait(lambda s:s['entities']==entities+1 and s['receipt']is not None)
  finally:pilot.cmd('xdotool','mouseup','1')
  pilot.refresh();s=receipt('COLOCADO');check('placement_receipt_follows_real_entity_creation',s['entities']==entities+1 and 'Cinta'in s['receipt']['detail'])
  # A displayed receipt owns its pixels; clicks cannot demolish/build through it.
  r=next(h['rect']for h in s['hits']if h['label']=='Confirmación de acción');pilot.cmd('xdotool','mousemove','--window',pilot.window(),str(r[0]+r[2]//2),str(r[1]+r[3]//2));s=pilot.state();assert s['receipt']is not None and s['receipt']['remaining']>.2,'Receipt expired before press; refusing stale target'
  pilot.cmd('xdotool','mousedown','1')
  try:
   pilot.refresh();record('press receipt while visible; hold through expiry');shot('06-colocacion-confirmada');pilot.wait(lambda s:s['receipt']is None,timeout=8);pilot.refresh();check('receipt_blocks_click_through',pilot.state()['entities']==entities+1)
  finally:pilot.cmd('xdotool','mouseup','1')
  pilot.refresh()

  key('Escape');pilot.move(*out);pilot.refresh();key('r');s=receipt('ORIENTACIÓN ACTUALIZADA');check('existing_belt_rotation_is_confirmed',s['flow']is not None and s['flow']['outputs'][0]['cell']==[6,5]);key('x');pilot.move(*out);pilot.refresh();pilot.point(*out);pilot.refresh();s=receipt('DESMONTADO');check('demolition_receipt_follows_actual_removal',s['entities']==entities);shot('07-desmontaje-confirmado');im=Image.open(OUT/shots[-1]).convert('RGB');r=next(h['rect']for h in s['hits']if h['label']=='Confirmación de acción');pixels=list(im.crop((r[0],r[1],r[0]+r[2],r[1]+r[3])).getdata());check('demolition_confirmation_has_real_amber_pixels',sum(r>150 and r>g*1.1 and b<g for r,g,b in pixels)>30)
  key('Escape');pilot.wait(lambda s:s['receipt']is None,timeout=8);check('receipt_expires_while_world_is_paused',pilot.state()['paused'])
  # Cost mode, zero inventory, empty site: a failed build is never labelled placed.
  key('m');key('6');s=pilot.state();site=next(v['screen']for v in s['placement_probes']if v['cell']==[10,4]);pilot.move(*site);pilot.refresh();d=planned();check('blocked_placement_is_explained_before_click',not d['valid']and 'Huella bloqueada'in d['connections']and 'insuficiente'in pilot.state()['placement'].lower());shot('08-no-se-puede-colocar');pilot.point(*site);pilot.refresh();s=receipt('ACCIÓN NO COMPLETADA');check('failed_build_has_no_success_or_entity',s['entities']==entities and 'insuficiente'in s['receipt']['detail'].lower());shot('09-error-confirmado');key('Escape');key('m');pilot.wait(lambda s:s['receipt']is None,timeout=8)
  key('F5');check('place_rotate_remove_roundtrip_preserves_original_map',save.read_bytes()==slot and pilot.state()['world_signature']==world and pilot.state()['player']==player);exit_clean();launch();s=pilot.state();check('restart_has_no_stale_receipt',s['receipt']is None);check('destination_scale_and_factory_survive_restart',s['destination']is not None and s['ui_scale']==150 and s['world_signature']==world and save.read_bytes()==slot);shot('10-reapertura');exit_clean();log.flush();check('expected_renderer',('Renderer: CPU diagnóstico 2D'if CPU else'Renderer: OpenGL 3.3;')in(OUT/'game.log').read_text())
  report={'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'platform':'Windows PE / Wine'if RUNNER else'Linux ELF','backend':'CPU'if CPU else'OpenGL / Mesa software','checks':checks,'process_launches':2,'screenshots':shots,'sizes_tested':[[1600,1200],[800,600]],'scales_tested':[150],'limits':['not real Windows/physical GPU/OS DPI certification','receipt is last recognised action, not a complete event history','preview acceptance only for known initial assembler material; other materials unknown; no throughput guarantee']};(OUT/'resultados.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report,ensure_ascii=False))
 except Exception:
  try:shot('FALLO')
  except Exception:pass
  (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
 finally:
  if p is not None and p.poll()is None:p.terminate();p.wait(timeout=15)
  trace.close();log.close()
