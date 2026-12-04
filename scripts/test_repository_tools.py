#!/usr/bin/env python3
"""Regression tests for current replay comparison; synthetic data, no game/OS calls."""
import json
import tempfile
import unittest
from pathlib import Path

from compare_current_replays import compare


class CurrentReplayTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.cases = [{"id": "sample", "steps": [{"op": "noop"}]}]
        for platform in ("linux", "windows"):
            replay = self.root / f"replay-{platform}"
            (replay / "native").mkdir(parents=True)
            (replay / "native.tsv").write_text('sample\t0\tok\t{"value":1}\n', encoding="utf-8")
            (replay / "native/sample-0.map").write_bytes(b"same state\n")
            trace = self.root / f"traza-{platform}"
            trace.mkdir()
            for i in range(8):
                (trace / f"{i:02}-state.map").write_bytes(f"trace {i}\n".encode())

    def test_identical_current_outputs(self):
        report = compare(self.root, self.cases)
        self.assertTrue(report["passed"])
        self.assertEqual(report["functional_checkpoints"], 1)
        self.assertEqual(report["trace_checkpoints"], 8)
        json.dumps(report)

    def test_missing_checkpoint_fails(self):
        (self.root / "replay-windows/native.tsv").write_text("", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "Missing or extra"):
            compare(self.root, self.cases)

    def test_duplicate_checkpoint_fails(self):
        path = self.root / "replay-windows/native.tsv"
        path.write_bytes(path.read_bytes() * 2)
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            compare(self.root, self.cases)

    def test_observation_mismatch_fails(self):
        (self.root / "replay-windows/native.tsv").write_text('sample\t0\tok\t{"value":2}\n', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "Observation mismatch"):
            compare(self.root, self.cases)

    def test_state_mismatch_fails(self):
        (self.root / "replay-windows/native/sample-0.map").write_bytes(b"different\n")
        with self.assertRaisesRegex(ValueError, "State mismatch"):
            compare(self.root, self.cases)

    def test_missing_trace_fails(self):
        (self.root / "traza-windows/07-state.map").unlink()
        with self.assertRaisesRegex(ValueError, "eight trace"):
            compare(self.root, self.cases)

    def test_trace_mismatch_fails(self):
        (self.root / "traza-windows/07-state.map").write_bytes(b"different\n")
        with self.assertRaisesRegex(ValueError, "Trace mismatch"):
            compare(self.root, self.cases)


if __name__ == "__main__":
    unittest.main()
