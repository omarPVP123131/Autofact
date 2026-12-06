#!/usr/bin/env python3
"""Real X11 keyboard/pointer pilot for the engineer-attached camera (Mesa, not physical GPU)."""
from pathlib import Path
import hashlib
import json
import os
import re
import subprocess as sp
import tempfile
import traceback
from native_pilot import Pilot

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(os.environ.get('AUTOFACT_TEST_OUTPUT', '/var/tmp/autofact-first-person')).resolve()
OUT.mkdir(parents=True, exist_ok=True)
assert not any(OUT.iterdir()), 'Use a fresh output directory for every attempt'
BIN = Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE', ROOT / 'target/release/autofact')).resolve()
checks = []


def camera(state):
    return {k: float(v) for k, v in re.findall(r'(\w+): ([-+\d.eE]+)', state['camera'])}


def first_person(state):
    return 'first_person: true' in state['camera']


def check(name, passed):
    assert passed, name
    checks.append(name)
    with (OUT / 'checks.jsonl').open('a') as log:
        log.write(json.dumps({'check': name, 'passed': True}) + '\n')


with tempfile.TemporaryDirectory(prefix='autofact-fp-') as tmp:
    tmp = Path(tmp)
    env = dict(os.environ, AUTOFACT_DATA_DIR=str(tmp / 'data'), AUTOFACT_QA_DIR=str(tmp / 'qa'), LIBGL_ALWAYS_SOFTWARE='1')
    pilot = Pilot(tmp / 'qa', env)
    game = None
    try:
        fixture = tmp / 'map'
        fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto none 60 0 0 3 0\n')
        sp.run([str(BIN), '--import-legacy', str(fixture)], env=env, check=True, capture_output=True)
        with (OUT / 'game.log').open('w') as log:
            game = sp.Popen([str(BIN)], env=env, stdout=log, stderr=log)
            pilot.wait(lambda s: s['screen'] == 'Start', 45)
            pilot.key('F9')
            pilot.wait(lambda s: s['screen'] == 'Playing')
            pilot.key('space')
            pilot.wait(lambda s: s['paused'])
            pilot.move(650, 400)
            for _ in range(12):
                pilot.refresh()
            normal = pilot.state()
            check('starts_in_normal_view', not first_person(normal))
            pilot.key('i')
            pilot.key('F6')
            check('inventory_owns_toggle', not first_person(pilot.state()))
            pilot.key('Escape')
            pilot.click('System')
            pilot.key('F6')
            check('system_owns_toggle', not first_person(pilot.state()))
            pilot.key('Escape')
            pilot.key('F6')
            fp = pilot.wait(first_person)
            check('f6_enters_from_engineer_eyes', first_person(fp))
            check('camera_only_toggle_preserves_factory_and_player', fp['world_signature'] == normal['world_signature'] and fp['player'] == normal['player'])
            pilot.shot(OUT / '01-first-person.png')
            c = camera(fp)
            check('eye_height_and_flat_start', 1.0 < c['first_person_height'] < 1.3 and abs(c['pitch']) < 0.001)
            pilot.move(650, 400)  # Leave the System button; HUD deliberately owns look input.
            pilot.key('Next')  # Existing PageDown lowers pitch, allowing a view above the horizon.
            up = pilot.state()
            check('existing_pitch_keys_allow_looking_up', camera(up)['pitch'] < -0.1)
            pilot.key('u')
            turned = pilot.state()
            check('existing_yaw_keys_turn_first_person', camera(turned)['yaw'] > c['yaw'] + 0.1)
            pilot.key('w')
            moved = pilot.state()
            check('wasd_moves_the_engineer', moved['player'] != fp['player'])
            c = camera(moved)
            player = moved['player']
            check('camera_tracks_engineer_without_free_pan', abs(c['x'] + c['view_w'] / (2 * c['zoom']) - player[0]) < 0.03 and abs(c['y'] + c['view_h'] / (2 * c['zoom']) - player[1]) < 0.03)
            pilot.key('Home')
            for _ in range(15):
                pilot.refresh()
            pilot.move(650, 300)  # Above horizon, outside top HUD.
            pilot.key('1')
            before = pilot.state()
            pilot.point(650, 300)
            after = pilot.state()
            check('sky_click_never_builds_a_false_ground_cell', after['entities'] == before['entities'] and after['world_signature'] == before['world_signature'])
            pilot.shot(OUT / '02-sky-pick-safe.png')
            pilot.key('F6')
            back = pilot.wait(lambda s: not first_person(s))
            for _ in range(15):
                pilot.refresh()
            back = pilot.state()
            a, b = camera(normal), camera(back)
            check('f6_restores_normal_angles_zoom_and_focus', all(abs(a[k] - b[k]) < 0.02 for k in ['x', 'y', 'zoom', 'yaw', 'pitch']))
            check('leaving_view_does_not_teleport_engineer', back['player'] == after['player'])
            pilot.shot(OUT / '03-restored.png')
            pilot.click('System')
            pilot.exit_click('Lifecycle(RequestExit)', game)
            if game.poll() is None:
                pilot.wait(lambda s: s['screen'] == 'ConfirmExit')
                pilot.exit_click('Lifecycle(DiscardExit)', game)
            check('clean_exit_zero', game.wait(20) == 0)
        result = dict(passed=True, checks=checks, binary_sha256=hashlib.sha256(BIN.read_bytes()).hexdigest(), backend='Linux X11 / OpenGL Mesa', limits=['Not physical Windows/GPU/FPS or two-PC LAN certification'])
        (OUT / 'resultados.json').write_text(json.dumps(result, ensure_ascii=False, indent=2))
        print(json.dumps(result, ensure_ascii=False))
    except Exception:
        (OUT / 'FALLO.txt').write_text(traceback.format_exc())
        raise
    finally:
        if game and game.poll() is None:
            game.terminate()
            try:
                game.wait(10)
            except sp.TimeoutExpired:
                game.kill()
                game.wait(10)
