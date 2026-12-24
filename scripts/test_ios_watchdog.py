#!/usr/bin/env python3
"""Tests for the iOS test jobs' watchdog (apps/ios/screenshots.sh test), with xcodebuild faked.

The watchdog decides whether a macOS job passes without waiting on xcodebuild, so these hold it
to failing closed: a hang, a failure or a missing shot is red, and only a finished, passing run
with every shot written is green, whether xcodebuild exits or is stopped.
"""

import os
import pathlib
import shutil
import stat
import subprocess
import tempfile
import textwrap
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent.parent / "apps/ios/screenshots.sh"

# A stand-in xcodebuild: plays the test process through TEST_RUNNER_SNAPSHOT_DIR and _NOTES as
# SnapshotTests does, as $FAKE says, then exits or hangs.
XCODEBUILD = textwrap.dedent("""\
    #!/usr/bin/env bash
    out=$TEST_RUNNER_SNAPSHOT_DIR notes=$TEST_RUNNER_SNAPSHOT_NOTES
    shots=(home-nave about-nave)
    case "$FAKE" in
      hang-before) exec sleep 600 ;;
    esac
    printf '%s\\n' "${shots[@]}" > "$notes/expected.txt"
    for s in "${shots[@]}"; do
      if [ "$FAKE" = missing-shot ] && [ "$s" = about-nave ]; then continue; fi
      printf 'png' > "$out/$s.png"
    done
    case "$FAKE" in
      failed-then-hang) printf 'tests=3\\nfailures=1\\nskipped=0\\nissue: home: not drawn\\n' > "$notes/finished.txt"; exec sleep 600 ;;
      crashed-then-hang) printf 'tests=1\\nfailures=0\\nskipped=0\\n' > "$notes/finished.txt"; exec sleep 600 ;;
      exit-failure) echo "Test Case 'x' failed"; exit 65 ;;
      exit-ok) echo "** TEST EXECUTE SUCCEEDED **"; exit 0 ;;
    esac
    printf 'tests=3\\nfailures=0\\nskipped=1\\n' > "$notes/finished.txt"
    exec sleep 600
""")


class WatchdogTest(unittest.TestCase):
    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp())
        bin_dir = self.tmp / "bin"
        bin_dir.mkdir()
        for name, body in [("xcodebuild", XCODEBUILD), ("xcrun", "#!/bin/sh\nexit 0\n"),
                           ("vm_stat", "#!/bin/sh\nexit 0\n"), ("pgrep", "#!/bin/sh\necho $$\n"),
                           # sample PID SECONDS -mayDie -file PATH
                           ("sample", "#!/bin/sh\necho 'Thread_1 SettingsPanel.body' > \"$5\"\n")]:
            path = bin_dir / name
            path.write_text(body)
            path.chmod(path.stat().st_mode | stat.S_IEXEC)
        # Three tests on the phone, the fourth being the iPad's shots.
        (self.tmp / "tests").mkdir()
        (self.tmp / "tests/T.swift").write_text("".join(f"    func test{n}() throws {{\n" for n in "ABCD"))
        self.out, self.logs = self.tmp / "review", self.tmp / "logs"
        self.env = {**os.environ, "PATH": f"{bin_dir}:{os.environ['PATH']}",
                    "TESTS_DIR": str(self.tmp / "tests"), "TEST_BUDGET": "3", "TEST_GRACE": "1", "TEST_POLL": "0.2"}

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def run_test(self, fake, role="phone"):
        result = subprocess.run(
            ["bash", str(SCRIPT), "test", role, "SIM", "x.xctestrun", str(self.out), str(self.logs)],
            env={**self.env, "FAKE": fake}, capture_output=True, text=True, timeout=60)
        return result.returncode, result.stdout + result.stderr

    def test_finished_tests_pass_without_waiting_on_xcodebuild(self):
        status, output = self.run_test("ok-then-hang")
        self.assertEqual(status, 0, output)
        self.assertIn("so it was stopped rather than waited on", output)

    def test_xcodebuild_that_exits_passing_with_every_shot_passes(self):
        status, output = self.run_test("exit-ok")
        self.assertEqual(status, 0, output)

    def test_a_failed_test_fails_though_xcodebuild_is_stopped(self):
        status, output = self.run_test("failed-then-hang")
        self.assertEqual(status, 1, output)
        self.assertIn("reported 1 failures in 3 tests", output)
        self.assertIn("home: not drawn", output)

    def test_a_crash_the_tests_were_relaunched_past_fails(self):
        status, output = self.run_test("crashed-then-hang")
        self.assertEqual(status, 1, output)
        self.assertIn("counts 1 of 3 tests", output)

    def test_xcodebuild_failing_fails(self):
        status, output = self.run_test("exit-failure")
        self.assertEqual(status, 1, output)
        self.assertIn("xcodebuild failed (status 65)", output)

    def test_a_missing_shot_fails_and_is_named(self):
        status, output = self.run_test("missing-shot")
        self.assertEqual(status, 1, output)
        self.assertIn("1 of 2 shots were never written: about-nave", output)

    def test_a_hang_before_the_tests_finish_fails_naming_the_baselines_not_written(self):
        status, output = self.run_test("hang-before", role="ipad")
        self.assertEqual(status, 1, output)
        self.assertIn("had not finished 3s after xcodebuild started", output)
        # No list from the tests, so the iPad's baselines are the shots expected.
        self.assertIn("shots were never written: ipad-", output)
        self.assertNotIn(" home-nave", output.split("never written")[1].splitlines()[0])

    def test_a_hang_notes_where_the_app_stood(self):
        status, output = self.run_test("hang-before")
        self.assertEqual(status, 1, output)
        self.assertIn("longest wait between two looks", (self.logs / "stall-phone.log").read_text())
        self.assertIn("SettingsPanel.body", (self.logs / "sample-phone.log").read_text())
        self.assertIn("SettingsPanel.body", output)

    def test_a_note_that_cannot_be_taken_still_fails_as_a_hang(self):
        (self.tmp / "bin/sample").write_text("#!/bin/sh\nexit 1\n")
        status, output = self.run_test("hang-before")
        self.assertEqual(status, 1, output)
        self.assertIn("had not finished 3s after xcodebuild started", output)


if __name__ == "__main__":
    unittest.main()
