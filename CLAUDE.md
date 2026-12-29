# AWRV Benedictine Divine Office

Rust web application that renders the hours of the Benedictine Office, as used by the AWRV.
Cargo builds the server and CLI.

## Architecture

```
crates/
  data-format/             Corpus/ledger CSV, report JSON, quoting and parsing contracts
  calendar/                Computus, feast loading, occurrence, octaves, fasting; no file access
  corpus/                  Text loading, aliases, sidecars and shared line grammar
  liturgy/                 Document model, element kinds, prayer forms, voice spans and posture cues
  office/                  Hour composition, concurrence, scopes, summaries and tracing
  ordo/                    Text calendar and rubrics TSV
  render-text/             Plain-text office rendering
  render-tex/              LuaLaTeX booklet; caller supplies GABC lookup
  render-html/             HTML rendering, view models and minijinja templates
  render-blocks/           Platform-neutral blocks of styled runs for the native apps; tested
                           word-for-word against render-html. Holds the hour's vertical rhythm
                           (Space: steps of the body line), which the apps and style.css's
                           --space-* follow, its motion (Tempo: five motions, three curves),
                           which style.css's --tempo-*/--curve-*, Tempo.swift and Tempo.kt follow,
                           home's light moving with the hours (hour_light: the pass's timings,
                           which app.js's HOUR_LIGHT and the apps play), and the wall (wall: the
                           colour every front's launch and first frame shows)
  presentation/            Words every front shares: day, season and date names, the current-hour
                           schedule (app.js mirrors it), home's invitation, the report-issue link,
                           the usage beacon's vocabulary (server, app.js and native apps),
                           the ordo's year's course (course.rs: each month's runs of day colours
                           under the month strip, which the web and the apps draw, and the
                           date picker's day marks, which app.js fetches from /api/day-marks),
                           the crown's tap (crown.rs: which look it turns to, and the play's
                           timetable and pigments; app.js and style.css mirror them, the
                           apps read them through mobile-ffi's crown_plan)
  tools/                   Filesystem access, validation, audit, review, corpus edits and scaffolds
apps/
  cli/                     office command dispatch, dump stream and reach
  office-web/              Axum routes, usage SQLite store, reminders, embedded static/ assets
                           http.rs holds saved-link query/cookie parsing; web_time.rs handles
                           civil dates, time zones and reminder instants
  mobile-ffi/              UniFFI bindings for the native apps; embeds data/ at build time
  android/                 Kotlin/Compose app; Gradle drives cargo-ndk and binding generation
                           (see apps/android/README.md; `make android`, `make android-screenshots`)
  ios/                     SwiftUI app; build-core.sh builds the XCFramework and Swift bindings,
                           XcodeGen the project (see apps/ios/README.md; `make ios`, macOS only)
release-notes/             The apps' "What's new": one short .txt per notable reader-facing change
                           (most PRs add none); each platform's release carries the notes added
                           since its last (scripts/release_notes.py, release-notes/README.md)
tests/fixtures/            Rendered-hour and ordo text snapshots;
                           broken corpora for validation boundary tests
tools/
  genicons.py              App icon (web, iOS, Android) and link-preview card generator; requires
                           tools/requirements.txt
  genornaments.py          Painted ornament masks (crosses, sun, moon, quatrefoil, tailpiece, the
                           Apse vault tile and the Nave powdering cell) for the web
  genplaster.py            Texture generator; source photograph stays in ../resources/
  genarch.py               Home frontispiece's pointed head: clip-path polygons in style.css, and
                           the arcs' figures for the native apps (Arch.kt, Arch.swift) and
                           for the crown's play (app.js's ARCHES)
  gencross.py              Subsets the ✠ glyph from Noto Sans Symbols for the web and apps
  gengaramond.py           Builds the apps' heavier EB Garamond text faces from the variable fonts
data/
  feasts/                  Feast definitions (INI-like format)
  texts/                   Liturgical texts
  office/                  Hour structure definitions (one file per hour)
  audit-ok.txt             Feasts that intentionally use ordinary/common texts (suppress audit warnings)
  latin-incipits.txt       Latin incipit printed beside each psalm/canticle label. Our psalter is
                           Coverdale = HEBREW numbering; incipits come from the Vulgate, which runs
                           one behind — the file header records the join/split mapping, which the
                           psalm labels follow (Septuagint first, Hebrew in parentheses). Sits outside
                           data/texts/ (like collect-conclusions.txt) so it stays out of the corpus
                           provenance and Latin-lint sweeps.
  review/provenance.csv    Source/page attestations; citations only, never book contents
  review/composition-requirements.json  Executable source-backed appointment regression cases
  review/ordo-triage.csv   Ordo discrepancy classifications (see /ordo-verify)
  review/repair-backlog.csv Curated open issues included in project-status reports
  texts/chant/             GABC scores. The booklet's sit one level under psalms/, canticles/ and
                           hymns/ by slug; the apps' sit at chant/<corpus key>/<tune>.gabc for a
                           hymn or Marian antiphon (crates/office/src/chant.rs), and attach only
                           where their words match the composed text. An entry with several tunes
                           is sung by chant-tunes.txt; `make validate` checks them.
  chant-tunes.txt          The tune table: which of an entry's tunes is sung when (summer, a
                           Doctor's office, otherwise), from the books' hymn indexes
  chant-doxologies.txt     The seasonal and proper hymn endings cut into syllables, so a whole
                           hymn's score sings the day's ending to the notes of its own last stanza
scripts/
  diurnal-pages.py         Render/index page images; OCR only locates pages
  golden.py                Regenerate the text snapshots using the Rust CLI
  reach.py                 Which days, hours and forms a change moves, against its base (`make reach`)
  project-status.py        Clergy-facing status report (`make project-status`)
  sweep-targets.py         Delete target/ in idle checkouts (`make sweep-targets`)
  play-promote.py          Play upload track selection (play.yml) and daily promotion to
                           production with Internal hold (play-promote.yml)
  release_notes.py         Gathers release-notes/ for a platform's release; tags what each store has out
  appstore.py              iOS version numbers (testflight.yml) and daily App Review submission
                           (appstore-promote.yml)
  verify-psalms.py         Read-only comparison with the official BCP Psalter
  ordo-compare.py          Diff app output against a parish ordo PDF (see /ordo-verify skill)
```

## Keeping the fronts in sync

The web (in Chromium and Safari), the iOS app and the Android app stay in step: a change a reader
can see or use on one front lands on the others in the same PR. Shared words go in
`presentation`, shared structure in `render-blocks` (its tests hold the apps to the web's
words), and each front draws them in its own idiom. When a front truly cannot follow yet, the
PR says so and an issue tracks the rest.

A notable change a reader will see also adds a release note, `release-notes/<slug>.txt`, a sentence
or two in plain words (release-notes/README.md). Fixes, text corrections and internal work add none.

## Reference materials & verification

`../resources/` (sibling of this repo) holds archdiocesan ordo PDFs (2017–2026, no 2020) and
rubrics documents on a local checkout. **In a cloud session in the Daily Office project there is
no `../resources/`**: the ordo PDFs and the Monastic Diurnal scan sit at the root of
`/mnt/project-files/`, and `/mnt/project-files/sources/` holds the rubrics PDFs, the Martyrology,
`ordos/YYYY-ordo.pdf.txt` (text extracts; 2024–2026 have spaces collapsed), `ordos-layout/` and
the Diurnal page index `diurnal-pages/`. `/mnt/project-files/.notes/inputs.md` describes them.
Pass these paths explicitly (`--resources`, `ORDO_RESOURCES`, `BOOKS_DIR`). To read one ordo day
or one printed Diurnal page, use the diurnal repo's `scripts/ordo.py DATE` and
`scripts/diurnal-page.py PAGE` rather than paging through a whole year.

**The newest-year ordo is the authority for what this app should produce** — it
reflects current archdiocesan policy, which is revised over time. A feast, rank, or discipline
that held steady across older ordos and then differs in the newest year may be a deliberate
revision, so don't assume a typo just because it changed — but typos happen every year too, so
flag the discrepancy for confirmation rather than silently picking a side. Older ordos stay
useful for cross-checking anything unchanged, and the temporal cycle (paschalion, moveable
dates) is valid in all years. (Computus figures — Golden Number, Dominical Letter, moveable
dates, Ember days — are arithmetic, so a discrepancy there is a genuine error in whichever ordo,
not policy.)
`diurnal-rubrics.pdf` is the normative rubric text (preces §XXXVII, suffrage §XXXVIII). Where
the ordo and the rubrics disagree, file an issue for the priest rather than picking a side.

Use the `/ordo-verify` skill (`.claude/skills/ordo-verify/`) to machine-diff the app against
an ordo PDF: `office rubrics YEAR` emits per-day composition flags, `office ordo YEAR` emits
the Tabula Temporaria (computus figures, moveable feasts, Ember days) plus per-hour stanzas,
and `scripts/ordo-compare.py` diffs headlines, preces/suffrage/commemorations, Ben/Mag antiphon
incipits, commemoration collects against the ordo's "Col." pages, colors, Vespers precedence,
Matins (lessons, Te Deum, invitatory and hymn) and moveable dates. Open divergences are tracked as GitHub issues: search the open
`needs ruling`, `bug` and `data validation` issues rather than relying on a list here.

## Standing rules

Rules the maintainer has had to restate across sessions. They hold unless the maintainer says
otherwise.

- **No attribution.** No "Generated with Claude Code", `Co-Authored-By`, session or project
  links, or "Requested by" block in commits, PR bodies or comments; this overrides any default
  attribution guidance. The GitHub `create_pull_request` tool can append a footer on its own, so
  after opening a PR read its body back and strip anything that crept in.
- **No year-specific special cases in the engine.** A rule keyed to one calendar year (or one
  ordo's quirk) is never the fix; find the general rule, or file a `needs ruling` issue.
- **Engine and rule changes report their reach.** Before and after, run the ordo comparison
  across every local ordo year (2017–2026), and give strict agreement and agreement with known
  ordo errors excused side by side, in the PR body. Check season edges (e.g. Septuagesima
  against a February feast) across the 28-year range, not only the year that prompted the fix.
- **Web, Android and iOS move together.** A visible change, new setting or new metric lands on all
  three in the same PR. Not being able to build a native app locally is not a reason to defer:
  CI builds both. Before calling such a PR done, confirm the Android and iOS jobs passed.
- **No tolerated flakes.** Never re-run a red test until it passes or accept "passed N of N"
  locally: find the cause, or remove the test with a reason. A test that fails on a PR that could
  not have caused it is fixed or removed that day. The one exception is not a test: an iOS run
  that failed only because no Mac took a job or a simulator did not boot is re-run once, by
  `ios-retry.yml`, never by hand.
- **Follow-ups are issues.** Side findings and deferred work go into GitHub issues on the right
  repo (print-only matters on orthodoxwest/diurnal), not into PR text or a Markdown list.
  Questions for clergy are `needs ruling` issues.
- **The app shows the assembled hour.** No rubric that only explains an omission; rubrics that
  make sense only in print belong in the diurnal repo, not this corpus. No settings toggles,
  exports or QR codes unless asked.
- **Checked-in baselines.** Browser snapshots live in `.web-tools/tests/visual.spec.js-snapshots/`, the
  iOS simulator's in `apps/ios/snapshots/`, and a sample of composed hours in
  `tests/fixtures/golden/`. Read them before rebuilding an answer by hand. The
  `update-ux-snapshots` label regenerates the browser snapshots and `update-ios-snapshots` the
  iOS ones (on macOS, in CI); a PR that renames visible text
  or changes fonts runs `make test-ux` and refreshes the browser's and, when the iOS job runs, the
  iOS ones too.

## Composition checks

Use the source-requirement checklist in REVIEWING.md. Record the cited rubric,
expected behavior, representative/boundary dates and prayer forms, and linked
tests or open questions. Keep known incomplete Triduum work separate from an
assessment of the rest of the year.

## Text provenance

Every corpus entry must have a current `verified` attestation in `data/review/provenance.csv`; `make validate` fails otherwise (a stale hash counts as unverified). Adding or editing a text means attesting it (`./office review attest`, `--replace` for an edit) in the same PR. Comment lines (`#`) inside INI text sections are stripped by the corpus loader and never render. Keep source PDFs, page images, and extracted text out of Git and under ignored `output/`. The web server does not load provenance.

## Git workflow

All changes must go through a pull request — do not push directly to `master`.

1. Create a feature branch: `git checkout -b your-branch-name`
2. Make changes and commit with clear messages
3. Push the branch: `git push -u origin your-branch-name`
4. Open a PR against `master` and bring CI, iOS, Android and Reach to green
5. Stop there. **Only the maintainer puts a PR into the merge queue**: their "Merge when ready" is
   the approval. An agent never merges, never turns on auto-merge or adds a PR to the queue by
   any route, and never pushes to a PR that is queued or set to merge when ready (the approval
   would cover commits the maintainer has not seen). If one needs a change, say so and wait for
   it to be taken out.

The queue tests each PR on top of the newest master (CI, with the whole WebKit suite, iOS,
Android and Reach; each skips what the PR does not touch) and merges it only if that passes; otherwise the PR
drops out and stays open. Base a PR on `master`, not on another PR's branch.

The ruleset on `master` must require the checks `CI`, `iOS`, `Android` and `Reach` — with each check's
**Expected source** verified to accept both GitHub Actions check runs and the commit statuses
posted by `workflow_dispatch` runs from the label workflows (leave **Expected source** as "Any
source" unless both are accepted) — and keep the queue on merge commits, with **Require all queue
entries to pass required checks** (`ALLGREEN`) checked (so every entry must pass on its own rather
than riding a later entry's green check) and a status check timeout of 180 minutes (Macs queue).

### The Reach check

A PR that changes the engine or the texts runs `make reach` before it is opened. It composes every
hour of 2026–2053 (Matins and all three prayer forms included) with the branch and with its base,
and lists the days and hours that moved. Read the list; if it is what the change is meant to move,
put the `Reach: …` line it prints in the PR body, and say in the body why anything unexpected is
right. The required `Reach` check comments the same list and fails while the body lacks the line
for the current reach, so a later commit that moves something else, or the same hours to
other words, needs a new one, and so can a change to the same hours that reaches master first.
Editing the body re-runs it; no push is needed. Change what `office reach` hashes (its `FORMAT`) in
a PR of its own: across that change nothing can be compared.

The goldens in `tests/fixtures/golden/` are a small sample to read (each hour on a few kinds of
day, and two years' ordos). `cargo test` checks them and `make golden` regenerates them. After a
merge conflict there, leave deleted what master deleted (`parity-snapshot.json` and most of the
hours went in December 2026), take either side of the rest, and run `make golden`.

## Issue labeling

Repo labels `bug`, `needs ruling`, and `data validation` together cover nearly every issue worth filing here. Apply based on where the defect actually lives, not the symptom:

- **`bug`** — the Rust code (composers, resolvers, formatters) produces output that contradicts a rubric or spec we already agree on. The fix is a code change. E.g. `concurrence_winner` picking the wrong feast per XIII.10, Preces firing on the wrong days.
- **`data validation`** — the code is correct but a text/data file is missing, wrong, or a placeholder (missing propers, wrong antiphon corpus, wording mismatch against the printed Diurnal). The fix is editing `data/`, not the Rust engine.
- **`needs ruling`** — the ordo/rubrics are ambiguous, contradictory, or silent, and only clergy can settle it. File the question, then make the app give the most likely answer and keep the issue open until clergy rule. The newest ordo breaks ties between ordos unless its line is a carried-over template (copied from another year or from the neighbouring days) or it contradicts itself; then the rubric or Diurnal decides. Keep each guess easy to flip: name the issue in the code or data comment beside the rule and in one test, and add a `data/review/ordo-triage.csv` row wherever the guess contradicts an ordo line.

These aren't mutually exclusive — an issue can need a ruling *and* turn into a bug/data-validation fix once the ruling lands (see #13, #15). Use the other labels (`enhancement`, `question`, `documentation`, `duplicate`, `invalid`, `wontfix`, `good first issue`, `help wanted`) only when none of the three above fit.

## Dev commands

```bash
make build       # Build binary
make test        # Rust and Python tests, including the rendered-hour goldens
make lint        # Run Clippy
make fmt         # Reformat Rust source
make fmt-check   # Check Rust formatting
make check       # Formatting, Clippy, JS lint, tests, data validation and text lint
make serve       # Start web server on :8080
make neuma-web   # Rebuild static/neuma.mjs and static/neuma.wasm (the web's chant engine) after moving the neuma pin
make ordo        # Print text ordo (Tabula Temporaria header + per-hour stanzas) for YEAR (default 2026)
./office rubrics YEAR  # Per-day TSV of composed rubric flags, Ben/Mag antiphons, commemoration collects and Matins' form (for ordo cross-checks)
make validate    # Validate data files (fails on any unverified or stale corpus entry)
make audit       # Report placeholder texts, missing propers + composition sweep (./office audit -year N)
make scaffold-propers  # Ensure proper files exist with commented key catalogs (never overwrites live sections)
make lint-texts  # Lint text corpus: mechanical findings fail, advisory printed
make pages       # Render and index diurnal/supplement pages under ignored output/
make review-provenance # Report generated corpus source coverage
./office review explain HOUR DATE # JSON dependencies and rule decisions
./office review attest --source SOURCE --page PAGE KEY REVIEWER # Record verified text
make tex         # Emit .tex booklet (HOUR=lauds DATE=2026-03-11; DATE defaults to today)
make pdf         # Generate PDF via lualatex (HOUR=compline; DATE defaults to today)
make mutate      # Mutation-test a Rust crate (MUTATE_PKG=calendar) — see MUTATION-TESTING.md
make mutate-diff # Mutation-test only lines changed vs master (local review)
make test-coverage # Optional local Rust line-coverage diagnostic
make golden      # Regenerate the text snapshots after intentional changes
make rust-check  # Rust workspace: cargo fmt --check, clippy -D warnings, tests
make test-ux      # Playwright behavior tests locally
make test-visual  # Check browser snapshots in CI’s Jammy image (Docker and Node required)
make test-visual UPDATE=1  # Refresh only changed or missing snapshots
make reach       # Which days, hours and forms this branch moves, 2026–2053, against master (BASE=commit)
make android     # Sideloadable Android preview APK (needs Android SDK/NDK, cargo-ndk)
make android-screenshots # Render Android screens on the JVM (Robolectric) for review
make ios         # iOS core (XCFramework + Swift bindings) and Xcode project (macOS, Xcode, XcodeGen)
make clean       # Remove artifacts
```

For visual tests Docker builds and runs `office` in the same Rust image so its glibc
always matches. Docker caches Cargo builds in a volume and gives the browser a temporary
`node_modules` volume. On ARM hosts Docker needs amd64 emulation for CI’s Chromium build.
See `output/playwright/visual/report/` for diffs.

## PDF booklet pipeline

`crates/render-tex/` — TeX document renderer

Produces a complete LuaLaTeX document (half-letter 5.5"×8.5") from a composed `OfficeHour`. Uses the same composed document model as the plain-text and HTML renderers.

- CLI: `./office tex HOUR [YYYY-MM-DD]` — date defaults to today
- Makefile: `make pdf HOUR=compline` (chains `./office tex` → `lualatex`)
- Font: EB Garamond (`fonts-ebgaramond`). Cross ✠ via Noto Sans Symbols Black (`fonts-noto-extra`).
- Layout: two-sided (inner margin alternates for booklet imposition), running heads via `fancyhdr`, headings and psalm/hymn labels kept with their text via `needspace`, PDF title/subject via `hyperref`. Display text goes through the same `corpus::typography::typeset` as the web (curly quotes, en-dash verse ranges).
- Initials: `\initial` in the preamble mirrors the web's initial system (small-caps opening word; dropped, raised or elevated by the lines the opening takes; per-letter optical profiles from `style.css`, eased for print on a few letters). Recalibrate against a specimen of every letter when changing the initial face.
- gregoriotex: required (TeX Live `gregorio` package) — the preamble loads it unconditionally; it supplies the ℣/℟ glyphs (`\Vbar`/`\Rbar`) even in non-chant booklets.
- GABC chant files: `data/texts/chant/{psalms,canticles,hymns}/{slug}.gabc`. When present, element renders as `\gregorioscore{}` instead of formatted text. Psalm slugs zero-padded to 3 digits (e.g. `psalms/067.gabc`); a canticle's slug is its corpus key (`canticles/exodus-15.gabc`), since two canticles share a name.

## Liturgical specifics

- **Calendar**: Julian paschalion, pre-1962 ranking system
- **Hours**: Lauds, Prime, Terce, Sext, None, Vespers, Compline. Matins (`crates/office/src/matins.rs`,
  `data/office/matins.txt`, and `matins-dead.txt` for All Souls) is composed but not published:
  the CLI (`./office matins DATE`) and the web's unlisted, noindexed `/preview/matins` offer it,
  and the apps refuse it. `liturgy::COMPOSABLE_HOURS` is what the engine composes, `HOUR_NAMES`
  what the fronts publish
- **Psalter**: Coverdale (Book of Common Prayer)
- **English only**
- **AWRV additions**: post-schism Eastern saints (St. Raphael of Brooklyn, St. Innocent of Alaska, St. Tikhon of Moscow, St. Herman of Alaska)

## Data format

INI-like text format for feast/season definitions:

```
[feast-id]
Name = Feast Name
Rank = double-1st-class
Color = white
Category = lord
Month = 12
Day = 25
```

Keys: Name, Rank, Color, FirstVespersColor (optional colour for I Vespers), SundayColor (optional colour when the day is a Sunday), Category, DateRule (moveable), Month/Day (fixed), HasOctave, OctaveClass (Rubrics VII.3 groups; inherited by generated days), OctaveDays/OctaveDay2–8 (ordo names for generated octave days), PrimaryOfOurLord (Diurnal rank table; §X Double exception), Secondary (Diurnal rank table; X.1(c) primary before secondary), CommemorationClass (named XIV.14 ferial exceptions), HasVigil, IsVigil with VigilOf, OctaveOf (octave continued by a day whose ID does not name it), CompanionOf, HymnMtv (`true` or `unless-first-vespers`: the Proper's "m.t.v.", Iste Confessor's changed lines from the Common's `hymn-vespers-mtv`, Diurnal p. 34*), Source, Notes.

`data/feasts/monastic.txt` holds observances the ordo brackets "(Monastics & Oblates Only)". They
are notation, not feasts: the ordo page, the text ordo and the apps' ordo print each as a bracketed
line under the parish office of its date, and nothing in the file enters occurrence or composes an
office. Keys: Name, Rank (the ordo's printed letter), Month, Day, Office (where its office is
found), Source, Notes.
