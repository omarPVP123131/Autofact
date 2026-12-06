#!/usr/bin/env python3
"""Extend an isolated productive line; demolishing a loaded belt must rescue its item.
Real OS input, read-only QA/save inspection. Deliberate fixture, NOT New-game evidence.
"""
from pathlib import Path
import os,json,hashlib,subprocess as sp,tempfile,traceback,re
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/factory-rebuild')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve();CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];game=None

def check(name,value):
    assert value,name;checks.append(name)
    with (OUT/'checks.jsonl').open('a')as f:f.write(json.dumps({'check':name,'passed':True})+'\n')

with tempfile.TemporaryDirectory(prefix='autofact-rebuild-')as tmp:
    tmp=Path(tmp);data=tmp/'data';qa=tmp/'qa';env=dict(os.environ,AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa),LIBGL_ALWAYS_SOFTWARE='1',XDG_CACHE_HOME=str(tmp/'cache'));p=Pilot(qa,env)
    fixture=tmp/'line.map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nCONFIG logistic_net 0\nMINER 6 4 E 8 ore 0\nBELT 7 4 E ore 1\nSMELTER2 8 4 E iron ore 60 0 8 3 0\nBELT 10 4 E plate 1\nBELT 11 4 E plate 1\nASSEMBLER 12 4 1 E gear 0 4 0 0 2 0\nBELT 14 4 E gear 1\nSILO 15 4 0 0\nBACKPACK 0 40 0 12 0 0 0 0 0\n')
    sp.run([str(BIN),'--import-legacy',str(fixture)],env=env,capture_output=True,check=True)
    def bag():return p.state()['shared_inventory']['backpack']
    def target(x,y):return next(t['screen']for t in p.state()['world_targets']if t['cell']==[x,y])
    def probe(x,y):return next(t['screen']for t in p.state()['construction_probes']if t['cell']==[x,y])
    def save():p.key('F5');return (data/'autofact.map').read_text()
    def line(text,prefix):return next(l for l in text.splitlines()if l.startswith(prefix))
    def asm_count(s):
        d=s['production_diagnosis'];m=re.search(r'Salida almacenada: (\d+)/',d['explanation'])if d else None
        return int(m[1])if m else 0
    def click_scroll(action):
        for _ in range(30):
            if any(h['action']==action and h['enabled']and h['rect'][3]>=30 for h in p.state()['hits']):p.click(action);return
            p.move(700,500);p.cmd('xdotool','click','5');p.refresh();p.refresh()
        raise AssertionError('Unreachable '+action)
    def inspect(x,y):p.click('Tool(0)');p.point(*target(x,y));p.wait(lambda s:s['inspector_selection']==[x,y])
    def exit_clean():
        p.click('System');p.exit_click('Lifecycle(RequestExit)',game)
        if game.poll()is None:p.wait(lambda s:s['screen']=='ConfirmExit');p.exit_click('Lifecycle(DiscardExit)',game)
        check('clean_exit_zero',game.wait(20)==0)
    with (OUT/'game.log').open('w')as log:
        try:
            game=sp.Popen([str(BIN),*(['--cpu']if CPU else[])],env=env,stdout=log,stderr=log);p.wait(lambda s:s['screen']=='Start',60);p.key('F9');p.wait(lambda s:s['screen']=='Playing');p.key('space');p.wait(lambda s:s['paused'])
            if p.state()['build_mode']=='Sandbox':p.key('m')
            check('explicit_cost_mode',p.state()['build_mode']=='Cost');before=save();original_bag=bag();original_entities=p.state()['entities'];original_rows=[l for l in before.splitlines()if l.startswith(('MINER ','BELT ','SMELTER2 ','ASSEMBLER ','SILO '))];check('source_belt_carries_real_ore',line(before,'BELT 7 4 ').split()[4]=='ore')
            inspect(12,4);signature=p.state()['world_signature'];click_scroll('CopyConfiguration');check('copy_is_read_only',p.state()['world_signature']==signature and p.state()['copied_configuration']is not None);p.key('q');check('pipette_closes_inspector_and_equips_source_kind',p.state()['inspector_selection']is None and p.state()['tool']=='Build(Assembler)');p.key('r');p.move(*probe(12,8));p.refresh();preview=p.state()['placement_feedback'];check('rotated_duplicate_preview_is_south_and_valid',preview['direction']=='S'and preview['valid']and preview['anchor']==[12,8]);p.point(*probe(12,8));expected=original_bag.copy();expected[1]-=10;expected[3]-=6;check('duplicate_spends_exact_assembler_cost',bag()==expected and p.state()['entities']==original_entities+1)
            inspect(12,8);click_scroll('PasteConfiguration');check('paste_applies_recipe_and_source_orientation','Engranaje'in p.state()['selected_configuration']and p.state()['selected_configuration'].endswith('E'));after=save();check('copy_and_duplicate_never_edit_original_line',all(row in after.splitlines()for row in original_rows));click_scroll('Command(37)');p.key('Escape')
            # Repair one source belt while paused. Its cargo is distinct from its plate cost.
            cell=target(7,4);before_repair=save();before_bag=bag();player=p.state()['player'];entities=p.state()['entities'];p.click('Tool(13)');p.point(*cell);expected=before_bag.copy();expected[0]+=1;expected[1]+=1
            (OUT/'demolition-observation.json').write_text(json.dumps({'before':before_bag,'after':bag(),'expected':expected,'entities_before':entities,'entities_after':p.state()['entities'],'source_belt':line(before_repair,'BELT 7 4 '),'build_mode':p.state()['build_mode']},indent=2)+'\n')
            check('loaded_belt_demolition_returns_one_ore_plus_one_plate',bag()==expected and p.state()['entities']==entities-1);p.key('F5');check('loaded_belt_is_actually_removed','BELT 7 4 'not in(data/'autofact.map').read_text());p.shot(OUT/'01-cargo-rescued.png');p.point(*cell);check('repeating_demolition_cannot_duplicate_item',bag()==expected)
            p.click('Tool(0)');p.move(*target(11,4));p.key('q');check('belt_pipette_equips_original_east_direction',p.state()['tool']=='Build(Belt)'and p.state()['placement_feedback']['direction']=='E');p.point(*cell);expected[1]-=1;check('rebuild_spends_only_plate_and_keeps_rescued_ore',bag()==expected and p.state()['entities']==entities);repaired=save();check('rebuilt_belt_is_empty_and_points_east',line(repaired,'BELT 7 4 ').split()[3:5]==['E','none']);rows=[l for l in before_repair.splitlines()if l.startswith(('MINER ','BELT ','SMELTER2 ','ASSEMBLER ','SILO '))and not l.startswith('BELT 7 4 ')];check('repair_does_not_change_other_machine_buffers_or_player',all(row in repaired.splitlines()for row in rows)and p.state()['player']==player)
            p.click('Tool(0)');p.key('space');p.wait(lambda s:not s['paused']);inspect(12,8);p.wait(lambda s:asm_count(s)>0,90);check('copied_new_branch_really_produces',asm_count(p.state())>0);p.key('Escape');p.wait(lambda s:any(t['cell']==[15,4]and t['stored']and t['stored']>0 for t in s['world_targets']),90);p.key('space');check('original_line_still_delivers_after_repair',True);p.click('Tool(0)');p.move(700,500);p.shot(OUT/'02-extended-and-repaired.png');final=save();(OUT/'repaired-factory.map').write_text(final);expected_bag=bag();exit_clean()
            game=sp.Popen([str(BIN),*(['--cpu']if CPU else[])],env=env,stdout=log,stderr=log);p.wait(lambda s:s['screen']=='Start',60);p.key('F9');p.wait(lambda s:s['screen']=='Playing');p.key('space');check('rescued_ore_survives_real_restart',bag()==expected_bag and bag()[0]==1);p.key('F5');check('reloaded_belt_has_same_direction',line((data/'autofact.map').read_text(),'BELT 7 4 ').split()[3]=='E');exit_clean()
            result={'passed':True,'checks':checks,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'backend':'CPU/Xvfb'if CPU else'OpenGL/Mesa/Xvfb','limits':['Deliberate productive-line fixture; not New-game progression evidence','Real OS input, no QA dispatch, cost mode explicit; power/veins disabled in fixture','No physical GPU/audio/Windows/macOS/FPS or two-process LAN certification']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
        except Exception:
            try:p.shot(OUT/'FALLO.png')
            except Exception:pass
            (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
        finally:
            if game is not None and game.poll()is None:game.terminate();game.wait(20)
