#!/usr/bin/env python3
"""Compare freshly generated Linux/Windows results, not a frozen historical oracle."""
import argparse
import hashlib
import json
from pathlib import Path


def rows(path):
    result = {}
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        case, index, status, observation = line.split("\t")
        key = (case, int(index))
        if key in result:
            raise ValueError(f"Duplicate checkpoint: {key}")
        result[key] = (status, json.loads(observation))
    return result


def compare(root, cases):
    left = rows(root / "replay-linux/native.tsv")
    right = rows(root / "replay-windows/native.tsv")
    expected = {(c["id"], i) for c in cases for i in range(len(c["steps"]))}
    if set(left) != expected or set(right) != expected:
        raise ValueError("Missing or extra functional checkpoints")
    records = []
    for case, index in sorted(expected):
        key = (case, index)
        if left[key] != right[key]:
            raise ValueError(f"Observation mismatch: {key}")
        name = f"{case}-{index}.map"
        a = (root / "replay-linux/native" / name).read_bytes()
        b = (root / "replay-windows/native" / name).read_bytes()
        if not a or a != b:
            raise ValueError(f"State mismatch: {name}")
        records.append({"checkpoint": name, "sha256": hashlib.sha256(a).hexdigest()})
    traces_a = {p.name: p for p in (root / "traza-linux").glob("[0-9][0-9]-*.map")}
    traces_b = {p.name: p for p in (root / "traza-windows").glob("[0-9][0-9]-*.map")}
    if len(traces_a) != 8 or set(traces_a) != set(traces_b):
        raise ValueError("Expected the same eight trace checkpoints")
    for name, path in traces_a.items():
        if not path.stat().st_size or path.read_bytes() != traces_b[name].read_bytes():
            raise ValueError(f"Trace mismatch: {name}")
    return {
        "passed": True,
        "functional_checkpoints": len(records),
        "trace_checkpoints": len(traces_a),
        "records": records,
        "limits": [
            "Current platform equality only; no comparison to the historical web oracle.",
            "Equal outputs can share a bug; unit and OS-input regressions remain necessary.",
            "No GPU, visual equivalence, physical performance or exhaustive gameplay certification.",
        ],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("pruebas-windows"))
    parser.add_argument("--cases", type=Path, default=Path("auditoria-funcional/casos.json"))
    args = parser.parse_args()
    output = args.root / "paridad-actual.json"
    output.unlink(missing_ok=True)  # Never leave a stale PASS after a failed attempt.
    report = compare(args.root, json.loads(args.cases.read_text(encoding="utf-8")))
    output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"PASS: {report['functional_checkpoints']} current states; eight traces. See report limits.")


if __name__ == "__main__":
    main()
