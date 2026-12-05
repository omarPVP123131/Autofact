#!/usr/bin/env python3
"""Operate the *real* native game, not a web replica. No QA dispatch cheats.
Launch with AUTOFACT_QA_DIR + isolated AUTOFACT_DATA_DIR. Observe semantic read-only
state, then inject actual OS input. This CLI also lets an agent inspect/play an
already-running isolated session: --state DIR inspect|click ACTION|key KEY|shot FILE.
"""
from pathlib import Path
import os,json,time,subprocess as sp,argparse,shlex
from PIL import ImageGrab
class Pilot:
 def __init__(self,state,env=None):self.path=Path(state)/'state.json';self.env=env or dict(os.environ)
 def state(self):return json.loads(self.path.read_text())
 def wait(self,condition,timeout=12):
  deadline=time.monotonic()+timeout;last=None
  while time.monotonic()<deadline:
   try:
    last=self.state()
    if condition(last):return last
   except (FileNotFoundError,json.JSONDecodeError):pass
   time.sleep(.06)
  raise AssertionError(f'QA state timeout; last={last}')
 def cmd(self,*a):return sp.run(a,env=self.env,check=True,capture_output=True,text=True)
 def window(self):return self.cmd('xdotool','search','--onlyvisible','--name','^Autofact').stdout.splitlines()[0]
 def refresh(self):
  frame=self.state()['frame'];return self.wait(lambda s:s['frame']!=frame or s['screen']=='Exited')
 def focus(self):
  self.cmd('xdotool','windowfocus',self.window());self.refresh();self.refresh()
  return self.wait(lambda s:s.get('focus_ready',True))
 def key(self,key):
  self.focus();self.cmd('xdotool','keydown',key)
  try:
   time.sleep(.85);self.refresh();self.refresh()
  finally:self.cmd('xdotool','keyup',key)
  self.refresh();return self.refresh()
 def text(self,value):
  self.focus()
  # External Win32 SendInput tool, never a game-side QA command.
  if self.env.get('AUTOFACT_TEST_TEXT_INJECTOR'):
   self.cmd(*shlex.split(self.env.get('AUTOFACT_TEST_RUNNER','')),self.env['AUTOFACT_TEST_TEXT_INJECTOR'],str(self.state()['pid']),value);self.refresh();return self.refresh()
  for char in value:
   self.cmd('xdotool','type','--clearmodifiers','--delay','160',char);self.refresh();self.refresh()
  return self.state()
 def move(self,x,y):self.cmd('xdotool','mousemove','--window',self.window(),str(x),str(y));return self.refresh()
 def point(self,x,y,settle=True):
  self.move(x,y);self.cmd('xdotool','mousedown','1')
  try:
   time.sleep(.85)
   # A slow software frame can queue down+up between polls. Keep the button
   # held across observed frames; never dispatch directly into the game.
   if settle:self.refresh();self.refresh()
  finally:self.cmd('xdotool','mouseup','1')
  if not settle:return self.state()
  self.refresh();return self.refresh()
 def click(self,action,settle=True):
  s=self.state();matches=[h for h in s['hits']if h['action']==action and h['enabled']];assert len(matches)==1,(action,matches)
  x,y,w,h=matches[0]['rect'];return self.point(x+w//2,y+h//2,settle=settle)
 def exit_click(self,action,process):
  # Only an explicitly closing action may destroy the window between down/up.
  # QA can skip its final even frame; never require a final Exited observation.
  assert action in ('Lifecycle(RequestExit)','Lifecycle(DiscardExit)','Lifecycle(SaveExit)')
  matches=[h for h in self.state()['hits'] if h['action']==action and h['enabled']]
  assert len(matches)==1,(action,matches)
  x,y,w,h=matches[0]['rect'];self.move(x+w//2,y+h//2)
  before=self.state()['frame'];seen=set();deadline=time.monotonic()+20
  self.cmd('xdotool','mousedown','1')
  try:
   while process.poll() is None and len(seen)<2:
    assert time.monotonic()<deadline,'Closing input not observed'
    s=self.state()
    if s['frame']!=before:seen.add(s['frame'])
    time.sleep(.06)
  finally:self.cmd('xdotool','mouseup','1')
  if process.poll() is not None:assert process.returncode==0,'Nonzero native exit'
  return self.state()
 def shot(self,path):
  g=dict(l.split('=',1)for l in self.cmd('xdotool','getwindowgeometry','--shell',self.window()).stdout.splitlines()if '='in l);x,y=int(g['X']),int(g['Y']);p=Path(path);p.parent.mkdir(parents=True,exist_ok=True);screen=ImageGrab.grab(xdisplay=self.env['DISPLAY']);assert x>=0 and y>=0 and x+int(g['WIDTH'])<=screen.width and y+int(g['HEIGHT'])<=screen.height,('Screenshot would clip window',g,screen.size);screen.crop((x,y,x+int(g['WIDTH']),y+int(g['HEIGHT']))).save(p);return p
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--state',required=True);p.add_argument('command',choices=['inspect','click','key','shot']);p.add_argument('argument',nargs='?');a=p.parse_args();pilot=Pilot(a.state)
 if a.command=='inspect':print(json.dumps(pilot.state(),ensure_ascii=False,indent=2))
 elif a.command=='click':print(json.dumps(pilot.click(a.argument),ensure_ascii=False,indent=2))
 elif a.command=='key':print(json.dumps(pilot.key(a.argument),ensure_ascii=False,indent=2))
 else:print(pilot.shot(a.argument))
