#!/usr/bin/env python3
"""Continue the genuinely built new-game save on the final binary; native close-up."""
from pathlib import Path
import os,sys,tempfile,subprocess as sp,json,time,hashlib
from PIL import ImageGrab
from native_pilot import Pilot
BIN=Path(sys.argv[1]).resolve();SAVE=Path(sys.argv[2]).resolve();OUT=Path(sys.argv[3]).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
with tempfile.TemporaryDirectory(prefix='autofact-closeup-')as tmp:
 t=Path(tmp);data=t/'Continuación José';data.mkdir();(data/'autofact.map').write_bytes(SAVE.read_bytes());qa=t/'qa';env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_QA_MOTION='1',AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa));pilot=Pilot(qa,env)
 with (OUT/'game.log').open('w')as log:
  p=sp.Popen([str(BIN)],env=env,cwd=t,stdout=log,stderr=log)
  try:
   pilot.wait(lambda s:s['screen']=='Start',timeout=60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.cmd('xdotool','windowsize',pilot.window(),'1600','1200');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0');pilot.wait(lambda s:s['physical_viewport']==[1600,1200]);pilot.click('Focus')
   initial=pilot.state();player=initial['player'];signature=initial['world_signature'];stored=next(v['stored']for v in initial['world_targets']if v['cell']==[13,10]);target=next(v['screen']for v in initial['world_targets']if v['cell']==[8,8]);pilot.move(*target);pilot.cmd('xdotool','click','--repeat','7','--delay','230','4');time.sleep(1);pilot.refresh();pilot.key('L');pilot.move(1100,950);pilot.refresh();pilot.shot(OUT/'01-detalle-final-dia.png');assert pilot.state()['world_signature']==signature;assert pilot.state()['player']==player
   pilot.key('space');frames=[];times=[];states=[];deadline=time.monotonic()+9
   while time.monotonic()<deadline:
    s=pilot.state();states.append(s);times.append(time.monotonic());frames.append(ImageGrab.grab(xdisplay=':99').crop((180,220,1260,980)).resize((810,570)));time.sleep(.15)
   durations=[max(50,int((times[i+1]-times[i])*1000))for i in range(len(times)-1)]+[150]
   frames[0].save(OUT/'02-flujo-nativo.webp',save_all=True,append_images=frames[1:],duration=durations,loop=0,quality=85,method=4)
   pilot.key('space');s=pilot.state();assert next(v['stored']for v in s['world_targets']if v['cell']==[13,10])>stored;assert all(sum((a-b)**2 for a,b in zip(states[i]['player'],states[i-1]['player']))<64**2 for i in range(1,len(states)));pilot.shot(OUT/'03-detalle-produccion.png');pilot.key('L');pilot.move(1100,950);pilot.refresh();pilot.shot(OUT/'04-detalle-final-noche.png')
   (OUT/'resultados.json').write_text(json.dumps({'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'continued_save_sha256':hashlib.sha256(SAVE.read_bytes()).hexdigest(),'checks':['final_binary_loads_genuinely_built_new_game','zoom_and_light_do_not_mutate_paused_world','final_binary_continued_production_delivers_more_plates','paused_view_preserves_player_live_belt_carry_is_continuous'],'crop_xyxy':[180,220,1260,980],'output_size':[810,570],'capture_monotonic_seconds':times,'duration_ms':durations,'states':states,'limits':['Linux Mesa software, not physical GPU','Continue existing genuinely built factory, not a repeat of fresh cost construction; spawn is on a conveyor, which legitimately carries the engineer while running','WebP is a crop/resize/compressed native recording, no generated/interpolated video frames']},ensure_ascii=False,indent=2)+'\n')
  finally:p.terminate();p.wait(timeout=20)
