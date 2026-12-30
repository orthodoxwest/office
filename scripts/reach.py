#!/usr/bin/env python3
"""Compare a full composition sweep of the working tree to a Git revision."""

import argparse
from collections import Counter
from datetime import date, timedelta
import difflib
import html
import io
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
PAIR_HEADER = "rule\tkept_id\tkept_key\tdropped_id\tdropped_key\n"
LEGACY_HEADER = "surface\tprincipal\trule\tdropped_id\n"


def records(stream, merges, start=START, years=YEARS, *, legacy=False):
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

    row(("office-reach/2" if legacy else "office-reach/3", str(start), str(years)), 0)
    for year in range(start, start + years):
        yield f"{year}/year/calendar", hashes(row((str(year), "year"), 1)), 0
        current = date(year, 1, 1)
        while current.year == year:
            day = current.isoformat()
            calendar, office, count = row((day, "day"), 3)
            if not re.fullmatch(r"0|[1-9][0-9]*", count):
                raise ValueError(f"Invalid commemoration count on {day}")
            for _ in range(int(count)):
                fields = row((day, "merge"), 4 if legacy else 7)
                surface, principal, rule, *participants = fields
                if (surface not in ("occurrence", "vespers") or not all(participants) or
                        rule not in ("commemoration:matches-winner", "commemoration:duplicate-name")):
                    raise ValueError(f"Invalid commemoration on {day}")
                # Two commemorations can match on a day or at Vespers without a principal.
                # The legacy reporter only knew the displayed feast and the dropped ID.
                if rule == "commemoration:matches-winner" and (not principal or (not legacy and principal != participants[0])):
                    raise ValueError(f"Invalid commemoration principal on {day}")
                merges[(day, *fields)] += 1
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
    # Date, frequency and the surrounding principal are context. A principal that
    # actually participates in a match is always pinned as the kept feast.
    pairs = sorted({(surface, *pair) for day, surface, principal, *pair in merges})
    return "surface\t" + PAIR_HEADER + "".join("\t".join(row) + "\n" for row in pairs)


def legacy_projection(merges):
    """Compare the evidence common to a legacy base and its candidate."""
    result = Counter()
    for row, count in merges.items():
        if len(row) == 5:
            day, surface, principal, rule, dropped = row
        else:
            day, surface, principal, rule, _, _, dropped, _ = row
        # The displayed feast can be assigned after deduplication (Saturday BVM).
        # Only a matches-winner decision actually compared against the principal.
        if rule == "commemoration:duplicate-name":
            principal = ""
        result[day, surface, principal, rule, dropped] += count
    return result


def dated_report(path, header, before, after):
    with path.open("w") as f:
        f.write("before\tafter\tdate\t" + header)
        for row in sorted(before.keys() | after.keys()):
            f.write(f"{before[row]}\t{after[row]}\t" + "\t".join(row) + "\n")


def lf_lines(text):
    # Unlike str.splitlines(), keep U+0085, U+2028 and U+2029 inside a name or JSON string.
    return io.StringIO(text).readlines()


def merge_report(out, before, after, *, legacy=False):
    if legacy:
        dated_report(out / "commemorations.tsv", LEGACY_HEADER, legacy_projection(before), legacy_projection(after))
        with (out / "candidate-commemorations.tsv").open("w") as f:
            f.write("count\tdate\tsurface\tprincipal\t" + PAIR_HEADER)
            for row, count in sorted(after.items()):
                f.write(f"{count}\t" + "\t".join(row) + "\n")
    else:
        (out / "candidate-commemorations.tsv").unlink(missing_ok=True)
        dated_report(out / "commemorations.tsv", "surface\tprincipal\t" + PAIR_HEADER, before, after)
    actual = inventory(after)
    (out / INVENTORY.name).write_text(actual)
    return "".join(difflib.unified_diff(lf_lines(INVENTORY.read_text()), lf_lines(actual),
                                        fromfile=INVENTORY.name, tofile="composed"))


def show(command, cells):
    result = subprocess.check_output([*command, "-show", ",".join(cells)]).decode("utf-8")
    if not result.endswith("\n"):
        raise ValueError("Unterminated record from office reach -show")
    records = lf_lines(result)
    if len(records) != len(cells):
        raise ValueError("Wrong number of records from office reach -show")
    return [lf_lines(json.dumps(json.loads(record), indent=2, ensure_ascii=False, sort_keys=True) + "\n")
            for record in records]


def differences(before, after, cells):
    if not cells:
        return {}
    result = {}
    for cell, old, new in zip(cells, show(before, cells), show(after, cells), strict=True):
        result[cell] = "".join(difflib.unified_diff(old, new, f"a/{cell}", f"b/{cell}", n=2))
    return result


def report(base, head, counts, total, examples, before, after, mismatch, *, legacy=False, note=""):
    if legacy:
        before, after = legacy_projection(before), legacy_projection(after)
    lines = ["## Office Reach", "", f"Compared `{base}` → `{head}`."]
    if note:
        lines += ["", note, ""]
    lines += [
        f"Both sides completed {START}–{START + YEARS - 1}, including Matins and Prime with and without the Martyrology.",
        f"**{total:,} changed records** across all three forms. Review the changes before queueing.", "",
        f"Fuzzy commemorations — {sum(after.values())} sightings, {sum((after - before).values())} added, "
        f"{sum((before - after).values())} removed.",
    ]
    if legacy:
        lines += ["The legacy comparison uses date, surface, rule and dropped ID, plus the principal for "
                  "`matches-winner`. See `candidate-commemorations.tsv` for the full matches "
                  "checked against the reviewed inventory."]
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


def ci_comparison(event, payload, sha, parents, dispatch_merge_base=""):
    """Select the baseline and describe comparisons made outside a test merge."""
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
        return parents[0], ""
    if event == "workflow_dispatch":
        base = payload.get("inputs", {}).get("base_sha")
        if base:
            if not re.fullmatch("[0-9a-f]{40}", base):
                raise ValueError("Invalid dispatch base SHA")
            if not dispatch_merge_base:
                return base, ("**Direct dispatch comparison.** The common ancestor was unavailable. "
                              "Changes on the supplied base alone can appear as reversals. "
                              "Check the PR or queue merge before attributing them to this branch.")
            if not re.fullmatch("[0-9a-f]{40}", dispatch_merge_base):
                raise ValueError("Invalid dispatch merge base SHA")
            return dispatch_merge_base, ("**Dispatched branch comparison.** The baseline is the common ancestor "
                                         f"of the pushed head and the requested base `{base}`. "
                                         "The queue tests the actual merge.")
        return parents[0], "**Dispatched branch comparison.** No base was supplied. Compared with the first parent."
    if event != "push":
        raise ValueError(f"Unsupported CI event {event}")
    return parents[0], ""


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
        (cli / "reach").mkdir(exist_ok=True)
        shutil.copyfile(ROOT / "scripts/reach_legacy.rs", cli / "reach/merges.rs")
    subprocess.run(["cargo", "build", "--locked", "--release", "-p", "office-cli", "--target-dir", target],
                   cwd=tree, check=True)
    return [target / "release/office", "reach", "-data", tree / "data"]


def run(args, tree):
    head = git("rev-parse", "HEAD")
    note = ""
    if args.ci:
        if head != os.environ["GITHUB_SHA"]:
            raise ValueError("CI checkout does not match the event")
        args.base, note = ci_comparison(
            os.environ["GITHUB_EVENT_NAME"], json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text()),
            head, git("show", "-s", "--format=%P", "HEAD").split(), os.environ.get("REACH_DISPATCH_MERGE_BASE", ""))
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
        # Only the base can use the older evidence format. The hash grid is identical.
        legacy = a.readline().startswith("office-reach/2\t")
        a.seek(0)
        counts, total, cells = compare(records(a, old, legacy=legacy), records(b, new), index)
    mismatch = merge_report(out, old, new, legacy=legacy)
    examples = differences(before, after, cells)
    (out / "examples.diff").write_text("".join(examples.values()))
    summary = report(base, head if args.ci else "working tree", counts, total, examples, old, new, mismatch, legacy=legacy, note=note)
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
