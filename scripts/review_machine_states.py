#!/usr/bin/env python3
"""Native matrix of operating prerequisites, without opening inspectors to read states.
Fixtures use the public legacy importer; one manual stop uses real inspector input.
"""
from pathlib import Path
import os,sys,json,time,tempfile,subprocess as sp,hashlib,shlex
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[1];BIN=Path(sys.argv[1]).resolve();OUT=Path(sys.argv[2]).resolve();RUNNER=shlex.split(os.environ.get('AUTOFACT_TEST_RUNNER',''));OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir());checks=[];shots=[]
with tempfile.TemporaryDirectory(prefix='autofact-state-matrix-')as tmp:
 t=Path(tmp)
 for case,fixture in [('matrix','# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 8 8 E auto ore 60 0 20 0 0\nSMELTER2 11 8 E auto ore 0 0 0 0 0\nSMELTER2 14 8 E auto ore 60 0 20 8 0\nSMELTER2 8 11 E auto ore 60 0 20 0 0\nASSEMBLER 11 11 1 E gear 0 20 0 0 6 0\nASSEMBLER 14 11 1 E gear 0 20 0 0 10 0\n'),('power','# Autofact save v11\nCONFIG require_power 1\nCONFIG require_veins 0\nSMELTER2 40 40 E auto ore 60 0 20 0 0\n')]:
  data=t/(case+' José');qa=t/(case+'-qa');env=dict(os.environ,DISPLAY=':99',LC_ALL='C.UTF-8',LIBGL_ALWAYS_SOFTWARE='1',AUTOFACT_QA_MOTION='1',AUTOFACT_DATA_DIR='Z:'+data.as_posix()if RUNNER else str(data),AUTOFACT_QA_DIR='Z:'+qa.as_posix()if RUNNER else str(qa));pilot=Pilot(qa,env)
  f=t/(case+'.map');f.write_text(fixture);sp.run([*RUNNER,str(BIN),'--import-legacy','Z:'+f.as_posix()if RUNNER else str(f)],env=env,cwd=t,check=True,capture_output=True)
  def check(n,v):assert v,n;checks.append(case+'_'+n)
  def target(cell):return next(v for v in pilot.state()['world_targets']if v['cell']==list(cell))
  def shot(n):
   pilot.move(800,1000);pilot.refresh();pilot.shot(OUT/(n+'.png'));shots.append({'name':n+'.png','state':pilot.state()})
  with (OUT/(case+'.log')).open('w')as log:
   p=sp.Popen([*RUNNER,str(BIN)],env=env,cwd=t,stdout=log,stderr=log)
   try:
    pilot.wait(lambda s:s['screen']=='Start',timeout=60);pilot.cmd('xdotool','windowfocus',pilot.window());pilot.point(1090,800);pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space')
    if RUNNER:pilot.cmd(*RUNNER,os.environ.get('AUTOFACT_TEST_RESIZE_HELPER',str(ROOT/'target/x86_64-pc-windows-gnu/release/examples/native_window_resize.exe')),str(pilot.state()['pid']),'1600','1200')
    else:pilot.cmd('xdotool','windowsize',pilot.window(),'1600','1200');pilot.cmd('xdotool','windowmove',pilot.window(),'0','0')
    pilot.wait(lambda s:s['physical_viewport']==[1600,1200]);pilot.click('Focus')
    if case=='matrix':
     pilot.point(*target((8,11))['screen'])
     for _ in range(18):
      if any(h['action']=='Command(36)'and h['rect'][3]>=30 for h in pilot.state()['hits']):break
      pilot.move(800,600);pilot.cmd('xdotool','click','5');pilot.refresh()
     pilot.click('Command(36)');pilot.key('Escape')
     expected=[((8,8),'Ready'),((11,8),'Input'),((14,8),'Output'),((8,11),'Disabled'),((11,11),'Ready'),((14,11),'Output')]
     for cell,state in expected:check(str(cell)+'_'+state,target(cell)['machine_state']==state)
     signature=pilot.state()['world_signature'];pilot.move(*target((11,8))['screen']);pilot.cmd('xdotool','click','--repeat','3','--delay','250','4');time.sleep(1);pilot.refresh();pilot.key('L');shot('01-requisitos-dia');pilot.key('L');shot('02-requisitos-noche');check('view_preserves_factory',pilot.state()['world_signature']==signature)
     pilot.click('System');pilot.click('Settings');pilot.click('UiScale(150)');pilot.key('Escape');pilot.click('Focus');shot('04-noche-150-etiqueta-final');labels=[h['label']for h in pilot.state()['hits']if h['action']=='FocusDestination'];check('compact_destination_label_150',len(labels)==1 and len(labels[0].split('\n')[-1])<=25)
    else:
     pilot.click('LocateIssue(Power)');pilot.key('Escape');check('real_no_grid_state',target((40,40))['machine_state']=='Power');pilot.key('L');pilot.key('L');shot('03-sin-energia')
   finally:p.terminate();p.wait(timeout=20)
 (OUT/'resultados.json').write_text(json.dumps({'passed':True,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'checks':checks,'shots':shots,'limits':['Fixtures, not new-game progression','States observed with global pause; Ready is prerequisites not throughput','Native OS input, Mesa software; Wine not physical Windows']},ensure_ascii=False,indent=2)+'\n')
