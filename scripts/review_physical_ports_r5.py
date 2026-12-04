#!/usr/bin/env python3
"""Real native 1920x1080 screenshots and original-frame GIFs; isolated fixtures.
No state-changing QA commands; all camera/light/pause input goes through OS.
"""
from pathlib import Path
from PIL import Image,ImageGrab
import os,sys,json,subprocess as sp,tempfile,time,hashlib,re,math
from native_pilot import Pilot
B=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();O.mkdir(parents=True,exist_ok=True)
assert not any(O.iterdir());checks=[];results=[]
cases=[(kind,d,1)for kind in ['miner','smelter','assembler']for d in range(4)]+[('assembler',0,2),('assembler',0,3)]
if os.environ.get('AUTOFACT_R5_SMOKE'):cases=cases[4:5]
def save_real_gif(path,frames,durations):
 # Fixed palette avoids temporal palette noise on otherwise stationary pixels.
 palette=frames[0].quantize(colors=256)
 indexed=[f.quantize(palette=palette,dither=Image.Dither.NONE)for f in frames]
 indexed[0].save(path,save_all=True,append_images=indexed[1:],duration=durations,loop=0,disposal=1,optimize=True)
for kind,rot,tier in cases:
 name=f'{kind}-{tier}-'+['E','S','W','N'][rot];out=O/name;out.mkdir()
 with tempfile.TemporaryDirectory(prefix='autofact-r5-ports-')as tmp:
  t=Path(tmp);qa=t/'qa';env=dict(os.environ,DISPLAY=':100',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_QA_MOTION='1',AUTOFACT_QA_EVERY_FRAME='1',AUTOFACT_DATA_DIR=str(t/'isolated'),AUTOFACT_QA_DIR=str(qa));pilot=Pilot(qa,env)
  def entity(x,y,size):
   u,v=x+size/2-9,y+size/2-9
   for _ in range(rot):u,v=-v,u
   return round(u+9-size/2),round(v+9-size/2)
  lines=['# Autofact save v11','CONFIG require_power 0','CONFIG require_veins 0'];d='ESWN'[rot]
  def line(tag,x,y,size,tail):
   x,y=entity(x,y,size);lines.append(f'{tag} {x} {y} '+tail);return(x,y)
  if kind=='miner':
   target=line('MINER',8,8,1,f'{d} 0.20 ore');line('BELT',9,8,1,f'{d} none 0');line('SILO',10,8,1,'0')
  elif kind=='smelter':
   line('MINER',6,8,1,f'{d} 0.20 ore');line('BELT',7,8,1,f'{d} none 0');target=line('SMELTER2',8,8,2,f'{d} auto ore 0.30 0 4 0 0');line('BELT',10,8,1,f'{d} none 0');line('SILO',11,8,1,'0')
  else:
   size=tier+1;line('MINER',2,8,1,f'{d} 0.15 ore');line('BELT',3,8,1,f'{d} none 0');line('SMELTER2',4,8,2,f'{d} auto ore 0.2 0 4 0 0');line('BELT',6,8,1,f'{d} none 0');line('BELT',7,8,1,f'{d} none 0');target=line('ASSEMBLER',8,8,size,f'{tier} {d} gear 0 4 0 0 0 0');line('BELT',8+size,8,1,f'{d} none 0');line('SILO',9+size,8,1,'0')
  fixture=t/'fixture.map';fixture.write_text('\n'.join(lines)+'\n');(out/'fixture.map').write_text(fixture.read_text())
  sp.run([str(B),'--import-legacy',str(fixture)],env=env,cwd=t,check=True,capture_output=True)
  with(out/'game.log').open('w')as log:
   p=sp.Popen([str(B)],env=env,cwd=t,stdout=log,stderr=log)
   try:
    pilot.wait(lambda s:s['screen']=='Start',60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing')
    if not pilot.state()['paused']:pilot.key('space')
    pilot.cmd('xdotool','windowsize',pilot.window(),'1920','1080');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0');pilot.wait(lambda s:s['physical_viewport']==[1920,1080])
    pilot.key('Escape');pilot.key('q');pilot.key('L');assert pilot.state()['status'].startswith('Sol Fijo')
    # Keep the same readable three-quarter view relative to each rotated machine.
    if rot:
     pilot.move(950,600);pilot.cmd('xdotool','mousedown','2');pilot.refresh()
     pilot.cmd('xdotool','mousemove','--window',pilot.window(),str(950+round(rot*math.pi/2/.0065)), '600');pilot.refresh();pilot.refresh();pilot.cmd('xdotool','mouseup','2');time.sleep(.5);pilot.refresh()
    def pos():return next(v['screen']for v in pilot.state()['world_targets']if v['cell']==list(target))
    for _ in range(14):
     x,y=pos();pilot.move(x,y);pilot.cmd('xdotool','click','4');pilot.refresh()
    time.sleep(.6);pilot.refresh()
    size=1 if kind=='miner'else 2 if kind=='smelter'else tier+1
    def reframe(reverse=False):
     goalx=(1100+100*(size-1))if reverse else(900-100*(size-1));goaly=650-25*(size-1)
     for _ in range(7):
      x,y=pos();dx=max(-250,min(250,goalx-x));dy=max(-160,min(160,goaly-y))
      if abs(dx)<25 and abs(dy)<25:break
      # Slow empty-ground drag avoids frame-rate dependent fling inertia.
      pilot.move(350,350);pilot.cmd('xdotool','mousedown','1');pilot.refresh()
      for j in range(1,17):
       pilot.cmd('xdotool','mousemove','--window',pilot.window(),str(350+round(dx*j/16)),str(350+round(dy*j/16)));pilot.refresh()
      pilot.cmd('xdotool','mouseup','1');time.sleep(1.);pilot.refresh();pilot.key('Escape')
     x,y=pos();assert abs(x-(goalx))<100 and abs(y-(goaly))<100,('detail framing failed',pos())
    reframe()
    pilot.move(1800,1010);pilot.key('space');assert not pilot.state()['paused']
    initial=pilot.state();frames=[];times=[];states=[];last=-1;end=time.monotonic()+8
    while time.monotonic()<end:
     s=pilot.state()
     if s['frame']!=last:
      # Native pixel crop, no enlargement or frame interpolation.
      full=ImageGrab.grab(xdisplay=':100').crop((0,0,1920,1080));frames.append(full.crop((320,220,1600,940)));times.append(time.monotonic());states.append(s);last=s['frame']
     time.sleep(.035)
    assert len(frames)>5
    pilot.shot(out/'dia-1920.png');final=pilot.state();assert final['physical_viewport']==[1920,1080]
    assert any((v.get('stored')or 0)>0 for v in final['world_targets']),'no final output observed'
    assert any(any(v.get('cargo_visual')for v in s['world_targets'])for s in states),'no moving cargo captured'
    durations=[max(2,round((times[i+1]-times[i])*100)) *10 for i in range(len(times)-1)]+[200]
    save_real_gif(out/'flujo-real-1280.gif',frames,durations)
    if kind in ['smelter','assembler'] and rot==0:
     # Opposite camera for the real rear intake, not a second copy of the outlet.
     pilot.move(700,500);pilot.cmd('xdotool','mousedown','2');pilot.refresh();pilot.cmd('xdotool','mousemove','--window',pilot.window(),'1183','500');pilot.refresh();pilot.refresh();pilot.cmd('xdotool','mouseup','2');time.sleep(.5);pilot.refresh();reframe(True);pilot.move(1800,1010)
     extra=[];et=[];last=-1;end=time.monotonic()+6
     while time.monotonic()<end:
      state=pilot.state()
      if state['frame']!=last:
       extra.append(ImageGrab.grab(xdisplay=':100').crop((320,220,1600,940)));et.append(time.monotonic());last=state['frame']
      time.sleep(.035)
     assert len(extra)>5
     ed=[max(2,round((et[i+1]-et[i])*100))*10 for i in range(len(et)-1)]+[200]
     save_real_gif(out/'entrada-real-1280.gif',extra,ed);pilot.shot(out/'entrada-dia-1920.png')
     (out/'entrada-tiempos.json').write_text(json.dumps(dict(capture_times=et,duration_ms=sum(ed),frames=len(extra))))
    pilot.key('space');frozen=pilot.state();time.sleep(.5);pilot.refresh();assert pilot.state()['world_signature']==frozen['world_signature'];checks.append(name+'_paused_world_frozen')
    pilot.key('L');assert pilot.state()['status'].startswith('Noche Fija');pilot.shot(out/'noche-1920.png');assert pilot.state()['world_signature']==frozen['world_signature']
    pilot.key('space');pilot.wait(lambda s:s['world_signature']!=frozen['world_signature']);checks.append(name+'_production_light_pause_resume')
    record=dict(case=name,kind=kind,tier=tier,direction=d,frames=len(frames),duration_ms=sum(durations),capture_size=[1920,1080],gif_native_crop=[320,220,1600,940],initial=initial,final=final,capture_times=times,states=states)
    (out/'observaciones.json').write_text(json.dumps(record,ensure_ascii=False,indent=2));results.append({k:v for k,v in record.items()if k not in ['states','initial','final']});print(name,'OK',len(frames),'frames',flush=True)
   finally:p.terminate();p.wait(timeout=20)
(O/'resultados.json').write_text(json.dumps(dict(passed=True,binary_sha256=hashlib.sha256(B.read_bytes()).hexdigest(),checks=checks,cases=results,limits=['Imported fixtures with inventory and power disabled, not player progression','Wine/physical Windows and GPU not covered by this Linux capture pilot','Native pixel screenshots 1920x1080; GIFs are unscaled 1280x720 native crops with capture-based durations','No automatic image assertion proves all cargo/shadow clearance; geometry and visual review are separate']),ensure_ascii=False,indent=2)+'\n')
