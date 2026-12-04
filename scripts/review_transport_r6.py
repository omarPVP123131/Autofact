#!/usr/bin/env python3
"""Finite-stock native transport audit. Real OS input, no game-side mutation API.
PNG 1920x1080 and original-pixel 1280x720 GIFs. Imported, isolated fixtures.
Conservation comes from F5 saves, not inferred from an overview screenshot.
"""
from pathlib import Path
from PIL import Image, ImageGrab
import os,sys,json,subprocess as sp,tempfile,time,hashlib,math
from native_pilot import Pilot
B=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();O.mkdir(parents=True,exist_ok=True)
assert not any(O.iterdir());checks=[];results=[]
cases=[(kind,r,mode)for kind in ['miner','smelter','assembler']for r in range(4)for mode in ['blocked','competition']]
if os.environ.get('AUTOFACT_R6_SMOKE'):cases=[('smelter',0,'blocked'),('smelter',0,'competition')]
if os.environ.get('AUTOFACT_R6_CASES'):
 wanted=os.environ['AUTOFACT_R6_CASES'].split(',');cases=[c for c in cases if f'{c[0]}-{"ESWN"[c[1]]}-{c[2]}'in wanted]
def gif(path,frames,times):
 ds=[max(20,round((times[i+1]-times[i])*100)*10)for i in range(len(times)-1)]+[200]
 palette=frames[0].quantize(colors=256);fs=[f.quantize(palette=palette,dither=Image.Dither.NONE)for f in frames]
 fs[0].save(path,save_all=True,append_images=fs[1:],duration=ds,loop=0,disposal=1,optimize=True)
 return ds

def inventory(text):
 # No crafting or external source in these fixtures. Ore reserves + finished
 # output buffers + belt contents + silo contents are a closed finite system.
 counts={};sources={}
 def add(it,n):counts[it]=counts.get(it,0)+int(n)
 lines=[l.split()for l in text.splitlines()if l and not l.startswith('#')]
 vein_types={(l[1],l[2]):l[3]for l in lines if l[0]=='VEIN'}
 for l in lines:
  tag=l[0];cell=','.join(l[1:3])
  if tag=='VEIN_STOCK':add(vein_types.get((l[1],l[2]),'ore'),l[3]);sources[cell]=int(l[3])
  if tag=='BELT'and l[4]!='none':add(l[4],1)
  if tag=='SMELTER2':
   assert int(l[8])==0,'fixture must not craft';add('plate',l[9]);sources[cell]=int(l[9])
  if tag=='ASSEMBLER':
   assert all(int(v)==0 for v in l[7:10]),'fixture must not craft';add('gear',l[10]);sources[cell]=int(l[10])
  if tag=='SILO2':
   for it,n in zip(['ore','plate','copper_ore','copper_plate','wire','gear','circuit','coal','wood'],l[3:]):add(it,n)
 return dict(sorted((it,n)for it,n in counts.items()if n)),sources

for kind,rot,mode in cases:
 name=f'{kind}-'+ 'ESWN'[rot]+'-'+mode;out=O/name;out.mkdir();size=1 if kind=='miner'else 2
 with tempfile.TemporaryDirectory(prefix='autofact-r6-')as tmp:
  t=Path(tmp);qa=t/'qa';data=t/'isolated';env=dict(os.environ,DISPLAY=':100',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_QA_MOTION='1',AUTOFACT_QA_EVERY_FRAME='1',AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa));pilot=Pilot(qa,env)
  lines=['# Autofact save v11','CONFIG require_power 0','CONFIG require_veins 0']
  def cell(x,y,n=1):
   u,v=x+n/2-9,y+n/2-9
   for _ in range(rot):u,v=-v,u
   return round(u+9-n/2),round(v+9-n/2)
  def source(x,y,d):
   x,y=cell(x,y,size);direction='ESWN'[(d+rot)%4]
   if kind=='miner':lines.extend([f'VEIN {x} {y} ore',f'MINER {x} {y} {direction} 0.2 ore',f'VEIN_STOCK {x} {y} 4'])
   elif kind=='smelter':lines.append(f'SMELTER2 {x} {y} {direction} iron ore 100 0 0 4 0')
   else:lines.append(f'ASSEMBLER {x} {y} 1 {direction} gear 0 0 0 0 4 0')
   return x,y
  target=source(8,8,0);belt=cell(8+size,8);d='ESWN'[rot];item={'miner':'ore','smelter':'plate','assembler':'gear'}[kind]
  lines.append(f'BELT {belt[0]} {belt[1]} {d} '+(f'{item} 1'if mode=='blocked'else'none 0'))
  if mode=='competition':
   # Use the first SOUTH port for the shared receiver. Placing this at
   # x=8+size would also expose another port directly to the silo, bypassing
   # competition. x=9 puts all other output cells over the primary body.
   source(9,8-size,1);sx,sy=cell(9+size,8);lines.append(f'SILO {sx} {sy} 0')
  fixture='\n'.join(lines)+'\n';(out/'fixture.map').write_text(fixture);f=t/'fixture.map';f.write_text(fixture)
  initial_counts,initial_sources=inventory(fixture)
  sp.run([str(B),'--import-legacy',str(f)],env=env,cwd=t,check=True,capture_output=True)
  original_save=(data/'autofact.map').read_bytes();(out/'imported.map').write_bytes(original_save)
  with(out/'game.log').open('w')as log:
   p=sp.Popen([str(B)],env=env,cwd=t,stdout=log,stderr=log)
   try:
    pilot.wait(lambda s:s['screen']=='Start',60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing')
    if not pilot.state()['paused']:pilot.key('space')
    pilot.cmd('xdotool','windowsize',pilot.window(),'1920','1080');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0');pilot.wait(lambda s:s['physical_viewport']==[1920,1080]);pilot.key('Escape');pilot.key('q');pilot.key('L');assert pilot.state()['status'].startswith('Sol Fijo')
    if rot:
     pilot.move(950,600);pilot.cmd('xdotool','mousedown','2');pilot.refresh();pilot.cmd('xdotool','mousemove','--window',pilot.window(),str(950+round(rot*math.pi/2/.0065)),'600');pilot.refresh();pilot.refresh();pilot.cmd('xdotool','mouseup','2');time.sleep(.5);pilot.refresh()
    def pos():return next(v['screen']for v in pilot.state()['world_targets']if v['cell']==list(target))
    for _ in range(14):
     x,y=pos();pilot.move(x,y);pilot.cmd('xdotool','click','4');pilot.refresh()
    time.sleep(.6);pilot.refresh()
    goalx,goaly=900-100*(size-1),650-25*(size-1)
    for _ in range(7):
     x,y=pos();dx=max(-250,min(250,goalx-x));dy=max(-160,min(160,goaly-y))
     if abs(dx)<25 and abs(dy)<25:break
     pilot.move(350,350);pilot.cmd('xdotool','mousedown','1');pilot.refresh()
     for j in range(1,17):
      pilot.cmd('xdotool','mousemove','--window',pilot.window(),str(350+round(dx*j/16)),str(350+round(dy*j/16)));pilot.refresh()
     pilot.cmd('xdotool','mouseup','1');time.sleep(1);pilot.refresh();pilot.key('Escape')
    x,y=pos();assert abs(x-goalx)<100 and abs(y-goaly)<100,('framing',pos())
    # Reload the unchanged isolated initial save AFTER camera setup, while paused.
    # F9 is an ordinary user action; no game-side QA commands are available.
    assert (data/'autofact.map').read_bytes()==original_save;pilot.key('F9');assert pilot.state()['paused'];pilot.move(1800,1010)
    assert inventory((data/'autofact.map').read_text())[0]==initial_counts
    def pause(want):
     prev=pilot.state();pilot.cmd('xdotool','keydown','space');end=time.monotonic()+15
     try:
      while True:
       s=pilot.state()
       if s['paused']==want:break
       prev=s;assert time.monotonic()<end;time.sleep(.005)
     finally:pilot.cmd('xdotool','keyup','space')
     if want:
      assert s['world_signature']==prev['world_signature'],'pause changes world'
      assert s['motion_phase']==prev['motion_phase'],'pause changes phase'
      def cargos(st):return [(v['cell'],v['cargo_visual'])for v in st['world_targets']if v['kind']=='belt']
      assert cargos(prev)==cargos(s),'pause changes cargo'
     return s
    start=pause(False);frames=[];times=[];states=[];last=-1;begin=time.monotonic();pause_record=None
    # Include a real pause and resume inside the same continuous GIF.
    while time.monotonic()-begin<(45 if mode=='competition'else 11):
     elapsed=time.monotonic()-begin
     if elapsed>=3 and pause_record is None:
      frozen=pause(True);pause_record=dict(before=states[-1]if states else None,frozen=frozen,at=time.monotonic()-begin);pilot.shot(out/'pausa-1920.png')
     if pause_record and not pause_record.get('resumed')and elapsed>=5:
      held=pilot.state();assert held['world_signature']==pause_record['frozen']['world_signature'];assert held['motion_phase']==pause_record['frozen']['motion_phase'];pause_record['held']=held;pause_record['resumed']=pause(False);pause_record['resume_at']=time.monotonic()-begin
     s=pilot.state()
     if s['frame']!=last:
      when=time.monotonic();full=ImageGrab.grab(xdisplay=':100').crop((0,0,1920,1080));frames.append(full.crop((320,0,1600,720)));times.append(when);states.append(s);last=s['frame']
      if not (out/'dia-1920.png').exists()and elapsed>=1:full.save(out/'dia-1920.png')
     if mode=='competition'and elapsed>=11 and max((v.get('stored')or 0)for v in s['world_targets'])==8:break
     time.sleep(.025)
    (out/'trace-unchecked.json').write_text(json.dumps(dict(states=states,capture_times=times,pause=pause_record),ensure_ascii=False)+'\n')
    assert len(frames)>8 and pause_record and pause_record.get('resumed')
    final=pause(True);pilot.shot(out/'final-1920.png');pilot.key('F5');assert (data/'autofact.map').exists();final_save=(data/'autofact.map').read_text();(out/'final.map').write_text(final_save)
    final_counts,final_sources=inventory(final_save);assert initial_counts==final_counts,('finite conservation',initial_counts,final_counts)
    checks.append(name+'_finite_stock_conserved_by_real_F5_save')
    belt_states=[next(v for v in s['world_targets']if v['cell']==list(belt))for s in states]
    entries=sorted(set(v['belt_visual']['entry']for v in belt_states if v['belt_visual']))
    stored=max((v.get('stored')or 0)for v in final['world_targets'])
    if mode=='blocked':
     assert initial_sources==final_sources,('blocked producer lost output',initial_sources,final_sources)
     assert all(v['cargo_visual']==belt_states[0]['cargo_visual']for v in belt_states),'blocked item moved'
     assert all(len(v['cargo_visual'])<=1 for v in belt_states),'blocked ghost arrival'
     checks.append(name+'_blocked_cargo_and_source_stock_fixed')
    else:
     expected=sorted(['West','North','East','South'][(rot+i)%4]for i in [0,1])
     assert entries==expected,('both entry directions not observed',entries,expected)
     assert all(n==0 for n in final_sources.values()),('finite producers did not empty',final_sources)
     assert stored==8,('all eight products not delivered',stored)
     checks.append(name+'_both_producers_observed_and_eight_delivered')
    sig=pilot.state()['world_signature'];pilot.key('L');assert pilot.state()['status'].startswith('Noche Fija');pilot.shot(out/'noche-1920.png');assert pilot.state()['world_signature']==sig
    # Freeze frame/image in the GIF remains exactly as acquired; no artificial
    # pause holds, frame interpolation or time rescaling are introduced.
    durations=gif(out/'transporte-real-1280.gif',frames,times)
    record=dict(case=name,kind=kind,direction=d,mode=mode,frames=len(frames),duration_ms=sum(durations),capture_size=[1920,1080],gif_native_crop=[320,0,1600,720],initial_counts=initial_counts,final_counts=final_counts,initial_sources=initial_sources,final_sources=final_sources,entry_directions=entries,stored=stored,capture_times=times,durations_ms=durations,pause=pause_record,states=states)
    (out/'observaciones.json').write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n');results.append({k:v for k,v in record.items()if k not in ['states','pause','capture_times','durations_ms']});checks.append(name+'_native_pause_resume_and_night_world_preserved');print(name,'OK',len(frames),'frames',entries,flush=True)
   finally:p.terminate();p.wait(timeout=20)
(O/'resultados.json').write_text(json.dumps(dict(passed=True,binary_sha256=hashlib.sha256(B.read_bytes()).hexdigest(),cases=results,checks=checks,limits=['Isolated imported finite-stock fixtures, no power requirement, no player progression claim','Linux Mesa native rendering; not physical Windows/GPU or WebGL','Only base assembler in native matrix; all tiers covered separately by deterministic Rust tests','Finite totals from before/after F5 saves plus per-tick conservation tests, not a pixel-based no-clipping certificate','Screenshots are native 1920x1080; GIFs native 1280x720 crops with real capture timing rounded to 10ms','QA semantic sample precedes image readback; no exact image/state simultaneity claim','Blocked scenes remain blocked after resume; unblocking recovery is in deterministic tests only']),ensure_ascii=False,indent=2)+'\n')
