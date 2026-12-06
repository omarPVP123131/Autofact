#!/usr/bin/env python3
"""Build a first factory from New game using OS input only; contextual G reuses collection."""
from pathlib import Path
import os,json,hashlib,subprocess as sp,tempfile,traceback,re,math
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/first-factory')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve();CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];game=None

def check(name,value):
    assert value,name;checks.append(name)
    with (OUT/'checks.jsonl').open('a')as f:f.write(json.dumps({'check':name,'passed':True})+'\n')

# Read-only ground projection, mirroring Camera's documented Orbit3D convention.
# Used solely to aim the physical mouse; no application/QA dispatch.
def project(p,cx,cy):
    c=p.state()['camera'];v={k:float(re.search(r'\b'+k+r': ([-0-9.]+)',c)[1])for k in ['x','y','zoom','yaw','pitch','view_w','view_h']}
    x,y,z,yaw,pitch,w,h=[v[k]for k in ['x','y','zoom','yaw','pitch','view_w','view_h']]
    if 'projection: TopDown' in c:return round((cx*32-x)*z),round((cy*32-y)*z)
    fx=x+w/2/z;fy=y+h/2/z
    sy,cyaw,ss,cc=math.sin(yaw),math.cos(yaw),math.sin(pitch),math.cos(pitch);right=[cyaw,sy,0];up=[sy*ss,-cyaw*ss,cc];back=[-sy*cc,cyaw*cc,ss];t=math.tan(math.pi/12);dist=.5*h/(32*z*t)
    rel=[cx-fx/32-back[0]*dist,cy-fy/32-back[1]*dist,-back[2]*dist];dot=lambda a,b:sum(x*y for x,y in zip(a,b));depth=max(.25,-dot(rel,back))
    return round((dot(rel,right)/(depth*w/h*t)*.5+.5)*w),round((.5-dot(rel,up)/(depth*t)*.5)*h)

with tempfile.TemporaryDirectory(prefix='autofact-first-factory-')as tmp:
    tmp=Path(tmp);data=tmp/'data';qa=tmp/'qa';env=dict(os.environ,AUTOFACT_DATA_DIR=str(data),AUTOFACT_QA_DIR=str(qa),LIBGL_ALWAYS_SOFTWARE='1',XDG_CACHE_HOME=str(tmp/'cache'));p=Pilot(qa,env)
    def place(tool,x,y,size=1):
        p.click(f'Tool({tool})');point=project(p,x+(size-1)/2 if size>1 else x+.5,y+(size-1)/2 if size>1 else y+.5);p.move(*point);p.refresh();preview=p.state()['planned_build'];check(f'valid_cost_preview_{tool}_{x}_{y}',preview is not None and preview['valid']and preview['anchor']==[x,y]);n=p.state()['entities'];p.point(*point);check(f'placed_{tool}_{x}_{y}',p.state()['entities']==n+1)
    def bag():return p.state()['shared_inventory']['backpack']
    def save():p.key('F5');return (data/'autofact.map').read_text()
    def asm_output(text):return int(next(l.split()for l in text.splitlines()if l.startswith('ASSEMBLER 12 14 '))[-2])
    def inspect(x,y):p.click('Tool(0)');p.point(*project(p,x+.5,y+.5));p.wait(lambda s:s['inspector_selection']==[x,y])
    with (OUT/'game.log').open('w')as log:
        try:
            game=sp.Popen([str(BIN),*(['--cpu']if CPU else[])],env=env,stdout=log,stderr=log);p.wait(lambda s:s['screen']=='Start',60);p.key('n');p.wait(lambda s:s['screen']=='Playing');p.key('space');p.wait(lambda s:s['paused']);p.key('i');p.click('Command(33)');check('new_game_kit_claimed_once',bag()==[0,52,0,10,4,4,0,6,8]);p.key('Escape')
            p.click('Tool(0)');p.move(600,410);p.cmd('xdotool','click','--repeat','3','--delay','250','5');p.refresh();p.refresh()
            for a in [(5,7,14,1),(1,8,14,1),(6,9,14,2),(10,9,11,1),(1,11,14,1),(7,12,14,2),(10,12,11,1)]:place(*a)
            check('first_factory_exact_construction_costs',bag()==[0,16,0,4,4,4,0,6,8]);inspect(12,14);p.click('Command(19)');p.key('Escape');p.key('space');p.wait(lambda s:all(s['startup_guide']['done']),90);p.key('space');check('real_extraction_belt_smelting_and_assembly_observed',all(p.state()['startup_guide']['done']))
            saved=save();count=asm_output(saved);check('factory_produced_its_own_gears',count>0);inspect(12,14);p.shot(OUT/'01-production-before-collection.png');before=bag();player=p.state()['player'];camera=p.state()['camera'];p.key('g');expected=before.copy();expected[5]+=count
            check('g_collects_exact_output_from_open_assembler',bag()==expected and asm_output(save())==0);check('collection_keeps_inspector_camera_player_and_pause',p.state()['inspector_selection']==[12,14]and p.state()['player']==player and p.state()['camera']==camera and p.state()['paused']);p.key('g');check('repeated_g_cannot_collect_or_refund_twice',bag()==expected);p.shot(OUT/'02-collected-without-closing.png');p.key('Escape')
            place(8,15,14);place(1,14,14);check('expansion_spends_remaining_sixteen_plates',bag()[1]==0);p.key('space');p.wait(lambda s:any(t['cell']==[15,14]and t['stored']and t['stored']>=2 for t in s['world_targets']),90);p.key('space');check('expanded_chain_delivers_gears_to_new_silo',True);p.shot(OUT/'03-expanded-factory.png')
            inspect(15,14);stored=next(t['stored']for t in p.state()['world_targets']if t['cell']==[15,14]);before=bag();p.key('g');expected=before.copy();expected[5]+=stored;check('g_collects_exact_silo_inventory',bag()==expected and next(t['stored']for t in p.state()['world_targets']if t['cell']==[15,14])==0)
            p.key('Escape');p.key('space');p.wait(lambda s:any(t['cell']==[15,14]and t['stored']and t['stored']>=1 for t in s['world_targets']),90);p.key('space');inspect(15,14);before=bag();p.key('i');p.key('g');check('inventory_does_not_collect_hidden_inspector',bag()==before);p.key('Escape')
            inspect(15,14);p.cmd('xdotool','windowsize',p.window(),'800','600');p.wait(lambda s:s['physical_viewport']==[800,600]);before=bag();stored=next(t['stored']for t in p.state()['world_targets']if t['cell']==[15,14]);p.key('g');expected=before.copy();expected[5]+=stored;check('g_also_works_in_compact_inspector',bag()==expected);p.key('Escape');final=save();(OUT/'first-factory.map').write_text(final);check('original_power_and_vein_rules_preserved','CONFIG require_veins 1'in final and 'CONFIG require_power 1'in final)
            p.click('System');p.exit_click('Lifecycle(RequestExit)',game)
            if game.poll()is None:p.wait(lambda s:s['screen']=='ConfirmExit');p.exit_click('Lifecycle(DiscardExit)',game)
            check('clean_exit_zero',game.wait(20)==0)
            result={'passed':True,'checks':checks,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'backend':'CPU/Xvfb'if CPU else'OpenGL/Mesa/Xvfb','limits':['New game, no imported world or QA commands','Not physical GPU/audio/Windows/macOS/FPS certification','Collection uses existing authority and material-transfer rules']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
        except Exception:
            try:p.shot(OUT/'FALLO.png')
            except Exception:pass
            (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
        finally:
            if game is not None and game.poll()is None:game.terminate();game.wait(20)
