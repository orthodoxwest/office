#!/usr/bin/env python3
"""Tests for the decisions of scripts/play-promote.py, with Google Play and GitHub stood in for."""

import contextlib
import importlib.util
import io
import os
import pathlib
import sys
import unittest
from unittest import mock

SCRIPT = pathlib.Path(__file__).with_name("play-promote.py")
SPEC = importlib.util.spec_from_file_location("play_promote", SCRIPT)
PROMOTE = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = PROMOTE
SPEC.loader.exec_module(PROMOTE)

TESTING = [{"status": "completed", "versionCodes": ["120"]}]


def notes(base, head):
    """The release notes the stand-in release_notes gives for the notes added from base to head."""
    return [{"language": "en-US", "text": f"Notes {base}..{head}"}]


NOW = PROMOTE.dt.datetime(2026, 11, 12, 15, 0, tzinfo=PROMOTE.dt.timezone.utc)


OUTPUTS = []
HELD = []
PUT_ORDER = []
ABANDONED = 0


def tested(code, hours_ago, name=None, release_notes=None):
    """A Closed-testing (or held Internal) release of `code`, uploaded `hours_ago`."""
    at = NOW - PROMOTE.dt.timedelta(hours=hours_ago)
    rel = {"status": "completed", "versionCodes": [str(code)],
           "name": name if name is not None else f"0.1.{code} tested from {at:%Y-%m-%dT%H:%MZ}"}
    if release_notes is not None:
        rel["releaseNotes"] = release_notes
    return [rel]


def run(argv, production, testing=TESTING, internal=(), tagged=(), conflicts=0):
    """main()'s production release for these tracks, or None when it sends nothing.

    `internal` is Internal testing's releases (a list of release dicts, or empty). Every version
    code's commit is "c<code>", except 999's, which is not on master. The step outputs written go
    to OUTPUTS, what was pinned on Internal testing to HELD, track put order to PUT_ORDER, and
    abandoned edit count to ABANDONED. `conflicts` makes the first N commits raise EditConflict."""
    global ABANDONED
    sent = []
    OUTPUTS.clear()
    HELD.clear()
    PUT_ORDER.clear()
    ABANDONED = 0
    remaining_conflicts = [conflicts]

    class Play:
        def __init__(self, _key):
            self.staged_edit = {}
            self.order = []

        def track(self, name):
            if name == "internal":
                return list(internal)
            return testing if name == "alpha" else production

        def put(self, track, release):
            self.staged_edit[track] = release
            self.order.append(track)

        def commit(self):
            if remaining_conflicts[0] > 0:
                remaining_conflicts[0] -= 1
                raise PROMOTE.EditConflict("409 edit out of date")
            PUT_ORDER.extend(self.order)
            if "production" in self.staged_edit:
                sent.append(self.staged_edit["production"])
            if "internal" in self.staged_edit:
                HELD.append(self.staged_edit["internal"])

        def abandon(self):
            global ABANDONED
            ABANDONED += 1
            self.staged_edit.clear()

    with mock.patch.object(PROMOTE, "Play", Play), \
            mock.patch.object(PROMOTE.release_notes, "commit_of", lambda n: None if n == 999 else f"c{n}"), \
            mock.patch.object(PROMOTE.release_notes, "has_tag", lambda _p, v, _b: v in tagged), \
            mock.patch.object(PROMOTE.release_notes, "release_text", lambda _p, base, head: notes(base, head)[0]["text"]), \
            mock.patch.object(PROMOTE, "output", lambda k, v: OUTPUTS.append((k, v))), \
            mock.patch.object(PROMOTE, "now", lambda: NOW), \
            mock.patch.object(PROMOTE.time, "sleep", lambda _: None), \
            mock.patch.dict(os.environ, {"PLAY_SERVICE_ACCOUNT_JSON": "{}"}), \
            mock.patch.object(sys, "argv", ["play-promote.py", *argv]), \
            contextlib.redirect_stdout(io.StringIO()):
        PROMOTE.main()
    return sent[0] if sent else None


def staged(code, hours_ago, name=None):
    at = NOW - PROMOTE.dt.timedelta(hours=hours_ago)
    return {"status": "inProgress", "versionCodes": [str(code)], "userFraction": 0.2,
            "name": name if name is not None else f"0.1.{code} staged {at:%Y-%m-%dT%H:%MZ}"}


def held_codes():
    return [r["versionCodes"][0] for r in HELD]


COMPLETED_100 = [{"status": "completed", "versionCodes": ["100"]}]


class UploadTracksTest(unittest.TestCase):
    def test_pins_to_internal_when_internal_is_empty(self):
        run(["upload-tracks", "--version-code", "130"], COMPLETED_100, internal=[])
        self.assertEqual(dict(OUTPUTS), {
            "tracks": "alpha,internal",
            "name": "0.1.130 tested from 2026-11-12T15:00Z",
        })
        self.assertEqual(ABANDONED, 1)

    def test_pins_to_internal_when_held_build_is_already_in_production(self):
        run(["upload-tracks", "--version-code", "130"], [staged(120, 10)], internal=tested(120, 30))
        self.assertEqual(dict(OUTPUTS)["tracks"], "alpha,internal")

    def test_pins_to_internal_when_existing_internal_build_is_unstamped_or_draft(self):
        # An old direct upload or draft on Internal testing (never put on Closed testing) is replaced.
        for internal in (
            [{"status": "completed", "versionCodes": ["125"], "name": ""}],
            [{"status": "completed", "versionCodes": ["125"], "name": None}],
            [{"status": "draft", "versionCodes": ["125"], "name": "0.1.125 tested from 2026-11-12T00:00Z"}],
        ):
            run(["upload-tracks", "--version-code", "130"], COMPLETED_100, internal=internal)
            self.assertEqual(dict(OUTPUTS)["tracks"], "alpha,internal", internal)

    def test_leaves_internal_alone_when_it_already_holds_a_newer_tested_build(self):
        run(["upload-tracks", "--version-code", "130"], COMPLETED_100, internal=tested(120, 6))
        self.assertEqual(dict(OUTPUTS), {
            "tracks": "alpha",
            "name": "0.1.130 tested from 2026-11-12T15:00Z",
        })

    def test_leaves_internal_alone_when_production_is_halted(self):
        halted = [COMPLETED_100[0], {"status": "halted", "versionCodes": ["110"], "userFraction": 0.2}]
        run(["upload-tracks", "--version-code", "130"], halted, internal=[])
        self.assertEqual(dict(OUTPUTS)["tracks"], "alpha")

    def test_requires_positive_version_code(self):
        for bad in (["upload-tracks"], ["upload-tracks", "--version-code", "-1"]):
            with self.assertRaises(SystemExit):
                run(bad, COMPLETED_100)


class AutoTest(unittest.TestCase):
    def test_a_day_on_closed_testing_then_all_users_with_the_notes_since_production(self):
        release = run(["auto"], COMPLETED_100, testing=tested(120, 24))
        self.assertEqual(release, {"versionCodes": ["120"], "status": "completed",
                                   "releaseNotes": notes("c100", "c120")})
        # Production's completed build is handed to the tag step, not the release just sent for review.
        self.assertEqual(OUTPUTS, [("live", "100")])
        self.assertEqual(HELD, [])

    def test_a_day_on_closed_testing_then_a_fifth_with_the_notes_since_production(self):
        release = run(["auto", "--rollout", "0.2"], COMPLETED_100, testing=tested(120, 24))
        self.assertEqual(release, {"versionCodes": ["120"], "status": "inProgress", "userFraction": 0.2,
                                   "releaseNotes": notes("c100", "c120"), "name": "0.1.120 staged 2026-11-12T15:00Z"})
        # Production's completed build is handed to the tag step, not the release just sent for review.
        self.assertEqual(OUTPUTS, [("live", "100")])
        self.assertEqual(HELD, [])

    def test_a_build_younger_than_a_day_waits_and_keeps_its_hold(self):
        self.assertIsNone(run(["auto"], COMPLETED_100, testing=tested(130, 4), internal=tested(120, 23)))
        # 120 stays pinned on Internal testing: 130 must not reset its 24-hour clock.
        self.assertEqual(held_codes(), [])

    def test_a_build_put_on_closed_testing_elsewhere_counts_as_a_day_old(self):
        for name in ("", None):
            release = run(["auto"], COMPLETED_100, testing=[{"status": "completed", "versionCodes": ["120"], "name": name}])
            self.assertEqual(release["versionCodes"], ["120"])

    def test_held_build_promotes_even_after_newer_merges_hit_closed_testing(self):
        # 120 has been on Closed testing 26 hours (held on Internal with stale notes); 130 landed
        # 4 hours ago. 120 goes to production with notes computed for c100..c120 (never leaking
        # c130's or stale internal notes), production is updated before internal, and 130 is pinned
        # on Internal keeping its original timestamp.
        alpha_notes = notes("a", "c130")
        release = run(["auto"], COMPLETED_100,
                      testing=tested(130, 4, release_notes=alpha_notes),
                      internal=tested(120, 26, release_notes=notes("stale", "old")))
        self.assertEqual(release["versionCodes"], ["120"])
        self.assertEqual(release["releaseNotes"], notes("c100", "c120"))
        self.assertEqual(OUTPUTS, [("live", "100")])
        self.assertEqual(PUT_ORDER, ["production", "internal"])
        self.assertEqual(HELD, [{"versionCodes": ["130"], "status": "completed",
                                 "name": "0.1.130 tested from 2026-11-12T11:00Z",
                                 "releaseNotes": alpha_notes}])

    def test_prefers_newer_mature_closed_testing_build_over_older_held_build(self):
        # Both 120 (held) and 130 (Closed testing) are at least 24 hours old: ship 130 and advance
        # Internal to 130 too so Internal is never left shadowed behind production.
        release = run(["auto"], COMPLETED_100, testing=tested(130, 25), internal=tested(120, 50))
        self.assertEqual(release["versionCodes"], ["130"])
        self.assertEqual(PUT_ORDER, ["production", "internal"])
        self.assertEqual(HELD, [{"versionCodes": ["130"], "status": "completed",
                                 "name": "0.1.130 tested from 2026-11-11T14:00Z"}])

    def test_same_code_on_alpha_and_internal_uses_earlier_timestamp(self):
        release = run(["auto"], COMPLETED_100, testing=tested(120, 25), internal=tested(120, 10))
        self.assertEqual(release["versionCodes"], ["120"])

    def test_unstamped_internal_build_is_never_promoted_and_is_replaced_when_alpha_is_higher(self):
        # Pre-migration build 125 on Internal testing was never on Closed testing; 130 > 125 replaces it.
        unstamped = [{"status": "completed", "versionCodes": ["125"], "name": ""}]
        self.assertIsNone(run(["auto"], COMPLETED_100, testing=tested(130, 6), internal=unstamped))
        self.assertEqual(HELD, [{"versionCodes": ["130"], "status": "completed",
                                 "name": "0.1.130 tested from 2026-11-12T09:00Z"}])
        # Hold-only commit still hands production's completed build to the tag step.
        self.assertEqual(OUTPUTS, [("live", "100")])

    def test_never_downgrades_internal_when_unstamped_internal_exceeds_alpha(self):
        # Live migration / manual internal upload shape: production is finishing 110, alpha has
        # 120, and internal has a higher unstamped 150. Finish 110 cleanly without downgrading internal.
        rollout = staged(110, 40) | {"releaseNotes": notes("c100", "c110")}
        unstamped = [{"status": "completed", "versionCodes": ["150"], "name": ""}]
        release = run(["auto"], [COMPLETED_100[0], rollout], testing=tested(120, 30), internal=unstamped)
        self.assertEqual(release["status"], "completed")
        self.assertEqual(release["versionCodes"], ["110"])
        self.assertEqual(HELD, [])

    def test_advances_hold_when_closed_testing_build_is_already_mature(self):
        # Production is mid-rollout on 110; 120 is held (50h) and 130 on Closed testing is already
        # 26h old: advance the hold to 130 so later merges don't evict 130 before 110 finishes.
        self.assertIsNone(run(["auto"], [staged(110, 20)], testing=tested(130, 26), internal=tested(120, 50)))
        self.assertEqual(HELD, [{"versionCodes": ["130"], "status": "completed",
                                 "name": "0.1.130 tested from 2026-11-11T13:00Z"}])

    def test_unstamped_alpha_pinned_to_internal_keeps_mature_age(self):
        # A manual upload to Closed testing (no `tested from` name) pinned during a staged rollout
        # is stamped as already --min-age old so it can promote as soon as the rollout finishes.
        self.assertIsNone(run(["auto"], [staged(110, 20)], testing=tested(130, 1, name=""), internal=tested(110, 50)))
        self.assertEqual(HELD, [{"versionCodes": ["130"], "status": "completed",
                                 "name": "0.1.130 tested from 2026-11-11T15:00Z"}])

    def test_does_not_overwrite_immature_or_mature_hold_with_immature_closed_testing(self):
        # Production is mid-rollout on 110; 120 is held (30h) and 130 is only 4h old: keep 120.
        self.assertIsNone(run(["auto"], [staged(110, 20)], testing=tested(130, 4), internal=tested(120, 30)))
        self.assertEqual(HELD, [])

    def test_pins_closed_testing_when_staged_rollout_already_passed_internal(self):
        self.assertIsNone(run(["auto"], [staged(110, 20)], testing=tested(130, 4), internal=tested(110, 50)))
        self.assertEqual(held_codes(), ["130"])

    def test_already_tagged_live_build_skips_tag_output(self):
        self.assertIsNone(run(["auto"], [{"status": "completed", "versionCodes": ["120"]}],
                              testing=tested(120, 50), internal=tested(120, 50), tagged={"0.1.120"}))
        self.assertEqual(OUTPUTS, [])

    def test_the_first_release_carries_every_note(self):
        release = run(["auto"], [], testing=tested(120, 30))
        self.assertEqual(release["versionCodes"], ["120"])
        self.assertEqual(release["releaseNotes"], notes(None, "c120"))
        self.assertEqual(HELD, [])

    def test_a_staged_rollout_is_finished_at_40_hours(self):
        rollout = staged(110, 40) | {"releaseNotes": notes("c100", "c110")}
        release = run(["auto"], [COMPLETED_100[0], rollout], testing=tested(120, 30), internal=tested(120, 30))
        self.assertEqual(release["status"], "completed")
        self.assertEqual(release["versionCodes"], ["110"])
        self.assertEqual(release["releaseNotes"], notes("c100", "c110"))
        self.assertNotIn("userFraction", release)
        # Finishing an already-reviewed staged rollout makes 110 live now, so it is tagged right away.
        self.assertEqual(OUTPUTS, [("live", "110")])

    def test_a_young_staged_rollout_waits_and_holds_back_newer_builds(self):
        self.assertIsNone(run(["auto"], [staged(110, 39)], testing=tested(120, 30), internal=tested(120, 30)))

    def test_a_staged_rollout_started_elsewhere_is_left_alone(self):
        self.assertIsNone(run(["auto"], [staged(110, 100, name="")], testing=tested(120, 30), internal=tested(120, 30)))

    def test_a_halted_rollout_stops_promotion_and_hold_changes(self):
        self.assertIsNone(run(["auto"], [{"status": "halted", "versionCodes": ["110"], "userFraction": 0.2}],
                              testing=tested(120, 30), internal=[]))
        self.assertEqual(HELD, [])

    def test_nothing_when_production_is_current(self):
        self.assertIsNone(run(["auto"], [{"status": "completed", "versionCodes": ["120"]}],
                              testing=tested(120, 30), internal=tested(120, 30)))

    def test_dry_run_changes_nothing(self):
        self.assertIsNone(run(["auto", "--dry-run"], COMPLETED_100, testing=tested(130, 4), internal=tested(120, 30)))
        self.assertEqual((HELD, OUTPUTS, ABANDONED), ([], [], 1))

    def test_retries_edit_conflict_and_abandons_stale_edits(self):
        release = run(["auto"], COMPLETED_100, testing=tested(130, 4), internal=tested(120, 26), conflicts=2)
        self.assertEqual(release["versionCodes"], ["120"])
        self.assertEqual(held_codes(), ["130"])
        self.assertEqual(ABANDONED, 2)

    def test_exits_after_exhausting_edit_conflict_retries(self):
        with self.assertRaises(SystemExit):
            run(["auto"], COMPLETED_100, testing=tested(120, 26), conflicts=PROMOTE.COMMIT_ATTEMPTS)
        self.assertEqual(ABANDONED, PROMOTE.COMMIT_ATTEMPTS)


class ManualTest(unittest.TestCase):
    def test_testings_newest_goes_to_everyone(self):
        release = run(["manual", "--rollout", "1"], [{"status": "completed", "versionCodes": ["100"]}])
        self.assertEqual(release, {"versionCodes": ["120"], "status": "completed", "releaseNotes": notes("c100", "c120")})

    def test_manual_notes_override(self):
        release = run(["manual", "--rollout", "1", "--notes", "Custom release note."],
                      [{"status": "completed", "versionCodes": ["100"]}])
        self.assertEqual(release["releaseNotes"], [{"language": "en-US", "text": "Custom release note."}])

    def test_manual_notes_over_limit_rejected(self):
        with self.assertRaises(SystemExit):
            run(["manual", "--rollout", "1", "--notes", "x" * 501], [])

    def test_a_named_build_at_a_share(self):
        release = run(["manual", "--rollout", "0.5", "--version-code", "115"], [])
        self.assertEqual(release, {"versionCodes": ["115"], "status": "inProgress", "userFraction": 0.5,
                                   "releaseNotes": notes(None, "c115"), "name": "0.1.115 staged 2026-11-12T15:00Z"})

    def test_never_older_than_production(self):
        with self.assertRaises(SystemExit), contextlib.redirect_stdout(io.StringIO()):
            run(["manual", "--version-code", "90"], [{"status": "completed", "versionCodes": ["100"]}])
        self.assertEqual(ABANDONED, 1)

    def test_manual_runs_do_not_touch_internal(self):
        run(["manual"], COMPLETED_100, testing=tested(130, 4), internal=[])
        self.assertEqual(HELD, [])

    def test_dry_run_sends_and_tags_nothing(self):
        self.assertIsNone(run(["manual", "--dry-run"], [{"status": "completed", "versionCodes": ["100"]}]))
        self.assertEqual(OUTPUTS, [])

    def test_replacing_a_staged_or_halted_release_carries_its_notes_again(self):
        # 110 reached a fifth of users (or none, if Google rejected it); 120's notes count from 100.
        for status in ("inProgress", "halted"):
            production = [{"status": "completed", "versionCodes": ["100"]},
                          {"status": status, "versionCodes": ["110"], "userFraction": 0.2}]
            release = run(["manual", "--rollout", "1"], production)
            self.assertEqual(release["releaseNotes"], notes("c100", "c120"), status)

    def test_a_build_not_on_master_gets_the_standing_line(self):
        release = run(["manual", "--version-code", "999"], [{"status": "completed", "versionCodes": ["100"]}])
        self.assertEqual(release["releaseNotes"][0]["text"], PROMOTE.release_notes.DEFAULT_NOTES)

    def test_rollout_out_of_range(self):
        with self.assertRaises(SystemExit):
            run(["manual", "--rollout", "1.5"], [])


if __name__ == "__main__":
    unittest.main()
