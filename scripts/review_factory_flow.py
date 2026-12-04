#!/usr/bin/env python3
"""Real OS-input new-game first chain and expansion. No fixture import or free materials.
Read-only QA gives projected cell locations/state; all edits are mouse/keyboard.
"""
from pathlib import Path
import os,sys,json,time,tempfile,subprocess as sp,hashlib,shlex,traceback
from PIL import Image,ImageGrab
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[1];BIN=Path(sys.argv[1]).resolve();OUT=Path(sys.argv[2]).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));checks=[];shots=[];actions=[];p=None;start=time.monotonic()
with tempfile.TemporaryDirectory(prefix='autofact-new-flow-')as tmp:
 t=Path(tmp);data=t/'Partida nueva José';qa=t/'qa';env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_QA_MOTION='1',WINEDEBUG='-all',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa))
 pilot=Pilot(qa,env);log=(OUT/'game.log').open('w');direction='E'
 def record(a):
  s=pilot.state();actions.append({'seconds':round(time.monotonic()-start,2),'action':a,'state':s});return s
 def key(k):pilot.key(k);return record('key '+k)
 def click(a):pilot.click(a);return record('click '+a)
 def check(n,v):assert v,n;checks.append(n)
 def target(cell):return next(v for v in pilot.state()['world_targets']if v['cell']==list(cell))
 def probe(cell):return next(v['screen']for v in pilot.state()['construction_probes']if v['cell']==list(cell))
 def shot(n):
  pilot.move(800,1000);pilot.refresh();pilot.shot(OUT/(n+'.png'));shots.append(n+'.png');record('shot '+n)
 def save(n):
  key('F5');raw=(data/'autofact.map').read_bytes();(OUT/(n+'.map')).write_bytes(raw);return raw.decode()
 def plates(text):return int(next((l.split()[2]for l in text.splitlines()if l.startswith('BACKPACK ')),0))
 def build(tool,cell,dir):
  global direction
  key(tool)
  for _ in range(('ESWN'.index(dir)-'ESWN'.index(direction))%4):key('r')
  direction=dir;pilot.move(*probe(cell));pilot.refresh();s=record('preview '+str(cell));check('valid_'+tool+'_'+str(cell),s['placement']=='OK'and s['planned_build']['anchor']==list(cell))
  entities=s['entities'];pilot.point(*probe(cell));pilot.wait(lambda s:s['entities']==entities+1);record('placed '+str(cell));key('Escape')
 def pause_machine(cell):
  pilot.point(*target(cell)['screen'])
  for _ in range(18):
   if any(h['action']=='Command(36)'and h['rect'][3]>=30 for h in pilot.state()['hits']):break
   pilot.move(800,600);pilot.cmd('xdotool','click','5');pilot.refresh()
  click('Command(36)');key('Escape')
 def resize():
  if RUNNER:pilot.cmd(*RUNNER,os.environ.get('AUTOFACT_TEST_RESIZE_HELPER',str(ROOT/'target/x86_64-pc-windows-gnu/release/examples/native_window_resize.exe')),str(pilot.state()['pid']),'1600','1200')
  else:pilot.cmd('xdotool','windowsize',pilot.window(),'1600','1200');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0')
  pilot.wait(lambda s:s['physical_viewport']==[1600,1200])
 def launch():
  global p
  (qa/'state.json').unlink(missing_ok=True);p=sp.Popen([*RUNNER,str(BIN)],cwd=t,env=env,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',timeout=60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800)
 try:
  launch();click('Lifecycle(New)');pilot.wait(lambda s:s['screen']=='Playing');key('space');resize();key('Escape');click('Focus');player=pilot.state()['player']
  initial=save('00-inicio');check('new_progression_has_36_plates',plates(initial)==36);check('power_and_veins_enabled','CONFIG require_power 1'in initial and 'CONFIG require_veins 1'in initial);shot('01-partida-nueva')
  for tool,cell,d in [('5',(6,8),'E'),('6',(8,8),'E'),('1',(7,8),'E'),('1',(10,8),'S'),('1',(10,9),'E'),('1',(11,9),'E'),('1',(12,9),'S'),('1',(12,10),'E')]:build(tool,cell,d)
  first=save('02-primera-cadena');check('first_chain_exact_cost_26_plates',plates(first)==10);shot('02-primera-cadena')
  key('space');pilot.wait(lambda s:any(v['cell']==[13,10]and v['stored']>=8 for v in s['world_targets']),timeout=120);key('space');check('first_chain_delivers_at_least_eight_plates',target((13,10))['stored']>=8);shot('03-primera-produccion')
  # Expand with only the ten original plates remaining, no inventory grants.
  for tool,cell,d in [('5',(6,6),'E'),('1',(7,6),'S'),('1',(7,7),'S')]:build(tool,cell,d)
  expanded=save('04-ampliada');check('expansion_uses_only_remaining_ten_plates',plates(expanded)==0);prior=target((13,10))['stored'];shot('04-ampliacion')
  # Observe live lateral entries and clocks with original production rules.
  key('space');observed=set();frames=[];times=[];end=time.monotonic()+12
  while time.monotonic()<end:
   s=pilot.state()
   for v in s['world_targets']:
    if v['cell']==[7,8]and v['belt_visual']:observed.add(v['belt_visual']['entry'])
   frames.append(ImageGrab.grab(xdisplay=':99').crop((0,0,1600,1200)).resize((960,720)));times.append(time.monotonic());time.sleep(.20)
  if frames:
   durations=[max(60,int((times[i+1]-times[i])*1000))for i in range(len(times)-1)]+[200]
   frames[0].save(OUT/'05-flujo-real.gif',save_all=True,append_images=frames[1:],duration=durations,loop=0)
   (OUT/'05-flujo-tiempos.json').write_text(json.dumps({'capture_monotonic_seconds':times,'observed_merge_entries':sorted(observed)},indent=2))
  pilot.wait(lambda s:any(v['cell']==[13,10]and v['stored']>prior for v in s['world_targets']),timeout=90);key('space');check('expanded_chain_still_produces',target((13,10))['stored']>prior);check('native_merge_observed_north_entry','North'in observed)
  before=target((8,8))['motion_clock'];pause_machine((8,8));check('manual_stop_has_distinct_state',target((8,8))['machine_state']=='Disabled');shot('06-parada-manual');key('space');time.sleep(3);pilot.refresh();key('space');check('stopped_machine_clock_frozen',target((8,8))['motion_clock']==before)
  pause_machine((8,8));key('space');time.sleep(3);pilot.refresh();key('space');check('restarted_clock_advances',target((8,8))['motion_clock']>before);shot('07-reactivada')
  # Honest orientation labels at both scales; no mutation by viewing/lighting.
  signature=pilot.state()['world_signature']
  for scale in [100,150]:
   if scale==150:click('System');click('Settings');click('UiScale(150)');key('Escape')
   click('Focus');key('L');check('fixed_day_'+str(scale),pilot.state()['status'].startswith('Sol Fijo'));shot('08-dia-'+str(scale));key('L');check('fixed_night_'+str(scale),pilot.state()['status'].startswith('Noche Fija'));shot('09-noche-'+str(scale));key('L')
   check('no_false_outside_safe_hud_label_'+str(scale),not any('Fuera del área visible'in h['label']for h in pilot.state()['hits']))
  check('view_and_light_preserve_factory',pilot.state()['world_signature']==signature);check('no_player_teleport',pilot.state()['player']==player)
  saved=save('10-final');stored=target((13,10))['stored'];click('System');pilot.click('Lifecycle(RequestExit)',settle=False);assert p.wait(timeout=30)==0
  launch();key('F9');pilot.wait(lambda s:s['screen']=='Playing');key('space');check('new_factory_survives_fresh_process',target((13,10))['stored']>=stored);check('saved_cost_and_structures_survive',plates((data/'autofact.map').read_text())==0 and 'MINER'in saved and 'SMELTER'in saved);shot('10-reapertura')
  result={'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'platform':'Windows GNU under Wine'if RUNNER else'Linux','checks':checks,'screenshots':shots,'elapsed_seconds':time.monotonic()-start,'merge_entries_seen':sorted(observed),'limits':['Actual new progression, not full progression/fun certification','No fixture import, cheats, sandbox switch or inventory grants','Mesa software/Wine not physical GPU/Windows/DPI','Belt presentation delayed one fixed tick; ambiguous/non-belt arrivals use static fallback','GIF records actual native frames with timestamps, reduced to 960x720']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
 except Exception:
  (OUT/'FALLO.txt').write_text(traceback.format_exc())
  try:shot('FALLO')
  except Exception:pass
  raise
 finally:
  if p is not None and p.poll()is None:p.terminate();p.wait(timeout=20)
  log.close();(OUT/'acciones.json').write_text(json.dumps(actions,ensure_ascii=False,indent=2)+'\n')
