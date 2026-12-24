#!/usr/bin/env python3
"""Say which days, hours and prayer forms a change moves, against the commit it is based on.

  scripts/reach.py [--base COMMIT] [--output FILE] [--ack FILE]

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
TARGET = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")
CACHE = Path(os.environ.get("REACH_CACHE") or Path.home() / ".cache/office-reach")
START, YEARS = 2026, 28
# What the command line's engine is built from, and what it reads.
SOURCES = ["Cargo.toml", "Cargo.lock", "crates", "apps/cli"]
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


class NotComparable(Exception):
    """The two sides hash different things."""


def parse(text):
    """`office reach` output: ((START, YEARS, FORMAT), {cell: hashes}, {date: celebration})."""
    lines = text.splitlines()
    header = tuple(lines[0].split("\t"))
    cells, names = {}, {}
    for line in lines[1:]:
        fields = line.split("\t")
        if fields[1] == "year":
            cells[(fields[0], "year", "")] = fields[2:]
        elif fields[1] == "day":
            cells[(fields[0], "day", "")] = fields[2:4]
            names[fields[0]] = fields[4]
        else:
            cells[tuple(fields[:3])] = fields[3:]
    return header, cells, names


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


def token(moved, base, head):
    """Covers the cells and their hashes on both sides, so other words in the same places, or the
    same words over a base that has since moved there, are a new reach."""
    lines = sorted("\t".join([*cell, *base.get(cell, ["-"]), *head.get(cell, ["-"])]) for cell in moved)
    return hashlib.sha256("\n".join(lines).encode()).hexdigest()[:12]


def reported(kinds):
    """The kinds a cell is listed under. Changed words change what is displayed too, and any change
    to an hour tends to change its trace: the lesser kinds are listed only where they moved alone."""
    for kind in HOUR_KINDS:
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
    return sum(366 if y % 4 == 0 else 365 for y in range(START, START + YEARS))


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
            if kind != "year" and cell not in chosen:
                chosen.append(cell)
    return chosen


def summary(table, moved):
    """One line for the pull request's body, beside the token."""
    dates = {cell[0] for cell in moved if len(cell[0]) == 10}
    kinds = [KINDS[k] for k in KINDS if any(r[0] == k for r in table)]
    return f"{'; '.join(kinds)}: {len(moved):,} cells on {len(dates):,} days"


def report(moved, names, show):
    """The Markdown report. `show(kind, cell)` gives a cell's difference, as lines."""
    if not moved:
        return "**No reach.** Every hour of 2026–2053 composes as it did.\n"
    table = rows(moved)
    hours = sum(cell[1] in HOURS for cell in moved)
    days = len({cell[0] for cell in moved if len(cell[0]) == 10})
    out = [f"**{hours:,} of {days_covered() * len(HOURS) * len(FORMS):,} composed hours move, "
           f"on {days:,} of {days_covered():,} days** (2026–2053, each prayer form counted).", "",
           "| What | Hour | Days | Which | The office of those days |", "|---|---|---|---|---|"]
    for kind, hour_names, forms, dates in table[:40]:
        form = "" if len(forms) in (0, 3) else f" ({' and '.join(forms)})"
        name = "" if kind in ("calendar", "office", "year") else title(hour_names) + form
        of = "" if kind == "year" else offices(dates, names).replace("|", "\\|")
        out.append(f"| {KINDS[kind]} | {name} | {len(dates):,} | {when(dates)} | {of} |")
    if len(table) > 40:
        out.append(f"\n… and {len(table) - 40} more rows.")
    seen, samples, room = set(), [], REPORT_LIMIT - sum(map(len, out))
    for kind, date, hour, form in pick(table)[:3 * SAMPLES]:
        if len(samples) == SAMPLES:
            break
        diff = show(kind, (date, hour, form))
        # The same words changed on another day are the same difference, whatever stands around them.
        edits = tuple(x for x in diff if x.startswith(("-", "+")))
        if not edits or edits in seen:
            continue
        seen.add(edits)
        where = f"{date} {KINDS[kind].lower()}" if hour == "day" else f"{hour.capitalize()} {date} ({form}), {KINDS[kind].lower()}"
        fence = "`" * max(3, 1 + max(map(len, re.findall("`+", "\n".join(diff))), default=0))
        sample = (f"<details><summary>{where}</summary>\n\n{fence}diff\n" + "\n".join(diff) + f"\n{fence}\n</details>")
        room -= len(sample) + 1
        if room < 0:
            break
        samples.append(sample)
    if samples:
        out += ["", *samples]
    return "\n".join(out) + "\n"


def acknowledged(body, wanted):
    """Whether a pull request's body carries the token on a `Reach:` line."""
    found = re.findall(r"^[\s>*_`-]*Reach[*_`]*:[\s*_`]*([0-9a-f]{12})\b", body or "", re.M | re.I)
    return wanted in (t.lower() for t in found)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def same(base, paths):
    """Whether the working tree holds what `base` does under `paths`."""
    changed = subprocess.run(["git", "diff", "--quiet", base, "--", *paths], cwd=ROOT).returncode
    if changed > 1:
        sys.exit(f"git could not compare with {base}")
    return not changed and not git("ls-files", "--others", "--exclude-standard", "--", *paths)


def tree_key(base, paths):
    return hashlib.sha256("\n".join(git("rev-parse", f"{base}:{p}") for p in paths).encode()).hexdigest()[:20]


def keep_newest(pattern, count):
    for old in sorted(CACHE.glob(pattern), key=lambda p: p.stat().st_mtime, reverse=True)[count:]:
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
    return subprocess.check_output([str(binary), "reach", "-data", str(tree / "data"), *args], cwd=tree, text=True)


def digest(binary, tree):
    return reach(binary, tree, "-start", str(START), "-years", str(YEARS))


def base_digest(base, binary, tree):
    path = CACHE / f"cells-{START}-{YEARS}-{tree_key(base, SOURCES + TEXTS)}"
    if not path.exists():
        cells = digest(binary, tree)
        store(path, lambda part: part.write_text(cells))
    os.utime(path)
    keep_newest("cells-*", 5)
    return path.read_text()


def record(binary, tree, cell, kind):
    date, hour, form = cell
    return json.loads(reach(binary, tree, "-show", f"{date}/{hour}/{kind if hour == 'day' else form}"))


def compute(base):
    """(token or None, one-line summary, Markdown report)."""
    if same(base, SOURCES + TEXTS):
        return None, "", "**No reach.** Neither the engine nor the texts changed.\n"
    if subprocess.run(["git", "cat-file", "-e", f"{base}:apps/cli/src/reach.rs"], cwd=ROOT, stderr=subprocess.DEVNULL).returncode:
        return None, "", "**Not compared.** The base has no `office reach` to compare with.\n"
    one_engine = same(base, SOURCES)
    with tempfile.TemporaryDirectory() as tmp:
        tree, head_engine = Path(tmp) / "base", Path(tmp) / "office"
        build(ROOT, TARGET)
        # A copy, since another checkout sharing the target directory may build over it.
        shutil.copy2(TARGET / "release/office", head_engine)
        if one_engine != same(base, SOURCES):
            sys.exit("The engine's sources changed while it was being built; run this again.")
        # The workspace's manifests name every app, so the whole of apps/ comes along.
        tree.mkdir()
        archive = subprocess.Popen(["git", "archive", base, "Cargo.toml", "Cargo.lock", "crates", "apps", "data"],
                                   cwd=ROOT, stdout=subprocess.PIPE)
        subprocess.run(["tar", "-x", "-C", str(tree)], stdin=archive.stdout, check=True)
        if archive.wait():
            sys.exit(f"git could not export {base}")
        engine = head_engine if one_engine else base_engine(base, tree)
        print("Composing every hour of 2026–2053, before and after…", file=sys.stderr)
        before, base_cells, base_names = parse(base_digest(base, engine, tree))
        text = digest(head_engine, ROOT)
        after, head_cells, head_names = parse(text)
        if before != after:
            # Nothing says what moved, so the token stands for everything the change composes.
            wanted = hashlib.sha256(f"{before} {text}".encode()).hexdigest()[:12]
            return wanted, "not comparable", (
                f"**Not comparable.** `office reach` changed what it hashes (`{before[0]}` to `{after[0]}`), "
                "so this check cannot say what moved. Change that in a pull request of its own, which moves "
                "nothing else.\n")
        moved = compare(base_cells, head_cells)

        def show(kind, cell):
            return difference(kind, record(engine, tree, cell, kind), record(head_engine, ROOT, cell, kind))

        text = report(moved, {**base_names, **head_names}, show)
    if not moved:
        return None, "", text
    return token(moved, base_cells, head_cells), summary(rows(moved), moved), text


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--base", help="commit to compare with (default: where this branch left origin/master)")
    parser.add_argument("--output", type=Path, help="write the report here as well")
    parser.add_argument("--ack", type=Path, help="file holding the pull request's body; fail unless it acknowledges the reach")
    args = parser.parse_args()
    base = git("rev-parse", "--verify", f"{args.base}^{{commit}}") if args.base else git("merge-base", "HEAD", "origin/master")
    wanted, short, text = compute(base)
    line = f"Reach: {wanted} ({short})" if wanted else ""
    known = not wanted or args.ack is None or acknowledged(args.ack.read_text(), wanted)
    if wanted:
        text += ("\nThe pull request's body acknowledges this reach.\n" if args.ack and known else
                 f"\nIf this is what the change is meant to move, say so with this line in the pull request's body:\n\n```\n{line}\n```\n")
    print(text)
    if args.output:
        args.output.write_text(text)
    if not known:
        sys.exit("The pull request's body does not acknowledge this reach.")


if __name__ == "__main__":
    main()
