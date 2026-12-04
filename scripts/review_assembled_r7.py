#!/usr/bin/env python3
"""r7 real native movement: large tiers, night transport and reverse intake views.
Every screenshot is native 1920x1080. GIF crops use original pixels/timing.
Fixtures and data are isolated; QA observations are read-only, input is OS input.
"""
from pathlib import Path
from PIL import Image,ImageGrab
import os,sys,json,subprocess as sp,tempfile,time,hashlib,math,re
from native_pilot import Pilot
B=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();O.mkdir(parents=True,exist_ok=True)
DISPLAY=os.environ.get("AUTOFACT_R7_DISPLAY",":100")
assert os.environ.get("AUTOFACT_R7_RESUME") or not any(O.iterdir());checks=[];results=[]
cases=[(k,1,0,'flow')for k in ['miner','smelter','assembler']]+[('assembler',tier,r,mode)for tier in [2,3]for r in range(4)for mode in ['flow','blocked','competition']]
if os.environ.get('AUTOFACT_R7_SMOKE'):cases=[('smelter',1,0,'flow'),('assembler',3,0,'flow'),('assembler',3,0,'competition')]
REVERSE_ONLY=os.environ.get('AUTOFACT_R7_REVERSE_ONLY')=='1'
if REVERSE_ONLY:cases=[c for c in cases if c[0]!='miner'and c[3]=='flow']
if os.environ.get('AUTOFACT_R7_CASES'):
 wanted=os.environ['AUTOFACT_R7_CASES'].split(',');cases=[c for c in cases if f'{c[0]}-{c[1]}-{"ESWN"[c[2]]}-{c[3]}'in wanted]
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

for kind,tier,rot,mode in cases:
 name=f'{kind}-{tier}-'+ 'ESWN'[rot]+'-'+mode;out=O/name
 if (out/'observaciones.json').exists():
  rec=json.loads((out/'observaciones.json').read_text());assert rec['binary_sha256']==hashlib.sha256(B.read_bytes()).hexdigest();results.append(rec)
  checks.extend([name+'_real_day_and_night_transport',name+'_native_pause_resume_preserved']if mode=='flow'else[name+'_finite_conservation',name+'_blocked_fixed_or_both_producers_delivered',name+'_native_pause_resume_preserved']);print(name,'REUSED validated',flush=True);continue
 out.mkdir();size=1 if kind=='miner'else 2 if kind=='smelter'else tier+1
 with tempfile.TemporaryDirectory(prefix='autofact-r7-')as tmp:
  t=Path(tmp);qa=t/'qa';data=t/'isolated';env=dict(os.environ,DISPLAY=DISPLAY,LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_QA_MOTION='1',AUTOFACT_QA_EVERY_FRAME='1',AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa));pilot=Pilot(qa,env)
  crop=(320,220,1600,940)if mode=='flow'else(320,0,1600,720)
  lines=['# Autofact save v11','CONFIG require_power 0','CONFIG require_veins 0'];d='ESWN'[rot]
  def cell(x,y,n=1):
   u,v=x+n/2-9,y+n/2-9
   for _ in range(rot):u,v=-v,u
   return round(u+9-n/2),round(v+9-n/2)
  def line(tag,x,y,n,tail):
   x,y=cell(x,y,n);lines.append(f'{tag} {x} {y} '+tail);return x,y
  def source(x,y,dr):
   dr='ESWN'[(dr+rot)%4]
   if kind=='miner':
    x,y=cell(x,y);lines.extend([f'VEIN {x} {y} ore',f'MINER {x} {y} {dr} 0.2 ore',f'VEIN_STOCK {x} {y} 4']);return x,y
   if kind=='smelter':return line('SMELTER2',x,y,2,f'{dr} iron ore 100 0 0 4 0')
   return line('ASSEMBLER',x,y,size,f'{tier} {dr} gear 0 0 0 0 4 0')
  if mode=='flow':
   if kind=='miner':target=line('MINER',8,8,1,f'{d} 0.20 ore');line('BELT',9,8,1,f'{d} none 0');line('SILO',10,8,1,'0')
   elif kind=='smelter':
    line('MINER',6,8,1,f'{d} 0.20 ore');line('BELT',7,8,1,f'{d} none 0');target=line('SMELTER2',8,8,2,f'{d} auto ore 0.30 0 4 0 0');line('BELT',10,8,1,f'{d} none 0');line('SILO',11,8,1,'0')
   else:
    line('MINER',2,8,1,f'{d} 0.15 ore');line('BELT',3,8,1,f'{d} none 0');line('SMELTER2',4,8,2,f'{d} auto ore 0.2 0 4 0 0');line('BELT',6,8,1,f'{d} none 0');line('BELT',7,8,1,f'{d} none 0');target=line('ASSEMBLER',8,8,size,f'{tier} {d} gear 0 4 0 0 0 0');line('BELT',8+size,8,1,f'{d} none 0');line('SILO',9+size,8,1,'0')
  else:
   target=source(8,8,0);belt=cell(8+size,8);lines.append(f'BELT {belt[0]} {belt[1]} {d} '+('gear 1'if mode=='blocked'else'none 0'))
   if mode=='competition':source(9,8-size,1);line('SILO',9+size,8,1,'0')
  fixture='\n'.join(lines)+'\n';(out/'fixture.map').write_text(fixture);f=t/'fixture.map';f.write_text(fixture)
  initial_counts,initial_sources=inventory(fixture)if mode!='flow'else ({},{})
  sp.run([str(B),'--import-legacy',str(f)],env=env,cwd=t,check=True,capture_output=True);original_save=(data/'autofact.map').read_bytes();(out/'imported.map').write_bytes(original_save)
  with(out/'game.log').open('w')as log:
   p=sp.Popen([str(B)],env=env,cwd=t,stdout=log,stderr=log)
   try:
    pilot.wait(lambda s:s['screen']=='Start',60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing')
    if not pilot.state()['paused']:pilot.key('space')
    pilot.cmd('xdotool','windowsize',pilot.window(),'1920','1080');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0');pilot.wait(lambda s:s['physical_viewport']==[1920,1080]);pilot.key('Escape');pilot.key('q');pilot.key('L');assert pilot.state()['status'].startswith('Sol Fijo')
    if rot:
     pilot.move(950,600);pilot.cmd('xdotool','mousedown','2');pilot.refresh();pilot.cmd('xdotool','mousemove','--window',pilot.window(),str(950+round(rot*math.pi/2/.0065)),'600');pilot.refresh();pilot.refresh();pilot.cmd('xdotool','mouseup','2');time.sleep(.5);pilot.refresh()
    def pos():return next(v['screen']for v in pilot.state()['world_targets']if v['cell']==list(target))
    wheel=8 if mode=='competition'else 14
    for _ in range(wheel):
     x,y=pos();pilot.move(x,y);pilot.cmd('xdotool','click','4');pilot.refresh()
    time.sleep(.5);pilot.refresh()
    if mode=='competition':
     # Explicitly zoom OUT from the known 4.5 cap: two large factories must fit.
     for _ in range(2 if tier==3 else 1):
      pilot.move(*pos());pilot.cmd('xdotool','click','5');pilot.refresh();time.sleep(.5);pilot.refresh()
     zoom=float(re.search(r'zoom: ([0-9.]+)',pilot.state()['camera']).group(1));assert 2.3<zoom<3.6,('competition zoom',zoom)
    def reframe(reverse=False):
     gx=(1100+100*(size-1))if reverse else(900-100*(size-1));gy=650-25*(size-1)
     if reverse and tier==3:gx,gy=1250,440
     if mode=='competition':gx,gy=850-35*size,700
     for _ in range(9):
      x,y=pos();dx=max(-250,min(250,gx-x));dy=max(-160,min(160,gy-y))
      if abs(dx)<25 and abs(dy)<25:break
      pilot.move(350,350);pilot.cmd('xdotool','mousedown','1');pilot.refresh()
      for j in range(1,17):pilot.cmd('xdotool','mousemove','--window',pilot.window(),str(350+round(dx*j/16)),str(350+round(dy*j/16)));pilot.refresh()
      pilot.cmd('xdotool','mouseup','1');time.sleep(.6);pilot.refresh();pilot.key('Escape')
     x,y=pos();assert abs(x-gx)<100 and abs(y-gy)<100,('framing',pos(),gx,gy)
    reframe();pilot.move(1800,1010)
    def pause(want):
     prev=pilot.state();pilot.cmd('xdotool','keydown','space');end=time.monotonic()+15
     try:
      while True:
       s=pilot.state()
       if s['paused']==want:break
       prev=s;assert time.monotonic()<end;time.sleep(.005)
     finally:pilot.cmd('xdotool','keyup','space')
     if want:
      assert s['world_signature']==prev['world_signature']and s['motion_phase']==prev['motion_phase']
      def cargos(st):return [(v['cell'],v['cargo_visual'])for v in st['world_targets']if v['kind']=='belt']
      assert cargos(prev)==cargos(s)
     return s
    stages=[]
    def record(label,seconds,with_pause=True,closed=True):
     start=pause(False);frames=[];times=[];states=[];last=-1;begin=time.monotonic();pr=None
     while time.monotonic()-begin<(45 if mode=='competition'else seconds):
      elapsed=time.monotonic()-begin
      if with_pause and elapsed>=3 and pr is None:
       frozen=pause(True);pr=dict(frozen=frozen,at=time.monotonic()-begin)
      if pr and not pr.get('resumed')and elapsed>=5:
       held=pilot.state();assert held['world_signature']==pr['frozen']['world_signature']and held['motion_phase']==pr['frozen']['motion_phase'];pr['held']=held;pr['resumed']=pause(False);pr['resume_at']=time.monotonic()-begin
      s=pilot.state()
      if s['frame']!=last:
       when=time.monotonic();full=ImageGrab.grab(xdisplay=DISPLAY).crop((0,0,1920,1080));frames.append(full.crop(crop));times.append(when);states.append(s);last=s['frame']
       if not(out/(label+'-marcha-1920.png')).exists()and elapsed>=1:full.save(out/(label+'-marcha-1920.png'))
      if mode=='competition'and elapsed>=seconds and max((v.get('stored')or 0)for v in s['world_targets'])==8:break
      time.sleep(.025)
     final=pause(True);pilot.shot(out/(label+'-pausa-1920.png'));(out/(label+'-trace.json')).write_text(json.dumps(dict(initial=start,final=final,states=states,capture_times=times,pause=pr),ensure_ascii=False)+'\n');assert len(frames)>5
     durations=gif(out/(label+'-real-1280.gif'),frames,times)
     moving_samples=sum(bool(v.get('cargo_visual'))for s in states if not s['paused']for v in s['world_targets'])
     stored0=max((v.get('stored')or 0)for v in start['world_targets']);stored=max((v.get('stored')or 0)for v in final['world_targets'])
     if mode=='flow':assert stored>stored0 and moving_samples>2,('no real transport',label,stored0,stored,moving_samples)
     record=dict(label=label,frames=len(frames),duration_ms=sum(durations),stored_initial=stored0,stored_final=stored,moving_cargo_samples=moving_samples,night=label.startswith('noche'),pause_checked=bool(pr and pr.get('resumed')),camera=final['camera'])
     stages.append(record);return states,final
    if REVERSE_ONLY:
     pilot.key('L');assert pilot.state()['status'].startswith('Noche Fija')
    for light in ([]if REVERSE_ONLY else ['dia','noche']if mode=='flow'else['dia']):
     assert (data/'autofact.map').read_bytes()==original_save;pilot.key('F9');assert pilot.state()['paused']
     if light=='noche':
      sig=pilot.state()['world_signature'];pilot.key('L');assert pilot.state()['status'].startswith('Noche Fija');assert pilot.state()['world_signature']==sig
     states,final=record(light,11)
     if mode!='flow':
      pilot.key('F5');txt=(data/'autofact.map').read_text();(out/'final.map').write_text(txt);counts,sources=inventory(txt);assert counts==initial_counts
      bs=[next(v for v in s['world_targets']if v['cell']==list(belt))for s in states];entries=sorted(set(v['belt_visual']['entry']for v in bs if v['belt_visual']));stored=max((v.get('stored')or 0)for v in final['world_targets'])
      if mode=='blocked':assert sources==initial_sources and all(v['cargo_visual']==bs[0]['cargo_visual']for v in bs)and all(len(v['cargo_visual'])<=1 for v in bs)
      else:assert entries==sorted(['West','North','East','South'][(rot+i)%4]for i in [0,1])and all(n==0 for n in sources.values())and stored==8,(entries,sources,stored)
      checks.extend([name+'_finite_conservation',name+'_blocked_fixed_or_both_producers_delivered'])
    if mode=='flow'and kind!='miner':
     pilot.move(700,500);pilot.cmd('xdotool','mousedown','2');pilot.refresh();pilot.cmd('xdotool','mousemove','--window',pilot.window(),'1183','500');pilot.refresh();pilot.refresh();pilot.cmd('xdotool','mouseup','2');time.sleep(.5);pilot.refresh();reframe(True);pilot.move(1800,1010);record('noche-entrada',11 if REVERSE_ONLY else 7,False)
    if mode=='flow':pilot.key('F5');(out/'final.map').write_bytes((data/'autofact.map').read_bytes());checks.append(name+('_real_reverse_night_transport'if REVERSE_ONLY else'_real_day_and_night_transport'))
    checks.append(name+'_native_pause_resume_preserved');rec=dict(case=name,kind=kind,tier=tier,direction=d,mode=mode,stages=stages,original_png_size=[1920,1080],gif_crop=list(crop),binary_sha256=hashlib.sha256(B.read_bytes()).hexdigest(),initial_counts=initial_counts)
    (out/'observaciones.json').write_text(json.dumps(rec,ensure_ascii=False,indent=2)+'\n');results.append(rec);print(name,'OK',','.join(x['label']for x in stages),flush=True)
   finally:p.terminate();p.wait(timeout=20)
(O/'resultados.json').write_text(json.dumps(dict(passed=True,binary_sha256=hashlib.sha256(B.read_bytes()).hexdigest(),checks=checks,cases=results,limits=['Isolated imported fixtures, power disabled; not player progression','All four rotations for Mk.2/Mk.3 flow (day/night/rear-night), blockage and competition (day)','Miner, smelter and Mk.1 new flow videos only east; previous rotations remain r5/r6 scope','Native Linux/Mesa; no physical Windows/GPU or WebGL runtime certification','Night recordings are real running transport, not only an empty paused final view','PNG1920x1080, GIF native1280x720 crops; original capture intervals rounded to10ms, final frame200ms','Pause transition checked semantically; QA sample precedes screenshot readback','A finite throat prism and sampled accessory transforms do not certify the entire machine interior, all cargo or every shadow']),ensure_ascii=False,indent=2)+'\n')
