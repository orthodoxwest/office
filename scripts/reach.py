#!/usr/bin/env python3
"""Say which days, hours and prayer forms a change moves, against the commit it is based on.

  scripts/reach.py [--base COMMIT] [--output FILE] [--json-out FILE] [--ack FILE] [--raw]

Composes every hour of 2026-2053 in every prayer form, Matins included, with the working tree's
engine and texts and with the base's (`office reach`), and prints the cells that differ, grouped,
with a few of the differences in full. It builds both engines, and keeps the base's.

A change that moves anything has a token, which covers the cells moved and what they were and became:
the pull request says it knows its reach with a line in its body,

  Reach: 0123456789ab

With --ack, the file holding the body, a reach the body does not acknowledge fails
(.github/workflows/reach.yml).
"""

import argparse
import calendar
import collections
import difflib
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / (os.environ.get("CARGO_TARGET_DIR") or "target")
CACHE = Path(os.environ.get("REACH_CACHE") or Path.home() / ".cache/office-reach")
START, YEARS = 2026, 28
# What `office reach` depends on (engine + CLI) and what it reads (texts/feasts).
SOURCES = [
    "Cargo.toml",
    "Cargo.lock",
    "crates/data-format",
    "crates/calendar",
    "crates/corpus",
    "crates/liturgy",
    "crates/office",
    "crates/tools",
    "apps/cli",
]
TEXTS = ["data"]

HOURS = ["matins", "lauds", "prime", "terce", "sext", "none", "vespers", "compline"]
FORMS = ["private", "deacon", "priest"]
# The kinds of difference, in the order they are reported.
KINDS = {
    "words": "Words",
    "calendar": "Day's calendar entry",
    "office": "Day's Vespers and Marian antiphon",
    "year": "Year's moveable dates",
    "presentation": "Display, chant and postures",
    "sources": "Text sources only",
    "decisions": "Rule trace only",
}
CELL_KINDS = {"year": ["year"], "day": ["calendar", "office"]}
HOUR_KINDS = ["words", "presentation", "sources", "decisions"]
SAMPLES, SAMPLE_LINES, SAMPLE_WIDTH = 8, 30, 300
# GitHub refuses a comment over 65,536 characters.
REPORT_LIMIT = 55_000


def parse(text):
    """`office reach` output: ((FORMAT, START, YEARS), {cell: hashes}, {date: celebration}, merges)."""
    lines = text.splitlines()
    if not lines:
        raise ValueError("empty `office reach` output")
    header = tuple(lines[0].split("\t"))
    cells, names, merges = {}, {}, set()
    for line in lines[1:]:
        fields = line.split("\t")
        if fields[1] == "year":
            cells[(fields[0], "year", "")] = fields[2:]
        elif fields[1] == "day":
            cells[(fields[0], "day", "")] = fields[2:4]
            names[fields[0]] = fields[4] if len(fields) > 4 else ""
        elif fields[1] == "merge":
            # DATE \t merge \t SURFACE \t WINNER \t RULE \t DETAIL
            merges.add((fields[0], fields[2], fields[3], fields[4], fields[5] if len(fields) > 5 else ""))
        else:
            cells[tuple(fields[:3])] = fields[3:]
    return header, cells, names, merges


def compare(base, head):
    """{cell: [kinds that differ]}; a cell on one side only differs in every kind."""
    moved = {}
    for cell in base.keys() | head.keys():
        a, b = base.get(cell), head.get(cell)
        if a == b:
            continue
        kinds = CELL_KINDS.get(cell[1], HOUR_KINDS)
        moved[cell] = [k for i, k in enumerate(kinds) if a is None or b is None or a[i] != b[i]]
    return moved


def compare_merges(base_merges, head_merges):
    """(added, removed), each a sorted list of (date, surface, winner, rule, detail)."""
    added = sorted(head_merges - base_merges)
    removed = sorted(base_merges - head_merges)
    return added, removed


def token(moved, base, head, merge_diff=None):
    """Covers the cells, their hashes on both sides, and any commemoration-merge diffs, so other
    words in the same places, or the same words over a base that has since moved there, are a new
    reach."""
    lines = ["\t".join([*cell, *base.get(cell, ["-"]), *head.get(cell, ["-"])]) for cell in moved]
    if merge_diff:
        added, removed = merge_diff
        lines += ["\t".join(["+merge", *entry]) for entry in added]
        lines += ["\t".join(["-merge", *entry]) for entry in removed]
    lines.sort()
    return hashlib.sha256("\n".join(lines).encode("utf-8")).hexdigest()[:12]


def reported(kinds):
    """The kinds a cell is listed under. Any change to an hour tends to change its sources or trace,
    so those are listed only where they moved alone; words and presentation are kept separate so a
    wording edit cannot hide a chant, posture, or display regression."""
    visible = [k for k in ("words", "presentation") if k in kinds]
    if visible:
        return visible
    for kind in ("sources", "decisions"):
        if kind in kinds:
            return [kind]
    return kinds


def rows(moved):
    """[(kind, hours, forms, dates)]: cells of the same kind on the same days in the same forms
    make one row."""
    by_hour = collections.defaultdict(lambda: collections.defaultdict(set))
    for (date, hour, form), kinds in moved.items():
        for kind in reported(kinds):
            by_hour[kind, hour][date].add(form)
    merged = collections.defaultdict(list)
    for (kind, hour), dates in by_hour.items():
        by_forms = collections.defaultdict(list)
        for date, forms in dates.items():
            by_forms[tuple(f for f in FORMS if f in forms)].append(date)
        for forms, days in by_forms.items():
            merged[kind, forms, tuple(sorted(days))].append(hour)
    order = list(KINDS)
    out = [(kind, sorted(hours, key=lambda h: HOURS.index(h) if h in HOURS else -1), forms, dates)
           for (kind, forms, dates), hours in merged.items()]
    return sorted(out, key=lambda r: (order.index(r[0]), -len(r[3]), r[1], r[2]))


def when(dates):
    """Which days, briefly: the same day of every year, or the first few."""
    if len(dates[0]) == 4:
        return "every year" if len(dates) == YEARS else ", ".join(dates[:5]) + (" and later" if len(dates) > 5 else "")
    if len(dates) == days_covered():
        return "every day"
    days = collections.Counter(d[5:] for d in dates)
    if set(days.values()) == {YEARS} and len(days) <= 6:
        return ", ".join(sorted(days)) + " every year"
    return ", ".join(dates[:4]) + (f" … {dates[-1]}" if len(dates) > 4 else "")


def days_covered():
    return sum(366 if calendar.isleap(y) else 365 for y in range(START, START + YEARS))


def offices(dates, names):
    count = collections.Counter(names.get(d) or "feria" for d in dates)
    top = [f"{name} ({n})" if n > 1 else name for name, n in count.most_common(3)]
    return ", ".join(top) + (f" and {len(count) - 3} more" if len(count) > 3 else "")


def title(hours):
    return "All hours" if hours == HOURS else ", ".join(h.capitalize() for h in hours)


def describe(value):
    """A record field on one line."""
    return value if isinstance(value, str) else json.dumps(value, ensure_ascii=False, sort_keys=True)


def lines_of(kind, record):
    """The lines of a record that a kind of difference shows in."""
    if kind in ("calendar", "office", "year"):
        return json.dumps(record, ensure_ascii=False, sort_keys=True, indent=1).splitlines()
    if kind == "decisions":
        return [f"{d['rule']}: {d['outcome']}" + (f" ({d['detail']})" if d["detail"] else "") for d in record["decisions"]]
    out = []
    if kind == "words":
        out += [f"{k}: {record[k]}" for k in ("hour_label", "title", "season", "feast", "color") if record[k]]
    if kind == "presentation":
        out += [f"{k}: {record[k]}" for k in ("rank", "paschaltide", "bare") if record.get(k)]
    fields = {
        "words": ["label", "incipit", "rubric", "text", "voice"],
        "presentation": ["display_text", "announce", "unrepeated", "leader_slot", "rubric_spans", "postures", "voice", "score"],
        "sources": ["slot_ref", "source_ref", "source_refs", "commemoration_owner_id", "is_commemoration"],
    }[kind]
    for section in record["sections"]:
        marks = [k for k in {"words": ["collapsible"], "presentation": ["bare"]}.get(kind, []) if section.get(k)]
        out.append(" ".join(["##", section["label"] or "", *(f"[{k}]" for k in marks)]).strip())
        for element in section["elements"]:
            out.append(f"[{element['type']}]")
            for field in fields:
                # Only announced antiphons transform their display text; other elements live under words.
                if kind == "presentation" and field == "display_text":
                    if not (element.get("type") == "antiphon" and element.get("announce")):
                        continue
                if kind == "presentation" and field == "voice":
                    roles = [v.get("role") for v in (element.get("voice") or [])]
                    if roles:
                        out.append(f"voice_roles: {describe(roles)}")
                    continue
                if element.get(field) not in (None, "", [], False):
                    out += [f"{field}: {part}" if i == 0 and field != "text" else part
                            for i, part in enumerate(describe(element[field]).splitlines())]
    return out


def shorten(diff):
    """Cuts long lines, keeping the part of a changed line that changed in sight."""
    out = []
    for i, line in enumerate(diff):
        start = 1
        if len(line) > SAMPLE_WIDTH and line[0] in "-+":
            # Its counterpart: the most alike line of the other sign nearby.
            others = [x for x in diff[max(0, i - SAMPLE_LINES):i + SAMPLE_LINES] if x[0] in "-+" and x[0] != line[0]]
            alike = max((len(os.path.commonprefix([line[1:], x[1:]])) for x in others), default=0)
            start = max(1, 1 + alike - SAMPLE_WIDTH // 3)
        cut = line[start:start + SAMPLE_WIDTH]
        out.append(line[0] + ("…" if start > 1 else "") + cut + ("…" if start + SAMPLE_WIDTH < len(line) else ""))
    return out


def difference(kind, base, head):
    before, after = ([] if r is None else lines_of(kind, r) for r in (base, head))
    # The voices repeat the text: show them only when nothing else says what changed.
    quiet = [[x for x in side if not x.startswith("voice: ")] for side in (before, after)]
    if quiet[0] != quiet[1]:
        before, after = quiet
    # The first two lines are the files' names.
    diff = shorten(list(difflib.unified_diff(before, after, lineterm="", n=1))[2:])
    if len(diff) > SAMPLE_LINES:
        diff = diff[:SAMPLE_LINES] + [f"… {len(diff) - SAMPLE_LINES} more lines"]
    return diff


def pick(table):
    """The cells to show in full: each row's first day, then each row's last, while there is room."""
    chosen = []
    for which in (0, -1):
        for kind, hours, forms, dates in table:
            cell = (kind, dates[which], hours[0], forms[0] if forms else "")
            if cell not in chosen:
                chosen.append(cell)
    return chosen


def merge_section(merge_diff):
    """Untruncated human-review inventory of added/removed fuzzy commemoration merges."""
    if not merge_diff:
        return []
    added, removed = merge_diff
    if not added and not removed:
        return []
    out = ["", "### Commemoration merges", "",
           "Review every added pair for false fuzzy merges (`REVIEWING.md`):", ""]
    for label, entries in (("Added", added), ("Removed", removed)):
        grouped = collections.defaultdict(list)
        for date, surface, winner, rule, detail in entries:
            grouped[(surface, winner, rule, detail)].append(date)
        for (surface, winner, rule, detail), dates in sorted(grouped.items()):
            who = f"`{winner}`" if winner else "(feria)"
            safe_detail = detail.replace("`", "'")
            count = f"{len(dates)} day" if len(dates) == 1 else f"{len(dates)} days"
            out.append(f"- **{label}** (`{surface}`, winner {who}, `{rule}`): `{safe_detail}` — {when(dates)} ({count})")
    return out


def summary(table, moved, merge_diff=None):
    """One line for the pull request's body, beside the token."""
    dates = {cell[0] for cell in moved if len(cell[0]) == 10}
    kinds = [KINDS[k] for k in KINDS if any(r[0] == k for r in table)]
    parts = []
    if kinds:
        parts.append(f"{'; '.join(kinds)}: {len(moved):,} cells on {len(dates):,} days")
    if merge_diff and (merge_diff[0] or merge_diff[1]):
        added, removed = merge_diff
        merge_parts = []
        if added:
            merge_parts.append(f"+{len(added)}")
        if removed:
            merge_parts.append(f"-{len(removed)}")
        parts.append(f"Commemoration merges: {'/'.join(merge_parts)}")
    return "; ".join(parts)


def report(moved, names, show, merge_diff=None):
    """The Markdown report. `show(kind, cell)` gives a cell's difference, as lines."""
    has_merges = bool(merge_diff and (merge_diff[0] or merge_diff[1]))
    if not moved and not has_merges:
        return "**No reach.** Every hour of 2026–2053 composes as it did.\n"
    table = rows(moved)
    hours = sum(cell[1] in HOURS for cell in moved)
    days = len({cell[0] for cell in moved if len(cell[0]) == 10})
    years_moved = sum(cell[1] == "year" for cell in moved)
    if hours:
        headline = (f"**{hours:,} of {days_covered() * len(HOURS) * len(FORMS):,} composed hours move, "
                    f"on {days:,} of {days_covered():,} days** (2026–2053, each prayer form counted).")
    elif days:
        headline = f"**No composed hours move; day metadata moves on {days:,} of {days_covered():,} days** (2026–2053)."
    elif years_moved:
        headline = f"**No composed hours move; moveable dates move in {years_moved:,} of {YEARS} years** (2026–2053)."
    else:
        headline = "**No composed hours move; commemoration merges changed** (2026–2053)."
    out = [headline]
    if table:
        out += ["", "| What | Hour | Days | Which | The office of those days |", "|---|---|---|---|---|"]
        for kind, hour_names, forms, dates in table[:40]:
            form = "" if len(forms) in (0, 3) else f" ({' and '.join(forms)})"
            name = "" if kind in ("calendar", "office", "year") else title(hour_names) + form
            of = "" if kind == "year" else offices(dates, names).replace("|", "\\|")
            out.append(f"| {KINDS[kind]} | {name} | {len(dates):,} | {when(dates)} | {of} |")
        if len(table) > 40:
            out.append(f"\n… and {len(table) - 40} more rows.")
    out += merge_section(merge_diff)
    seen, samples, room = set(), [], REPORT_LIMIT - sum(len(line) + 1 for line in out)
    for kind, date, hour, form in pick(table)[:3 * SAMPLES]:
        if len(samples) == SAMPLES:
            break
        diff = show(kind, (date, hour, form))
        # The same words changed on another day are the same difference, whatever stands around them.
        edits = tuple(x for x in diff if x.startswith(("-", "+")))
        if not edits or edits in seen:
            continue
        seen.add(edits)
        if hour in ("day", "year"):
            where = f"{date} {KINDS[kind].lower()}"
        else:
            where = f"{hour.capitalize()} {date} ({form}), {KINDS[kind].lower()}"
        fence = "`" * max(3, 1 + max(map(len, re.findall("`+", "\n".join(diff))), default=0))
        sample = (f"<details><summary>{where}</summary>\n\n{fence}diff\n" + "\n".join(diff) + f"\n{fence}\n</details>")
        room -= len(sample) + 1
        if room < 0:
            break
        samples.append(sample)
    if samples:
        out += ["", *samples]
    return "\n".join(out) + "\n"


def strip_ignored_markdown(body):
    """Removes HTML comments and CommonMark fenced code blocks so quoted examples cannot match."""
    text = (body or "").replace("\r\n", "\n")
    text = re.sub(r"<!--[\s\S]*?-->", "", text)
    out, fence_char, fence_len = [], "", 0
    for line in text.split("\n"):
        if fence_char:
            if re.match(rf"^ {{0,3}}{re.escape(fence_char)}{{{fence_len},}}[ \t]*$", line):
                fence_char, fence_len = "", 0
            continue
        m = re.match(r"^ {0,3}(`{3,}|~{3,})", line)
        if m:
            fence_char, fence_len = m.group(1)[0], len(m.group(1))
            continue
        out.append(line)
    return "\n".join(out)


def acknowledged(body, wanted):
    """Whether a pull request's body carries the token on a `Reach:` line (excluding quotes,
    fenced code blocks, and HTML comments)."""
    cleaned = strip_ignored_markdown(body)
    found = re.findall(r"^[ \t*_`-]*Reach[*_`]*:[ \t*_`]*([0-9a-f]{12})\b", cleaned, re.M | re.I)
    return wanted in (t.lower() for t in found)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True, encoding="utf-8").strip()


def same(base, paths):
    """Whether the working tree holds what `base` does under `paths`."""
    changed = subprocess.run(["git", "diff", "--quiet", base, "--", *paths], cwd=ROOT).returncode
    if changed > 1:
        sys.exit(f"git could not compare with {base}")
    return not changed and not git("ls-files", "--others", "--exclude-standard", "--", *paths)


def base_has_reach(base):
    """Whether `base` exposes `office reach`, without swallowing git/repository errors."""
    res = subprocess.run(
        ["git", "show", f"{base}:apps/cli/src/main.rs"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    if res.returncode != 0:
        commit_ok = subprocess.run(["git", "cat-file", "-e", f"{base}^{{commit}}"], cwd=ROOT, capture_output=True)
        if commit_ok.returncode != 0:
            sys.exit(f"git could not read commit {base}: {res.stderr.strip()}")
        if "does not exist in" in res.stderr or "exists on disk, but not in" in res.stderr:
            return False
        sys.exit(f"git could not inspect {base}:apps/cli/src/main.rs: {res.stderr.strip()}")
    return "mod reach;" in res.stdout


def tree_key(base, paths):
    return hashlib.sha256("\n".join(git("rev-parse", f"{base}:{p}") for p in paths).encode("utf-8")).hexdigest()[:20]


def keep_newest(pattern, count):
    entries = []
    for p in CACHE.glob(pattern):
        try:
            entries.append((p.stat().st_mtime, p))
        except FileNotFoundError:
            pass
    entries.sort(key=lambda item: item[0], reverse=True)
    for _, old in entries[count:]:
        old.unlink(missing_ok=True)


def store(path, write):
    """Writes a cached file whole or not at all, so an interrupted run leaves nothing half-made."""
    path.parent.mkdir(parents=True, exist_ok=True)
    handle, part = tempfile.mkstemp(dir=path.parent)
    os.close(handle)
    try:
        write(Path(part))
        os.replace(part, path)
    finally:
        Path(part).unlink(missing_ok=True)


def build(tree, target):
    subprocess.run(["cargo", "build", "--locked", "--release", "-p", "office-cli"], cwd=tree, check=True,
                   env={**os.environ, "CARGO_TARGET_DIR": str(target)})


def base_engine(base, tree):
    """The base's office binary, built from its own sources once and kept."""
    binary = CACHE / f"office-{tree_key(base, SOURCES)}"
    if not binary.exists():
        print("Building the base's engine…", file=sys.stderr)
        build(tree, tree / "target")
        store(binary, lambda part: shutil.copy2(tree / "target/release/office", part))
    os.utime(binary)
    keep_newest("office-*", 3)
    return binary


def reach(binary, tree, *args):
    """Runs `office reach` on the texts of `tree`, named outright: left alone, the program reads the
    data/ beside itself, which can be another checkout's."""
    return subprocess.check_output(
        [str(binary), "reach", "-data", str(tree / "data"), *args],
        cwd=tree,
        text=True,
        encoding="utf-8",
    )


def digest(binary, tree):
    return reach(binary, tree, "-start", str(START), "-years", str(YEARS))


def base_digest(base, binary, tree):
    path = CACHE / f"cells-{START}-{YEARS}-{tree_key(base, SOURCES + TEXTS)}"
    if not path.exists():
        cells = digest(binary, tree)
        store(path, lambda part: part.write_text(cells, encoding="utf-8"))
    os.utime(path)
    keep_newest("cells-*", 5)
    return path.read_text(encoding="utf-8")


def record(binary, tree, cell, kind):
    date, hour, form = cell
    if hour == "year":
        spec = f"{date}/year/calendar"
    elif hour == "day":
        spec = f"{date}/day/{kind}"
    else:
        spec = f"{date}/{hour}/{form}"
    return json.loads(reach(binary, tree, "-show", spec))


def export_base(base, dest):
    dest.mkdir()
    paths = []
    for p in ("Cargo.toml", "Cargo.lock", "crates", "data"):
        if subprocess.run(["git", "cat-file", "-e", f"{base}:{p}"], cwd=ROOT,
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
            paths.append(p)
    apps_tree = subprocess.run(
        ["git", "ls-tree", "--name-only", base, "apps/"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    if apps_tree.returncode == 0:
        for entry in apps_tree.stdout.splitlines():
            if entry not in ("apps/ios", "apps/android"):
                paths.append(entry)
    with subprocess.Popen(
        ["git", "archive", base, *paths],
        cwd=ROOT,
        stdout=subprocess.PIPE,
    ) as archive:
        try:
            subprocess.run(["tar", "-x", "-C", str(dest)], stdin=archive.stdout, check=True)
        finally:
            if archive.stdout is not None:
                archive.stdout.close()
        if archive.wait():
            sys.exit(f"git could not export {base}")


def compute(base):
    """(token or None, one-line summary, Markdown report, status)."""
    has_reach = base_has_reach(base)
    if has_reach and same(base, SOURCES + TEXTS):
        return None, "", "**No reach.** Neither the engine nor the texts changed.\n", "none"
    one_engine = has_reach and same(base, SOURCES)
    with tempfile.TemporaryDirectory() as tmp:
        tree, head_engine = Path(tmp) / "base", Path(tmp) / "office"
        build(ROOT, TARGET)
        # A copy, since another checkout sharing the target directory may build over it.
        shutil.copy2(TARGET / "release/office", head_engine)
        if not has_reach:
            print("Base has no `office reach`; composing every hour of 2026–2053 on HEAD…", file=sys.stderr)
            text = digest(head_engine, ROOT)
            parse(text)
            wanted = hashlib.sha256(f"bootstrap {text}".encode("utf-8")).hexdigest()[:12]
            total_hours = days_covered() * len(HOURS) * len(FORMS)
            return wanted, "not compared", (
                f"**Not compared.** The base has no `office reach` yet; this branch composed all "
                f"{total_hours:,} hours of {START}–{START + YEARS - 1} cleanly.\n"), "not-compared"
        if one_engine != same(base, SOURCES):
            sys.exit("The engine's sources changed while it was being built; run this again.")
        export_base(base, tree)
        engine = head_engine if one_engine else base_engine(base, tree)
        print("Composing every hour of 2026–2053, before and after…", file=sys.stderr)
        before, base_cells, base_names, base_merges = parse(base_digest(base, engine, tree))
        text = digest(head_engine, ROOT)
        after, head_cells, head_names, head_merges = parse(text)
        if before != after:
            # Nothing says what moved, so the token stands for everything the change composes.
            wanted = hashlib.sha256(f"{before} {text}".encode("utf-8")).hexdigest()[:12]
            return wanted, "not comparable", (
                f"**Not comparable.** `office reach` changed what it hashes (`{before[0]}` to `{after[0]}`), "
                "so this check cannot say what moved. Change that in a pull request of its own, which moves "
                "nothing else.\n"), "not-comparable"
        moved = compare(base_cells, head_cells)
        merge_diff = compare_merges(base_merges, head_merges)

        def show(kind, cell):
            before_rec = record(engine, tree, cell, kind) if cell in base_cells else None
            after_rec = record(head_engine, ROOT, cell, kind) if cell in head_cells else None
            return difference(kind, before_rec, after_rec)

        text = report(moved, {**base_names, **head_names}, show, merge_diff=merge_diff)
    has_merges = bool(merge_diff[0] or merge_diff[1])
    if not moved and not has_merges:
        return None, "", text, "none"
    return token(moved, base_cells, head_cells, merge_diff=merge_diff), summary(rows(moved), moved, merge_diff=merge_diff), text, "moved"


def resolve_base(base_arg):
    if base_arg:
        return git("rev-parse", "--verify", f"{base_arg}^{{commit}}")
    for ref in ("origin/master", "master"):
        if subprocess.run(["git", "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}"], cwd=ROOT,
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
            return git("merge-base", "HEAD", ref)
    sys.exit("Could not find origin/master or master; pass --base COMMIT.")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--base", help="commit to compare with (default: where this branch left origin/master)")
    parser.add_argument("--output", type=Path, help="write the report here as well")
    parser.add_argument("--json-out", type=Path, help="write machine-readable reach metadata JSON here")
    parser.add_argument("--ack", type=Path, help="file holding the pull request's body; fail unless it acknowledges the reach")
    parser.add_argument("--raw", action="store_true", help="omit the acknowledgement footer from the report")
    args = parser.parse_args()
    base = resolve_base(args.base)
    head_tree = git("rev-parse", "HEAD^{tree}")
    wanted, short, text, status = compute(base)
    line = f"Reach: {wanted} ({short})" if wanted and short else (f"Reach: {wanted}" if wanted else "")
    known = not wanted or args.ack is None or acknowledged(args.ack.read_text(encoding="utf-8"), wanted)
    if wanted and not args.raw:
        text += ("\nThe pull request's body acknowledges this reach.\n" if args.ack and known else
                 f"\nIf this is what the change is meant to move, say so with this line in the pull request's body:\n\n```\n{line}\n```\n")
    print(text)
    if args.output:
        args.output.write_text(text, encoding="utf-8")
    if args.json_out:
        meta = {
            "status": status,
            "token": wanted or "",
            "summary": short,
            "base": base,
            "head_tree": head_tree,
        }
        args.json_out.write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    if not known:
        sys.exit("The pull request's body does not acknowledge this reach.")


if __name__ == "__main__":
    main()
