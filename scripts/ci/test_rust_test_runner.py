#!/usr/bin/env python3
"""OS-independent contracts for preserving Rust failure status and public CI diagnostics."""
import io
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from run_rust_tests import COMMAND, annotation, failure_chunks, run


class RustTestRunnerTests(unittest.TestCase):
    def invoke(self, code, github=True):
        output = io.StringIO()
        status = run([sys.executable, '-c', code], output, github)
        return status, output.getvalue()

    def test_default_command_is_unchanged_and_locked(self):
        self.assertEqual(COMMAND, ('cargo', 'test', '--workspace', '--locked'))

    def test_success_streams_without_failure_annotation(self):
        status, output = self.invoke("print('test result: ok')")
        self.assertEqual(status, 0)
        self.assertIn('test result: ok', output)
        self.assertNotIn('::error', output)

    def test_failure_101_is_not_a_pass(self):
        status, output = self.invoke("import sys; print('test FAILED'); sys.exit(101)")
        self.assertEqual(status, 101)
        self.assertIn('::error title=Rust test command failed::Exit status 101.', output)
        self.assertIn('test FAILED', output)

    def test_other_nonzero_status_is_preserved(self):
        self.assertEqual(self.invoke('raise SystemExit(7)')[0], 7)

    def test_stderr_and_multiline_failure_reach_annotation(self):
        status, output = self.invoke("import sys; print('panic\\nneedle', file=sys.stderr); sys.exit(1)")
        self.assertEqual(status, 1)
        self.assertIn('panic%0Aneedle', output.split('::error', 1)[1])

    def test_non_ci_does_not_emit_github_commands(self):
        status, output = self.invoke("print('FAILED'); raise SystemExit(101)", github=False)
        self.assertEqual(status, 101)
        self.assertNotIn('::error', output)

    def test_tail_is_bounded_and_escapes_command_data(self):
        _, output = self.invoke("print('z' * 20000); print('last%line'); raise SystemExit(101)")
        emitted = output.split('::error title=Rust test command failed::', 1)[1]
        self.assertLess(len(emitted), 12500)
        self.assertIn('last%25line', emitted)
        self.assertEqual(annotation('x%\r\ny'), 'x%25%0D%0Ay')

    def test_multibyte_escaped_annotation_bytes_stay_below_limit(self):
        chunks = failure_chunks(('á🚧%\n' * 3000) + 'PANIC_AT_END')
        self.assertGreater(len(chunks), 1)
        self.assertTrue(all(len(c.encode('utf-8')) <= 2400 for c in chunks))
        self.assertTrue(chunks[-1].endswith('PANIC_AT_END'))

    def test_panic_tail_is_emitted_first_and_not_lost_after_test_names(self):
        _, output = self.invoke("print('passed test\\n' * 200); print('PANIC_AT_END'); raise SystemExit(101)")
        first_tail = output.split('::error title=Rust failure tail ', 1)[1].split('\n', 1)[0]
        self.assertIn('PANIC_AT_END', first_tail)

    def test_launch_failure_is_not_success(self):
        output = io.StringIO()
        self.assertEqual(run(['/definitely/missing/autofact-rust-test-command'], output, True), 127)
        self.assertIn('::error', output.getvalue())


if __name__ == '__main__':
    unittest.main()
