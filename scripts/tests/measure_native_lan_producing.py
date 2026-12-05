#!/usr/bin/env python3
"""Opt-in, two real GL windows: producing factories, frame stages and actual TCP bytes.
Run on an isolated X11 DISPLAY; injects OS input. Software Mesa is not physical FPS
certification. QA/CSV instrumentation overhead remains enabled in both comparisons.
"""
import argparse
import csv
import hashlib
import json
import os
import signal
from pathlib import Path
import subprocess as sp
import tempfile
import time
from native_pilot import Pilot

class NamedPilot(Pilot):
    def window(self):
        return self.win

def fixtures(lines):
    text = '# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nPLANET 0000000000000001 0\n'
    for i in range(lines):
        x, y = 6 + (i % 32) * 10, 4 + (i // 32) * 4
        text += (f'MINER {x} {y} E 0.2 ore 0\nBELT {x+1} {y} E none 0\n'
                 f'SMELTER2 {x+2} {y} E auto none 0.25 0 0 0 0\n'
                 f'BELT {x+4} {y} E none 0\nBELT {x+5} {y} E none 0\n'
                 f'SILO2 {x+6} {y} 0 0 0 0 0 0 0 0 0\n')
    return text

def profiles(path):
    with path.open() as f:
        return list(csv.DictReader(f))

def percentile(values, p):
    return sorted(values)[(len(values)-1)*p//100]

def plates(path):
    return sum(int(v[4]) for line in path.read_text().splitlines()
               if (v := line.split()) and v[0] == 'SILO2')

def close(p, game):
    if game.poll() is not None:
        assert game.returncode == 0
        return
    p.focus()
    if not any(h['action'] == 'Lifecycle(RequestExit)' for h in p.state()['hits']):
        p.click('System')
    p.exit_click('Lifecycle(RequestExit)', game)
    if game.poll() is None:
        p.wait(lambda s: s['screen'] == 'ConfirmExit', 30)
        p.exit_click('Lifecycle(DiscardExit)', game)
    assert game.wait(30) == 0

def measure(binary, out, lines, seconds, warmup, stall):
    out.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix='autofact-producing-') as tmp:
        tmp = Path(tmp)
        games, pilots, logs = [], [], []
        try:
            for name in ['host', 'guest']:
                env = dict(os.environ, AUTOFACT_DATA_DIR=str(tmp/name/'data'),
                           AUTOFACT_QA_DIR=str(tmp/name/'qa'), LIBGL_ALWAYS_SOFTWARE='1',
                           AUTOFACT_RENDER_PROFILE=str(out/(name+'-frames.csv')))
                env.pop('AUTOFACT_RENDER_PROFILE_SYNC', None)
                fixture = tmp/(name+'.map')
                fixture.write_text(fixtures(lines if name == 'host' else 1))
                sp.run([str(binary), '--import-legacy', str(fixture)], env=env, check=True, capture_output=True)
                before = set(sp.run(['xdotool', 'search', '--onlyvisible', '--name', '^Autofact'], env=env,
                                    capture_output=True, text=True).stdout.splitlines())
                log = (out/(name+'.log')).open('w'); logs.append(log)
                game = sp.Popen([str(binary)], env=env, stdout=log, stderr=log); games.append(game)
                p = NamedPilot(tmp/name/'qa', env)
                p.wait(lambda s: s['screen'] == 'Start', 90)
                now = set(p.cmd('xdotool', 'search', '--onlyvisible', '--name', '^Autofact').stdout.splitlines())
                assert len(now-before) == 1
                p.win = (now-before).pop(); pilots.append(p)
                p.cmd('xdotool', 'windowsize', p.win, '1100', '820')
                p.cmd('xdotool', 'windowmove', p.win, '0' if name == 'host' else '1150', '0')
                p.focus(); p.key('F9'); p.wait(lambda s: s['screen'] == 'Playing', 60)
                p.key('space'); p.wait(lambda s: s['paused'])
            host, guest = pilots
            host.focus(); host.click('System'); host.click('LanHost'); host.wait(lambda s: s['lan_host']); host.key('Escape')
            guest.focus(); guest.click('System'); guest.click('LanScan')
            guest.wait(lambda s: any(h['action'] == 'LanJoin(0)' and h['enabled'] for h in s['hits']), 30)
            guest.click('LanJoin(0)'); guest.wait(lambda s: s['lan_client'] and s['lan_sync_state'] == 'Listo', 60)
            guest.key('Escape')
            host.key('space'); host.wait(lambda s: not s['paused'])
            time.sleep(warmup)
            host.key('F5'); first_plates = plates(tmp/'host/data/autofact.map')
            start_rows = {n: len(profiles(out/(n+'-frames.csv'))) for n in ['host', 'guest']}
            initial = {n: p.state()['lan_metrics'] for n,p in zip(['host','guest'],pilots)}
            started = time.monotonic(); observations = []
            while time.monotonic()-started < seconds:
                observations.append(dict(elapsed=time.monotonic()-started,
                    host=host.state()['lan_metrics'], guest=guest.state()['lan_metrics']))
                assert all(g.poll() is None for g in games), 'Early native process exit'
                assert host.state()['lan_host'] and guest.state()['lan_client'], 'Connection lost under load'
                time.sleep(.1)
            elapsed = time.monotonic()-started
            final = {n: p.state()['lan_metrics'] for n,p in zip(['host','guest'],pilots)}
            end_rows = {n: len(profiles(out/(n+'-frames.csv'))) for n in ['host','guest']}
            stress = None
            if stall:
                host_frame, guest_frame = host.state()['frame'], guest.state()['frame']
                os.kill(games[1].pid, signal.SIGSTOP)
                try:
                    time.sleep(stall)
                    advanced = host.state()['frame']-host_frame
                    assert advanced > 0 and host.state()['lan_host'], 'Host blocked by stalled guest'
                finally:
                    os.kill(games[1].pid, signal.SIGCONT)
                guest.wait(lambda s: s['frame'] > guest_frame and s['lan_client'], 30)
                stress = dict(guest_process_stopped_seconds=stall, host_frames_advanced=advanced,
                              host_continued=True, guest_resumed=True)
            host.key('space'); host.wait(lambda s: s['paused']); host.key('F5')
            delivered = plates(tmp/'host/data/autofact.map')-first_plates
            assert delivered > 0, 'Must deliver plates, not just animate a paused factory'
            # Pause publication must converge to identical canonical state.
            guest.wait(lambda s: s['paused'] and s['world_signature'] == host.state()['world_signature'], 60)
            result = dict(lines=lines, entities=lines*6, delivered_including_boundary_controls=delivered,
                          measured_seconds=elapsed, backend='OpenGL Mesa software, 1100x820 per window',
                          slow_consumer=stress, host={}, guest={})
            for name in ['host','guest']:
                rows = profiles(out/(name+'-frames.csv'))[start_rows[name]:end_rows[name]]
                assert len(rows) >= 10, ('Too few instrumented frames', name, len(rows))
                assert all(r['mode'] == 'cpu_submit' and r['paused'] == '0' for r in rows)
                stages = [k for k in rows[0] if k.endswith('_ms')]
                times = [sum(float(r[k]) for k in stages) for r in rows]
                samples = [v[name] for v in observations]
                result[name] = dict(frames=len(rows),
                    instrumented_frame_ms={f'p{p}':percentile(times,p) for p in [50,95,99]},
                    stage_ms={k:{f'p{p}':percentile([float(r[k]) for r in rows],p) for p in [50,95,99]} for k in stages},
                    actual_tcp_tx_Bps=(final[name]['tx_bytes']-initial[name]['tx_bytes'])/elapsed,
                    actual_tcp_rx_Bps=(final[name]['rx_bytes']-initial[name]['rx_bytes'])/elapsed,
                    observed_sync_us={k:percentile([v[k] for v in samples],95) for k in ['serialize_us','apply_us','handoff_us']},
                    initial=initial[name], final=final[name])
            (out/'observations.json').write_text(json.dumps(observations, indent=2)+'\n')
            (out/'result.json').write_text(json.dumps(result, indent=2)+'\n')
            print(json.dumps(result), flush=True)
            for p,g in reversed(list(zip(pilots,games))): close(p,g)
            assert all(g.returncode == 0 for g in games)
            (out/'clean-exit.json').write_text(json.dumps(dict(exit_codes=[g.returncode for g in games]))+'\n')
            return result
        finally:
            for game in games:
                if game.poll() is None:
                    game.terminate(); game.wait(15)
            for log in logs: log.close()

if __name__ == '__main__':
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--binary', type=Path, required=True)
    ap.add_argument('--output', type=Path, required=True)
    ap.add_argument('--seconds', type=float, default=20)
    ap.add_argument('--warmup', type=float, default=10)
    ap.add_argument('--stall', type=float, default=0, help='Linux SIGSTOP guest after timed sample, less than LAN timeout')
    ap.add_argument('--lines', type=int, nargs='+', default=[16,128,1024])
    args = ap.parse_args(); binary=args.binary.resolve(); out=args.output.resolve()
    assert binary.is_file() and args.seconds >= 5 and args.warmup >= 0 and 0 <= args.stall <= 2
    assert not out.exists(), 'Use a fresh evidence directory'
    results=[measure(binary,out/str(n),n,args.seconds,args.warmup,args.stall) for n in args.lines]
    (out/'SUMMARY.json').write_text(json.dumps(dict(binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),results=results,
        limits=['Instrumented software Mesa/Xvfb loopback, not physical FPS/GPU/Wi-Fi capacity',
                'Frame values sum named CPU/submission/present stages, not GPU timestamp queries or inter-frame deadline measurements',
                'QA signature serialization/CSV/file writes remain enabled; overhead included and separately attributed',
                'Camera/viewport fixed near first chains; not every entity is visible at once',
                'Power and veins disabled; all factories produce; traffic uses actual socket byte counters',
                'Plate boundary includes pause/save controls outside the timed interval; no throughput claim from plate count']),indent=2)+'\n')
