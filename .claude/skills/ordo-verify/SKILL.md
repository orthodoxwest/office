---
name: ordo-verify
description: Assess calendar and composed-office parity against local archdiocesan ordos, diagnose discrepancies, and verify calendar, engine, or corpus repairs.
---

# Ordo verification

Establish whether the app supplies the appointed office. A perfect match to
an error-bearing PDF is not the target; a difference is a finding to diagnose.

## Authority and evidence

Locate the available ordos in the resources directory (in a cloud session of the
Daily Office project: the PDFs at the root of `/mnt/project-files/`, text extracts in
`/mnt/project-files/sources/ordos/`; there is no 2020 ordo); use the newest local
archdiocesan ordo for current practice. Set the comparison year explicitly
rather than relying on script defaults. Older ordos are comparison witnesses,
not grounds for overriding a newer appointment. A closed issue or an old
classification is not itself a clergy ruling.

When the current ordo conflicts with the Diurnal, normative rubrics, or older
ordos, document the conflict for clergy and leave the affected entries
unapplied. Distinguish confirmed app defects, proposed printed errata, and
unresolved source conflicts. Independently check computus discrepancies by
arithmetic and the stated calendar convention. Do not reproduce a numerical
error to improve agreement.

Read the printed page when an extracted instruction, scope, or wording is in
doubt. Keep PDFs outside Git and generated evidence under ignored `output/`.
Use `scripts/diurnal-pages.py` to locate and inspect page images, and attest
any text change with `office review attest` (see [REVIEWING.md](../../../REVIEWING.md)).
Source verification does not certify an appointment or composed office.

## Capture a reproducible comparison

Work from the checkout being assessed and build its binary. Record its commit,
local changes, PDF hash, target year, and default/scoped calendar being compared.
Locate resources explicitly in a worktree; they may not be at `../resources`.
Set `ORDO_YEAR`, `ORDO_RESOURCES`, and a fresh `ORDO_RUN` beneath `output/`:

```bash
make build
mkdir -p "$ORDO_RUN"
pdftotext -layout "$ORDO_RESOURCES/$ORDO_YEAR-ordo.pdf" "$ORDO_RUN/reference.txt"
./office ordo "$ORDO_YEAR" > "$ORDO_RUN/ours.txt"
./office rubrics "$ORDO_YEAR" > "$ORDO_RUN/rubrics.tsv"
python3 scripts/project-status.py --year "$ORDO_YEAR" --resources "$ORDO_RESOURCES" \
  --output "$ORDO_RUN" --offline
```

The status command writes Markdown, JSON, and a finding CSV. `--offline` skips
its optional GitHub query; check the current ruling issue when adjudicating a
finding. The triage ledger is `data/review/ordo-triage.csv`; reassess stale
classifications instead of inheriting them as facts.

For focused diagnostics, `python3 scripts/ordo-compare.py COMMAND REFERENCE APP`
accepts `calendar`, `colors`, and `vespers` with `ours.txt`; `rubrics`,
`commemorations`, `antiphons`, `collects` and `matins` use `rubrics.tsv`. `matins`
compares the lesson count (read from the structure when the line prints none), *Te Deum*
where the ordo prints it (16 days a year in 2017–2019, a handful since), and the invitatory
and hymn where the ordo names their common or cites a page (a Common's starred page, or a
season's own, which our seasonal text must match); it lists the lines it cannot compare, those that contradict
themselves (2026's summer saints: "III Lessons / … Short Lesson from Vita") and those
the text layer ran into another day's. Prefer commemoration names
to presence/absence alone. `collects` compares each commemoration's collect with the
Diurnal page (and quoted opening words) of the ordo's "Col. NNN", by way of the page in
`data/review/provenance.csv`; only the 2023 and later ordos cite collect pages. The generated ordo's Tabula supports separate checks
of computus and moveable dates.

## Diagnose before repairing

First check the comparison's boundaries: all expected dates parsed, no next-year
or appendix contamination, the default office separated from optional offices,
and titles/quotes/commemoration lists extracted correctly. Missing I/II Vespers
notation makes ownership unasserted; it is not an assertion of a different owner.
Known parser defects belong in regression tests, not a growing exceptions list
in this skill.

For a substantive discrepancy, connect the printed appointment to the actual
civil date, hour, liturgical owner, requested slot, selected source, and fallback
path. A verified text can still be selected for the wrong office. Useful tools:

```bash
./office review explain HOUR YYYY-MM-DD
./office review provenance -start "$ORDO_YEAR" -years 1 \
  > "$ORDO_RUN/provenance.txt"
```

Inspect the rendered hour as well as its resolution evidence. Check I versus II
Vespers, seasonal/ProperID redirects, outgoing versus incoming commemorations,
and whether a proper ends at None. When changing a resolver, examine its other
affected slots; repairing one fallback can expose a missing hour-specific proper.
Group symptoms by supported cause and retain date-level evidence. Keep evolving
findings and errata in run reports, the triage ledger, and relevant issues.

## Verify and report

Freeze before/after outputs and use the **same comparator** on both. If the
comparator changes, reprocess the frozen baseline too; report measurement
corrections separately from application repairs. Check newly introduced and
changed discrepancies, not only the net count.

After implementation, use direct appointment/boundary regressions, inspect
rendered changes, and run the repository's required checks. Refresh golden
snapshots after reviewing why they changed. A documentation-only skill edit
does not require a new annual parity sweep.

Report comparable assertions, differences, cleared repair targets, and remaining
uncertainty. For an engine or rule change, run the before/after comparison for
every local ordo year, not just the one that prompted it, and state whether the
change strictly improves parity: give strict agreement and agreement with known
ordo errors excused side by side, and list any newly introduced differences. A
fix keyed to a single year is not acceptable; generalize it or file a ruling.
Keep these measures distinct:

- Headline/incipit matches do not verify ranks, full wording, collects, psalmody,
  or complete office structure. Mass is outside the comparison. Matins is compared
  for its form (lessons, *Te Deum*, the invitatory's and hymn's common), not for its
  psalms, lessons or responsories.
- Static proper-slot coverage permits suppressions and fallbacks and may miss
  redirects. No unresolved text markers does not mean every proper is correct.
- Hash-bound source attestations and usage-weighted coverage measure source
  verification, not correct selection.

For composition review, follow the source-requirement checklist in
[REVIEWING.md](../../../REVIEWING.md#composition-review): record the cited rule,
expected behavior, representative/boundary cases, and linked tests or open
questions. Keep known incomplete Triduum work separate from ordinary-year
assessment.

Do not turn the aggregate agreement percentage, old “known residue,” or the
number of likely ordo typos into a claim of whole-office correctness.
