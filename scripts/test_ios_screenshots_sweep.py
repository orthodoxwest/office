#!/usr/bin/env python3
"""Tests for scripts/ios_screenshots_sweep.py: which screenshots branches may be deleted."""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from ios_screenshots_sweep import PREFIX, stale  # noqa: E402


class SweepTest(unittest.TestCase):
    def test_only_branches_whose_pull_requests_are_all_closed_go(self):
        states = {"done": {"closed"}, "open": {"open"}, "reused": {"closed", "open"}, "master": {"closed"}}
        names = ["done", "done-store", "done-probe", "open", "open-store", "reused", "never-a-pr", "master", "master-store"]
        self.assertEqual(stale([PREFIX + n for n in names], states),
                         [PREFIX + n for n in ("done", "done-store", "done-probe")])

    def test_nothing_outside_the_screenshots_goes(self):
        self.assertEqual(stale(["refs/heads/done", "refs/heads/master"], {"done": {"closed"}}), [])

    def test_a_head_that_itself_ends_in_a_suffix_is_kept_while_open(self):
        self.assertEqual(stale([PREFIX + "app-store"], {"app-store": {"open"}, "app": {"closed"}}), [])


if __name__ == "__main__":
    unittest.main()
