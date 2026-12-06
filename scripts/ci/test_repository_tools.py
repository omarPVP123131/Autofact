#!/usr/bin/env python3
"""Regression tests for current replay comparison; synthetic data, no game/OS calls."""
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

from compare_current_replays import compare
from check_layout import ROOT, validate


class LayoutTests(unittest.TestCase):
    def problems(self, name):
        return "\n".join(validate([name]))

    def test_loose_markdown_rejected(self):
        self.assertIn("Unexpected root file", self.problems("NOTES.md"))

    def test_old_design_name_rejected(self):
        self.assertIn("Unexpected root directory", self.problems("diseno/spec.md"))

    def test_flat_scripts_rejected(self):
        self.assertIn("Uncategorized tool", self.problems("scripts/old.py"))

    def test_code_fixture_in_design_rejected(self):
        self.assertIn("does not belong", self.problems("design/reference.rs.txt"))

    def test_active_tree_accepted(self):
        import subprocess
        raw = subprocess.check_output(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT)
        names = [n.decode() for n in raw.split(b"\0") if n and (ROOT / n.decode()).is_file()]
        self.assertEqual(validate(names), [])

    def test_retired_monolithic_module_rejected(self):
        self.assertIn("Retired monolithic module", self.problems("crates/autofact-render/src/session/update.rs"))

    def test_update_budget_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            name = "crates/autofact-render/src/session/update/grown.rs"
            path = root / name
            path.parent.mkdir(parents=True)
            path.write_text("// scope creep\n" * 301)
            self.assertTrue(any("exceeds 300" in p for p in validate([name], root)))

    def test_ab_reference_replaces_only_minimap(self):
        path = ROOT / "scripts/packaging/build_hud_ab_windows.py"
        spec = importlib.util.spec_from_file_location("ab_builder", path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        candidate = (ROOT / "crates/autofact-render/src/session/minimap.rs").read_text()
        fixture = (ROOT / "crates/autofact-render/tests/fixtures/minimap_reference.rs.txt").read_text()
        reference = module.build_reference(candidate, fixture)
        self.assertNotEqual(candidate, reference)
        self.assertEqual(candidate.split("    pub fn pack_minimap", 1)[0], reference.split("    pub fn pack_minimap", 1)[0])
        self.assertEqual(reference.count("pub fn pack_minimap("), 1)
        self.assertTrue(reference.endswith("\n}\n"))
        self.assertIn(fixture, reference)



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


class PublicationAssetTests(unittest.TestCase):
    def test_unused_web_atlas_copies_do_not_return_and_canonical_inputs_remain(self):
        from check_repository import RETIRED_ASSET_COPIES
        source = (ROOT / "crates/autofact-assets/src/lib.rs").read_text()
        ignored = (ROOT / ".gitignore").read_text().splitlines()
        for name in RETIRED_ASSET_COPIES:
            atlas = Path(name).name
            self.assertFalse((ROOT / name).exists(), name)
            self.assertTrue((ROOT / "crates/autofact-assets/sprites" / atlas).is_file())
            self.assertIn(f'include_bytes!("../sprites/{atlas}")', source)
            self.assertIn("/" + name, ignored)


if __name__ == "__main__":
    unittest.main()
