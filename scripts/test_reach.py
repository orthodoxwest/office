"""Regression cases for the Reach comparison and queue policy."""

from collections import Counter
from datetime import date, timedelta
import io
from pathlib import Path
import subprocess
import tempfile
import textwrap
import unittest
from unittest.mock import patch

import reach


def leap_year():
    lines = ["office-reach/2\t2028\t1", "2028\tyear\t" + "1" * 16]
    day = date(2028, 1, 1)
    while day.year == 2028:
        lines.append(f"{day}\tday\t{'a' * 16}\t{'b' * 16}\t{int(day.day == 29)}")
        if day.day == 29:
            lines.append(f"{day}\tmerge\toccurrence\twinner\tcommemoration:matches-winner\tdropped")
        for hour in reach.HOURS:
            for form in reach.FORMS:
                lines.append(f"{day}\t{hour}\t{form}" + ("\t" + "0" * 16) * 5)
        day += timedelta(days=1)
    return lines


class Coverage(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.lines = leap_year()

    def read(self, lines):
        merges = Counter()
        rows = list(reach.records(io.StringIO("\n".join(lines) + "\n"), merges, 2028, 1))
        return rows, merges

    def test_complete(self):
        rows, merges = self.read(self.lines)
        self.assertEqual(len(rows), 1 + 366 * (2 + 9 * 3))
        self.assertEqual(rows[-1][0], "2028-12-31/prime-martyrology/priest")
        self.assertEqual(len(merges), 12)

    def test_incomplete_duplicate_or_incompatible_is_fatal(self):
        data = self.lines
        leap = next(i for i, line in enumerate(data) if line.startswith("2028-02-29\tday"))
        for why, lines in [
                ("header only", data[:1]), ("truncated", data[:-1]), ("missing year", data[:1] + data[2:]),
                ("missing leap day", data[:leap] + data[leap + 29:]), ("missing merge", data[:leap + 1] + data[leap + 2:]),
                ("duplicate", data[:4] + data[3:]), ("missing form", data[:4] + data[5:]),
                ("missing hash", data[:3] + [data[3].rsplit("\t", 1)[0]] + data[4:]),
                ("invalid hash", data[:1] + [data[1][:-1] + "z"] + data[2:]),
                ("extra", data + [data[-1]]), ("version", ["office-reach/3\t2028\t1"] + data[1:])]:
            with self.subTest(why), self.assertRaises(ValueError):
                self.read(lines)

    def test_inventory_pins_names_and_keeps_all_sightings_in_report(self):
        _, before = self.read(self.lines)
        after = before.copy()
        after["2028-06-03", "vespers", "new", "commemoration:duplicate-name", "other"] += 1
        with tempfile.TemporaryDirectory() as directory:
            out = Path(directory)
            expected = out / "reviewed" / "names.tsv"
            expected.parent.mkdir()
            expected.write_text(reach.inventory(before))
            with patch.object(reach, "INVENTORY", expected):
                self.assertEqual(reach.merge_report(out, before, before), "")
                self.assertIn("other", reach.merge_report(out, before, after))
                self.assertEqual(expected.read_text(), reach.inventory(before))
                self.assertEqual(len((out / "commemorations.tsv").read_text().splitlines()), 14)


class Report(unittest.TestCase):
    def test_rare_change_and_every_group_survive_a_broad_change(self):
        old, new = [], []
        for i in range(1, 25):
            cell = f"2028-01-{i:02}/matins/private"
            old.append((cell, ["a", "b", "c", "d"], i))
            new.append((cell, ["A", "B", "C", "D"], i + (100 if i == 13 else 1)))
        index = io.StringIO()
        counts, total, examples = reach.compare(old, new, index)
        self.assertEqual(total, 24)
        for category in reach.GROUPS:
            self.assertEqual(counts["matins", category], 24)
        self.assertEqual(len(index.getvalue().splitlines()), 1 + 24 * 4)
        self.assertIn("2028-01-13/matins/private", examples)

    def test_overlapping_independent_changes_are_advisory_in_both_orders(self):
        cell = "2026-02-25/lauds/private"
        for before, after, group in [
                ("0000", "1000", "words"), ("0100", "1100", "words"),
                ("0000", "0100", "presentation"), ("1000", "1100", "presentation"),
                ("1000", "2000", "words"), ("3000", "2000", "words")]:
            with self.subTest(before=before, after=after):
                result = reach.compare([(cell, before, 4)], [(cell, after, 7)], io.StringIO())
                self.assertEqual(result, ({("lauds", group): 1}, 1, [cell]))
        self.assertEqual(reach.compare([(cell, "0000", 1)], [(cell, "0000", 2)], io.StringIO())[1], 0)

    def test_invalid_or_partial_comparisons_fail(self):
        row = ("2026/day/office", ["a"], 0)
        for other in ([], [("2026/day/calendar", ["a"], 0)]):
            with self.assertRaises(ValueError):
                reach.compare([row], other, io.StringIO())

    def test_summary_limits_and_escapes_examples(self):
        diffs = {str(i): "</pre>" + "界" * 50000 for i in range(8)}
        summary = reach.report("a", "b", Counter(), 8, diffs, Counter(), Counter(), "")
        self.assertIn("&lt;/pre&gt;", summary)
        self.assertLess(len(summary.encode()), 60000)


class ComparisonBase(unittest.TestCase):
    def test_pr_checks_both_parents(self):
        event = {"pull_request": {"base": {"sha": "b"}, "head": {"sha": "h"}}}
        self.assertEqual(reach.ci_base("pull_request", event, "m", ["b", "h"]), "b")
        for parents in (["b"], ["b", "bad"], ["bad", "h"]):
            with self.assertRaises(ValueError):
                reach.ci_base("pull_request", event, "m", parents)

    def test_queue_uses_immediate_predecessor(self):
        event = {"merge_group": {"base_sha": "master", "head_sha": "m"}}
        self.assertEqual(reach.ci_base("merge_group", event, "m", ["queued", "h"]), "queued")
        for sha, parents in (("wrong", ["queued", "h"]), ("m", ["master"])):
            with self.assertRaises(ValueError):
                reach.ci_base("merge_group", event, sha, parents)

    def test_required_ci_cannot_skip_a_comparison(self):
        ci = (reach.ROOT / ".github/workflows/ci.yml").read_text().split("\n  ci:\n", 1)[1]
        self.assertIn("reach", ci.split("needs: [", 1)[1].split("]", 1)[0].split(", "))
        self.assertIn("REACH: ${{ needs.reach.result }}", ci)
        script = textwrap.dedent(ci.split("run: |\n", 1)[1].split("\n\n", 1)[0])
        env = dict.fromkeys(("CHANGES", "FAST", "BUILD", "RUST", "GOLDEN", "UX", "CONTAINER"), "success")
        env.update(RUN_UX="true", RUN_CONTAINER="true")
        for state in ("success", "skipped", "failure", "cancelled", ""):
            with self.subTest(state=state):
                result = subprocess.run(["bash", "-ec", script], env=dict(env, REACH=state), capture_output=True)
                self.assertEqual(result.returncode == 0, state == "success")

    def test_dispatch_respects_pinned_base(self):
        event = {"inputs": {"base_sha": "a" * 40}}
        self.assertEqual(reach.ci_base("workflow_dispatch", event, "m", ["p"]), "a" * 40)
        self.assertEqual(reach.ci_base("workflow_dispatch", {}, "m", ["p"]), "p")
        self.assertEqual(reach.ci_base("push", {}, "m", ["p", "h"]), "p")
        with self.assertRaises(ValueError):
            reach.ci_base("workflow_dispatch", {"inputs": {"base_sha": "HEAD"}}, "m", ["p"])
