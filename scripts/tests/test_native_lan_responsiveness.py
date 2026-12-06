#!/usr/bin/env python3
"""Two OS-driven local windows: clock authority, prediction before ACK, convergence and exit.
Frames before/after join are observations on this machine, not a physical-GPU FPS certificate.
"""
from pathlib import Path
import hashlib
import json
import os
import signal
import subprocess as sp
import tempfile
import time
import traceback
from native_pilot import Pilot

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(os.environ.get('AUTOFACT_TEST_OUTPUT', ROOT / 'pruebas-nativas/lan-response')).resolve()
OUT.mkdir(parents=True, exist_ok=True)
assert not any(OUT.iterdir()), 'Use a fresh output directory'
BIN = Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE', ROOT / 'target/release/autofact')).resolve()
CPU = os.environ.get('AUTOFACT_TEST_CPU') == '1'
checks = []


class NamedPilot(Pilot):
    def window(self):
        return self.win


def ids(env):
    r = sp.run(['xdotool', 'search', '--onlyvisible', '--name', '^Autofact'], env=env, capture_output=True, text=True)
    return set(r.stdout.splitlines())


def check(name, value):
    assert value, name
    checks.append(name)


def frame_sample(p, seconds=2):
    p.refresh()
    before = p.state()['frame']
    start = time.monotonic()
    time.sleep(seconds)
    after = p.state()['frame']
    elapsed = time.monotonic() - start
    return dict(frames=after-before, elapsed_seconds=elapsed, observed_frames_per_second=(after-before)/elapsed)


def close(p, game):
    if game.poll() is not None:
        check('clean_exit_zero', game.returncode == 0)
        return
    p.focus()
    if not any(h['action'] == 'Lifecycle(RequestExit)' for h in p.state()['hits']):
        p.click('System')
    p.exit_click('Lifecycle(RequestExit)', game)
    if game.poll() is None:
        p.wait(lambda s: s['screen'] == 'ConfirmExit')
        p.exit_click('Lifecycle(DiscardExit)', game)
    check('clean_exit_zero', game.wait(20) == 0)


with tempfile.TemporaryDirectory(prefix='autofact-lan-response-') as tmp:
    tmp = Path(tmp)
    games, pilots, logs = [], [], []
    stopped = False
    try:
        # Identical factory in both windows BEFORE joining: avoid conflating map size with networking.
        fixture = '# Autofact save v11\nPLANET 0000000000000001 0\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto none 60 0 0 3 0\n'
        for name in ['host', 'guest']:
            env = dict(os.environ, AUTOFACT_DATA_DIR=str(tmp/name/'data'), AUTOFACT_QA_DIR=str(tmp/name/'qa'), AUTOFACT_QA_EVERY_FRAME='1', LIBGL_ALWAYS_SOFTWARE='1')
            f = tmp/(name+'.map')
            f.write_text(fixture)
            sp.run([str(BIN), '--import-legacy', str(f)], env=env, check=True, capture_output=True)
            before = ids(env)
            log = (OUT/(name+'.log')).open('w')
            logs.append(log)
            game = sp.Popen([str(BIN), *(['--cpu'] if CPU else [])], env=env, stdout=log, stderr=log)
            games.append(game)
            p = NamedPilot(tmp/name/'qa', env)
            p.wait(lambda s: s['screen'] == 'Start', 60)
            added = ids(env)-before
            assert len(added) == 1
            p.win = added.pop()
            pilots.append(p)
            p.cmd('xdotool', 'windowmove', p.win, '0' if name == 'host' else '1150', '0')
            p.key('F9')
            p.wait(lambda s: s['screen'] == 'Playing')
            p.key('space')
            p.wait(lambda s: s['paused'])
            p.move(650, 400)
        host, guest = pilots
        baseline = frame_sample(guest)
        host.focus()
        host.click('System')
        host.click('LanHost')
        host.key('Escape')
        guest.focus()
        guest.click('System')
        guest.click('LanScan')
        guest.wait(lambda s: any(h['action'] == 'LanJoin(0)' and h['enabled'] for h in s['hits']), 30)
        guest.click('LanJoin(0)')
        guest.wait(lambda s: s['lan_client'] and s['lan_sync_state'] == 'Listo', 60)
        guest.key('Escape')
        guest.move(650, 400)
        guest.wait(lambda s: s['lan_metrics']['live_frame'] > 0)
        connected = frame_sample(guest)
        host.move(650, 400)
        host.key('l')
        guest.wait(lambda s: s['solar']['mode'] == 1)
        check('fixed_day_is_shared', not guest.state()['solar']['night'])
        host.key('l')
        guest.wait(lambda s: s['solar']['mode'] == 2 and s['solar']['night'])
        check('fixed_night_is_shared', guest.state()['solar']['mode'] == host.state()['solar']['mode'])
        guest.key('l')
        check('guest_cannot_override_host_clock', guest.state()['solar']['mode'] == 2)
        if not CPU:
            guest.key('F6')
            check('first_person_works_as_guest', 'first_person: true' in guest.state()['camera'])
        guest.move(650, 400)
        guest.focus()
        for _ in range(4):
            guest.refresh()
        before = guest.state()
        original_world = before['world_signature']
        # Actual process stall, not a fake ACK: the guest must respond without the host running.
        os.kill(games[0].pid, signal.SIGSTOP)
        stopped = True
        started = time.monotonic()
        guest.cmd('xdotool', 'keydown', 'd')
        try:
            moved = guest.wait(lambda s: s['player'] != before['player'], timeout=2)
            response_seconds = time.monotonic()-started
            check('movement_is_predicted_while_host_cannot_ack', moved['lan_metrics']['predicted_pending'] > 0)
            check('prediction_does_not_simulate_factory', moved['world_signature'] == original_world)
        finally:
            guest.cmd('xdotool', 'keyup', 'd')
            os.kill(games[0].pid, signal.SIGCONT)
            stopped = False
        # Let authoritative input processing catch up and include the explicit release.
        time.sleep(1)
        guest.wait(lambda s: s['lan_metrics']['predicted_pending'] <= 8, 20)
        guest.wait(lambda s: ((s['player'][0]-host.state()['remote_engineer'][0])**2 + (s['player'][1]-host.state()['remote_engineer'][1])**2)**0.5 < 3, 20)
        check('prediction_converges_to_authoritative_engineer', True)
        check('bounded_history', guest.state()['lan_metrics']['predicted_pending'] <= 64)
        check('world_still_matches_after_reconciliation', guest.state()['world_signature'] == host.state()['world_signature'])
        pilot_state = guest.state()
        guest.shot(OUT/'guest-synchronized.png')
        for p, g in reversed(list(zip(pilots, games))):
            close(p, g)
        result = dict(passed=True, checks=checks, backend='CPU' if CPU else 'OpenGL Mesa software', binary_sha256=hashlib.sha256(BIN.read_bytes()).hexdigest(), guest_baseline=baseline, guest_connected=connected, input_response_while_host_stopped_seconds=response_seconds, final_metrics=pilot_state['lan_metrics'], solar=pilot_state['solar'], limits=['Linux loopback, isolated identical small fixtures, paused factory and opt-in QA overhead', 'Short frame observations are not a benchmark of physical Windows/GPU/FPS or VPN capacity', 'SIGSTOP is a deliberate stall, not simulated packet loss or an Internet latency certificate'])
        (OUT/'resultados.json').write_text(json.dumps(result, ensure_ascii=False, indent=2)+'\n')
        print(json.dumps(result, ensure_ascii=False))
    except Exception:
        (OUT/'FALLO.txt').write_text(traceback.format_exc())
        raise
    finally:
        if stopped:
            os.kill(games[0].pid, signal.SIGCONT)
        for game in games:
            if game.poll() is None:
                game.terminate()
                try:
                    game.wait(10)
                except sp.TimeoutExpired:
                    game.kill()
                    game.wait(10)
        for log in logs:
            log.close()
