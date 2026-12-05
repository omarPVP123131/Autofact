#!/usr/bin/env python3
"""Genuine X11 focus loss, held input recovery and unmap/remap, not physical Alt+Tab."""
from pathlib import Path
import os, json, hashlib, subprocess as sp, tempfile, time, traceback
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2]
OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/focus')).resolve()
OUT.mkdir(parents=True,exist_ok=True)
assert not any(OUT.iterdir()),'Use a fresh output directory'
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve()
CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1'
checks=[]
def check(name,value):
    assert value,name
    checks.append(name)
    with (OUT/'checks.jsonl').open('a') as f:f.write(json.dumps(dict(check=name,passed=True))+'\n')
with tempfile.TemporaryDirectory(prefix='autofact-focus-') as tmp:
    tmp=Path(tmp); env=dict(os.environ,AUTOFACT_DATA_DIR=str(tmp/'data'),AUTOFACT_QA_DIR=str(tmp/'qa'),LIBGL_ALWAYS_SOFTWARE='1')
    pilot=Pilot(tmp/'qa',env); game=None;other=None
    try:
        fixture=tmp/'map';fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\n')
        sp.run([str(BIN),'--import-legacy',str(fixture)],env=env,check=True,capture_output=True)
        with (OUT/'game.log').open('w') as log:
            game=sp.Popen([str(BIN),*(['--cpu']if CPU else [])],env=env,stdout=log,stderr=log)
            pilot.wait(lambda s:s['screen']=='Start',45)
            win=pilot.window();pilot.cmd('xdotool','windowfocus',win);pilot.wait(lambda s:s['focus_ready'])
            pilot.key('F9');pilot.wait(lambda s:s['screen']=='Playing');pilot.move(650,400)
            other=sp.Popen(['xmessage','-title','Focus sink','-buttons','OK','Outside Autofact'],env=env,stdout=sp.DEVNULL,stderr=sp.DEVNULL)
            sink=pilot.cmd('xdotool','search','--sync','--name','^Focus sink$').stdout.splitlines()[0]
            pilot.cmd('xdotool','windowfocus',win);pilot.wait(lambda s:s['focus_ready'])
            pilot.cmd('xdotool','keydown','w');time.sleep(.3);pilot.refresh()
            pilot.cmd('xdotool','windowfocus',sink);lost=pilot.wait(lambda s:not s['focus_ready'])
            time.sleep(.2);stopped=pilot.refresh()
            check('movement_stops_without_implicit_pause',stopped['player']==lost['player'] and not stopped['paused'])
            pilot.cmd('xdotool','windowfocus',win);time.sleep(.2);held=pilot.refresh()
            check('held_key_cannot_rearm',not held['focus_ready'] and held['player']==stopped['player'])
            pilot.cmd('xdotool','keyup','w');pilot.wait(lambda s:s['focus_ready']);before=pilot.state()['player']
            pilot.key('d');check('new_press_after_release_moves',pilot.state()['player']!=before)
            # Pointer and orbit held across focus transitions must stay neutral.
            pilot.key('1');pilot.move(640,420);before=pilot.state()
            pilot.cmd('xdotool','windowfocus',sink);pilot.wait(lambda s:not s['focus_ready'])
            pilot.cmd('xdotool','mousedown','1');pilot.cmd('xdotool','mousedown','2');pilot.cmd('xdotool','windowfocus',win)
            time.sleep(.2);pilot.move(720,470);during=pilot.refresh()
            check('held_pointer_does_not_build',during['entities']==before['entities'] and not during['focus_ready'])
            pilot.cmd('xdotool','mouseup','1');pilot.cmd('xdotool','mouseup','2');pilot.wait(lambda s:s['focus_ready'])
            after=pilot.refresh();check('release_does_not_build_or_pipette',after['entities']==before['entities'] and after['tool']==before['tool'])
            camera=after['camera'];pilot.cmd('xdotool','windowunmap',win);pilot.wait(lambda s:not s['focus_ready'])
            pilot.cmd('xdotool','windowsize',win,'1200','860');pilot.cmd('xdotool','windowmap',win);pilot.cmd('xdotool','windowfocus',win)
            after=pilot.wait(lambda s:s['focus_ready'] and 'view_w: 1200' in s['camera'])
            check('remap_resize_recovers_viewport','view_h: 860' in after['camera'] and not after['paused'])
            pilot.click('System');pilot.click('AudioMute');check('audio_toggle_exposed',pilot.state()['audio_muted'])
            pilot.shot(OUT/'focus-restored.png')
            pilot.exit_click('Lifecycle(RequestExit)',game)
            if game.poll() is None:
                pilot.wait(lambda s:s['screen']=='ConfirmExit')
                pilot.exit_click('Lifecycle(DiscardExit)',game)
            check('clean_exit_zero',game.wait(20)==0)
        prefs=(tmp/'data'/'ui.cfg')
        # Actual path depends on NativePaths; inspect its saved preferences, not a guessed file.
        check('mute_preference_written',any('AUDIO_MUTED 1' in f.read_text() for f in (tmp/'data').rglob('*') if f.is_file() and f.suffix in ('.cfg','.txt')))
        result=dict(passed=True,checks=checks,binary_sha256=hashlib.sha256(BIN.read_bytes()).hexdigest(),backend='CPU'if CPU else 'OpenGL Mesa',limits=['X11 automated focus/unmap only; not physical Windows/macOS Alt+Tab or audio listening'])
        (OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2));print(json.dumps(result,ensure_ascii=False))
    except Exception as error:
        print("::error::Native focus pilot: "+repr(error).replace("%","%25").replace("\n","%0A").replace("\r","%0D"),flush=True)
        (OUT/'FALLO.txt').write_text(traceback.format_exc());raise
    finally:
        for p in (game,other):
            if p and p.poll() is None:p.terminate();p.wait(15)
