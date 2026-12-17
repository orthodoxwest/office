# Prime Martyrology

Prime normally ends with *May the souls of the faithful*, as the Diurnal's
Prime does when the Capitular Office is not said (p. 10; #960). A reader who
turns **Martyrology** on in Settings (off by default; web, Android and iOS)
then hears the reviewed announcement for the **following civil date**, if
one exists, along with the common conclusion and response. The CLI omits the
reading. Prime never prints the Capitular Office rubric “Then the Martyrology
is read in Choir”. The Triduum still suppresses the whole section. Readings
follow civil dates regardless of feast transfers.

The corpus covers 362 of 365 dates in a common year and 363 of 366 in a
leap year. Three dates remain on hold because the place is either unidentified
or not an ancient see. They are May 29 (Eleutherius at Arce), July 5 (Philomena
at San Severino) and July 29 (Seraphina at Mamia). Prime on May 28, July 4
and July 28 omits both the reading and its rubric even with the setting on.
Terse early-layer notices with no later claim are kept
without an exact chronology (proposed answer to #476, awaiting confirmation).

At Prime on December 7 and 14, the December 8 and 15 entries announce
“The Conception of the Blessed Virgin Mary” and its octave. Fr Jason's
December 16, 2026 ruling on #477 (3b A) omits “Immaculate” and the sentence
on the 1854 definition. All subsequent notices on both days are retained
(1916 Roman Martyrology, Introduction and July–December, pp. 50, 52).

At Prime on December 24, the December 25 entry opens with the full Christmas
Proclamation, including the printed chronology (1916 Roman Martyrology,
Introduction and July–December, p. 55, Fr Jason's December 16, 2026 ruling
on #477, 3a A). The usual eligibility rules apply to the notices that follow.

Leap years follow the source's bissextile rule (January–June, p. 15), as the
calendar does for the feasts: February 24 reads `02-24-bissextile`, and
February 25–29 read the printed 24th–28th.

## Announcements

Prime uses the feasts kept after transfers and anticipations. The calendar
includes vigils even when the season suppresses their offices.

- Holy Name and twelve vigils carry `martyrology-announcement` in their
  propers. Prime reads these after the heading for tomorrow, before the
  fixed notices. A common vigil falling on Sunday moves to Saturday.
  Epiphany’s stays on January 5. St Matthias’s moves to February 24 in leap
  years. These rules await confirmation (#475, #477).
- All Souls carries `martyrology-announcement-on-day`. At Prime on the day
  All Souls is kept, the announcement follows the Collect and precedes
  tomorrow’s date and reading (Monastic Diurnal, p. 653). If November 2
  falls on Sunday, this announcement moves to Monday. With the setting off,
  Prime goes directly from the Collect to “The righteous shall be had”.
- The short commemoration printed under November 2 in the 1916 Roman
  Martyrology (Introduction and July–December, p. 40) remains in the fixed
  reading at Prime on November 1. The longer text is from the Diurnal.

The 1916 Martyrology's other moveable-feast announcements (p. 2: Septuagesima
through the Sacred Heart, Easter read before the date) fit these two keys; each
waits on a check that the AWRV keeps the feast and on its reviewed wording.

On the web the setting lives in the browser (`office-martyrology` in
localStorage, like the theme), so the page never varies by reader: Prime carries
the Martyrology section twice, empty and as the reading
(`data-martyrology-variant`), and the root's `data-martyrology` shows one before
first paint. The offline copy therefore serves either setting. The native apps
compose Prime again when the setting changes. Programmatic use goes through
`Engine::compose_hour_with_options` with
`ComposeOptions { martyrology: true, ..Default::default() }`. Making the section
collapsible is a separate decision.

The usage report's **Martyrology at Prime** breakdown (`martyrology:shown|hidden`)
counts Prime readers on days with a reading, by whether the setting showed it;
see DEPLOYMENT.md, "Usage metrics".

Tests cover next-day selection, year and leap-year rollover, civil time across
DST, missing readings, the Triduum, the Conception and its octave, and the
Christmas Proclamation. They also check that Holy Name, every listed vigil
and All Souls follow the calendar across 2026–2053.

## Eligibility

The 1916 Roman Martyrology is the base text. Notices keep their traditional
dates and order; retained wording is not edited.

- Judge each person by death, never canonization, relic translation, or a
  feast's institution. Keep a notice whose whole plausible death range is at
  or before 1200 (an exact year is unnecessary: "under Diocletian" or "fourth
  century" suffices). Omit it if the range reaches past 1200. A terse notice
  from the early layers (a name at an ancient church, no later claim) counts
  as early; flag for human review only a notice that is neither.
- Identify by name, place, companions, and date together; homonyms are common.
- When a retained notice mentions a later saint, omit the smallest clause that
  still reads correctly. Never invent a revised companion count; send
  inseparable cases to review.
- Feast announcements, octaves, vigils, and translations are not people.
  Review their AWRV observance and wording separately.
  A feast, octave or devotion announced on its Roman date stays only when the
  AWRV calendar keeps that observance on that date. Vigil lines are left out
  of the day's entry; Prime adds them from the vigil's proper on the day the
  calendar keeps the vigil.
- Absence from the AWRV office calendar is no reason to omit an eligible
  notice, and presence in it is no exception to the cutoff.

## Adding dates

1. Cache pages with `scripts/diurnal-pages.py` (see
   [REVIEWING.md](REVIEWING.md#reading-scanned-pages)); keep raw page images
   and readings under ignored `output/`.
2. Record a keep/omit/flag decision per notice with its cited death date or
   range, in ignored `output/`.
3. Add only days with no flagged notice as `ordinary/martyrology/MM-DD`, and
   attest the source wording with `office review attest` and an explicit note
   of omissions. A partly decided day stays out of the corpus.
4. Check Prime on the preceding civil date and add tests. Any dated entry
   becomes live when the setting is on; the corpus is curated, not filtered at
   runtime.

Check any further moveable-feast announcements against the current ordo.
