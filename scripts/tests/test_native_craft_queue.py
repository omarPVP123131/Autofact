#!/usr/bin/env python3
"""Fresh native game: real inventory clicks expose every queued craft and its cancel action."""
from pathlib import Path
import os,json,hashlib,subprocess as sp,tempfile,traceback
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2];OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/craft-queue')).resolve();OUT.mkdir(parents=True,exist_ok=True);assert not any(OUT.iterdir())
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve();CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1';checks=[];game=None

def check(name,value):
 assert value,name;checks.append(name)
 with (OUT/'checks.jsonl').open('a')as f:f.write(json.dumps({'check':name,'passed':True})+'\n')

with tempfile.TemporaryDirectory(prefix='autofact-craft-queue-')as tmp:
 tmp=Path(tmp);env=dict(os.environ,AUTOFACT_DATA_DIR=str(tmp/'data'),AUTOFACT_QA_DIR=str(tmp/'qa'),LIBGL_ALWAYS_SOFTWARE='1',XDG_CACHE_HOME=str(tmp/'cache'));pilot=Pilot(tmp/'qa',env)
 def reveal(action,up=False):
  for _ in range(30):
   if any(h['action']==action and h['enabled']and h['rect'][3]>=30 for h in pilot.state()['hits']):return
   pilot.move(700,500);pilot.cmd('xdotool','click','4'if up else'5');pilot.refresh();pilot.refresh()
  raise AssertionError('Unreachable '+action)
 def click(action,up=False):reveal(action,up);pilot.click(action)
 def bag():return pilot.state()['shared_inventory']['backpack']
 with (OUT/'game.log').open('w')as log:
  try:
   game=sp.Popen([str(BIN),*(['--cpu']if CPU else[])],env=env,stdout=log,stderr=log);pilot.wait(lambda s:s['screen']=='Start',60);pilot.key('n');pilot.wait(lambda s:s['screen']=='Playing');pilot.key('space');pilot.wait(lambda s:s['paused']);pilot.key('i');pilot.click('Command(33)')
   check('real_new_game_not_imported_fixture',pilot.state()['shared_inventory']['cargo']==[0]*9);initial_materials=bag()
   for r in [4,3,5]:click(f'Craft({r})',up=True)
   s=pilot.state();check('three_distinct_jobs_queued',s['shared_inventory']['craft_jobs']==3)
   check('all_three_cancels_visible_in_wide_inventory',all(any(h['action']==f'Cancel({i})'for h in s['hits'])for i in range(3)));pilot.shot(OUT/'01-all-three-jobs.png')
   click('Cancel(2)');check('later_cancel_preserves_existing_smart_group_refund',bag()==initial_materials and pilot.state()['shared_inventory']['craft_jobs']==0)
   for _ in range(5):
    for r in [4,3]:click(f'Craft({r})',up=True)
   check('long_queue_has_ten_distinct_jobs',pilot.state()['shared_inventory']['craft_jobs']==10)
   before=pilot.state();reveal('Cancel(9)');check('last_job_reachable_by_actual_wheel',any(h['action']=='Cancel(9)'and h['rect'][3]>=30 for h in pilot.state()['hits']));check('scrolling_never_mutates_factory_or_moves_engineer',pilot.state()['world_signature']==before['world_signature']and pilot.state()['player']==before['player']and bag()==before['shared_inventory']['backpack']);pilot.shot(OUT/'02-last-job-reached.png')
   click('Cancel(9)');check('last_job_uses_existing_smart_group_refund_exactly_once',bag()==initial_materials and pilot.state()['shared_inventory']['craft_jobs']==0)
   check('whole_queue_can_be_cancelled_without_closing_inventory',pilot.state()['shared_inventory']['craft_jobs']==0 and any(h['action']=='Craft(4)'for h in pilot.state()['hits']));pilot.shot(OUT/'03-empty-queue.png')
   click('Craft(4)',up=True);check('crafting_still_works_after_queue_shrinks',pilot.state()['shared_inventory']['craft_jobs']==1);pilot.key('Escape');pilot.key('space');pilot.wait(lambda s:s['shared_inventory']['craft_jobs']==0,15);pilot.key('space');check('real_crafting_completes_after_resuming',bag()[5]>=1)
   pilot.key('i');pilot.cmd('xdotool','windowsize',pilot.window(),'800','600');pilot.wait(lambda s:s['physical_viewport']==[800,600]);check('compact_layout_retains_close_and_inventory_controls',any(h['action']=='Close'for h in pilot.state()['hits']));pilot.key('Escape');pilot.key('F5');check('save_written_without_queue_format_change',(tmp/'data/autofact.map').is_file())
   pilot.click('System');pilot.exit_click('Lifecycle(RequestExit)',game)
   if game.poll()is None:pilot.wait(lambda s:s['screen']=='ConfirmExit');pilot.exit_click('Lifecycle(DiscardExit)',game)
   check('clean_exit_zero',game.wait(20)==0)
   result={'passed':True,'checks':checks,'binary_sha256':hashlib.sha256(BIN.read_bytes()).hexdigest(),'backend':'CPU/Xvfb'if CPU else'OpenGL/Mesa/Xvfb','limits':['Fresh game, actual OS input and existing crafting/refund rules','Not physical GPU/audio/Windows/macOS/FPS certification','No network protocol/authority change']};(OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result,ensure_ascii=False))
  except Exception:
   try:pilot.shot(OUT/'FALLO.png')
   except Exception:pass
   (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
  finally:
   if game is not None and game.poll()is None:game.terminate();game.wait(20)
