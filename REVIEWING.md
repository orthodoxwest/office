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

## Reach

`make reach` composes every hour of 2026–2053, Matins included, in all three
prayer forms, with the branch and with the commit it left master at, and lists
what moved: the words, the day's calendar entry and Vespers, the display (chant
and postures), the text sources, and the rule trace, with the first differences
in full. A pull request that moves anything repeats the `Reach:` line it prints
in its body; the Reach check fails without it, or if a later commit moves
something else. Read the list before copying the line: it is the statement that
these days, and no others, were meant to change.

Fuzzy name matching drops duplicate commemorations (`commemoration:matches-winner`,
`commemoration:duplicate-name` in the trace). The full inventory (69 kept/dropped
pairs) was human-reviewed on 2026-07-17 with no false merges. When a reach shows
a new pair, review it, and fix a false merge narrowly with a dedicated test.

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
Reach check covers all three forms. Forms only replace marked ordinary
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
