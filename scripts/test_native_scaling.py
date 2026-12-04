#!/usr/bin/env python3
"""Alpha.9 real OS input, four sizes, shared transform, disk persistence. Read-only telemetry."""
from pathlib import Path
import os,subprocess as sp,tempfile,shlex,time,json,hashlib,traceback
from PIL import Image,ImageChops
from native_pilot import Pilot
R=Path(__file__).resolve().parents[1]
OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',R/'pruebas-alpha9/escala-linux')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir()),'Empty evidence directory required'
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',R/'target/release/autofact')).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1'
checks=[];shots=[];p=None
with tempfile.TemporaryDirectory(prefix='autofact-scale-')as tmp:
 t=Path(tmp);data=t/'Partida José';qa=t/'observacion';env=dict(os.environ,DISPLAY=os.environ.get('DISPLAY',':99'),LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa))
 fixture=t/'fixture.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto ore 1 0 0 8 0\nASSEMBLER 9 8 2 E circuit 0 0 0 0 0 0\nBACKPACK 0 24 0 8 0 0 0 0 0\n')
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
  else:
   pilot.cmd('xdotool','windowsize',pilot.window(),str(w),str(h));pilot.cmd('xdotool','windowmove',pilot.window(),'0','0')
  s=pilot.wait(lambda s:s['physical_viewport']==[w,h],timeout=20);pilot.refresh();pilot.refresh();return record('OS resize '+str([w,h]))
 def settings():
  click('System');click('Settings');return pilot.wait(lambda s:any(h['action']=='UiScale(150)'for h in s['hits']))
 def scroll(n=5):
  w,h=pilot.state()['physical_viewport'];pilot.move(w//2,h*3//4);pilot.cmd('xdotool','click','--repeat',str(n),'--delay','180','5');pilot.refresh();return record('OS wheel down '+str(n),pilot.refresh())
 def launch():
  global p
  (qa/'state.json').unlink(missing_ok=True);p=sp.Popen([*RUNNER,str(BIN),*(['--cpu']if CPU else[])],env=env,cwd=t,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',timeout=35);pilot.cmd('xdotool','windowfocus',pilot.window());time.sleep(2);pilot.point(1090,800);pilot.refresh();record('launch/background activation')
 def enter():key('F9');pilot.wait(lambda s:s['screen']=='Playing');key('space');pilot.wait(lambda s:s['paused'])
 def exit_clean():
  click('System');record('request exit',pilot.click('Lifecycle(RequestExit)',settle=False));assert p.wait(timeout=20)==0
 try:
  launch();enter();key('F5');slot=(data/'autofact.map').read_bytes();world=pilot.state()['world_signature'];player=pilot.state()['player'];resize(1600,1200)
  camera=pilot.state()['camera'];sizes={}
  for scale in [100,125,150]:
   settings();click('UiScale('+str(scale)+')');s=pilot.wait(lambda s:s['ui_scale']==scale and s['effective_scale']==scale);check('exact_scale_'+str(scale),s['effective_scale']==scale);shot('ajustes-'+str(scale));key('Escape');s=pilot.state();check('scale_preserves_camera_'+str(scale),s['camera']==camera)
   sizes[scale]=next(h['rect'][2:]for h in s['hits']if h['action']=='Pause');shot('hud-'+str(scale));click('Pause');pilot.wait(lambda s:not s['paused']);click('Pause');pilot.wait(lambda s:s['paused'])
   # Actual physical world picking, while UI has a different coordinate system.
   target=next(t for t in pilot.state()['world_targets']if t['cell']==[4,4]);pilot.point(*target['screen']);pilot.refresh();s=pilot.state();check('world_pick_and_inspector_'+str(scale),s['flow']is not None and s['flow']['title'].startswith('Horno (4, 4)') and any(h['action']=='Close'for h in s['hits']));key('Escape')
  check('panels_buttons_and_text_visibly_grow',sizes[150][0]>sizes[125][0]>sizes[100][0] and ImageChops.difference(Image.open(OUT/'ajustes-100.png'),Image.open(OUT/'ajustes-150.png')).getbbox()is not None)
  check('scale_changes_preserve_factory_and_player',pilot.state()['world_signature']==world and pilot.state()['player']==player)
  for w,h,effective in [(1100,820,137),(800,600,100),(640,480,80)]:
   resize(w,h);check('auto_fit_'+str(w),pilot.state()['ui_scale']==150 and pilot.state()['effective_scale']==effective)
   settings();s=scroll(8);check('small_settings_scroll_'+str(w),s['settings_scroll']>0 and any(h['action']=='RestoreAlerts'for h in s['hits']));shot('ajuste-ventana-'+str(w));key('Escape')
   key('i');click('Tab(false)');s=pilot.state();check('compact_inventory_collect_visible_'+str(w),any(hit['action']=='Command(22)'and hit['rect'][1]+hit['rect'][3]<=h for hit in s['hits']))
   # Scroll the compact recipe lane, then the building catalogue; no dispatch shortcut.
   pilot.move(w*3//4,h*3//4);pilot.cmd('xdotool','click','--repeat','7','--delay','180','5');pilot.refresh();pilot.refresh();s=record('scroll compact recipes');check('last_recipe_reachable_'+str(w),any(hit['action']=='Craft(5)'for hit in s['hits']));click('Tab(true)');pilot.move(w*3//4,h*3//4);pilot.cmd('xdotool','click','--repeat','30','--delay','90','5');pilot.refresh();pilot.refresh();check('last_building_reachable_'+str(w),any(hit['action']=='Tool(12)'for hit in pilot.state()['hits']));shot('inventario-'+str(w));key('Escape')
   key('F4');click('MarkerAdd');click('MarkerRename');pilot.wait(lambda s:s['editing_marker']);key('Escape');shot('mapa-'+str(w));click('MarkerGuide');s=pilot.state();check('map_navigation_keeps_physical_camera_'+str(w),not s['atlas_open'] and ('view_w: '+str(float(w)))in s['camera'] and ('view_h: '+str(float(h)))in s['camera'] and s['player']==player)
  # Disk settings independent of map bytes, visible at next process startup.
  resize(1600,1200);settings();click('LargeHudText');click('ToggleIssue(Input)');key('Escape');key('F5');saved=(data/'autofact.map').read_bytes();check('ui_map_navigation_does_not_change_saved_factory',saved==slot);exit_clean();prefs=data/'autofact-ui.cfg';original=prefs.read_text();check('checked_scale_written_with_other_preferences','UI_SCALE 1\npercent 150\nSCALE_END 'in original and 'muted_issues 8\n'in original)
  (OUT/'preferencias.cfg').write_text(original);launch();s=pilot.state();check('scale_and_options_restored_before_world',s['ui_scale']==150 and s['large_hud_text']and s['muted_issues']==8);enter();check('markers_and_factory_survive_restart',len(pilot.state()['markers'])==3 and (data/'autofact.map').read_bytes()==saved);shot('reapertura');exit_clean()
  prefs.write_text(original.replace('percent 150','percent 125'));launch();s=pilot.state();check('corrupt_scale_only_falls_back_to_100',s['ui_scale']==100 and s['large_hud_text']and s['muted_issues']==8);enter();check('corrupt_scale_preserves_markers_and_save',len(pilot.state()['markers'])==3 and (data/'autofact.map').read_bytes()==saved);exit_clean();log.flush();check('expected_renderer',('Renderer: CPU diagnóstico 2D'if CPU else'Renderer: OpenGL 3.3;')in(OUT/'game.log').read_text())
  report={'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'platform':'Windows PE / Wine'if RUNNER else'Linux ELF','backend':'CPU'if CPU else'OpenGL / Mesa software','checks':checks,'process_launches':3,'screenshots':shots,'sizes_tested':[[1600,1200],[1100,820],[800,600],[640,480]],'scales_tested':[100,125,150],'limits':['not real Windows/physical GPU/OS DPI certification','automatic fit may reduce requested scale; nearest-neighbour raster scaling','no performance certification']};(OUT/'resultados.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report,ensure_ascii=False))
 except Exception:
  try:shot('FALLO')
  except Exception:pass
  (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
 finally:
  if p is not None and p.poll()is None:p.terminate();p.wait(timeout=15)
  trace.close();log.close()
