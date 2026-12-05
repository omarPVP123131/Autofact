#!/usr/bin/env python3
"""Alpha.7 actual-window regression: OS Unicode text, visible filters, readable HUD,
normal exit/restart, independently corrupt options. Isolated paths, never user saves.
"""
from pathlib import Path
import os,sys,tempfile,subprocess as sp,shlex,time,json,hashlib,traceback
from native_pilot import Pilot
from PIL import Image,ImageChops
R=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',str(R/'pruebas-alpha7/ux-linux'))).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir()),'Fresh output directory required'
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',str(R/'target/release/autofact'))).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];shots=[];p=None
with tempfile.TemporaryDirectory(prefix='autofact-ux-')as tmp:
 t=Path(tmp);data=t/'Datos José QA';qa=t/'observacion';env=dict(os.environ,DISPLAY=os.environ.get('DISPLAY',':99'),LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa))
 if RUNNER:
  injector=R/'target/x86_64-pc-windows-gnu/release/examples/native_text_inject.exe';assert injector.is_file(),'Build --release --example native_text_inject --target x86_64-pc-windows-gnu first';env['AUTOFACT_TEST_TEXT_INJECTOR']=str(injector)
 fixture=t/'fixture.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto ore 1 0 0 8 0\nSMELTER2 9 4 E auto ore 1 0 0 0 0\nLAB 4 9 E 0 0 1\nBACKPACK 0 24 0 8 0 0 0 0 0\n')
 sp.run([*RUNNER,str(BIN),'--import-legacy','Z:'+fixture.as_posix()if RUNNER else str(fixture)],env=env,capture_output=True,text=True,check=True)
 pilot=Pilot(qa,env);log=(OUT/'game.log').open('w');trace=(OUT/'acciones.jsonl').open('w')
 def record(action,s=None):
  s=s or pilot.state();trace.write(json.dumps({'action':action,'state':s},ensure_ascii=False)+'\n');trace.flush();return s
 def key(k):return record('key '+k,pilot.key(k))
 def click(a):return record('click '+a,pilot.click(a))
 def wait(f):return pilot.wait(f)
 def check(n,v):assert v,n;checks.append(n)
 def shot(n):pilot.shot(OUT/(n+'.png'));shots.append(n+'.png');record('screenshot '+n)
 def launch():
  global p
  (qa/'state.json').unlink(missing_ok=True);p=sp.Popen([*RUNNER,str(BIN),*(['--cpu']if CPU else[])],env=env,cwd=t,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',timeout=25);pilot.cmd('xdotool','windowfocus',pilot.window());time.sleep(2);pilot.refresh();pilot.point(1090,800);pilot.refresh();assert pilot.state()['screen']=='Start';record('launch and actual background activation click')
 def enter():key('F9');wait(lambda s:s['screen']=='Playing');key('space');wait(lambda s:s['paused'])
 def exit_clean():
  click('System');record('request exit',pilot.click('Lifecycle(RequestExit)',settle=False));time.sleep(1)
  if p.poll()is None:wait(lambda s:s['screen']=='ConfirmExit');record('save exit',pilot.click('Lifecycle(SaveExit)',settle=False))
  assert p.wait(timeout=12)==0
 def settings():click('System');click('Settings');wait(lambda s:any(h['action']=='LargeHudText'for h in s['hits']))
 try:
  launch();enter();key('F5');base=pilot.state()['world_signature'];player=pilot.state()['player'];shot('01-hud-normal');normal_hits={h['action']:h['rect']for h in pilot.state()['hits']};save=data/'autofact.map';slot=save.read_bytes()
  settings();click('LargeHudText')
  for kind in ['Power','Exhausted','Output','Input','Project','Science']:click('ToggleIssue('+kind+')')
  s=wait(lambda s:s['muted_issues']==63 and s['large_hud_text']);shot('02-preferencias');check('all_six_filters_are_selectable',s['muted_issues']==63)
  key('Escape');s=wait(lambda s:any(h['action']=='RestoreAlerts'for h in s['hits']));check('hidden_alert_cards_have_no_click_targets',not any(h['action'].startswith('LocateIssue(')for h in s['hits']));check('settings_do_not_mutate_world_or_player',s['world_signature']==base and s['player']==player);shot('03-hud-grande-filtrado')
  a=Image.open(OUT/'01-hud-normal.png').convert('RGB').crop((15,68,525,103));b=Image.open(OUT/'03-hud-grande-filtrado.png').convert('RGB').crop((15,68,525,103));check('large_hud_text_visibly_changes_camera_lane',ImageChops.difference(a,b).getbbox()is not None)
  current={h['action']:h['rect']for h in s['hits']};check('large_text_keeps_core_click_rectangles',all(current.get(k)==v for k,v in normal_hits.items()if k in ['Map','FollowEngineer','GuideBase','Pause','System']))
  click('RestoreAlerts');s=wait(lambda s:s['muted_issues']==0);check('one_click_recovers_hidden_alerts',any(h['action'].startswith('LocateIssue(')for h in s['hits']))
  settings();click('ToggleIssue(Input)');click('ToggleIssue(Power)');key('Escape');wait(lambda s:s['muted_issues']==9);key('F4');click('MarkerAdd');click('MarkerRename');wait(lambda s:s['editing_marker'])
  for _ in range(len(pilot.state()['marker_draft'])):key('BackSpace')
  # Real OS text events (not a direct game dispatch). Callbacks batch complete UTF-8 text.
  # Give Xvfb stable Latin-1 keysyms. xdotool's transient remaps can disappear
  # before a software-rendered frame consumes its event queue. This is an isolated display.
  pilot.cmd('xmodmap','-e','keycode 248 = iacute','-e','keycode 247 = eacute','-e','keycode 246 = ntilde');pilot.refresh();pilot.refresh()
  target='Minería José ñ';record('OS text '+target,pilot.text(target));s=wait(lambda s:s['marker_draft']==target);check('native_os_text_accepts_spanish_unicode',s['marker_draft']==target);key('Return');s=wait(lambda s:not s['editing_marker']);check('unicode_name_committed_exactly',s['markers'][0]['name']==target);shot('04-marcador-unicode')
  key('F4');check('typing_N_M_inside_editor_does_not_trigger_world_shortcuts',pilot.state()['world_signature']==base);exit_clean();prefs=data/'autofact-ui.cfg';text=prefs.read_text();check('options_written_as_independent_checked_extension','UI_OPTIONS 1\nlarge_text 1\nmuted_issues 9\n'in text and 'MARKERS 1 1'in text);check('preference_exit_preserves_saved_map',save.read_bytes()==slot)
  launch();check('global_options_loaded_before_world',pilot.state()['large_hud_text']and pilot.state()['muted_issues']==9);enter();s=pilot.state();check('unicode_marker_and_options_survive_process_restart',s['markers'][0]['name']==target and s['muted_issues']==9 and s['large_hud_text']);key('F4');shot('05-unicode-restaurado');key('F4');exit_clean()
  # Corrupt ONLY global options; marker/HUD block stays byte-identical and must still load.
  original=prefs.read_text();corrupt=original.replace('muted_issues 9','muted_issues 8');assert original!=corrupt;prefs.write_text(corrupt)
  launch();check('corrupt_options_revert_to_safe_defaults',not pilot.state()['large_hud_text']and pilot.state()['muted_issues']==0);enter();s=pilot.state();check('corrupt_options_do_not_destroy_map_bound_markers',s['markers'][0]['name']==target);exit_clean();log.flush();check('expected_native_renderer_used',('Renderer: CPU diagnóstico 2D'if CPU else'Renderer: OpenGL 3.3;')in (OUT/'game.log').read_text())
  report={'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'platform':'Windows PE / Wine'if RUNNER else'Linux ELF','backend':'CPU'if CPU else'OpenGL / Mesa software','checks':checks,'process_launches':3,'screenshots':shots,'unicode_entered':target,'limits':['not real Windows, GPU or DPI certification','this suite tests contextual HUD fonts; global scale has its own pilot','Spanish Unicode text verified; not IME/clipboard/grapheme certification']};(OUT/'resultados.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report,ensure_ascii=False))
 except Exception:
  try:shot('FALLO')
  except Exception:pass
  (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
 finally:
  if p is not None and p.poll()is None:p.terminate();p.wait(timeout=12)
  trace.close();log.close()
