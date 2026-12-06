#!/usr/bin/env python3
"""Native scale/restart smoke using the controlled blocked.map from factory_soak.
Not a long human playtest; all commands are actual OS input, QA is read-only.
"""
from pathlib import Path
import os,json,hashlib,subprocess as sp,tempfile,traceback
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/factory-soak')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve();FIXTURE=Path(os.environ.get('AUTOFACT_SOAK_FIXTURE',ROOT/'.cache/factory-soak/blocked.map')).resolve();assert FIXTURE.is_file(),'First run autofact-core --example factory_soak with a fresh output directory';CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];game=None

def check(name,value):
    assert value,name;checks.append(name)
    with (OUT/'checks.jsonl').open('a')as f:f.write(json.dumps({'check':name,'passed':True})+'\n')
with tempfile.TemporaryDirectory(prefix='autofact-soak-native-')as tmp:
    tmp=Path(tmp);data=tmp/'data';qa=tmp/'qa';env=dict(os.environ,AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa),LIBGL_ALWAYS_SOFTWARE='1',XDG_CACHE_HOME=str(tmp/'cache'));p=Pilot(qa,env)
    sp.run([str(BIN),'--import-legacy',str(FIXTURE)],env=env,capture_output=True,check=True)
    def target(x,y):return next(t['screen']for t in p.state()['world_targets']if t['cell']==[x,y])
    def stores(s):return {tuple(t['cell']):t['stored']for t in s['world_targets']if t['stored']is not None}
    def save():p.key('F5');return (data/'autofact.map').read_bytes()
    def launch(log):
        global game
        (qa/'state.json').unlink(missing_ok=True);game=sp.Popen([str(BIN),*(['--cpu']if CPU else[])],env=env,stdout=log,stderr=log);p.wait(lambda s:s['screen']=='Start',60);p.key('F9');p.wait(lambda s:s['screen']=='Playing');p.key('space');p.wait(lambda s:s['paused'])
    def exit_clean(label):
        p.click('System');p.exit_click('Lifecycle(RequestExit)',game)
        if game.poll()is None:p.wait(lambda s:s['screen']=='ConfirmExit');p.exit_click('Lifecycle(DiscardExit)',game)
        check(label,game.wait(20)==0)
    with (OUT/'game.log').open('w')as log:
        try:
            launch(log);check('loaded_32_lanes_and_deliberate_starved_assembler',p.state()['entities']==256);before=save();player=p.state()['player'];p.click('Tool(0)');p.point(*target(12,4));check('blocked_output_is_actionable_in_large_factory',p.state()['inspector_selection']==[12,4]and p.state()['production_diagnosis']['issue']=='Output');p.click('InspectorNeighbor(true)');check('next_assembler_reports_real_missing_inputs',p.state()['inspector_selection']==[20,4]and p.state()['production_diagnosis']['issue']=='Input'and any(n['missing']>0 for n in p.state()['production_diagnosis']['needs']));p.key('Escape');check('inspection_is_read_only_at_scale',save()==before and p.state()['player']==player)
            p.click('Tool(1)');p.move(*target(14,4));p.refresh();out=p.state()['planned_build']['outputs'][0];check('existing_belt_output_identifies_missing_receiver_cell',out['cell']==[15,4]);point=out['screen'];p.click('Tool(8)')
            if p.state()['build_mode']=='Cost':p.key('m')
            p.move(*point);p.refresh();preview=p.state()['planned_build'];check('repair_preview_targets_only_missing_silo',preview['anchor']==[15,4]and preview['valid']);p.point(*point);check('one_receiver_added_no_other_machine_removed',p.state()['entities']==257);p.click('Tool(0)');p.move(650,450);old=stores(p.state());p.key('space');p.wait(lambda s:not s['paused'])
            p.wait(lambda s:stores(s).get((15,4),0)>=2 and sum(n>old.get(cell,0)for cell,n in stores(s).items())>=20,90);p.key('space');now=stores(p.state());check('repaired_lane_and_twenty_other_lanes_advance',now[(15,4)]>=2 and sum(n>old.get(cell,0)for cell,n in now.items())>=20);check('all_32_silos_have_real_output',len(now)==32 and all(n>0 for n in now.values()));saved=save();(OUT/'native-final.map').write_bytes(saved);p.shot(OUT/'factory.png');check('pause_and_save_keep_entity_count_and_player',p.state()['entities']==257 and p.state()['player']==player);exit_clean('first_exit_zero')
            launch(log);check('save_file_not_rewritten_while_reloading',(data/'autofact.map').read_bytes()==saved);check('all_entities_and_stored_products_survive_restart',p.state()['entities']==257 and all(stores(p.state()).get(cell,0)>=n for cell,n in now.items()));check('native_integrity_marker_present',saved.startswith(b'# AUTOFACT_NATIVE_INTEGRITY 1 '));exit_clean('second_exit_zero')
            result={'passed':True,'checks':checks,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'fixture_sha256':hashlib.sha256(FIXTURE.read_bytes()).hexdigest(),'backend':'CPU/Xvfb'if CPU else'OpenGL/Mesa/Xvfb','fixture_entities':256,'final_entities':257,'processes':2,'limits':['Controlled iron-only fixture; power and vein requirements disabled','Short native OS-input smoke, not 10 minutes of human play or physical GPU/FPS certification','Headless 600-second simulation is separate evidence, not this runtime duration','No two-process LAN certification']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
        except Exception:
            try:p.shot(OUT/'FALLO.png')
            except Exception:pass
            (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
        finally:
            if game is not None and game.poll()is None:game.terminate();game.wait(20)
