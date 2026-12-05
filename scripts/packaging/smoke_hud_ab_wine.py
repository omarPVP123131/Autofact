#!/usr/bin/env python3
"""Exercise BOTH shipped Windows EXEs through Wine/Win32 OS input and normal UI exit.
Not a physical Windows or timing certification. Never touches normal user saves.
"""
from pathlib import Path
import os,sys,json,time,tempfile,subprocess as sp,hashlib,csv
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests"))
from native_pilot import Pilot
build=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();out.mkdir(parents=True,exist_ok=True)
assert not any(out.iterdir())
results=[]
for name in ['A-referencia','B-candidato']:
 exe=build/(name+'.exe');run=out/name;run.mkdir()
 with tempfile.TemporaryDirectory(prefix='autofact-ab-wine-') as tmp:
  t=Path(tmp);qa=t/'qa';profile=t/'profile.csv'
  env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',WINEDEBUG='-all',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_DATA_DIR='Z:'+str(t/'datos-aislados'),AUTOFACT_QA_DIR='Z:'+str(qa),AUTOFACT_RENDER_PROFILE='Z:'+str(profile),AUTOFACT_RENDER_PROFILE_SYNC='0')
  pilot=Pilot(qa,env)
  pilot.cmd('xdotool','mouseup','1');pilot.cmd('xdotool','keyup','space','L','Return');pilot.cmd('xdotool','mousemove','1850','1350')
  with (run/'motor.log').open('w') as log:
   p=sp.Popen(['/usr/lib/wine/wine64',str(exe)],cwd=t,env=env,stdout=log,stderr=log)
   try:
    pilot.wait(lambda s:s['screen']=='Start',60)
    pid=str(pilot.state()['pid'])
    def api(op,*args):
     return pilot.cmd('/usr/lib/wine/wine64',str(build/'probe.exe'),pid,op,*[str(x) for x in args]).stdout.strip()
    def advance():
     frame=pilot.state()['frame'];pilot.wait(lambda s:s['frame']>=frame+4,30)
    def click(action,expected_exit=False):
     state=pilot.state();hit=[h for h in state['hits'] if h['action']==action and h['enabled']];assert len(hit)==1,(action,state['screen'])
     api('focus');x,y,w,h=hit[0]['rect'];api('move',x+w//2,y+h//2)
     try:
      api('down');time.sleep(.25)
      if not expected_exit:advance()
     finally:
      try:api('up')
      except sp.CalledProcessError:
       if not expected_exit:raise
     if not expected_exit:advance()
    def key(vk):
     api('focus')
     try:api('keydown',vk);time.sleep(.25);advance()
     finally:api('keyup',vk)
     advance()
    api('focus');pilot.cmd('/usr/lib/wine/wine64',str(build/'resize.exe'),pid,'1280','720');advance()
    pilot.wait(lambda s:s['screen']=='Start' and any(h['action']=='Lifecycle(Demo)' and h['enabled'] for h in s['hits']),30)
    click('Lifecycle(Demo)');pilot.wait(lambda s:s['screen']=='Playing',60)
    key(32);pilot.wait(lambda s:s['paused']);click('Focus');key(76);assert pilot.state()['status'].startswith('Sol Fijo')
    key(32);pilot.wait(lambda s:not s['paused']);api('move',1260,700)
    time.sleep(5);first=pilot.state();pilot.wait(lambda s:s['frame']>=first['frame']+24,60);last=pilot.state()
    assert last['camera']==first['camera'] and last['physical_viewport']==first['physical_viewport']==[1280,720],(first['camera'],last['camera'],first['physical_viewport'],last['physical_viewport'])
    assert last['entities']==first['entities']==105
    from PIL import ImageGrab
    x,y,w,h=[int(v) for v in api('rect').split()]
    screen=ImageGrab.grab(xdisplay=':99');assert x>=0 and y>=0 and x+w<=screen.width and y+h<=screen.height
    screen.crop((x,y,x+w,y+h)).save(run/'demo.png')
    api('close');pilot.wait(lambda s:s['screen']=='ConfirmExit');click('Lifecycle(DiscardExit)',expected_exit=True)
    rc=p.wait(timeout=30);assert rc==0,rc
    stages=list(csv.DictReader(profile.open()));assert stages and all(r['mode']=='cpu_submit' for r in stages)
    text=(run/'motor.log').read_text();assert 'Renderer: OpenGL 3.3;' in text and 'panic' not in text.lower()
    item={'variant':name,'sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'exit_code':rc,'first':first,'last':last,'profile_rows':len(stages),'renderer':[x for x in text.splitlines() if 'Renderer:' in x],'checks':['Start','Demo','pause','Focus','fixed-day','resume','1280x720','camera/entities stable across observed endpoints','CPU-submit profile present','normal WM_CLOSE/DiscardExit and exitcode0'],'limit':'Wine/Linux/Mesa and Win32 input; not Windows PowerShell 5.1 or physical GPU, no FPS claim.'}
    (run/'resultados.json').write_text(json.dumps(item,ensure_ascii=False,indent=2)+'\n');results.append({k:v for k,v in item.items() if k not in ['first','last']})
    print(name,'PASS normal exit0',flush=True)
   finally:
    try:(run/'ultimo-estado.json').write_text(json.dumps(pilot.state(),ensure_ascii=False,indent=2)+'\n')
    except Exception:pass
    if p.poll() is None:p.terminate();p.wait(timeout=20)
 (run/'motor.log').write_text((run/'motor.log').read_text().replace(tmp,'<AISLADO>'))
(out/'RESULTADOS.json').write_text(json.dumps({'passed':True,'variants':results,'physical_windows':False},ensure_ascii=False,indent=2)+'\n')
