#!/usr/bin/env python3
"""Alpha.2: actual windows, lifecycle controls and genuine WM close messages.
Use an isolated DISPLAY: this script moves the pointer and injects keyboard input.
Requires built target/release/autofact, xdotool and Pillow. No real user saves.
"""
from pathlib import Path
from native_pilot import Pilot
import os,subprocess as sp,tempfile,time,json,zlib,re,ctypes as C,shlex
R=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',str(R/'pruebas-nativas')));OUT.mkdir(exist_ok=True,parents=True);BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',str(R/'target/release/autofact'))).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));WINE=bool(RUNNER);COMMAND=[*RUNNER,str(BIN)]
def decode(p):
 raw=p.read_bytes();header,rest=raw.split(b'\n',1);f=header.split();end=b'\n# AUTOFACT_NATIVE_END\n';assert f[:3]==[b'#',b'AUTOFACT_NATIVE_INTEGRITY',b'1']and rest.endswith(end);payload=rest[:-len(end)];assert int(f[3])==len(payload)and int(f[4],16)==zlib.crc32(payload);return payload
class Data(C.Union):_fields_=[('b',C.c_char*20),('s',C.c_short*10),('l',C.c_long*5)]
class Message(C.Structure):_fields_=[('type',C.c_int),('serial',C.c_ulong),('send_event',C.c_int),('display',C.c_void_p),('window',C.c_ulong),('message_type',C.c_ulong),('format',C.c_int),('data',Data)]
class Event(C.Union):_fields_=[('message',Message),('pad',C.c_long*24)]
with tempfile.TemporaryDirectory(prefix='autofact-alpha2-e2e-')as temp:
 t=Path(temp);a=t/'launch A';b=t/'launch B';a.mkdir();b.mkdir();data=t/'Datos José García con espacios';qa=t/'qa';env=dict(os.environ,AUTOFACT_QA_DIR=('Z:'+qa.as_posix()if WINE else str(qa)),AUTOFACT_DATA_DIR=('Z:'+data.as_posix()if WINE else str(data)),LIBGL_ALWAYS_SOFTWARE='1');save=data/'autofact.map';processes=[];results=[]
 current=[None];window=[None]
 class LifecyclePilot(Pilot):
  def window(self):return window[0]
 pilot=LifecyclePilot(qa,env)
 log=(OUT/'ventana.log').open('w')
 def cmd(*args):return sp.run(list(args),env=env,check=True,text=True,capture_output=True)
 def cli(cwd,*args):return sp.run([*COMMAND,*args],cwd=cwd,env=env,text=True,capture_output=True)
 def frames():
  # Observe real frames while holding OS input. Never assume a timed sleep was polled.
  before=pilot.state()['frame'];seen=set();deadline=time.monotonic()+20
  while current[0].poll()is None and len(seen)<2:
   assert time.monotonic()<deadline,'Native frames stalled during lifecycle input'
   state=pilot.state()
   if state['frame']!=before:seen.add(state['frame'])
   time.sleep(.03)
 def key(name):
  cmd('xdotool','keydown',name)
  try:frames()
  finally:cmd('xdotool','keyup',name)
  if current[0].poll()is None:frames()
 def click(wid,x,y):
  cmd('xdotool','mousemove','--window',wid,str(x),str(y));frames();cmd('xdotool','mousedown','1')
  try:frames()
  finally:cmd('xdotool','mouseup','1')
  if current[0].poll()is None:frames()
 def action(name):
  state=pilot.wait(lambda s:any(h['action']==name and h['enabled'] for h in s['hits']))
  hit=next(h for h in state['hits']if h['action']==name and h['enabled']);x,y,w,h=hit['rect']
  click(window[0],x+w//2,y+h//2)
 def launch(cwd,cpu=False):
  log.write(f'BEGIN WINDOW cpu={cpu}\n');log.flush()
  p=sp.Popen([*COMMAND,*(['--cpu']if cpu else [])],cwd=cwd,env=env,stdout=log,stderr=log);processes.append(p)
  for _ in range(120):
   assert p.poll()is None,'early application exit'
   r=sp.run(['xdotool','search','--onlyvisible','--name','^Autofact'],env=env,text=True,capture_output=True)
   if r.returncode==0 and r.stdout.strip():
    wid=r.stdout.splitlines()[0];current[0]=p;window[0]=wid
    pilot.wait(lambda state:state['pid']==p.pid and state['screen']=='Start',60)
    # This legacy pixel-coordinate pilot is defined at 1100x820; the app's
    # default viewport changed. Set its contract before clicking any controls.
    cmd('xdotool','windowsize',wid,'1100','820');time.sleep(2)
    cmd('xdotool','windowfocus',wid);frames();pilot.wait(lambda state:state['focus_ready']);click(wid,1090,800);return p,wid
   time.sleep(.1)
  raise AssertionError('window timeout')
 def request_close(wid):
  x=C.CDLL('libX11.so.6');x.XOpenDisplay.argtypes=[C.c_char_p];x.XOpenDisplay.restype=C.c_void_p;display=x.XOpenDisplay(env['DISPLAY'].encode());assert display
  x.XInternAtom.argtypes=[C.c_void_p,C.c_char_p,C.c_int];x.XInternAtom.restype=C.c_ulong
  e=Event();e.message.type=33;e.message.display=display;e.message.window=int(wid);e.message.message_type=x.XInternAtom(display,b'WM_PROTOCOLS',0);e.message.format=32;e.message.data.l[0]=x.XInternAtom(display,b'WM_DELETE_WINDOW',0)
  x.XSendEvent.argtypes=[C.c_void_p,C.c_ulong,C.c_int,C.c_long,C.POINTER(Event)];assert x.XSendEvent(display,int(wid),0,0,C.byref(e));x.XFlush.argtypes=[C.c_void_p];x.XFlush(display);x.XCloseDisplay.argtypes=[C.c_void_p];x.XCloseDisplay(display)
  if current[0].poll()is None:frames()
 def exited(p):assert p.wait(timeout=8)==0
 def alive(p):assert p.poll()is None
 def error_visible(wid):
  from PIL import ImageGrab
  fields=dict(line.split('=',1)for line in cmd('xdotool','getwindowgeometry','--shell',wid).stdout.splitlines()if'='in line);x=int(fields['X']);y=int(fields['Y'])
  image=ImageGrab.grab(xdisplay=env['DISPLAY']).crop((x+224,y+535,x+870,y+583)).convert('RGB')
  return sum(1 for r,g,b in (image.get_flattened_data()if hasattr(image,'get_flattened_data')else image.getdata())if r>130 and g>70 and r>g*1.15 and b<g*.85)>20
 def require_error(wid):
  for _ in range(20):
   if error_visible(wid):return
   time.sleep(.2)
  raise AssertionError('Expected native error text was not rendered')
 def screenshot(wid,name):
  from PIL import ImageGrab
  fields=dict(line.split('=',1)for line in cmd('xdotool','getwindowgeometry','--shell',wid).stdout.splitlines()if'='in line);x=int(fields['X']);y=int(fields['Y']);ImageGrab.grab(xdisplay=env['DISPLAY']).crop((x+180,y+140,x+920,y+690)).save(OUT/name)
 try:
  first=cli(a,'--paths');second=cli(b,'--paths');assert first.returncode==second.returncode==0 and first.stdout==second.stdout and not data.exists()
  # Start without a slot. Invalid Continue and F5 cannot leave startup or write.
  p,w=launch(a);screenshot(w,'inicio-nativo.png');key('F9');require_error(w);key('F5');alive(p);assert not save.exists()
  action('Lifecycle(Demo)');key('space') # third startup option: demonstration factory
  request_close(w);alive(p);screenshot(w,'salida-nativa.png');key('Escape');alive(p)
  request_close(w);alive(p);key('F5');exited(p);payload=decode(save);assert(data/'autofact-ui.cfg').is_file()
  results.append({'case':'new_demo_close_cancel_close_save','passed':True})
  # New process, different cwd, Continue from startup (no demo selection).
  target=re.sub(rb'^BACKPACK .*$',b'BACKPACK 0 123 0 0 0 0 0 0 0',payload,flags=re.M)
  save.write_bytes(f'# AUTOFACT_NATIVE_INTEGRITY 1 {len(target)} {zlib.crc32(target):08x}\n'.encode()+target+b'\n# AUTOFACT_NATIVE_END\n')
  p,w=launch(b);key('F9');key('space');key('F5');assert b'BACKPACK 0 123 'in decode(save);request_close(w);exited(p)
  results.append({'case':'continue_from_other_directory_save_clean_exit','passed':True})
  original=save.read_bytes();save.write_bytes(original.replace(b'BACKPACK 0 123',b'BACKPACK 0 124',1));damaged=save.read_bytes()
  p,w=launch(a);key('F9');require_error(w);screenshot(w,'error-continuar.png');key('F5');alive(p);assert save.read_bytes()==damaged
  key('n');assert save.read_bytes()==damaged;request_close(w);alive(p);action('Lifecycle(DiscardExit)');exited(p);assert save.read_bytes()==damaged
  results.append({'case':'corrupt_continue_preserves_slot_new_does_not_overwrite_discard','passed':True})
  # Real rename failure: destination is a non-empty directory. Never dismiss on failure.
  save.unlink();save.mkdir();(save/'keep').write_bytes(b'keep')
  p,w=launch(a);action('Lifecycle(Demo)');request_close(w);key('F5');require_error(w);alive(p);assert(save/'keep').read_bytes()==b'keep';screenshot(w,'error-guardar.png');key('Escape');alive(p);request_close(w);action('Lifecycle(DiscardExit)');exited(p);assert(save/'keep').read_bytes()==b'keep'
  results.append({'case':'save_exit_real_failure_stays_open_cancel_then_discard','passed':True})
  (save/'keep').unlink();save.rmdir()
  p,w=launch(a);key('Escape');exited(p);assert not save.exists()
  results.append({'case':'exit_from_startup_without_creating_save','passed':True})
  # Same UI and close handling in the CPU diagnostic backend.
  p,w=launch(a,cpu=True);action('Lifecycle(Demo)');key('space');request_close(w);alive(p);key('Escape');alive(p);request_close(w);key('F5');exited(p);decode(save)
  results.append({'case':'cpu_window_start_cancel_close_save_exit','passed':True})
  assert not(a/'autofact.map').exists()and not(b/'autofact.map').exists()
  before=save.read_bytes();old=t/'legacy.map';old.write_text('BACKPACK 0 7 0 0 0 0 0 0 0\n');assert cli(a,'--import-legacy',str(old)).returncode!=0 and save.read_bytes()==before
  log.flush();renderers=(OUT/'ventana.log').read_text(errors='replace');assert renderers.count('Renderer: OpenGL 3.3;')==5 and renderers.count('Renderer: CPU diagnóstico 2D')==1,'Unexpected renderer fallback'
  result={'version':cli(a,'--version').stdout.strip(),'execution_platform':'Windows PE under Wine'if WINE else'Linux ELF','compatibility_layer':WINE,'passed':True,'real_native_window':True,'opengl_windows_verified':5,'cpu_windows_verified':1,'display':'Xvfb virtual X11','gpu':'Mesa software, not physical GPU','process_launches':len(processes),'cases':results,'paths_diagnostic_no_writes':True,'different_launch_directories':True,'preferences_written_on_exit':True,'unicode_data_path_used':True,'import_refuses_existing_destination':True,'limitations':['Not a human playthrough or performance benchmark','Wine/X11 is not Windows real or physical GPU certification'if WINE else'Linux virtual X11; Windows/macOS/Wayland not runtime verified','No autosave; camera/player position not serialized']}
  (OUT/'ventana-resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
 finally:
  for p in processes:
   if p.poll()is None:p.terminate();p.wait(timeout=5)
  log.close()
