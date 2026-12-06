#!/usr/bin/env python3
"""Real OS-input regression for native modal/camera/resize ownership.
Linux Xvfb pilot; read-only QA observations, no game-side command injection.
"""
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
OUT = Path(os.environ.get('AUTOFACT_TEST_OUTPUT', ROOT / 'pruebas-nativas/input-boundary')).resolve()
OUT.mkdir(parents=True, exist_ok=True)
assert not any(OUT.iterdir()), 'Use a fresh AUTOFACT_TEST_OUTPUT for every attempt'
BIN = Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE', ROOT / 'target/release/autofact')).resolve()
CPU = os.environ.get('AUTOFACT_TEST_CPU') == '1'
checks = []


def camera(state):
    return {k: float(v) for k, v in re.findall(r'(\w+): ([-+\d.eE]+)', state['camera'])}


def focus(state):
    c = camera(state)
    return (c['x'] + c['view_w'] / (2 * c['zoom']), c['y'] + c['view_h'] / (2 * c['zoom']))


with tempfile.TemporaryDirectory(prefix='autofact-input-') as tmp:
    tmp = Path(tmp)
    data, qa = tmp / 'Partida José', tmp / 'qa'
    env = dict(os.environ, AUTOFACT_DATA_DIR=str(data), AUTOFACT_QA_DIR=str(qa), LC_ALL='C.UTF-8', LIBGL_ALWAYS_SOFTWARE='1')
    pilot = Pilot(qa, env)
    process = None
    with (OUT / 'game.log').open('w') as log, (OUT / 'actions.jsonl').open('w') as trace:
        def record(action, state=None):
            state = state or pilot.state()
            trace.write(json.dumps({'action': action, 'state': state}, ensure_ascii=False) + '\n')
            trace.flush()
            return state

        def key(value):
            return record('key ' + value, pilot.key(value))

        def click(value):
            return record('click ' + value, pilot.click(value))

        def check(name, passed):
            assert passed, name
            checks.append(name)

        def shot(name):
            pilot.shot(OUT / (name + '.png'))
            record('screenshot ' + name)

        def stable(before, label):
            after = pilot.state()
            check(label + '_factory_and_player', after['world_signature'] == before['world_signature'] and after['player'] == before['player'])
            check(label + '_pause', after['paused'] == before['paused'])
            a, b = camera(before), camera(after)
            check(label + '_camera', all(abs(a[k] - b[k]) < 0.02 for k in a))

        try:
            fixture = tmp / 'input.map'
            fixture.write_text('# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto none 60 0 0 3 0\n')
            sp.run([str(BIN), '--import-legacy', str(fixture)], env=env, capture_output=True, text=True, check=True)
            process = sp.Popen([str(BIN), *(['--cpu'] if CPU else [])], env=env, cwd=tmp, stdout=log, stderr=log)
            pilot.wait(lambda s: s['screen'] == 'Start', timeout=45)
            pilot.move(1090, 800)
            key('F9')
            pilot.wait(lambda s: s['screen'] == 'Playing')
            key('space')
            pilot.wait(lambda s: s['paused'])
            # A middle drag begun on a HUD button must not orbit after leaving it.
            for _ in range(8):
                pilot.refresh()
            hit = next(h for h in pilot.state()['hits'] if h['action'] == 'Inventory' and h['enabled'])
            x, y, w, h = hit['rect']
            pilot.move(x + w // 2, y + h // 2)
            before = pilot.state()
            pilot.cmd('xdotool', 'mousedown', '2')
            pilot.refresh()
            pilot.refresh()
            pilot.move(600, 400)
            pilot.refresh()
            pilot.cmd('xdotool', 'mouseup', '2')
            pilot.refresh()
            pilot.refresh()
            stable(before, 'hud_middle_drag_owned_through_release')
            click('LocateIssue(Input)')
            for _ in range(8):
                pilot.refresh()
            stock = pilot.state()['shared_inventory']['backpack']
            key('g')  # Explicit inspector action, not a world-shortcut leak.
            expected = stock.copy()
            expected[1] += 3
            check('inspector_g_collects_selected_smelter_exactly', pilot.state()['shared_inventory']['backpack'] == expected)
            before = pilot.state()
            for value in ['r', 'space', 'c', 'h', 'l', 'k', 'n', 'x', '1', 'p', 'Home', 'u', 'Prior']:
                key(value)
            stable(before, 'inspector_shortcuts_blocked')
            check('inspector_still_selected_not_replaced', pilot.state()['screen'] == 'Playing' and pilot.state()['selected_configuration'] == before['selected_configuration'])
            shot('01-inspector-owns-shortcuts')
            key('F5')
            slot = (data / 'autofact.map').read_bytes()
            check('save_shortcut_remains_available', bool(slot))
            key('Escape')
            click('System')
            before = pilot.state()
            for value in ['space', 'c', 'p', 'Home', 'r', 'g', 'n']:
                key(value)
            stable(before, 'system_shortcuts_blocked')
            key('Escape')
            key('F4')
            click('MarkerAdd')
            click('MarkerRename')
            for _ in range(len(pilot.state()['marker_draft'])):
                key('BackSpace')
            before = pilot.state()
            record('OS text', pilot.text('rgnxvc 12'))
            stable(before, 'text_entry_owns_keys')
            check('text_is_not_tool_shortcuts', pilot.state()['marker_draft'] == 'rgnxvc 12')
            shot('02-text-entry')
            key('Return')
            key('F4')
            click('System')
            click('Settings')
            for scale, size in [(150, (800, 600)), (125, (1600, 1200)), (100, (1100, 820))]:
                click(f'UiScale({scale})')
                before_focus = focus(pilot.state())
                w, h = size
                pilot.cmd('xdotool', 'windowsize', pilot.window(), str(w), str(h))
                pilot.cmd('xdotool', 'windowmove', pilot.window(), '0', '0')
                pilot.wait(lambda s: s['physical_viewport'] == [w, h])
                pilot.refresh()
                after = pilot.state()
                check(f'resize_{w}_focus', all(abs(a-b) < 0.02 for a, b in zip(before_focus, focus(after))))
                check(f'resize_{w}_close_target', any(x['action'] == 'Close' and x['enabled'] and x['rect'][0] >= 0 and x['rect'][1] >= 0 and x['rect'][0]+x['rect'][2] <= w and x['rect'][1]+x['rect'][3] <= h for x in after['hits']))
            shot('03-resize-settings')
            click('Close')
            key('space')
            check('fresh_world_shortcut_works_after_close', not pilot.state()['paused'])
            key('space')
            key('F5')
            check('blocked_commands_and_resize_preserve_save', (data / 'autofact.map').read_bytes() == slot)
            click('System')
            record('exit', pilot.click('Lifecycle(RequestExit)', settle=False))
            check('clean_exit_zero', process.wait(timeout=20) == 0)
            result = {'passed': True, 'checks': checks, 'binary_sha256': hashlib.sha256(BIN.read_bytes()).hexdigest(), 'backend': 'Linux CPU diagnostic' if CPU else 'Linux OpenGL Mesa software', 'limits': ['not physical Windows/GPU/DPI/performance certification', 'resize race is additionally covered by deterministic Rust contracts']}
            (OUT / 'resultados.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
            print(json.dumps(result, ensure_ascii=False))
        except Exception:
            (OUT / 'FALLO.txt').write_text(traceback.format_exc())
            try:
                shot('FALLO')
            except Exception:
                pass
            raise
        finally:
            if process is not None and process.poll() is None:
                process.terminate()
                process.wait(timeout=15)
