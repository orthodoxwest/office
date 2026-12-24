#!/usr/bin/env python3
"""Tests for scripts/reach.py and .github/workflows/reach.yml: grouping, tokens,
commemoration merges, acknowledgement parsing, base detection, and Job 2 validation."""

import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import reach  # noqa: E402

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
DAY = "2026-12-17"
DIGEST = f"""office-reach/1\t2026\t1
2026\tyear\taaaaaaaaaaaaaaaa
{DAY}\tday\tc1c1c1c1c1c1c1c1\to1o1o1o1o1o1o1o1\tEmber Friday
{DAY}\tmerge\toccurrence\tst-foo\tcommemoration:duplicate-name\tdropped bar
{DAY}\tlauds\tprivate\tw1w1w1w1w1w1w1w1\tp1p1p1p1p1p1p1p1\ts1s1s1s1s1s1s1s1\td1d1d1d1d1d1d1d1
{DAY}\tlauds\tdeacon\tw1w1w1w1w1w1w1w1\tp1p1p1p1p1p1p1p1\ts1s1s1s1s1s1s1s1\td1d1d1d1d1d1d1d1
{DAY}\tlauds\tpriest\tw1w1w1w1w1w1w1w1\tp1p1p1p1p1p1p1p1\ts1s1s1s1s1s1s1s1\td1d1d1d1d1d1d1d1
"""


def moved(edit):
    return reach.compare(reach.parse(DIGEST)[1], reach.parse(edit(DIGEST))[1])


def extract_job2_script():
    """Extracts the inline JS from the `Evaluate reach and comment` step of reach.yml."""
    text = (REPO_ROOT / ".github/workflows/reach.yml").read_text(encoding="utf-8")
    anchor = "      - name: Evaluate reach and comment\n"
    idx = text.index(anchor)
    tail = text[idx:]
    script_marker = "          script: |\n"
    s_idx = tail.index(script_marker) + len(script_marker)
    lines = []
    for line in tail[s_idx:].splitlines():
        if line and not line.startswith("            "):
            break
        lines.append(line[12:] if line.startswith("            ") else "")
    return "\n".join(lines)


class ReachTest(unittest.TestCase):
    def test_each_kind_of_difference_is_told_apart(self):
        lauds = (DAY, "lauds", "private")
        self.assertEqual(moved(lambda d: d), {})
        self.assertEqual(moved(lambda d: d.replace("private\tw1", "private\tw2")), {lauds: ["words"]})
        self.assertEqual(
            moved(lambda d: d.replace(
                "private\tw1w1w1w1w1w1w1w1\tp1p1p1p1p1p1p1p1\ts1s1s1s1s1s1s1s1\td1d1d1d1d1d1d1d1",
                "private\tw1w1w1w1w1w1w1w1\tp1p1p1p1p1p1p1p1\ts2s2s2s2s2s2s2s2\td2d2d2d2d2d2d2d2",
            )),
            {lauds: ["sources", "decisions"]},
        )
        self.assertEqual(moved(lambda d: d.replace("\tc1", "\tc2")), {(DAY, "day", ""): ["calendar"]})
        self.assertEqual(moved(lambda d: d.replace("\to1", "\to2")), {(DAY, "day", ""): ["office"]})
        self.assertEqual(moved(lambda d: d.replace("\taa", "\tab")), {("2026", "year", ""): ["year"]})

    def test_a_cell_on_one_side_only_has_moved(self):
        gone = moved(lambda d: d.replace(
            f"{DAY}\tlauds\tpriest\tw1w1w1w1w1w1w1w1\tp1p1p1p1p1p1p1p1\ts1s1s1s1s1s1s1s1\td1d1d1d1d1d1d1d1\n",
            "",
        ))
        self.assertEqual(gone, {(DAY, "lauds", "priest"): reach.HOUR_KINDS})

    def test_the_token_covers_the_cells_and_what_they_became(self):
        def token(*edit):
            base, head = reach.parse(DIGEST)[1], reach.parse(DIGEST.replace(*edit))[1]
            return reach.token(reach.compare(base, head), base, head)
        one = token("private\tw1", "private\tw2")
        self.assertRegex(one, r"^[0-9a-f]{12}$")
        self.assertEqual(one, token("private\tw1", "private\tw2"))
        self.assertNotEqual(one, token("private\tw1", "private\tw3"))
        self.assertNotEqual(one, token("deacon\tw1", "deacon\tw2"))
        self.assertNotEqual(
            one,
            token(
                "private\tw1w1w1w1w1w1w1w1\tp1",
                "private\tw2w1w1w1w1w1w1w1\tp2",
            ),
        )

    def test_words_and_presentation_are_reported_together(self):
        self.assertEqual(reach.reported(["words", "presentation", "decisions"]), ["words", "presentation"])
        self.assertEqual(reach.reported(["words", "sources", "decisions"]), ["words"])
        self.assertEqual(reach.reported(["presentation", "sources"]), ["presentation"])
        self.assertEqual(reach.reported(["sources", "decisions"]), ["sources"])
        cells = {(DAY, "vespers", "private"): ["words", "presentation", "decisions"]}
        self.assertEqual(
            reach.rows(cells),
            [
                ("words", ["vespers"], ("private",), (DAY,)),
                ("presentation", ["vespers"], ("private",), (DAY,)),
            ],
        )

    def test_presentation_diff_ignores_plain_text_and_shows_score_changes(self):
        def hour(text, score=None, announce=False):
            el = {
                "type": "hymn" if not announce else "antiphon",
                "label": None,
                "incipit": None,
                "rubric": None,
                "text": text,
                "display_text": text,
                "announce": announce,
                "score": score,
                "voice": [{"text": text, "spoken": True, "role": "all"}],
            }
            return {
                "hour_label": "Vespers",
                "title": None,
                "season": None,
                "feast": None,
                "color": None,
                "sections": [{"label": "Hymn", "elements": [el]}],
            }

        before = hour("old hymn", {"gabc": "(c4) A(f)", "sets": "whole-hymn"})
        after = hour("new hymn", {"gabc": "(c4) A(f)", "sets": "first-stanza"})
        diff = reach.difference("presentation", before, after)
        joined = "\n".join(diff)
        self.assertIn("whole-hymn", joined)
        self.assertIn("first-stanza", joined)
        self.assertNotIn("old hymn", joined)
        self.assertNotIn("new hymn", joined)

    def test_commemoration_merges_are_parsed_hashed_and_reported_untruncated(self):
        _, base_cells, _, base_merges = reach.parse(DIGEST)
        extra = DIGEST + f"2027-05-01\tmerge\tvespers\tst-bar\tcommemoration:matches-winner\tdropped baz\n"
        _, head_cells, _, head_merges = reach.parse(extra)
        merge_diff = reach.compare_merges(base_merges, head_merges)
        self.assertEqual(merge_diff[0], [("2027-05-01", "vespers", "st-bar", "commemoration:matches-winner", "dropped baz")])
        self.assertEqual(merge_diff[1], [])
        tok = reach.token({}, base_cells, head_cells, merge_diff=merge_diff)
        self.assertRegex(tok, r"^[0-9a-f]{12}$")
        self.assertNotEqual(tok, reach.token({}, base_cells, head_cells))
        text = reach.report({}, {}, lambda k, c: [], merge_diff=merge_diff)
        self.assertIn("commemoration merges changed", text)
        self.assertIn("### Commemoration merges", text)
        self.assertIn("st-bar", text)
        self.assertIn("dropped baz", text)
        self.assertIn("Commemoration merges: +1", reach.summary([], {}, merge_diff=merge_diff))

    def test_hours_moved_alike_share_a_row(self):
        cells = {(DAY, h, f): ["words", "decisions"] for h in ("terce", "sext") for f in reach.FORMS}
        cells[DAY, "vespers", "priest"] = ["decisions"]
        self.assertEqual(reach.rows(cells), [
            ("words", ["terce", "sext"], tuple(reach.FORMS), (DAY,)),
            ("decisions", ["vespers"], ("priest",), (DAY,)),
        ])

    def test_year_cells_are_picked_and_get_clean_headline(self):
        cells = {("2026", "year", ""): ["year"]}
        table = reach.rows(cells)
        self.assertEqual(reach.pick(table), [("year", "2026", "year", "")])
        text = reach.report(cells, {}, lambda kind, cell: ["@@ -1 +1 @@", '- "easter": "2026-04-05"', '+ "easter": "2026-04-12"'])
        self.assertIn("moveable dates move in 1 of 28 years", text)
        self.assertNotIn("0 of 245,448", text)
        self.assertIn("<summary>2026 year's moveable dates</summary>", text)

    def test_days_are_named_briefly(self):
        yearly = [f"{y}-12-17" for y in range(reach.START, reach.START + reach.YEARS)]
        self.assertEqual(reach.when(yearly), "12-17 every year")
        self.assertEqual(reach.when(yearly[:2]), "2026-12-17, 2027-12-17")
        self.assertEqual(reach.when(yearly[:9]), "2026-12-17, 2027-12-17, 2028-12-17, 2029-12-17 … 2034-12-17")
        self.assertEqual(reach.days_covered(), 10227)

    def test_a_report_shows_each_difference_once(self):
        cells = {(d, "lauds", f): ["words"] for d in (DAY, "2027-12-17") for f in reach.FORMS}
        text = reach.report(cells, {DAY: "Ember Friday"}, lambda kind, cell: ["@@ -1 +1 @@", "-old", "+new"])
        self.assertIn("| Words | Lauds | 2 | 2026-12-17, 2027-12-17 | Ember Friday, feria |", text)
        self.assertEqual(text.count("+new"), 1)
        self.assertIn("No reach", reach.report({}, {}, None))

    def test_a_words_difference_leaves_out_the_voices_that_repeat_it(self):
        def hour(text, role="all"):
            element = {"type": "prayer", "label": None, "incipit": None, "rubric": None, "text": text,
                       "voice": [{"text": text, "role": role}]}
            return {"hour_label": "Lauds", "title": None, "season": None, "feast": None, "color": None,
                    "sections": [{"label": "Collect", "elements": [element]}]}
        words = reach.difference("words", hour("old"), hour("new"))
        self.assertEqual([x for x in words if x[0] in "+-"], ["-old", "+new"])
        self.assertTrue(any("voice" in x for x in reach.difference("words", hour("old"), hour("old", "one"))))

    def test_a_long_line_is_cut_to_what_changed(self):
        old, new = "a" * 900 + "old" + "b" * 900, "a" * 900 + "new" + "b" * 900
        minus, plus = reach.shorten([f"-{old}", f"+{new}"])
        self.assertIn("old", minus)
        self.assertIn("new", plus)
        self.assertLess(max(len(minus), len(plus)), 310)

    def test_a_report_fits_in_a_comment(self):
        cells = {(f"{y}-01-{d:02}", h, f): ["words"] for y in range(2026, 2054) for d in range(1, 29)
                 for h in reach.HOURS for f in reach.FORMS if (y + d + len(h) + len(f)) % 3}
        text = reach.report(cells, {}, lambda kind, cell: [f"-{cell} {i} " + "x" * 300 for i in range(30)])
        self.assertLess(len(text), 60_000)

    def test_only_a_reach_line_with_the_token_acknowledges(self):
        wanted = "0123456789ab"
        for body in (
            "Reach: 0123456789ab",
            "text\n\n`Reach: 0123456789ab (Words; 3 cells)`\n",
            "- **Reach:** 0123456789AB",
            "Reach: ffffffffffff\r\nReach: 0123456789ab\r\n",
        ):
            self.assertTrue(reach.acknowledged(body, wanted), body)
        for body in (
            "",
            None,
            "0123456789ab",
            "Reach: 0123456789abcd",
            "Reach: ffffffffffff",
            "Reach: none",
            "> Reach: 0123456789ab",
            "> > Reach: 0123456789ab",
            "<!-- Reach: 0123456789ab -->",
            "<!--\nReach: 0123456789ab\n-->",
            "```\nReach: 0123456789ab\n```",
            "~~~\nReach: 0123456789ab\n~~~",
        ):
            self.assertFalse(reach.acknowledged(body, wanted), body)

    def test_one_sided_cell_in_compute_does_not_crash_show(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake_target = pathlib.Path(tmp) / "target"
            (fake_target / "release").mkdir(parents=True)
            (fake_target / "release/office").write_text("#!/bin/sh\n", encoding="utf-8")
            base_out = DIGEST.replace(
                f"{DAY}\tlauds\tpriest\tw1w1w1w1w1w1w1w1\tp1p1p1p1p1p1p1p1\ts1s1s1s1s1s1s1s1\td1d1d1d1d1d1d1d1\n",
                "",
            )
            calls = []

            def fake_record(binary, tree, cell, kind):
                calls.append((tree, cell, kind))
                return {
                    "hour_label": "Lauds",
                    "title": None,
                    "season": None,
                    "feast": None,
                    "color": None,
                    "sections": [{"label": "Collect", "elements": [{"type": "prayer", "text": "new"}]}],
                }

            with (
                mock.patch.object(reach, "TARGET", fake_target),
                mock.patch.object(reach, "base_has_reach", return_value=True),
                mock.patch.object(reach, "same", side_effect=[False, True, True]),
                mock.patch.object(reach, "build"),
                mock.patch.object(reach, "export_base", side_effect=lambda b, d: d.mkdir()),
                mock.patch.object(reach, "base_digest", return_value=base_out),
                mock.patch.object(reach, "digest", return_value=DIGEST),
                mock.patch.object(reach, "record", side_effect=fake_record),
            ):
                tok, _, md, status = reach.compute("deadbeef" * 5)
            self.assertEqual(status, "moved")
            self.assertRegex(tok, r"^[0-9a-f]{12}$")
            self.assertIn("+new", md)
            # Only queried HEAD (ROOT), never base (tree), for the cell absent from base.
            self.assertTrue(all(tree == reach.ROOT for tree, _, _ in calls))

    def test_base_has_reach_and_bootstrap_fail_closed_in_git_repo(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = pathlib.Path(tmp)
            env = {
                **os.environ,
                "GIT_AUTHOR_NAME": "Test",
                "GIT_AUTHOR_EMAIL": "test@example.com",
                "GIT_COMMITTER_NAME": "Test",
                "GIT_COMMITTER_EMAIL": "test@example.com",
            }
            subprocess.run(["git", "init", "-q"], cwd=repo, check=True, env=env)
            (repo / "apps/cli/src").mkdir(parents=True)
            (repo / "apps/cli/src/main.rs").write_text("mod dump;\nfn main() {}\n", encoding="utf-8")
            subprocess.run(["git", "add", "."], cwd=repo, check=True, env=env)
            subprocess.run(["git", "commit", "-q", "-m", "before reach"], cwd=repo, check=True, env=env)
            c1 = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repo, text=True).strip()

            (repo / "apps/cli/src/main.rs").write_text("mod dump;\nmod reach;\nfn main() {}\n", encoding="utf-8")
            (repo / "apps/cli/src/reach").mkdir()
            (repo / "apps/cli/src/reach/mod.rs").write_text("// module directory\n", encoding="utf-8")
            subprocess.run(["git", "add", "."], cwd=repo, check=True, env=env)
            subprocess.run(["git", "commit", "-q", "-m", "with reach dir"], cwd=repo, check=True, env=env)
            c2 = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repo, text=True).strip()

            fake_target = repo / "target"
            (fake_target / "release").mkdir(parents=True)
            (fake_target / "release/office").write_text("#!/bin/sh\n", encoding="utf-8")

            with mock.patch.object(reach, "ROOT", repo), mock.patch.object(reach, "TARGET", fake_target):
                self.assertFalse(reach.base_has_reach(c1))
                # Works even when reach is split into apps/cli/src/reach/mod.rs.
                self.assertTrue(reach.base_has_reach(c2))
                with self.assertRaises(SystemExit):
                    reach.base_has_reach("0" * 40)

                with (
                    mock.patch.object(reach, "build"),
                    mock.patch.object(reach, "digest", return_value=DIGEST),
                ):
                    tok, short, md, status = reach.compute(c1)
                self.assertEqual(status, "not-compared")
                self.assertEqual(short, "not compared")
                self.assertRegex(tok, r"^[0-9a-f]{12}$")
                self.assertIn("Not compared.", md)
                self.assertIn("245,448 hours", md)

    def test_empty_cargo_target_dir_defaults_to_target(self):
        code = "import os, sys; sys.path.insert(0, %r); import reach; print(reach.TARGET)" % str(pathlib.Path(__file__).parent)
        out = subprocess.check_output(
            [sys.executable, "-c", code],
            env={**os.environ, "CARGO_TARGET_DIR": ""},
            text=True,
            encoding="utf-8",
        ).strip()
        self.assertEqual(pathlib.Path(out), REPO_ROOT / "target")

    @unittest.skipUnless(shutil.which("node"), "node is required to test reach.yml Job 2 script")
    def test_workflow_job2_script_security_and_live_acknowledgement(self):
        script = extract_job2_script()

        def run_job2(
            *,
            event_name="pull_request",
            ref="refs/pull/42/merge",
            pr_body="",
            comments=None,
            compare_result="success",
            downloaded="success",
            md_content="**1 of 245,448 composed hours move**\n",
            meta=None,
            symlink_md=False,
        ):
            with tempfile.TemporaryDirectory() as tmp:
                tmp_path = pathlib.Path(tmp)
                reach_dir = tmp_path / "reach"
                reach_dir.mkdir()
                summary_path = tmp_path / "summary.md"
                if downloaded == "success":
                    md_path = reach_dir / "reach.md"
                    if symlink_md:
                        target = tmp_path / "secret.txt"
                        target.write_text("secret", encoding="utf-8")
                        os.symlink(target, md_path)
                    elif md_content is not None:
                        md_path.write_text(md_content, encoding="utf-8")
                    if meta is not None:
                        (reach_dir / "reach.json").write_text(json.dumps(meta), encoding="utf-8")

                harness = f"""
const outputs = {{}};
const warnings = [];
const created = [];
const updated = [];
const core = {{
  setOutput: (k, v) => {{ outputs[k] = String(v); }},
  warning: (m) => {{ warnings.push(String(m)); }},
}};
const context = {{
  eventName: {json.dumps(event_name)},
  ref: {json.dumps(ref)},
  repo: {{ owner: 'orthodoxwest', repo: 'office' }},
  payload: {{
    pull_request: {{
      number: 42,
      head: {{ sha: 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', repo: {{ full_name: 'orthodoxwest/office' }} }},
    }},
  }},
}};
const existingComments = {json.dumps(comments or [])};
const github = {{
  paginate: async (fn, params) => (await fn(params)).data,
  rest: {{
    pulls: {{
      get: async () => ({{ data: {{ body: {json.dumps(pr_body)} }} }}),
      list: async () => ({{ data: [{{ number: 42 }}] }}),
    }},
    issues: {{
      listComments: async () => ({{ data: existingComments }}),
      createComment: async (p) => {{ created.push(p); return {{ data: {{}} }}; }},
      updateComment: async (p) => {{ updated.push(p); return {{ data: {{}} }}; }},
    }},
  }},
}};
(async () => {{
await (async () => {{
{script}
}})();
console.log(JSON.stringify({{ outputs, warnings, created, updated }}));
}})().catch(err => {{ console.error(err); process.exit(1); }});
"""
                proc = subprocess.run(
                    ["node", "-e", harness],
                    env={
                        **os.environ,
                        "RUNNER_TEMP": str(tmp_path),
                        "GITHUB_STEP_SUMMARY": str(summary_path),
                        "COMPARE_RESULT": compare_result,
                        "REPORT_DOWNLOADED": downloaded,
                    },
                    capture_output=True,
                    text=True,
                    encoding="utf-8",
                    check=True,
                )
                return json.loads(proc.stdout)

        base_sha = "a" * 40
        moved_meta = {"status": "moved", "token": "0123456789ab", "summary": "Words: 1 cells on 1 days", "base": base_sha, "head_tree": "c" * 40}

        # 1. Strips injected HTML markers, handles deleted commenter (user: null), fails when unacknowledged.
        res = run_job2(
            pr_body="> Reach: 0123456789ab\n<!-- Reach: 0123456789ab -->\n```\nReach: 0123456789ab\n```",
            comments=[{"id": 1, "user": None, "body": "old"}],
            md_content="diff\n<!-- ios-snapshot-update -->\n",
            meta=moved_meta,
        )
        self.assertEqual(res["outputs"]["passed"], "false")
        self.assertEqual(len(res["created"]), 1)
        self.assertNotIn("ios-snapshot-update", res["created"][0]["body"])
        self.assertIn("<!-- reach-result -->", res["created"][0]["body"])

        # 2. Passes when live PR body acknowledges token and updates existing bot comment.
        res = run_job2(
            pr_body="Looks good.\n\nReach: 0123456789ab (Words: 1 cells on 1 days)",
            comments=[{"id": 99, "user": {"login": "github-actions[bot]"}, "body": "old\n<!-- reach-result -->"}],
            meta=moved_meta,
        )
        self.assertEqual(res["outputs"]["passed"], "true")
        self.assertEqual(len(res["updated"]), 1)
        self.assertEqual(res["updated"][0]["comment_id"], 99)
        self.assertIn("acknowledges this reach", res["updated"][0]["body"])

        # 3. Not-compared fails closed and is NOT suppressed.
        nc_meta = {"status": "not-compared", "token": "abcdef012345", "summary": "not compared", "base": base_sha, "head_tree": "c" * 40}
        res = run_job2(pr_body="", md_content="**Not compared.**\n", meta=nc_meta)
        self.assertEqual(res["outputs"]["passed"], "false")
        self.assertEqual(len(res["created"]), 1)

        # 4. Status none skips creating a brand-new comment and passes.
        none_meta = {"status": "none", "token": "", "summary": "", "base": base_sha, "head_tree": "c" * 40}
        res = run_job2(pr_body="", md_content="**No reach.**\n", meta=none_meta)
        self.assertEqual(res["outputs"]["passed"], "true")
        self.assertEqual(res["created"], [])

        # 5. Rejects oversized reach.md, symlink reach.md, and missing artifact when compare succeeded.
        res_big = run_job2(pr_body="Reach: 0123456789ab", md_content="x" * 60001, meta=moved_meta)
        self.assertEqual(res_big["outputs"]["passed"], "false")
        res_sym = run_job2(pr_body="Reach: 0123456789ab", symlink_md=True, meta=moved_meta)
        self.assertEqual(res_sym["outputs"]["passed"], "false")
        res_missing = run_job2(pr_body="Reach: 0123456789ab", downloaded="failure")
        self.assertEqual(res_missing["outputs"]["passed"], "false")

        # 6. merge_group skips overwriting comment on pass, annotates queue base on fail.
        res_mg_ok = run_job2(
            event_name="merge_group",
            ref=f"refs/heads/gh-readonly-queue/master/pr-42-{base_sha}",
            pr_body="Reach: 0123456789ab",
            meta=moved_meta,
        )
        self.assertEqual(res_mg_ok["outputs"]["passed"], "true")
        self.assertEqual(res_mg_ok["created"], [])
        res_mg_fail = run_job2(
            event_name="merge_group",
            ref=f"refs/heads/gh-readonly-queue/master/pr-42-{base_sha}",
            pr_body="",
            meta=moved_meta,
        )
        self.assertEqual(res_mg_fail["outputs"]["passed"], "false")
        self.assertEqual(len(res_mg_fail["created"]), 1)
        self.assertIn("merge queue, compared against", res_mg_fail["created"][0]["body"])


if __name__ == "__main__":
    unittest.main()
