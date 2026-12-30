# Reviewing the Office

Two kinds of review: checking corpus **wording** against the printed books, and
checking **composition** (which texts appear where) against the Diurnal,
supplements, rubrics, and current archdiocesan ordo. Every finding needs a
source citation and a reproducible example.

The newest local ordo governs current practice. If it conflicts with the
Diurnal, the normative rubrics, or older ordos, document the conflict for
clergy and leave the affected entries alone. A difference from the ordo may be
an app defect, a printed error, or an unresolved source conflict.

## Composition review

Start from a requirement in the sources, then check what the app renders. A
correct page says nothing about other dates, and feature or sample counts are
not a measure of completeness.

Keep a short checklist in the relevant issue or PR. For each check record:

- **Requirement and source:** the rubric or appointment, with edition and
  page/section. Paraphrase; keep scans and extracted text out of Git and
  generated evidence under ignored `output/`.
- **Cases:** civil date, hour, prayer form, calendar scope, and the expected
  selections, omissions, and order, including boundary and collision cases.
- **Result:** observed behavior and a link to the regression test, defect, or
  open source/clergy question. Name the reviewer, including agents.

Starting areas (not an exhaustive inventory):

| Area | Examples to check |
|---|---|
| Psalmody | Weekday, Sunday, and festal appointments at the affected hours |
| Seasonal changes | Preces, suffrages, Marian antiphons, doxologies, and boundary dates |
| Text selection | Proper/common/seasonal/ordinary appointments, hour-specific limits, redirects |
| Prayer forms | Private, deacon, and priest openings, greetings, confession, and endings |
| Calendar interactions | Occurrence, transfers, I/II Vespers, commemorations, octaves, and vigils |

Keep the known-incomplete Triduum work separate from the rest of the year. Turn
confirmed defects into repairs with direct appointment or boundary tests.
Golden snapshots detect change; they don't show that an existing appointment
is correct.

### Executable composition requirements

`data/review/composition-requirements.json` holds source-backed appointment
cases; `requirements_tests` checks the composed slot, source, optional wording,
omission, and relative order. Cases name a commemoration's owner explicitly so
a correct principal-office text can't hide a wrong commemoration. Add a
citation plus representative and boundary cases with each repair, and never
regenerate expectations from current output.

```bash
cargo test -p office requirements_tests
```

The calendar tests compose all seven hours on every date of 2026, 2027, and
2032, including unnamed ferias; all run in `make check`. See also
[seasonal appointment scopes](data/APPOINTMENT-SCOPES.md).

### Reporting a problem

Every hour page has a **Report a problem** link. Give the date, hour, prayer
form, what the source requires, and what the app shows. Distinguish wrong
wording from wrong selection: a proper can exist but be chosen on the wrong
day, and a generic fallback can hide a missing proper.

## Text provenance

A text attestation records that one corpus entry matches a named source and
page; it says nothing about where the entry is appointed.

```bash
make review-provenance                                 # source coverage, flat and usage-weighted
./office review explain lauds 2026-06-07 --form private
```

Attestations live in `data/review/provenance.csv`: citations, reviewer, corpus
key, and a content hash, never book text. Editing an entry makes its
attestation stale automatically. Record one with:

```bash
./office review attest --source "Printed Diurnal" --page 123 \
  --locator "Proper of Example" --note "word-for-word" \
  proper/example/collect reviewer
```

The command validates every field and rewrites the ledger atomically; pass
`--replace` only to supersede an existing attestation deliberately. Notes never
cite `output/` paths, which are ignored scratch space.

Every corpus entry must carry a verified attestation of its current text:
`office validate` (and so CI) fails on any entry that is unverified or stale.
A PR that adds or edits a text attests it in the same change. The web app does
not read provenance.

`./office review explain HOUR DATE` prints an hour's dependency states,
fallback tiers, and rule IDs as JSON.

## Reading scanned pages

Keep source PDFs outside the repository (`../resources/books` by default, or
`/mnt/project-files/` in a cloud session) and never commit book pages,
extracted or OCR text, or images; caches and scratch output stay under ignored
`output/`.

`scripts/diurnal-pages.py` renders PDF pages into a content-bound PNG/OCR
cache under `output/` so you can locate printed labels and inspect the page
images directly. OCR locates pages; wording always comes from reading the page
images.

```bash
make pages                                                 # render/index Diurnal + supplements (DPI=150)
make pages DPI=200 BOOKS_DIR=/path/to/books
python3 scripts/diurnal-pages.py locate monastic-diurnal 595
python3 scripts/diurnal-pages.py locate monastic-diurnal xxvi
python3 scripts/diurnal-pages.py find monastic-diurnal "blessed Athanasius"
python3 scripts/diurnal-pages.py feast-pages 7 17 "Translation of St. Osmund"
```

## Date-sensitive review

Before queueing a PR, read **Office Reach** in the CI run summary. On pull
requests CI compares GitHub’s test merge with its base. In the merge queue it
compares each actual merge with its first parent, including earlier queued
work. An ordinary push or a dispatch without a base uses the first parent.

For a snapshot bot dispatch, Reach uses the common ancestor of the pushed
head and the supplied base. This excludes changes that landed only on the
base while the branch was open. If GitHub cannot supply the common ancestor,
the summary flags a direct comparison. Check apparent reversals against the
PR or queue merge before attributing them to the branch.

Both revisions must build and compose 2026–2053 completely. This covers the
calendar and office day, all eight hours in all three forms, and a second
Prime with the Martyrology enabled. A missing form, malformed stream, incompatible
version, composition error or failed comparison blocks CI. A valid output change
is advisory. Look for unexpected dates, affected forms, changes to appointments,
lost sources or chant, and changes hidden by a widespread rubric. Keep regression
tests for the rule and its exceptions. The sweep sees only texts that reach a
composition. Validation, source requirements, the audit and rendered fixtures
remain separate checks.

```bash
make reach                                      # working tree against origin/master
make reach BASE=HEAD                            # local edits only
make reach BASE=HEAD^1 SHOW=2026-02-25/lauds/private
make reach BASE=HEAD^1 SHOW=2026-12-07/prime-martyrology/priest
make parity                                     # golden checks plus make reach
```

For a CI example, check out the candidate SHA shown in the summary and use
the listed base SHA. The **office-reach** artifact (locally `output/reach/`)
contains the following files.

- `changes.tsv` lists every changed cell and field group with both hashes.
  The words group covers the underlying text. Presentation includes the
  announced opening of an antiphon and any other text transformed for display.
  Pass the cell to `SHOW` for the full before/after diff. Calendar cells use
  `YEAR/year/calendar`, `DATE/day/calendar` and `DATE/day/office`.
- `summary.md` counts each changed group, so a cell can contribute to several
  columns. `examples.diff` contains full diffs for up to eight examples.
  The sampling key helps separate rare word or source edits from common ones.
  It has no effect on the change counts or CI verdict.
- `commemorations.tsv` shows each dated fuzzy match, its principal feast (when
  present) and its count on each side. A commemoration-only day or unowned
  Vespers can have two matching commemorations without a principal.
- `commemoration-merges.tsv` lists each distinct match in the candidate. CI
  checks the surface (occurrence or Vespers), rule, retained and dropped IDs
  and both normalized comparison keys against [the reviewed inventory](tests/fixtures/commemoration-merges.tsv).
  A principal participates in the approval when it is the retained feast.
  Dates, counts and unrelated principals appear only in the dated report.

When the base predates this evidence, the dated comparison includes the
principal only for `matches-winner`. The older reporter recorded the displayed
feast, which can be assigned after two commemorations were matched. The artifact
also includes `candidate-commemorations.tsv` with the full evidence for every
date. CI still checks the full candidate inventory.

Inspect each changed pair and its dates. The keys show the inputs used by
the matcher. If an octave day replaces a dated entry, later comparisons at
that position still use the original key. Fix false matches with a targeted
test. For an intentional change, copy the reviewed `commemoration-merges.tsv`
from `output/reach/` into `tests/fixtures/` and commit it. Neither `make golden`
nor `update-golden` can approve new matches.

The annual parity snapshot and `office dump -digest` were retired. For older
branches, merge master once and keep the deletion of
`tests/fixtures/golden/parity-snapshot.json`. The `update-golden` label can do
this when conflicts are confined to the generated fixtures.

## Annual cadence

When a new ordo arrives, compare the year with the `/ordo-verify` skill and
revisit affected requirements and open questions. Existing regression tests
don't certify a new ordo.

## Project status

```bash
make project-status YEAR=2026
```

Rebuilds the app, extracts `../resources/2026-ordo.pdf`, composes the ordo and
rubrics, runs the proper and provenance audits, and (optionally) counts open
`needs ruling` issues. It writes to ignored `output/status/`: a forwardable
Markdown report, a JSON snapshot, and `ordo-findings-2026.csv` listing every
date/aspect discrepancy. Offline, or in a worktree, run
`scripts/project-status.py --year 2026 --resources /path/to/resources --offline`.

The report keeps these figures separate:

- **known proper-slot coverage:** the six feast-proper slots audited by
  `office audit`; accepted fallbacks count as covered and `data/audit-ok.txt`
  exclusions leave the denominator;
- **rendered completeness:** composing every hour of the year;
- **text source verification:** the attestation rate;
- **strict ordo parity:** each comparable date/aspect weighted equally, with a
  commemoration set counted once per office and date.

It also derives diagnostic clusters (Vespers shares, commemoration direction,
co-occurring symptoms, repeated incipits, monthly hotspots, recurrence in the
previous year's ordo) to help order the queue. They never assign a cause.

### Ordo triage

Causes are never inferred from symptoms. `data/review/ordo-triage.csv` assigns
`translation-mismatch`, `data-gap`, `engine-bug`, `open-question`,
`suspected-reference-error`, or `reference-error`. `year`, `aspect`, and `date`
accept shell wildcards, and the more specific rule wins; prefer an exact row
with an issue number once a finding is diagnosed. Anything unmatched stays
`untriaged`. A mismatched canticle-antiphon incipit stays untriaged until
review separates a translation difference from a wrong antiphon.

A proposed printed error is `suspected-reference-error` with `provisional`
confidence and still counts as a difference; only `reference-error` with
`confirmed` confidence is credited. An agent's comment on someone's behalf is
not clergy endorsement. A confirmed `open-question` confirms the question, not
an answer. Use separate rows per aspect: a Vespers label ruling doesn't settle
an antiphon on the same date.

### Repair backlog

`data/review/repair-backlog.csv` is a curated list of concrete open problems,
included in the project-status report. It is not a defect count or a
completeness score. Add a row once a specific discrepancy or source establishes
work: the problem, dated examples (hour, form, owner, boundary), expected
behavior, citation, linked findings or issue, and the next action or blocker —
distinguishing a confirmed repair from diagnosis or a clergy question. Use
`scope=triduum` for Triduum rows and `ordinary-year` otherwise.

Rows don't close when a finding disappears; remove a row in the PR that fixes
it, keeping its regression tests.

## Prayer forms

Review links carry `?form=private|deacon|priest` so they reproduce regardless
of a device's saved choice; CLI commands take `--form` (default private). The
Reach sweep checks all three forms. Forms only replace marked ordinary
slots after proper resolution.

Sources:

- Greetings and choir confession: Monastic Diurnal Prime (pp. 7–9), closing
  versicles (p. 43), and Compline (pp. 147–148). All Souls Compline (p. 643)
  keeps Confession and Absolution but omits the opening blessing, lesson, Our
  help, and Lord's Prayer.
- The priest-led form uses the longer choir confession, with "grant you … your
  sins" in the absolution from the parish Compline draft (Compline Alex edit
  10-24 v.08.docx, p. 5), where the older Diurnal has "grant us … our sins".
  That draft reserves "Sir, ask a blessing" for a priest; by the maintainer's
  ruling (#691) a deacon, who may bless, is asked for it too, and only the
  private form uses "Lord, grant a blessing."
- Deacon-led prayer assigns the shared confession and "our sins" prayers to
  everyone, following the feature's priest-only confession scope; the printed
  Out of Choir rubric doesn't name deacons. Speaker labels mark every turn,
  including Amens, without changing wording.
- "O Lord, hear my prayer" also occurs as a fixed preces response at Prime
  (p. 9), Compline, and the Office of the Dead, and stays in every form. In
  private prayer the substituted greeting is omitted when the preceding prayer
  already ends with that pair (diurnal-tutorial.pdf, p. 8, note 21): Prime and
  Compline with preces, and Lauds, Vespers, and Compline of the Dead.
