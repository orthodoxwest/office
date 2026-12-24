#!/usr/bin/env python3
"""Tests for scripts/reach.py: what it groups, what its token covers, and what acknowledges it."""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import reach  # noqa: E402

DAY = "2026-12-17"
DIGEST = f"""office-reach/1\t2026\t1
2026\tyear\taa
{DAY}\tday\tc1\to1\tEmber Friday
{DAY}\tlauds\tprivate\tw1\tp1\ts1\td1
{DAY}\tlauds\tdeacon\tw1\tp1\ts1\td1
{DAY}\tlauds\tpriest\tw1\tp1\ts1\td1
"""


def moved(edit):
    return reach.compare(reach.parse(DIGEST)[1], reach.parse(edit(DIGEST))[1])


class ReachTest(unittest.TestCase):
    def test_each_kind_of_difference_is_told_apart(self):
        lauds = (DAY, "lauds", "private")
        self.assertEqual(moved(lambda d: d), {})
        self.assertEqual(moved(lambda d: d.replace("private\tw1", "private\tw2")), {lauds: ["words"]})
        self.assertEqual(moved(lambda d: d.replace("private\tw1\tp1\ts1\td1", "private\tw1\tp1\ts2\td2")),
                         {lauds: ["sources", "decisions"]})
        self.assertEqual(moved(lambda d: d.replace("\tc1", "\tc2")), {(DAY, "day", ""): ["calendar"]})
        self.assertEqual(moved(lambda d: d.replace("\to1", "\to2")), {(DAY, "day", ""): ["office"]})
        self.assertEqual(moved(lambda d: d.replace("\taa", "\tab")), {("2026", "year", ""): ["year"]})

    def test_a_cell_on_one_side_only_has_moved(self):
        gone = moved(lambda d: d.replace(f"{DAY}\tlauds\tpriest\tw1\tp1\ts1\td1\n", ""))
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
        self.assertNotEqual(one, token("private\tw1\tp1", "private\tw2\tp2"))

    def test_hours_moved_alike_share_a_row(self):
        cells = {(DAY, h, f): ["words", "decisions"] for h in ("terce", "sext") for f in reach.FORMS}
        cells[DAY, "vespers", "priest"] = ["decisions"]
        self.assertEqual(reach.rows(cells), [
            ("words", ["terce", "sext"], tuple(reach.FORMS), (DAY,)),
            ("decisions", ["vespers"], ("priest",), (DAY,))])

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
        for body in ("Reach: 0123456789ab", "text\n\n`Reach: 0123456789ab (Words; 3 cells)`\n", "- **Reach:** 0123456789AB",
                     "Reach: ffffffffffff\r\nReach: 0123456789ab\r\n"):
            self.assertTrue(reach.acknowledged(body, wanted), body)
        for body in ("", None, "0123456789ab", "Reach: 0123456789abcd", "Reach: ffffffffffff", "Reach: none"):
            self.assertFalse(reach.acknowledged(body, wanted), body)


if __name__ == "__main__":
    unittest.main()
