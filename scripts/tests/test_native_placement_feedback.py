#!/usr/bin/env python3
"""Minimal placement annotation, real native OS input. No QA commands or synthetic clicks."""
from pathlib import Path
import os,json,hashlib,subprocess as sp,tempfile,traceback
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2]
OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/placement-feedback')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve();CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];game=None

def check(name,value):
    assert value,name;checks.append(name)
    with (OUT/'checks.jsonl').open('a')as f:f.write(json.dumps({'check':name,'passed':True})+'\n')

with tempfile.TemporaryDirectory(prefix='autofact-placement-')as tmp:
    tmp=Path(tmp);data=tmp/'data';qa=tmp/'qa';env=dict(os.environ,AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa),LIBGL_ALWAYS_SOFTWARE='1')
    fixture=tmp/'fixture.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 1\nSILO 7 7 0 0\nBELT 10 6 E none 0\nBACKPACK 0 0 0 0 0 0 0 0 0\n')
    sp.run([str(BIN),'--import-legacy',str(fixture)],env=env,check=True,capture_output=True);pilot=Pilot(qa,env)
    def probe(cell):return next(v['screen']for v in pilot.state()['construction_probes']if v['cell']==list(cell))
    def hover(cell):pilot.move(*probe(cell));return pilot.wait(lambda s:s['placement_feedback']is not None and s['placement_feedback']['anchor']==list(cell))['placement_feedback']
    with (OUT/'game.log').open('w')as log:
        try:
            game=sp.Popen([str(BIN),*(['--cpu']if CPU else[])],env=env,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',60)
            pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused'])
            player=pilot.state()['player'];base=pilot.state()['world_signature'];entities=pilot.state()['entities']
            if pilot.state()['build_mode']=='Sandbox':pilot.key('m')
            pilot.key('6');p=hover((6,6));check('occupied_intersection_named_not_generic_blocked',p['anchor']==[6,6] and p['blocker']==[7,7] and p['reason']=='Ocupado (7,7)' and not p['valid'])
            check('minimal_badge_has_real_room_without_owning_input',p['chip_rect']is not None and not any(h['rect']==p['chip_rect']for h in pilot.state()['hits']))
            pilot.shot(OUT/'01-occupied-cell.png');pilot.point(*probe((6,6)));check('clicking_invalid_placement_never_builds_or_spends',pilot.state()['world_signature']==base and pilot.state()['entities']==entities)
            # An invalid click over an occupied footprint legitimately opens its inspector.
            if any(h['action']=='Close' for h in pilot.state()['hits']):pilot.key('Escape')
            for direction in ['S','O','N','E']:
                pilot.key('r');p=hover((6,6));check('orientation_'+direction+'_updates_without_mutation',p['direction']==direction and pilot.state()['world_signature']==base)
            p=hover((8,8));check('exact_material_shortage_is_not_a_spatial_blocker',p['reason']=='Placas Fe: 0/12' and p['blocker']is None and not p['valid']);pilot.shot(OUT/'02-materials.png')
            pilot.key('5');p=hover((8,8));check('missing_vein_is_named_at_cursor',p['reason']=='Falta una veta de mineral'and p['blocker']is None)
            pilot.key('1');pilot.key('r');p=hover((10,6));check('existing_belt_rotation_is_free_even_with_empty_inventory',p['valid']and p['reorient']and p['reason']=='Girar sin coste');pilot.shot(OUT/'03-free-rotation.png')
            pilot.point(*probe((10,6)));pilot.key('F5');saved=(data/'autofact.map').read_text();(OUT/'rotation.map').write_text(saved);check('free_rotation_changes_direction_without_new_entity_or_charge','BELT 10 6 S 'in saved and all(v==0 for v in pilot.state()['shared_inventory']['backpack']) and pilot.state()['entities']==entities)
            pilot.key('m');p=hover((8,8));before=pilot.state()['world_signature'];check('valid_preview_does_not_place_by_itself',p['valid']and not p['reorient']and p['reason']=='Listo para colocar'and pilot.state()['entities']==entities)
            pilot.key('i');check('modal_suppresses_contextual_annotation',pilot.state()['placement_feedback']is None);pilot.key('Escape');pilot.move(50,30);pilot.refresh();check('hovering_hud_suppresses_contextual_annotation',pilot.state()['placement_feedback']is None)
            check('preview_and_rotation_never_teleport_engineer',pilot.state()['player']==player)
            pilot.click('System');pilot.exit_click('Lifecycle(RequestExit)',game)
            if game.poll()is None:
                pilot.wait(lambda s:s['screen']=='ConfirmExit');pilot.exit_click('Lifecycle(DiscardExit)',game)
            check('clean_exit_zero',game.wait(20)==0)
            result={'passed':True,'checks':checks,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'backend':'CPU/Xvfb'if CPU else'OpenGL/Mesa/Xvfb','limits':['Linux OS input, not physical GPU/Windows/macOS/audio/FPS certification','preview reads current installed world; no reservation, guarantee of power/throughput or host acceptance']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
        except Exception:
            try:pilot.shot(OUT/'FALLO.png')
            except Exception:pass
            (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
        finally:
            if game is not None and game.poll()is None:game.terminate();game.wait(20)
