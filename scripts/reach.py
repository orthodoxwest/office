#!/usr/bin/env python3
"""Compare a full composition sweep of the working tree to a Git revision."""

import argparse
from collections import Counter
from datetime import date, timedelta
import difflib
import html
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
INVENTORY = ROOT / "tests/fixtures/commemoration-merges.tsv"
START, YEARS = 2026, 28
# Independent of the producer. Adding a form or an hour requires accounting for both sides.
HOURS = "matins lauds prime terce sext none vespers compline prime-martyrology".split()
FORMS = "private deacon priest".split()
GROUPS = ("words", "presentation", "sources", "decisions")
HASH = re.compile("[0-9a-f]{16}")
MERGE_HEADER = "surface\twinner\trule\tdetail\n"


def records(stream, merges, start=START, years=YEARS):
    """Demand the exact ordered grid, including leap days and every declared merge."""
    def row(key, fields):
        raw = stream.readline()
        values = raw.rstrip("\n").split("\t")
        if not raw.endswith("\n") or len(values) != len(key) + fields or values[:len(key)] != list(key):
            raise ValueError(f"Expected {'/'.join(key)} with {fields} fields, got {raw[:140]!r}")
        return values[len(key):]

    def hashes(values):
        if not all(map(HASH.fullmatch, values)):
            raise ValueError(f"Invalid Reach hash in {values!r}")
        return values

    row(("office-reach/2", str(start), str(years)), 0)
    for year in range(start, start + years):
        yield f"{year}/year/calendar", hashes(row((str(year), "year"), 1)), 0
        current = date(year, 1, 1)
        while current.year == year:
            day = current.isoformat()
            calendar, office, count = row((day, "day"), 3)
            if not re.fullmatch(r"0|[1-9][0-9]*", count):
                raise ValueError(f"Invalid commemoration count on {day}")
            for _ in range(int(count)):
                surface, winner, rule, detail = row((day, "merge"), 4)
                if (surface not in ("occurrence", "vespers") or not winner or not detail or
                        rule not in ("commemoration:matches-winner", "commemoration:duplicate-name")):
                    raise ValueError(f"Invalid commemoration on {day}")
                merges[day, surface, winner, rule, detail] += 1
            yield f"{day}/day/calendar", hashes([calendar]), 0
            yield f"{day}/day/office", hashes([office]), 0
            for hour in HOURS:
                for form in FORMS:
                    *groups, sample = hashes(row((day, hour, form), len(GROUPS) + 1))
                    yield f"{day}/{hour}/{form}", groups, int(sample, 16)
            current += timedelta(days=1)
    if stream.read(1):
        raise ValueError("Unexpected data after the last Reach record")


def compare(before, after, index):
    """Index every changed category, including sources and decisions alongside wording."""
    counts = Counter()
    samples = Counter()
    examples = {}
    index.write("cell\tgroup\tbefore\tafter\tsample_key\n")
    for (cell, old, a), (other, new, b) in zip(before, after, strict=True):
        if cell != other:
            raise ValueError(f"Mismatched Reach cells {cell} and {other}")
        if old == new:
            continue
        _, hour, form = cell.split("/")
        groups = GROUPS if hour in HOURS else (form,)
        changed = []
        # Only a sampling hint. It never determines equality or gates a merge.
        key = f"{(b - a) % (1 << 64):016x}"
        for group, left, right in zip(groups, old, new, strict=True):
            if left != right:
                index.write(f"{cell}\t{group}\t{left}\t{right}\t{key}\n")
                counts[hour, group] += 1
                changed.append(group)
        pattern = (hour, tuple(changed), key)
        samples[pattern] += 1
        examples.setdefault(pattern, cell)
    ordered = samples.most_common()
    # Include uncommon edits even when they fall in the middle of a broad change.
    chosen = dict.fromkeys(k for k, _ in ordered[:4] + ordered[-4:])
    return counts, sum(samples.values()), [examples[k] for k in chosen]


def inventory(merges):
    pairs = sorted({row[1:] for row in merges})
    return MERGE_HEADER + "".join("\t".join(row) + "\n" for row in pairs)


def merge_report(out, before, after):
    with (out / "commemorations.tsv").open("w") as f:
        f.write("before\tafter\tdate\t" + MERGE_HEADER)
        for row in sorted(before.keys() | after.keys()):
            f.write(f"{before[row]}\t{after[row]}\t" + "\t".join(row) + "\n")
    actual = inventory(after)
    (out / INVENTORY.name).write_text(actual)
    return "".join(difflib.unified_diff(INVENTORY.read_text().splitlines(True), actual.splitlines(True),
                                        fromfile=INVENTORY.name, tofile="composed"))


def show(command, cells):
    result = subprocess.check_output([*command, "-show", ",".join(cells)], text=True)
    records = [json.loads(line) for line in result.splitlines()]
    if len(records) != len(cells):
        raise ValueError("Wrong number of records from office reach -show")
    return [json.dumps(record, indent=2, ensure_ascii=False, sort_keys=True).splitlines(True) for record in records]


def differences(before, after, cells):
    if not cells:
        return {}
    result = {}
    for cell, old, new in zip(cells, show(before, cells), show(after, cells), strict=True):
        result[cell] = "".join(difflib.unified_diff(old, new, f"a/{cell}", f"b/{cell}", n=2))
    return result


def report(base, head, counts, total, examples, before, after, mismatch):
    lines = [
        "## Office Reach", "", f"Compared `{base}` → `{head}`.",
        f"Both sides completed {START}–{START + YEARS - 1}, including Matins and Prime with and without the Martyrology.",
        f"**{total:,} changed records** across all three forms. Review the changes before queueing.", "",
        f"Fuzzy commemorations — {sum(after.values())} sightings, {sum((after - before).values())} added, "
        f"{sum((before - after).values())} removed.",
    ]
    if mismatch:
        lines += ["", "**The commemoration inventory changed. Review the diff in the job log and artifact.**"]
    if counts:
        columns = ("calendar", "office", *GROUPS)
        lines += ["", "| Record | " + " | ".join(columns) + " |", "|---|" + "---:|" * len(columns)]
        for hour in ("year", "day", *HOURS):
            if any(counts[hour, name] for name in columns):
                lines.append(f"| {hour} | " + " | ".join(f"{counts[hour, name]:,}" for name in columns) + " |")
    lines += ["", "Download **office-reach** for every changed field group in `changes.tsv`, the dated "
              "commemorations, and unabridged example diffs."]
    if examples:
        lines += ["", f"Inspect a changed cell from the candidate checkout with "
                  f"`make reach BASE={base} SHOW={next(iter(examples))}`."]
    for cell, diff in examples.items():
        excerpt = diff[:2000] + ("\n… see examples.diff" if len(diff) > 2000 else "")
        lines += ["", f"<details><summary>{cell}</summary>", "", f"<pre>{html.escape(excerpt)}</pre>", "", "</details>"]
    return "\n".join(lines) + "\n"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def ci_base(event, payload, sha, parents):
    if event in ("pull_request", "merge_group"):
        if len(parents) != 2:
            raise ValueError("Expected a two-parent test merge")
        if event == "pull_request":
            pr = payload["pull_request"]
            if parents != [pr["base"]["sha"], pr["head"]["sha"]]:
                raise ValueError("Wrong parents for PR test merge")
        elif sha != payload["merge_group"]["head_sha"]:
            raise ValueError("Wrong merge group head")
        # A queued predecessor can be newer than merge_group.base_sha.
        return parents[0]
    if event == "workflow_dispatch":
        base = payload.get("inputs", {}).get("base_sha")
        if base:
            if not re.fullmatch("[0-9a-f]{40}", base):
                raise ValueError("Invalid dispatch base SHA")
            return base
    elif event != "push":
        raise ValueError(f"Unsupported CI event {event}")
    return parents[0]


def build_base(base, tree, target):
    # Use fresh mtimes even for an older commit. A cached Cargo target is only a build
    # accelerator, never the source of comparison data.
    with tempfile.TemporaryFile() as archive:
        subprocess.run(["git", "archive", base], cwd=ROOT, stdout=archive, check=True)
        archive.seek(0)
        subprocess.run(["tar", "-xm", "-C", tree], stdin=archive, check=True)
    cli = tree / "apps/cli/src"
    if not (cli / "reach.rs").exists():
        # Bridge the cutover only. Compile the reporter against the parent's own
        # crates, lockfile and data, including on the first PR and queue runs.
        if not (cli / "parity.rs").is_file() or not (tree / "tests/fixtures/golden/parity-snapshot.json").is_file():
            raise ValueError("Base has no Reach producer or legacy parity snapshot")
        for name in ("main.rs", "dump.rs", "reach.rs"):
            shutil.copyfile(ROOT / "apps/cli/src" / name, cli / name)
    subprocess.run(["cargo", "build", "--locked", "--release", "-p", "office-cli", "--target-dir", target],
                   cwd=tree, check=True)
    return [target / "release/office", "reach", "-data", tree / "data"]


def run(args, tree):
    head = git("rev-parse", "HEAD")
    if args.ci:
        if head != os.environ["GITHUB_SHA"]:
            raise ValueError("CI checkout does not match the event")
        args.base = ci_base(os.environ["GITHUB_EVENT_NAME"], json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text()),
                            head, git("show", "-s", "--format=%P", "HEAD").split())
    base = git("rev-parse", "--verify", "--end-of-options", args.base + "^{commit}")
    target = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")
    before = build_base(base, tree, target if args.ci else target / "reach-base")
    after = [ROOT / "office", "reach", "-data", ROOT / "data"]
    if args.show:
        print("".join(differences(before, after, args.show.split(",")).values()) or "No change.")
        return
    streams = []
    for name, command in (("base", before), ("candidate", after)):
        print(f"Composing {name}", flush=True)
        path = tree / f"{name}.tsv"
        with path.open("w") as f:
            subprocess.run([*command, "-start", str(START), "-years", str(YEARS)], stdout=f, check=True)
        streams.append(path)
    out = ROOT / "output/reach"
    out.mkdir(parents=True, exist_ok=True)
    old, new = Counter(), Counter()
    with streams[0].open() as a, streams[1].open() as b, (out / "changes.tsv").open("w") as index:
        counts, total, cells = compare(records(a, old), records(b, new), index)
    mismatch = merge_report(out, old, new)
    examples = differences(before, after, cells)
    (out / "examples.diff").write_text("".join(examples.values()))
    summary = report(base, head if args.ci else "working tree", counts, total, examples, old, new, mismatch)
    (out / "summary.md").write_text(summary)
    if args.ci:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as f:
            f.write(summary)
    else:
        print(summary)
    if mismatch:
        sys.exit(mismatch + "Review each changed commemoration before updating tests/fixtures/commemoration-merges.tsv.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", default="origin/master", help="local comparison revision")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--ci", action="store_true", help="compare the CI checkout to its event base")
    mode.add_argument("--show", help="show full diffs for comma-separated cells instead of sweeping")
    with tempfile.TemporaryDirectory() as temp:
        run(parser.parse_args(), Path(temp))
