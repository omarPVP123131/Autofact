#!/usr/bin/env python3
"""Observe cargo continuity across actual native pause input; no game-side commands.
Imported fixture for transport only, not evidence of new-game progression.
"""
from pathlib import Path
import hashlib,json,os,shlex,subprocess as sp,sys,tempfile,time
from native_pilot import Pilot
B=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();O.mkdir(parents=True,exist_ok=True);assert not any(O.iterdir());RUN=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));states=[];checks=[]
with tempfile.TemporaryDirectory(prefix='autofact-r4-pause-')as tmp:
 t=Path(tmp);data=t/'Pausa José';qa=t/'qa';env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_QA_MOTION='1',AUTOFACT_QA_EVERY_FRAME='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUN else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUN else str(qa));pilot=Pilot(qa,env)
 f=t/'fixture.map';f.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nMINER 6 8 E 0.2 ore\nBELT 7 8 E none 0\nSMELTER2 8 8 E auto ore 0.1 0 20 0 0\nMINER 10 7 S 0.2 ore\nBELT 10 8 E none 0\nBELT 11 8 E none 0\nSILO 12 8 0\n')
 sp.run([*RUN,str(B),'--import-legacy','Z:'+f.as_posix()if RUN else str(f)],env=env,cwd=t,check=True,capture_output=True)
 def cargo(s):return [(v['cell'],v.get('cargo_visual',[]))for v in s['world_targets']if v.get('kind')=='belt']
 def snap(s):return dict(frame=s['frame'],paused=s['paused'],phase=s['motion_phase'],signature=s['world_signature'],cargo=cargo(s))
 with(O/'game.log').open('w')as log:
  p=sp.Popen([*RUN,str(B)],env=env,cwd=t,stdout=log,stderr=log)
  try:
   pilot.wait(lambda s:s['screen']=='Start',timeout=60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.move(500,700)
   if pilot.state()['paused']:pilot.key('space')
   pilot.wait(lambda s:any(v.get('cargo_visual')for v in s['world_targets']),timeout=45)
   for cycle in range(5):
    # Poll every 5 ms, retaining last published moving frame. A strict match
    # proves the transition didn't substitute the authoritative tick sample.
    prev=pilot.state();pilot.cmd('xdotool','keydown','space');deadline=time.monotonic()+12
    try:
     while True:
      s=pilot.state()
      if s['paused']:break
      prev=s
      assert time.monotonic()<deadline,'pause input timeout';time.sleep(.005)
    finally:pilot.cmd('xdotool','keyup','space')
    assert prev['world_signature']==s['world_signature'],('pause changed world',cycle)
    assert prev['motion_phase']==s['motion_phase'],('pause changed phase',cycle)
    assert cargo(prev)==cargo(s),('pause changed cargo',cycle)
    frozen=snap(s);states.append(dict(cycle=cycle,before=snap(prev),paused=frozen));checks.append('pause_matches_last_moving_frame_'+str(cycle))
    time.sleep(.5);pilot.refresh();held=pilot.state();assert snap(held)['cargo']==frozen['cargo']and held['motion_phase']==frozen['phase']and held['world_signature']==frozen['signature'];checks.append('paused_cargo_and_world_frozen_'+str(cycle))
    if cycle==2:pilot.shot(O/'pausa-nativa.png')
    pilot.key('space');pilot.wait(lambda s:not s['paused']);time.sleep(.4)
   final=pilot.state();assert any(v.get('stored',0)or 0 for v in final['world_targets']),'fixture must deliver items';checks.append('production_continues_after_resumes');pilot.shot(O/'reanuda-nativa.png')
   (O/'resultados.json').write_text(json.dumps(dict(passed=True,binary_sha256=hashlib.sha256(B.read_bytes()).hexdigest(),checks=checks,transitions=states,limits=['Native OS input / Mesa, Wine not physical Windows','Pause transition and held frames checked; exact zero-time resume checked in Rust/GL fixtures, not inferred from resumed gameplay elapsed time','Imported transport fixture, not new-game progression']),ensure_ascii=False,indent=2)+'\n')
  finally:
   (O/'transiciones-observadas.json').write_text(json.dumps(states,ensure_ascii=False,indent=2)+'\n')
   p.terminate();p.wait(timeout=20)
