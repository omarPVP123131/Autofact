#!/usr/bin/env python3
"""Optional startup guide via real OS input and an actual productive chain. No QA commands."""
from pathlib import Path
import os, json, hashlib, subprocess as sp, tempfile, traceback
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2]
OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/startup-guide')).resolve()
OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve()
CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];game=None

def check(name,value):
    assert value,name;checks.append(name)
    with (OUT/'checks.jsonl').open('a')as f:f.write(json.dumps({'check':name,'passed':True})+'\n')

with tempfile.TemporaryDirectory(prefix='autofact-startup-guide-')as tmp:
    tmp=Path(tmp);data=tmp/'data';qa=tmp/'qa';env=dict(os.environ,AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa),LIBGL_ALWAYS_SOFTWARE='1')
    fixture=tmp/'chain.map'
    fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 1\nVEIN 6 4 ore\nMINER 6 4 E 8 ore 0\nBELT 7 4 E none 0\nSMELTER2 8 4 E auto none 1.25 0 0 0 0\nBELT 10 4 E none 0\nBELT 11 4 E none 0\nASSEMBLER 12 4 1 E gear 0 0 0 0 0 0\nBACKPACK 10 50 0 0 0 10 0 0 0\n')
    sp.run([str(BIN),'--import-legacy',str(fixture)],env=env,check=True,capture_output=True)
    pilot=Pilot(qa,env)
    with (OUT/'game.log').open('w')as log:
        try:
            game=sp.Popen([str(BIN),*(['--cpu']if CPU else[])],env=env,stdout=log,stderr=log)
            pilot.wait(lambda s:s['screen']=='Start',60)
            check('guide_not_exposed_over_start_modal',not any(h['action']=='StartupToggle'for h in pilot.state()['hits']))
            pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused'])
            check('loaded_stock_and_placed_chain_do_not_complete',pilot.state()['startup_guide']['done']==[False]*4)
            before=pilot.state();pilot.click('StartupToggle')
            check('guide_opens_by_real_pointer',pilot.state()['startup_guide']['expanded'])
            pilot.shot(OUT/'01-guide-paused.png');pilot.click('StartupFocus')
            check('locate_changes_camera_not_player_or_factory',pilot.state()['player']==before['player']and pilot.state()['world_signature']==before['world_signature']and pilot.state()['camera']!=before['camera'])
            pilot.click('StartupToggle');check('guide_hides_focus_hit',not any(h['action']=='StartupFocus'for h in pilot.state()['hits']))
            pilot.key('i');check('inventory_modal_owns_input',not any(h['action']=='StartupToggle'for h in pilot.state()['hits']));pilot.key('Escape')
            pilot.click('StartupToggle');pilot.key('space');pilot.wait(lambda s:not s['paused'])
            pilot.wait(lambda s:all(s['startup_guide']['done']),timeout=100)
            check('all_four_require_observed_chain_activity',all(pilot.state()['startup_guide']['done']))
            pilot.key('space');pilot.wait(lambda s:s['paused']);pilot.shot(OUT/'02-guide-completed.png')
            pilot.key('F5');save=(data/'autofact.map').read_text();check('guide_is_not_serialized','STARTUP'not in save and 'GUIDE'not in save)
            pilot.click('System');pilot.exit_click('Lifecycle(RequestExit)',game);check('clean_exit_zero',game.wait(20)==0)
            result={'passed':True,'checks':checks,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'backend':'CPU/Xvfb'if CPU else'OpenGL/Mesa/Xvfb','limits':['one Linux process, not physical GPU/Windows/audio or FPS certification','read-only sampled evidence, not a production ledger or proof all machines are connected']}
            (OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
        except Exception:
            try:pilot.shot(OUT/'FALLO.png')
            except Exception:pass
            (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
        finally:
            if game is not None and game.poll()is None:game.terminate();game.wait(20)
