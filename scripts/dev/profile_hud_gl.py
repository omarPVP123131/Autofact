#!/usr/bin/env python3
"""Sequential offscreen GL ABBA; measures calls/timestamps, NOT native presentation/FPS.
Run alone, after compilation, with an empty evidence directory. Requires Mesa EGL.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("output", type=Path)
parser.add_argument("--hd", action="store_true", help="1920x1080 instead of 1280x720")
args = parser.parse_args()
out = args.output.resolve()
out.mkdir(parents=True, exist_ok=True)
if any(out.iterdir()):
    parser.error("output must be empty")
cmd = ["cargo", "test", "--release", "-p", "autofact-render", "gpu_gl::tests::egl_headless_phase2b1_verify", "--locked", "--", "--exact", "--nocapture"]
subprocess.run(cmd[:cmd.index("--")] + ["--no-run"], cwd=ROOT, check=True)
results = {"commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(), "dirty": bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)), "limits": ["Mesa software/offscreen; no OS present, VSync, input latency or physical GPU claim", "Timestamp intervals include ordered GL idle/stalls; not isolated busy time", "24 samples per state; p99 is exploratory, not a tail-latency certification", "Asynchronous queries perturb execution; compare throughput separately without instrumentation"], "cases": {}}
for case in ["ref-A", "opt-A", "opt-B", "ref-B"]:
    dest = out / case
    dest.mkdir()
    env = dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1", AUTOFACT_DUMP_EGL="1", AUTOFACT_HUD_BLUR_REFERENCE="1" if case.startswith("ref") else "0", AUTOFACT_HUD_AUDIT=str(dest), AUTOFACT_HUD_PROFILE=str(dest / "timestamps.csv"))
    for key in ["AUTOFACT_RENDER_PROFILE", "AUTOFACT_RENDER_PROFILE_SYNC", "AUTOFACT_R9_HUD_EQUIVALENCE", "AUTOFACT_HUD_EQ_1080"]:
        env.pop(key, None)
    if args.hd:
        env["AUTOFACT_HUD_EQ_1080"] = "1"
    with (dest / "run.log").open("w") as log:
        subprocess.run(cmd, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    if not (dest / "renderer.txt").is_file():
        raise RuntimeError("EGL diagnostic did not execute")
    subprocess.run([sys.executable, str(ROOT / "scripts/dev/summarize_hud_gl.py"), str(dest)], check=True)
    hashes = {p.stem: hashlib.sha256(p.read_bytes()).hexdigest() for p in dest.glob("*.rgba")}
    results["cases"][case] = {"pixels_sha256": hashes, "summary": json.loads((dest / "SUMMARY.json").read_text())}
results["exact_pixels"] = all(c["pixels_sha256"] == results["cases"]["ref-A"]["pixels_sha256"] for c in results["cases"].values())
(out / "comparison.json").write_text(json.dumps(results, indent=2) + "\n")
if not results["exact_pixels"]:
    raise SystemExit("FAIL: full presentation pixels differ; candidate must not be accepted")
print("HUD_GL_ABBA_EXACT_PIXELS_PASS")
