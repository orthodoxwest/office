#!/usr/bin/env python3
"""Regenerate the text snapshots in tests/fixtures/golden/ with the Rust executable.

The file names choose what is composed: HOUR-DATE.txt or ordo-YEAR.txt. `cargo test` compares them
(crates/render-text/tests/golden.rs and crates/ordo/tests/golden.rs). They are a planned sample to
read, each hour on a few kinds of day; `make reach` is what shows every day a change moves.
"""
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parent.parent
GOLDEN = ROOT / "tests/fixtures/golden"
# `make build`'s copy: the program reads the data/ beside itself, so one in a target directory shared
# with another checkout could read that checkout's.
OFFICE = ROOT / "office"


def main():
    paths = sorted(GOLDEN.iterdir())
    if len(paths) < 40:
        raise RuntimeError(f"expected at least 40 golden fixtures in {GOLDEN}, found {len(paths)}")
    for path in paths:
        match = re.fullmatch(r"([a-z]+)-(\d{4}(?:-\d{2}-\d{2})?)\.txt", path.name)
        if not match:
            raise ValueError(f"unrecognized golden: {path.name}")
        # Only replace a golden after the entire command succeeds.
        path.write_bytes(subprocess.check_output([str(OFFICE), *match.groups()], cwd=ROOT))
        print(f"updated {path.name}", flush=True)


if __name__ == "__main__":
    main()
