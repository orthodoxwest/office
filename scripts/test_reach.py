"""Regression cases for the Reach comparison and queue policy."""

from collections import Counter
from datetime import date, timedelta
import io
import json
from pathlib import Path
import re
import subprocess
import tempfile
import textwrap
import unittest
from unittest.mock import patch

import reach


def leap_year():
    lines = ["office-reach/3\t2028\t1", "2028\tyear\t" + "1" * 16]
    day = date(2028, 1, 1)
    while day.year == 2028:
        lines.append(f"{day}\tday\t{'a' * 16}\t{'b' * 16}\t{int(day.day == 29)}")
        if day.day == 29:
            lines.append(f"{day}\tmerge\toccurrence\twinner\tcommemoration:matches-winner\twinner\tst paul\tdropped\tst paul martyr")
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
                ("extra", data + [data[-1]]), ("version", ["office-reach/4\t2028\t1"] + data[1:])]:
            with self.subTest(why), self.assertRaises(ValueError):
                self.read(lines)

    def test_unowned_occurrence_and_vespers_from_rust_writer(self):
        # The Rust writer test composes these rows from two adjacent days.
        events = (reach.ROOT / "tests/fixtures/reach-unowned.tsv").read_text().rstrip("\n").split("\n")
        lines = self.lines.copy()
        pos = next(i for i, row in enumerate(lines) if row.startswith("2028-01-29\tday\t"))
        lines[pos] = lines[pos][:-1] + "2"
        lines[pos + 1:pos + 2] = events
        _, merges = self.read(lines)
        self.assertEqual({r[1] for r in merges if not r[2]}, {"occurrence", "vespers"})
        self.assertIn("companion\tst paul\ttomorrow\tst paul martyr", reach.inventory(merges))
        for index in (5, 6, 7, 8):
            broken = lines.copy()
            fields = events[0].split("\t")
            fields[index] = ""
            broken[pos + 1] = "\t".join(fields)
            with self.subTest(index=index), self.assertRaises(ValueError):
                self.read(broken)

    def test_missing_or_wrong_principal_for_matches_winner_is_fatal(self):
        pos = next(i for i, row in enumerate(self.lines) if "\tmerge\t" in row)
        for value in ("", "other"):
            lines = self.lines.copy()
            lines[pos] = lines[pos].replace("\twinner\t", f"\t{value}\t", 1)
            with self.subTest(value=value), self.assertRaises(ValueError):
                self.read(lines)

    def test_inventory_pins_both_ids_and_keys_but_not_context_or_frequency(self):
        row = ("2028-06-03", "vespers", "feast", "commemoration:duplicate-name",
               "kept", "st paul", "dropped", "st paul martyr")
        before = Counter({row: 1})
        same = Counter({("2028-06-04", "vespers", "", *row[3:]): 2})
        with tempfile.TemporaryDirectory() as directory:
            out = Path(directory)
            expected = out / "reviewed" / "names.tsv"
            expected.parent.mkdir()
            expected.write_text(reach.inventory(before))
            with patch.object(reach, "INVENTORY", expected):
                self.assertEqual(reach.merge_report(out, before, before), "")
                self.assertEqual(reach.merge_report(out, before, same), "")
                dated = (out / "commemorations.tsv").read_text()
                self.assertIn("1\t0\t2028-06-03\tvespers\tfeast", dated)
                self.assertIn("0\t2\t2028-06-04\tvespers\t\t", dated)
                for i, value in [(4, "new-id"), (5, "paul"), (6, "new-drop"), (7, "st paul martyr of tarsus")]:
                    changed = Counter({(*row[:i], value, *row[i + 1:]): 1})
                    with self.subTest(field=i):
                        self.assertIn(value, reach.merge_report(out, before, changed))
                        self.assertIn(value, reach.merge_report(out, reach.legacy_projection(before), changed, legacy=True))
                        self.assertIn(value, (out / "candidate-commemorations.tsv").read_text())
                self.assertEqual(expected.read_text(), reach.inventory(before))

    def test_old_format_only_allowed_for_base_and_counts_projected_sightings(self):
        legacy = [line.replace("office-reach/3", "office-reach/2")
                  .replace("winner\tst paul\tdropped\tst paul martyr", "dropped") for line in self.lines]
        with self.assertRaises(ValueError):
            self.read(legacy)
        old = Counter()
        rows = list(reach.records(io.StringIO("\n".join(legacy) + "\n"), old, 2028, 1, legacy=True))
        current, new = self.read(self.lines)
        self.assertEqual(rows, current)
        self.assertEqual(old, reach.legacy_projection(new))
        day, *fields = next(iter(new))
        new[(day, *fields[:-1], "st paul martyr of tarsus")] += 1
        self.assertEqual(sum(reach.legacy_projection(new).values()), 13)
        self.assertEqual(len(reach.legacy_projection(new)), 12)

    def test_legacy_duplicates_ignore_a_principal_assigned_after_deduplication(self):
        day = "2026-06-20"
        rule = "commemoration:duplicate-name"
        old = Counter({(day, "occurrence", "saturday-office-bvm", rule, "dated"): 1})
        new = Counter({(day, "occurrence", "", rule, "kept", "st silverius", "dated", "st silverius"): 1})
        with tempfile.TemporaryDirectory() as directory:
            out = Path(directory)
            reach.merge_report(out, old, new, legacy=True)
            self.assertEqual((out / "commemorations.tsv").read_text().splitlines()[1:],
                             [f"1\t1\t{day}\toccurrence\t\t{rule}\tdated"])
            self.assertIn("kept\tst silverius", (out / "candidate-commemorations.tsv").read_text())
        summary = reach.report("a", "b", Counter(), 0, {}, old, new, "", legacy=True)
        self.assertIn("0 added, 0 removed", summary)
        # The principal still identifies a genuine winner match.
        winners = Counter({(day, "occurrence", "winner", "commemoration:matches-winner", "dated"): 1})
        self.assertEqual(reach.legacy_projection(winners), winners)


class Report(unittest.TestCase):
    def test_show_only_splits_json_lines_on_lf(self):
        text = "St Raphael\u2028of Brooklyn\u2029next\u0085line"
        cells = ["2026-02-27/day/calendar", "2026-02-27/day/office"]
        old = b'{"name":"Raphael"}\n{}\n'
        new = ('{"name":"' + text + '"}\n{}\n').encode()
        with patch("reach.subprocess.check_output", side_effect=[old, new]):
            diffs = reach.differences(["old"], ["new"], cells)
        self.assertIn(f'+  "name": "{text}"\n', diffs[cells[0]])
        self.assertEqual(diffs[cells[1]], "")

    def test_show_rejects_incomplete_extra_or_malformed_json(self):
        for data in (b"", b"{}", b"{}\n{}\n", b"\n", b'{"bad":}\n', b"{} {}\n"):
            with self.subTest(data=data), patch("reach.subprocess.check_output", return_value=data), self.assertRaises(ValueError):
                reach.show(["office"], ["2026-02-27/day/calendar"])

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
        self.assertEqual(reach.ci_comparison("pull_request", event, "m", ["b", "h"]), ("b", ""))
        for parents in (["b"], ["b", "bad"], ["bad", "h"]):
            with self.assertRaises(ValueError):
                reach.ci_comparison("pull_request", event, "m", parents)

    def test_queue_uses_immediate_predecessor(self):
        event = {"merge_group": {"base_sha": "master", "head_sha": "m"}}
        self.assertEqual(reach.ci_comparison("merge_group", event, "m", ["queued", "h"]), ("queued", ""))
        for sha, parents in (("wrong", ["queued", "h"]), ("m", ["master"])):
            with self.assertRaises(ValueError):
                reach.ci_comparison("merge_group", event, sha, parents)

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

    def test_dispatch_compares_from_the_common_ancestor_even_if_the_file_list_is_empty(self):
        # Exercise the actual change detector against a snapshot branch behind master.
        ci = (reach.ROOT / ".github/workflows/ci.yml").read_text()
        script = re.search(r"(?m)^          script: \|\n((?:            .*\n|\n)+)", ci)[1]
        pinned, head, ancestor = "a" * 40, "b" * 40, "c" * 40
        event = {"inputs": {"base_sha": pinned}}
        harness = """
            const input = JSON.parse(require("fs").readFileSync(0, "utf8"));
            const outputs = {};
            const core = {notice() {}, setOutput: (name, value) => outputs[name] = value};
            const context = {eventName: "workflow_dispatch", sha: input.head, payload: input.event};
            const github = {rest: {repos: {compareCommitsWithBasehead: async ({basehead}) => {
                outputs.request = basehead;
                return {data: {status: "diverged", files: [], merge_base_commit: {sha: input.ancestor}}};
            }}}};
            const AsyncFunction = Object.getPrototypeOf(async function(){}).constructor;
            new AsyncFunction("github", "context", "core", input.script)(github, context, core)
                .then(() => process.stdout.write(JSON.stringify(outputs)));
        """
        inputs = dict(script=textwrap.dedent(script), head=head, event=event, ancestor=ancestor)
        outputs = json.loads(subprocess.check_output(["node", "-e", harness], input=json.dumps(inputs), text=True))
        self.assertEqual(outputs["request"], f"{pinned}...{head}")
        base, note = reach.ci_comparison("workflow_dispatch", event, head, ["parent"], outputs["dispatch_merge_base"])
        self.assertEqual(base, ancestor)
        summary = reach.report(base, head, Counter(), 0, {}, Counter(), Counter(), "", note=note)
        self.assertIn("common ancestor", summary)
        self.assertIn(pinned, summary)
        self.assertIn(ancestor, summary)

    def test_dispatch_labels_fallbacks_and_rejects_invalid_shas(self):
        event = {"inputs": {"base_sha": "a" * 40}}
        base, note = reach.ci_comparison("workflow_dispatch", event, "m", ["p"])
        self.assertEqual(base, "a" * 40)
        self.assertIn("reversals", note)
        base, note = reach.ci_comparison("workflow_dispatch", {}, "m", ["p"])
        self.assertEqual(base, "p")
        self.assertIn("first parent", note)
        self.assertEqual(reach.ci_comparison("push", {}, "m", ["p", "h"]), ("p", ""))
        with self.assertRaises(ValueError):
            reach.ci_comparison("workflow_dispatch", event, "m", ["p"], "HEAD")
        with self.assertRaises(ValueError):
            reach.ci_comparison("workflow_dispatch", {"inputs": {"base_sha": "HEAD"}}, "m", ["p"])
