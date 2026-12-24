//! How the Office is named on every front: the web and the native apps set it in their own
//! type, but read the same words from here. A day's name and heading, a season's, a date's; the
//! office being prayed at a clock hour and home's invitation to it; the prefilled "Report a
//! problem" issue; and the usage beacon's vocabulary ([`usage`]). Pure functions of the calendar
//! and the composed hour: no templates, no platform, and nothing that composes an hour.

pub mod about;
pub mod course;
pub mod crown;
pub mod feast;
pub mod first_light;
pub mod gloss;
pub mod rails;
pub mod reminders;
pub mod stores;
pub mod sun;
pub mod usage;

use calendar::{CalendarDay, Color, Date, MoveableDates, Rank, Season};
use liturgy::{ElementType, OfficeHour, OfficeSection};

/// How far back and ahead of this year every front offers: the date pickers (app.js's
/// YEARS_BACK and YEARS_AHEAD, as Chrome.kt and Chrome.swift name them, and the templates'
/// date fields) and the ordo's year links stop at the ends, and the web server builds no year
/// beyond them, so that a crawler walking the ordo cannot keep it building years.
pub const YEARS_BACK: i32 = 30;
pub const YEARS_AHEAD: i32 = 100;

/// The years offered when it is `this_year` ([`YEARS_BACK`] before it to [`YEARS_AHEAD`] after).
pub fn offered_years(this_year: i32) -> std::ops::RangeInclusive<i32> {
    this_year - YEARS_BACK..=this_year + YEARS_AHEAD
}

/// Capitalizes the first letter ("advent" → "Advent").
pub fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii() => format!("{}{}", c.to_ascii_uppercase(), chars.as_str()),
        _ => s.to_string(),
    }
}

/// The ornament body class, the tint of the gilding, which follows the church's year as the
/// church dresses its images ("Seasonal ornament" in style.css). In order of precedence:
///
/// - Passiontide veils the gold, from I Vespers of Passion Sunday through None of Holy Saturday,
///   on a feast within it as on its ferias (the veils stay up for the Annunciation).
/// - A rose day (Gaudete, Laetare) lifts the quiet: the church lets its flowers back for the day.
/// - The penitential seasons, Advent, Septuagesima and Lent, feasts within them included, and
///   any other violet day (the Ember days, the vigils, the Rogation days) take the quiet gilding:
///   old gold without the light on it, a step short of the veil.
/// - Paschaltide warms the gold, through the Octave of Pentecost, as long as Regina caeli is sung.
/// - Every other day keeps the ordinary gold.
pub fn gilding_class(season: Option<Season>, color: Option<Color>, paschaltide: bool) -> &'static str {
    match (season, color) {
        (Some(Season::Passiontide), _) => "season-passiontide",
        (_, Some(Color::Rose)) => "",
        (Some(Season::Advent | Season::Septuagesima | Season::Lent), _) | (_, Some(Color::Violet)) => "season-quiet",
        _ if paschaltide => "season-eastertide",
        _ => "",
    }
}

/// Paschaltide for a whole day, as home and the ordo keep it: Eastertide, and the Octave of
/// Pentecost through its Saturday, whose None is Paschaltide's last hour (General Rubrics XXIV.3,
/// XXXI.5). An hour's own answer is `OfficeHour::paschaltide`, which turns at that Saturday's
/// I Vespers of Trinity.
pub fn day_in_paschaltide(day: &CalendarDay, m: &MoveableDates) -> bool {
    day.season == Season::Easter || (0..=6).contains(&day.date.days_since(m.pentecost))
}

/// The body class that frames a first-class feast's hour, or nothing. The ranking gives the
/// penitential days of the first class the same rank for precedence (the Sundays of Lent, Ash
/// Wednesday, Holy Week, the vigils), so the frame goes by the day's colour as well: a violet or
/// black first-class day is kept, not kept festival, and so is a rose one (Laetare is a Sunday of
/// Lent relaxed, not a feast). A bare hour (`OfficeHour::bare`), stripped of its hymn and Gloria
/// Patri, is never framed: Maundy Thursday and Holy Saturday are white for the Mass, and their
/// Hours are Tenebrae's.
pub fn rank_class(rank: Option<Rank>, color: Option<Color>, bare: bool) -> &'static str {
    match (rank, color) {
        _ if bare => "",
        (Some(Rank::Double1stClass), Some(Color::Violet | Color::Black | Color::Rose)) => "",
        (Some(Rank::Double1stClass), _) => "rank-first-class",
        _ => "",
    }
}

/// Whether home keeps the day as a first-class feast: by day its consecration cross is gilt, by
/// night the apse's stars stand a size larger and its leaf fillet is fully lit. The day's own rank
/// and colour decide it, as [`rank_class`] frames an hour: a violet, black or rose first-class day
/// is kept, not kept festival. Maundy Thursday and Holy Saturday are white for the Mass, but their
/// Hours are Tenebrae's (`OfficeHour::bare`), so home keeps them bare too. Every front reads it.
pub fn home_first_class(day: &CalendarDay, m: &MoveableDates) -> bool {
    let triduum = (0..=m.holy_saturday.days_since(m.holy_thursday)).contains(&day.date.days_since(m.holy_thursday));
    !rank_class(day.celebration.as_ref().map(|c| c.rank), Some(day.color), triduum).is_empty()
}

/// The season as an hour header names it, or nothing. A bare "Easter",
/// "Christmas", "Epiphany" or "Pentecost" beside a date reads as that feast
/// day, so the tides take their season names. The season after Pentecost is
/// left unnamed: "Time after Pentecost" is clumsy in a header line, and its
/// Sundays and feasts already name themselves.
pub fn season_label(season: &str) -> String {
    use calendar::Season::*;
    match Season::parse(season) {
        Ok(Christmas) => "Christmastide".into(),
        Ok(Epiphany) => "Epiphanytide".into(),
        Ok(Easter) => "Eastertide".into(),
        Ok(Pentecost) => String::new(),
        Ok(Advent | Septuagesima | Lent | Passiontide) | Err(_) => title_case(season),
    }
}

/// The day's display name, as home and the ordo name it: its celebration,
/// else its temporal title, else the season's feria. After Pentecost it is plain "Feria", as the
/// ordo prints it: "Pentecost feria" under an October date reads as the feast's week.
pub fn day_name(day: &CalendarDay) -> String {
    if let Some(c) = &day.celebration {
        return c.name.clone();
    }
    if let Some(t) = &day.tempora {
        return t.clone();
    }
    if day.season == Season::Pentecost {
        return "Feria".into();
    }
    format!("{} feria", title_case(day.season.as_str()))
}

/// A day's name parted from the familiar name the ordo gives after it in
/// parentheses: "The Feast of the Most Holy Body of Christ (Corpus Christi)"
/// is the name and "(Corpus Christi)". A parenthesis inside the name
/// ("Ss Fabian (Bishop) & Sebastian, Martyrs") is a qualifier, not an
/// alias, and stays put. The alias is empty when the name has none.
pub fn split_alias(name: &str) -> (&str, &str) {
    let name = name.trim_end();
    let Some(open) = name.strip_suffix(')').and_then(|inner| inner.rfind(" (")) else {
        return (name, "");
    };
    let alias = &name[open + 1..];
    if alias[1..alias.len() - 1].contains(['(', ')']) {
        return (name, "");
    }
    (&name[..open], alias)
}

/// Home's heading for a day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayHeading {
    /// The day's display name ([`day_name`]).
    pub feast: String,
    /// "Octave of …" within an octave the name does not already mention; the
    /// ordo carries the full wording.
    pub octave_note: String,
    /// The season's name as [`season_label`] gives it, empty when the celebration already
    /// names it or the season goes unnamed (after Pentecost).
    pub season: String,
}

pub fn day_heading(day: &CalendarDay) -> DayHeading {
    let feast = day_name(day);
    let lower = feast.to_lowercase();
    let octave_note = match &day.within_octave_of {
        Some(id) if !id.is_empty() && !lower.contains("octave") => format!("Octave of {}", calendar::builder::octave_display_name(id)),
        _ => String::new(),
    };
    // Named as the hour header names it ([`season_label`]): a bare "Pentecost" or "Easter"
    // under an October or April date reads as that feast day. Still left out when the day's
    // own name already says it ("III Sunday in Lent", "Ember Wednesday in Advent"). A tide is
    // not said by naming its feast: "Day II within the Octave of the Epiphany" and "II Sunday
    // after Easter" keep "Epiphanytide" and "Eastertide", as their hours' headers do.
    let label = season_label(day.season.as_str());
    let season = if !label.is_empty() && lower.contains(&label.to_lowercase()) { String::new() } else { label };
    DayHeading { feast, octave_note, season }
}

/// Whether home's head carries the day's versicle. A church is stripped through Passiontide
/// whatever the colour, and on the violet days of Advent, Septuagesima and Lent, the Ember days
/// and vigils (and the black ones); a feast within those seasons keeps its versicle, as it keeps
/// its flowers, and so do Gaudete and Laetare in rose. A day with commemorations already fills
/// the head with them.
pub fn home_shows_versicle(day: &CalendarDay) -> bool {
    day.season != Season::Passiontide && !matches!(day.color, Color::Violet | Color::Black) && day.commemorations.is_empty()
}

/// A versicle and its response, without their ℣. and ℟.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Versicle {
    pub versicle: String,
    pub response: String,
}

/// The versicle after the hymn in a composed Lauds or Vespers.
pub fn hour_versicle(hour: &OfficeHour) -> Option<Versicle> {
    let el = hour.sections.iter().flat_map(|s| &s.elements).find(|e| e.kind == ElementType::Versicle && e.slot_ref == "versicle")?;
    let line =
        |sigil: &str| el.text.lines().find_map(|l| l.trim().strip_prefix(sigil).map(|t| t.trim().to_string())).filter(|t| !t.is_empty());
    Some(Versicle { versicle: line("V.")?, response: line("R.")? })
}

/// Whether an hour's prayers before and after the Office open until the reader chooses: Matins,
/// Lauds, Prime and Vespers open theirs, the other hours keep them closed. Every front starts from this.
pub fn prayers_open_by_default(hour: &str) -> bool {
    matches!(hour, "matins" | "lauds" | "prime" | "vespers")
}

/// The line under the menu's Martyrology setting, on every front.
pub const MARTYROLOGY_HINT: &str = "Includes a reading of the following day’s saints at Prime.";

/// Change date's day links, worded on every front: beside the month's own arrows, "Previous"
/// and "Next" alone did not say that they turn the day.
pub const PREVIOUS_DAY: &str = "Previous day";
pub const NEXT_DAY: &str = "Next day";

/// What the ordo's fasting and abstinence marks (§ and the fish) say when tapped, on every front:
/// the note a rank's letters open with the rank's name.
pub const FAST_DAY: &str = "Day of Fasting";
pub const ABSTINENCE_DAY: &str = "Day of Abstinence";

/// The link at the head of an ordo day's opened details, on every front: a tap on the row opens
/// the details in place, and this leads on to the day (each front adds its own "›").
pub const OPEN_THIS_DAY: &str = "Open this day";

/// The line under the menu's Chant setting, on every front.
pub const CHANT_HINT: &str = "Shows the hymn and the Marian antiphon in chant notation, where notation is available.";

/// The metrics of the app's own EB Garamond (static/fonts, built by `neuma-metrics` from the faces
/// tools/gengaramond.py writes), which every front measures a score's lyrics with, so the
/// syllables sit where the notes put them: the server and the apps from here, chant.js from the
/// same file.
pub const CHANT_LYRIC_METRICS: &[u8] = include_bytes!("../../../apps/office-web/static/fonts/eb-garamond-lyrics.nmet");

pub const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub fn month_name(d: Date) -> &'static str {
    MONTHS[d.month() as usize - 1]
}

/// At least four year digits, with the sign outside them.
pub fn format_year(y: i32) -> String {
    if y < 0 { format!("-{:04}", -i64::from(y)) } else { format!("{y:04}") }
}

/// `Format("2006-01-02")`.
pub fn date_slug(d: Date) -> String {
    format!("{}-{:02}-{:02}", format_year(d.year()), d.month(), d.day())
}

/// `Format("Monday, January 2, 2006")`.
pub fn long_date(d: Date) -> String {
    format!("{}, {} {}, {}", d.weekday().name(), month_name(d), d.day(), format_year(d.year()))
}

/// From each clock hour, the office being prayed (slug and name) and its day offset: Compline
/// after midnight is yesterday's. The web's app.js mirrors it; office-web tests the two agree.
pub const CURRENT_HOUR_SCHEDULE: [(i8, &str, &str, i32); 8] = [
    (0, "compline", "Compline", -1),
    (2, "lauds", "Lauds", 0),
    (7, "prime", "Prime", 0),
    (9, "terce", "Terce", 0),
    (11, "sext", "Sext", 0),
    (13, "none", "None", 0),
    (17, "vespers", "Vespers", 0),
    (20, "compline", "Compline", 0),
];

/// The office being prayed at a clock hour (0–23): slug, name, and day offset.
pub fn current_hour_entry(hour: i8) -> (&'static str, &'static str, i32) {
    CURRENT_HOUR_SCHEDULE.iter().rev().find(|b| hour >= b.0).map(|b| (b.1, b.2, b.3)).unwrap_or(("compline", "Compline", -1))
}

/// The Compline whose prayed mark can darken Home. Only the Compline hours in
/// [`CURRENT_HOUR_SCHEDULE`] qualify, even if the reader has prayed ahead.
/// After midnight both today's Home and yesterday's still-open Home share that night.
pub fn compline_night_day(shown: Date, now: Date, now_hour: i8) -> Option<Date> {
    let (hour, _, offset) = current_hour_entry(now_hour);
    if hour != "compline" {
        return None;
    }
    let night = now.add_days(offset);
    (shown == now || shown == night).then_some(night)
}

/// Home's invitation to pray.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    /// The hour it opens.
    pub hour: &'static str,
    /// "Pray Vespers" today; "Open Lauds" on another day.
    pub label: String,
    /// The day of the hour it opens: yesterday for Compline after midnight.
    pub date: Date,
    /// The hour home's directory marks as now; empty when the invitation is
    /// not to this day's office.
    pub current: &'static str,
    /// What the hour it opens is, for a newcomer ("Evening prayer"), which a
    /// phone sets in the invitation under its words; empty for "Open Lauds". On an
    /// evening whose Vespers already keeps the morrow, [`Invitation::on_eve`] makes it
    /// "First Vespers of …".
    pub gloss: String,
    /// Whether the gloss is the eve's "First Vespers of …", which the wide niche sets under the
    /// invitation too, though its table glosses every hour (#959).
    pub eve: bool,
}

impl Invitation {
    /// The invitation on an evening whose Vespers is the First Vespers of `first_vespers_of`
    /// (the feast or Sunday that owns the evening, as `office::VespersOwner::IOfFollowing`
    /// names it): while it invites to this day's Vespers, its gloss says so
    /// ([`first_vespers_gloss`]) instead of "Evening prayer". Any other invitation is unchanged.
    pub fn on_eve(mut self, first_vespers_of: Option<&str>) -> Invitation {
        if let Some(feast) = first_vespers_of.filter(|f| !f.trim().is_empty())
            && self.current == "vespers"
        {
            self.gloss = first_vespers_gloss(feast);
            self.eve = true;
        }
        self
    }
}

/// Home's quiet word under "Pray Vespers" when the evening already belongs to the morrow:
/// "First Vespers of the Nativity of Our Lord", "First Vespers of I Sunday of Advent". It is a
/// gloss of one line under the invitation (cut short with an ellipsis on a narrow phone, as every
/// front sets it), so the name is its short form, read in the run of the
/// sentence: only up to its first comma ("St Cyril of Alexandria", not his titles), without a
/// "(Resumed)" or "(Gaudete)" after it, "The Feast of" going by its familiar name ("Corpus
/// Christi") or else dropped ("Our Lord Jesus Christ the King"), an anticipated Sunday's "Office
/// of" dropped, "B.V.M." spelled out, and "the" before a mystery or a day that takes one ("the
/// Epiphany of Our Lord", "the Octave Day of All Saints", "the Sunday of the Resurrection"). Each
/// front sets it as the hour's gloss, so it is typeset where that is.
pub fn first_vespers_gloss(feast: &str) -> String {
    // Mysteries, octaves and days whose name reads with "the" before it.
    const TAKES_THE: &[&str] = &[
        "Annunciation",
        "Ascension",
        "Assumption",
        "Circumcision",
        "Conception",
        "Dedication",
        "Epiphany",
        "Exaltation",
        "Expectation",
        "Finding",
        "Holy",
        "Most",
        "Motherhood",
        "Nativity",
        "Octave",
        "Presentation",
        "Purification",
        "Saturday",
        "Seven",
        "Solemnity",
        "Sunday",
        "Transfiguration",
        "Vigil",
        "Visitation",
    ];
    let (name, alias) = split_alias(feast);
    let alias = alias.trim_start_matches('(').trim_end_matches(')').trim();
    let name = name.trim();
    let name = match name.strip_prefix("The Feast of ").or_else(|| name.strip_prefix("Feast of ")) {
        Some(_) if !alias.is_empty() => alias,
        Some(rest) => rest,
        None => name,
    };
    let name = name.strip_prefix("Office of the ").or_else(|| name.strip_prefix("Office of ")).unwrap_or(name);
    let name = name.split(',').next().unwrap_or(name).trim().replace("B.V.M.", "Blessed Virgin Mary");
    let name = match name.strip_prefix("The ").or_else(|| name.strip_prefix("the ")) {
        Some(rest) => format!("the {rest}"),
        None if TAKES_THE.contains(&name.split(' ').next().unwrap_or("")) => format!("the {name}"),
        None => name,
    };
    format!("First Vespers of {name}")
}

/// What an hour is, for a newcomer reading home's invitation: "Evening prayer".
pub fn hour_gloss(slug: &str) -> &'static str {
    match slug {
        "lauds" => "Morning praise",
        "prime" => "Prayer as work begins",
        "terce" => "Mid-morning prayer",
        "sext" => "Midday prayer",
        "none" => "Afternoon prayer",
        "vespers" => "Evening prayer",
        "compline" => "Prayer before sleep",
        "matins" => "The night office",
        _ => "",
    }
}

/// What an hour the app does not yet pray says in its place on home and About: Matins, until
/// its texts are in. Set in small capitals under the hour's name, which is not a link.
pub const COMING_SOON: &str = "coming soon";

/// Whether an hour is shown but not yet prayed in the app ([`COMING_SOON`]).
pub fn hour_coming_soon(slug: &str) -> bool {
    slug == "matins"
}

/// How fast home's mark of an hour prayed lets a reader go: words a second, a quick silent
/// reading (480 a minute), so a reader praying at any pace earns it and one scrolling through
/// in seconds does not. app.js mirrors these three; office-web tests the two agree.
pub const PRAYED_WORDS_PER_SECOND: f64 = 8.0;
/// The share of an hour's words that must be read on screen: a reader may skip a psalm said
/// by heart and still have prayed the hour.
pub const PRAYED_SHARE: f64 = 0.7;
/// The most one step of a reading counts, in seconds: a device that slept does not read.
pub const PRAYED_LONGEST_STEP: f64 = 5.0;

/// A reader's way through an hour's words, for home's mark of the hours prayed. Words are
/// read only while on screen, at no more than [`PRAYED_WORDS_PER_SECOND`], each once, and in
/// order from the first unread word on screen: words scrolled past unread stay unread until
/// they are on screen again, and time spent at the end does not read the beginning.
///
/// The words read are kept as stretches of the hour's words, not as one point reached: a reader
/// whose swipe carries the page past the place being prayed, and who scrolls back to it, reads
/// the words passed over when they are said, as a reader turning a page too far does. A front
/// sends and keeps the stretches flat, as start and end pairs ([`Reading::flat`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// The stretches of the hour's words read, in order, apart, each from its start to its end.
    pub spans: Vec<(f64, f64)>,
}

impl Reading {
    /// `seconds` more on the page, with the hour's words from `first` to `end` on screen.
    pub fn advance(mut self, first: f64, end: f64, seconds: f64) -> Reading {
        let mut budget = seconds.clamp(0.0, PRAYED_LONGEST_STEP) * PRAYED_WORDS_PER_SECOND;
        let mut at = first.max(0.0);
        let mut i = 0;
        while budget > 0.0 && at < end {
            // Past the stretches that end before here; one that holds `at` moves it to its end.
            while i < self.spans.len() && self.spans[i].1 <= at {
                i += 1;
            }
            if i < self.spans.len() && self.spans[i].0 <= at {
                at = self.spans[i].1;
                continue;
            }
            let gap_end = self.spans.get(i).map_or(end, |s| s.0.min(end));
            let to = (at + budget).min(gap_end);
            // A budget too small to move past `at` (a rounding's remainder) reads nothing more.
            if to <= at {
                break;
            }
            budget -= to - at;
            self.spans.insert(i, (at, to));
            at = to;
        }
        self.spans.dedup_by(|b, a| {
            let join = b.0 <= a.1;
            if join {
                a.1 = a.1.max(b.1);
            }
            join
        });
        self
    }

    /// How many words have been read.
    pub fn read(&self) -> f64 {
        self.spans.iter().map(|(a, b)| b - a).sum()
    }

    /// Whether the reader, now at the hour's end, has prayed its `total` words. A stretch past
    /// the end (read before a section was folded away) counts only to the end.
    pub fn prayed(&self, total: f64, at_end: bool) -> bool {
        let read: f64 = self.spans.iter().map(|&(a, b)| (b.min(total) - a.max(0.0)).max(0.0)).sum();
        at_end && total > 0.0 && read >= total * PRAYED_SHARE
    }

    /// The stretches as a front sends and keeps them: start, end, start, end.
    pub fn flat(&self) -> Vec<f64> {
        self.spans.iter().flat_map(|&(a, b)| [a, b]).collect()
    }

    /// Stretches a front kept, read back: pairs in order, apart and finite, else none.
    pub fn from_flat(flat: &[f64]) -> Reading {
        let (pairs, _) = flat.as_chunks::<2>();
        let spans: Vec<(f64, f64)> = pairs.iter().map(|&[a, b]| (a, b)).collect();
        let ok = flat.len().is_multiple_of(2)
            && spans.iter().all(|&(a, b)| a.is_finite() && b.is_finite() && 0.0 <= a && a < b)
            && spans.windows(2).all(|w| w[0].1 < w[1].0);
        Reading { spans: if ok { spans } else { Vec::new() } }
    }
}

/// How long an hour keeps the reader's place, like the ribbon a breviary keeps in it: an hour
/// left in the middle when the reader was taken away (the phone locked, the door answered) and
/// the page then lost (a tab discarded, an installed web app or a native app closed by the
/// system in the background) opens again where it was, if it is opened again within this time.
/// Long enough for an interruption, short enough that a later return to the same hour is a new
/// beginning. The web renders it into the hour page; the apps ask [`reopens_at_place`].
pub const PLACE_KEPT_MINUTES: u32 = 45;

/// Whether an hour opens at the place the reader was taken away from, rather than at its top:
/// only that same hour of that same day (`same_hour`: the page's hour and date, Compline after
/// midnight still yesterday's), opened again within [`PLACE_KEPT_MINUTES`] of being left
/// (`seconds_away`; a clock set back counts as too long), and not yet prayed (home's mark).
///
/// A place is kept only while the system, not the reader, closed the page: an hour the reader
/// left by a link or a control of the app (home, another hour, the ordo, another day) keeps
/// none, so a deliberate return opens at the top. Each front keeps the place in its own way
/// (the web's `office-place`, iOS's scene storage, Android's saved state of the visit) and asks
/// this when the hour opens. Nothing moves: the page appears at the place, and scrolling up is
/// the way back to the start.
pub fn reopens_at_place(same_hour: bool, prayed: bool, seconds_away: f64) -> bool {
    same_hour && !prayed && (0.0..=f64::from(PLACE_KEPT_MINUTES) * 60.0).contains(&seconds_away)
}

/// The leaf on the consecration cross that ends an hour, under its last Amen. The hour is marked
/// prayed by [`Reading`] as ever, and home shows that mark as ever; the cross takes its gold only
/// once the hour has been marked and the cross then stands wholly on the screen (that mark is
/// made as the top of the cross first comes into sight, often while the Our Father is still being
/// said, and gold at the foot of the screen then would be a glint during the prayer). The gold
/// then comes up evenly over `render_blocks::Tempo::GILD`, once; reopened, an hour already
/// prayed is gilt from the first paint, with nothing moving. A bare hour (the Triduum, the Office
/// of the Dead, an hour whose last section is said bare) takes no leaf, as its capitals take none.
///
/// Whether an hour ends bare is [`ends_bare`], which every front reads (the web's `end_bare`,
/// the apps' `HourView::end_bare`). The apps ask [`EndLeaf::opens`] and [`EndLeaf::next`];
/// app.js mirrors them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndLeaf {
    /// The cross in its paint, as every hour ends.
    Paint,
    /// The gold coming up, in this visit: the one time it moves.
    Gilding,
    /// Gilt from the first paint: the hour was prayed before this visit.
    Gilt,
}

/// Whether an hour ends bare, so that the cross under its last Amen takes no leaf: a bare hour
/// (`OfficeHour::bare`), or one whose last section is said bare (Vespers of All Saints followed by
/// Vespers of the Dead on the eve of All Souls, Diurnal pp. 641–642: the bare sections close the
/// hour, so the cross follows them).
pub fn ends_bare(bare: bool, sections: &[OfficeSection]) -> bool {
    bare || sections.last().is_some_and(|s| s.bare)
}

/// The two gilt points beside the closing cross follow the double Alleluia in the
/// dismissal, even when a feast holds Vespers on the eve of Septuagesima.
pub fn ends_with_alleluia(hour: &OfficeHour) -> bool {
    hour.sections.iter().flat_map(|s| &s.elements).any(|e| e.source_ref == "shared/formulas/benedicamus-domino-alleluia")
}

impl EndLeaf {
    /// The cross as the hour opens: gilt at once if home already marks the hour `prayed`, unless
    /// the hour is `bare`.
    pub fn opens(bare: bool, prayed: bool) -> EndLeaf {
        if prayed && !bare { EndLeaf::Gilt } else { EndLeaf::Paint }
    }

    /// The cross after a look at the page: it starts gilding once the hour is marked `prayed` and
    /// the cross is `wholly_shown`, and never goes back.
    pub fn next(self, bare: bool, prayed: bool, wholly_shown: bool) -> EndLeaf {
        match self {
            EndLeaf::Paint if !bare && prayed && wholly_shown => EndLeaf::Gilding,
            leaf @ (EndLeaf::Paint | EndLeaf::Gilding | EndLeaf::Gilt) => leaf,
        }
    }
}

/// The invitation on home for `shown`, given the reader's own day and clock hour.
pub fn invitation(shown: Date, now: Date, now_hour: i8) -> Invitation {
    if shown != now {
        return Invitation { hour: "lauds", label: "Open Lauds".to_string(), date: shown, current: "", gloss: String::new(), eve: false };
    }
    let (hour, name, offset) = current_hour_entry(now_hour);
    Invitation {
        hour,
        label: format!("Pray {name}"),
        date: now.add_days(offset),
        current: if offset == 0 { hour } else { "" },
        gloss: hour_gloss(hour).to_string(),
        eve: false,
    }
}

/// The reminder page's hours, as the web offers them and the apps start from: slug, name, the
/// suggested time (hour, minute), and whether it starts chosen.
pub const REMINDER_DEFAULTS: [(&str, &str, u32, u32, bool); 7] = [
    ("lauds", "Lauds", 6, 45, true),
    ("prime", "Prime", 7, 30, false),
    ("terce", "Terce", 9, 0, false),
    ("sext", "Sext", 12, 0, false),
    ("none", "None", 15, 0, false),
    ("vespers", "Vespers", 18, 0, true),
    ("compline", "Compline", 21, 0, true),
];

/// A reminder's headline: the office and the day it keeps ("Vespers — III Sunday in Lent"), as
/// the web's calendar feed names its events and the apps name their notifications.
pub fn reminder_summary(hour: &str, day: &CalendarDay) -> String {
    format!("{} — {}", title_case(hour), day_name(day))
}

/// A reminder's detail: the celebration's rank, the season, the colour, and any commemorations.
pub fn reminder_description(day: &CalendarDay) -> String {
    let mut parts = Vec::new();
    if let Some(c) = &day.celebration {
        parts.push(c.rank.display_name().to_string());
    }
    parts.push(title_case(day.season.as_str()));
    parts.push(day.color.as_str().to_string());
    parts.extend(day.commemorations.iter().map(|c| format!("Comm. {}", c.name)));
    parts.join(" · ")
}

/// The GitHub new-issue endpoint behind "Report a problem".
const REPO_ISSUES_URL: &str = "https://github.com/orthodoxwest/office/issues/new";
/// "Report a problem" where no hour is composed to name (a page that could not be shown).
pub const REPORT_ISSUE_URL: &str = REPO_ISSUES_URL;

/// Escapes a query component; spaces become `+`.
pub fn query_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &c in s.as_bytes() {
        match c {
            b' ' => out.push('+'),
            c if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'~') => out.push(c as char),
            c => out.push_str(&format!("%{c:02X}")),
        }
    }
    out
}

/// `url.Values{title, body, labels=review}.Encode()`: keys sorted.
fn issue_url(title: &str, body: &str) -> String {
    format!("{REPO_ISSUES_URL}?body={}&labels=review&title={}", query_escape(body), query_escape(title))
}

pub fn season_str(hour: &OfficeHour) -> &'static str {
    hour.season.map(|s| s.as_str()).unwrap_or("")
}

/// The notice's title when a page fails to be put together, on every front.
pub const FAILED_TITLE: &str = "Something went wrong";
/// What the web's notice says under [`FAILED_TITLE`]; the engine's own words go to the log.
pub const FAILED_MESSAGE: &str = "This page could not be put together. Please try again in a moment.";
/// What the apps say when an hour cannot be composed, under [`FAILED_TITLE`].
pub const HOUR_FAILED: &str = "This hour could not be put together.";
/// What every front says when a feast's page or a search finds no feast.
pub const FEAST_MISSING: &str = "No feast or saint by that name";

/// What an hour's header names on the muted line after the date, where the season stands, on
/// the evening whose Vespers already keeps the morrow ([`gloss::FIRST_VESPERS_GLOSS`]).
pub const FIRST_VESPERS: &str = "First Vespers";

/// What Compline's header names on the muted line after the date on an evening whose Vespers
/// already kept the morrow ([`gloss::COMPLINE_EVE_GLOSS`]).
pub const COMPLINE_EVE: &str = "Eve";

/// An hour's header under its title: the muted line after the date, and the day's name under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HourHeading {
    /// The season as [`season_label`] names it ("Advent"), or [`FIRST_VESPERS`] / [`COMPLINE_EVE`]
    /// on an evening whose Vespers is the morrow's First Vespers: the date is today's and the name
    /// below it the morrow's, so the line says why, and the morrow's season would read as today's.
    /// Empty when the season goes unnamed (after Pentecost).
    pub season: String,
    /// The celebration the hour belongs to, or on a feria the day's name as home gives it
    /// ([`day_name`]: "Tuesday after Advent IV", "Advent feria"), so the hour names the day
    /// home named.
    pub feast: String,
}

/// The header of `hour`, composed for `day`; `first_vespers` when the evening is the First
/// Vespers of the morrow's feast or Sunday (`VespersDesignation::first_vespers_of`). Vespers says
/// [`FIRST_VESPERS`] and the Compline after it says [`COMPLINE_EVE`], except on Holy Saturday
/// (whose evening office belongs to the Paschal Triduum rather than ordinary First Vespers).
pub fn hour_heading(hour: &OfficeHour, day: &CalendarDay, first_vespers: bool) -> HourHeading {
    let is_holy_saturday = day.celebration.as_ref().is_some_and(|c| c.id == "holy-saturday");
    let eve = first_vespers && !is_holy_saturday && !hour.feast.is_empty();
    let season = if eve && hour.hour.eq_ignore_ascii_case("vespers") {
        FIRST_VESPERS.into()
    } else if eve && hour.hour.eq_ignore_ascii_case("compline") {
        COMPLINE_EVE.into()
    } else {
        season_label(season_str(hour))
    };
    HourHeading { season, feast: if hour.feast.is_empty() { day_name(day) } else { hour.feast.clone() } }
}

fn celebration(hour: &OfficeHour) -> String {
    if hour.feast.is_empty() { format!("{} feria", title_case(season_str(hour))) } else { hour.feast.clone() }
}

/// A prefilled issue identifying the exact page under review.
pub fn report_url(hour: &OfficeHour, hour_name: &str, date_slug: &str) -> String {
    let celebration = celebration(hour);
    let title = format!("[review] {} — {date_slug} ({celebration})", hour.title);
    let body = format!(
        "**Page:** /{hour_name}/{date_slug}?form={form}
**Prayer form:** {label}
**Celebration:** {celebration}
**Season:** {season}

**Category** (check all that apply):
- [ ] Missing proper — the app shows a generic/ordinary text where the diurnal or archdiocese supplement has a specific one
- [ ] Incorrect translation — wording differs from our diocesan books
- [ ] Logic or rubric error — wrong structure, missing or extra element, wrong psalms/antiphons for the day

**What the books say** (cite diurnal/supplement page if possible):

**What the app shows:**

",
        form = hour.form.as_str(),
        label = hour.form.label(),
        season = title_case(season_str(hour)),
    );
    issue_url(&title, &body)
}

/// One row of the Tabula Temporaria: a figure, or a date and the day it leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabulaRow {
    pub label: &'static str,
    pub value: String,
    pub date: Option<Date>,
    /// Feast identifier in `FeastIndex` when the row names a moveable feast, else empty.
    pub feast_id: &'static str,
}

/// The Tabula Temporaria as the printed ordo opens: the year's figures, its moveable feasts, and
/// its Ember days.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabulaRows {
    pub figures: Vec<TabulaRow>,
    pub moveable: Vec<TabulaRow>,
    pub ember: Vec<TabulaRow>,
}

pub fn tabula(year: i32) -> TabulaRows {
    let t = calendar::Tabula::compute(year);
    let moveable = calendar::MoveableDates::compute(year);
    let figure = |label, value| TabulaRow { label, value, date: None, feast_id: "" };
    let date = |label, d: Date, feast_id| TabulaRow { label, value: format!("{} {}", month_name(d), d.day()), date: Some(d), feast_id };
    let ember = |label, e: &calendar::computus::EmberSet| TabulaRow {
        label,
        value: format!("{} {}, {}, {}", month_name(e.wed), e.wed.day(), e.fri.day(), e.sat.day()),
        date: Some(e.wed),
        feast_id: "",
    };
    TabulaRows {
        figures: vec![
            figure("Golden Number", calendar::computus::roman(t.golden_number)),
            figure("Dominical Letter", t.dominical_letter.to_string()),
            figure("Sundays after Epiphany", t.sundays_after_epiphany.to_string()),
            figure("Sundays after Pentecost", t.sundays_after_pentecost.to_string()),
        ],
        moveable: vec![
            date("Septuagesima Sunday", moveable.septuagesima, "septuagesima"),
            date("Ash Wednesday", moveable.ash_wednesday, "ash-wednesday"),
            date("Easter (Pascha) Day", moveable.easter, "easter-sunday"),
            date("Ascension Day", moveable.ascension, "ascension"),
            date("Pentecost", moveable.pentecost, "pentecost"),
            date("Corpus Christi", moveable.corpus_christi, "corpus-christi"),
            date("Advent Sunday", moveable.advent1, ""),
        ],
        ember: vec![
            ember("Spring (Lent)", &t.spring),
            ember("Summer (Whitsun)", &t.summer),
            ember("Autumn (Holy Cross)", &t.autumn),
            ember("Winter (Advent)", &t.winter),
        ],
    }
}

/// "Anno Domini MMXXVI"'s numeral, or empty past the numerals' reach.
pub fn year_roman(year: i32) -> String {
    if (1..=3999).contains(&year) { calendar::computus::roman(year) } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every front's date picker and the templates' date fields keep to the offered years.
    #[test]
    fn every_front_offers_the_same_years() {
        let read =
            |path: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)).expect(path);
        assert_eq!(offered_years(2026), 1996..=2126);
        let (back, ahead) = (YEARS_BACK, YEARS_AHEAD);
        let js = read("apps/office-web/static/app.js");
        assert!(js.contains(&format!("var YEARS_BACK = {back};")) && js.contains(&format!("var YEARS_AHEAD = {ahead};")), "app.js");
        for template in ["home", "hour"] {
            let html = read(&format!("crates/render-html/templates/{template}.html"));
            assert!(html.contains(r#"min="{{ first_year }}-01-01" max="{{ last_year }}-12-31""#), "{template}.html's date field");
        }
        let kotlin = read("apps/android/app/src/main/kotlin/org/orthodoxwest/office/Chrome.kt");
        assert!(
            kotlin.contains(&format!("const val YEARS_BACK = {back}")) && kotlin.contains(&format!("const val YEARS_AHEAD = {ahead}")),
            "Chrome.kt"
        );
        let swift = read("apps/ios/Office/Chrome.swift");
        assert!(swift.contains(&format!("let yearsBack = {back}")) && swift.contains(&format!("let yearsAhead = {ahead}")), "Chrome.swift");
    }

    #[test]
    fn lauds_prime_and_vespers_open_their_prayers() {
        let open: Vec<_> = liturgy::HOUR_NAMES.into_iter().filter(|h| prayers_open_by_default(h)).collect();
        assert_eq!(open, ["lauds", "prime", "vespers"]);
        assert!(prayers_open_by_default("matins"));
    }

    #[test]
    fn query_escape_encodes_special_characters() {
        assert_eq!(query_escape("a b/c?d=é—*"), "a+b%2Fc%3Fd%3D%C3%A9%E2%80%94%2A");
    }

    #[test]
    fn split_alias_parts_a_trailing_familiar_name_only() {
        assert_eq!(
            split_alias("The Feast of the Most Holy Body of Christ (Corpus Christi)"),
            ("The Feast of the Most Holy Body of Christ", "(Corpus Christi)")
        );
        assert_eq!(split_alias("Saturday before Low Sunday (Sabbato in Albis)"), ("Saturday before Low Sunday", "(Sabbato in Albis)"));
        assert_eq!(
            split_alias("Commemoration of All the Faithful Departed (All Souls' Day)"),
            ("Commemoration of All the Faithful Departed", "(All Souls' Day)")
        );
        assert_eq!(split_alias("Ss Fabian (Bishop) & Sebastian, Martyrs"), ("Ss Fabian (Bishop) & Sebastian, Martyrs", ""));
        assert_eq!(
            split_alias("Ss Cornelius (Bishop) & Cyprian (Bishop), Martyrs"),
            ("Ss Cornelius (Bishop) & Cyprian (Bishop), Martyrs", "")
        );
        assert_eq!(split_alias("Christmas feria"), ("Christmas feria", ""));
        assert_eq!(split_alias("(Resumed)"), ("(Resumed)", ""));
    }

    #[test]
    fn season_label_names_tides_and_leaves_pentecost_unnamed() {
        assert_eq!(season_label("easter"), "Eastertide");
        assert_eq!(season_label("christmas"), "Christmastide");
        assert_eq!(season_label("epiphany"), "Epiphanytide");
        assert_eq!(season_label("pentecost"), "");
        assert_eq!(season_label("lent"), "Lent");
        assert_eq!(season_label("passiontide"), "Passiontide");
        assert_eq!(season_label("septuagesima"), "Septuagesima");
        assert_eq!(season_label("advent"), "Advent");
        assert_eq!(season_label(""), "");
    }

    fn bare_day(season: Season, tempora: &str) -> CalendarDay {
        CalendarDay {
            date: Date::new(2026, 10, 7),
            season,
            tempora: Some(tempora.into()),
            celebration: None,
            commemorations: Vec::new(),
            color: season.color(),
            resolution_rule: String::new(),
            occurrence_decisions: Vec::new(),
            feria_commemoration: None,
            temporal_week_id: None,
            within_octave_of: None,
            octave_office: None,
            penitential: Default::default(),
            monastic: Vec::new(),
        }
    }

    #[test]
    fn day_name_leaves_pentecost_off_a_plain_feria() {
        let mut day = bare_day(Season::Pentecost, "");
        day.tempora = None;
        assert_eq!(day_name(&day), "Feria");
        day.season = Season::Advent;
        assert_eq!(day_name(&day), "Advent feria");
    }

    #[test]
    fn day_heading_names_the_season_as_the_hours_do() {
        // A bare "Pentecost" under an October date reads as the feast; the season after it goes unnamed.
        assert_eq!(day_heading(&bare_day(Season::Pentecost, "Holy Rosary")).season, "");
        assert_eq!(day_heading(&bare_day(Season::Easter, "St Mark")).season, "Eastertide");
        assert_eq!(day_heading(&bare_day(Season::Lent, "St Joseph")).season, "Lent");
        // A name that already says the season keeps it off the line.
        assert_eq!(day_heading(&bare_day(Season::Lent, "III Sunday in Lent")).season, "");
        assert_eq!(day_heading(&bare_day(Season::Advent, "Ember Wednesday in Advent")).season, "");
        // Naming a tide's feast does not name the tide.
        assert_eq!(day_heading(&bare_day(Season::Epiphany, "Day II within the Octave of the Epiphany")).season, "Epiphanytide");
        assert_eq!(day_heading(&bare_day(Season::Epiphany, "II Sunday after Epiphany")).season, "Epiphanytide");
        assert_eq!(day_heading(&bare_day(Season::Easter, "Monday in Easter Week")).season, "Eastertide");
    }

    #[test]
    fn gilding_veils_passiontide_quiets_the_penitential_days_and_warms_paschaltide() {
        use Color::*;
        use Season::*;
        let class = |s, c, p| gilding_class(Some(s), Some(c), p);
        // The veil, on a feria and a feast alike: the Annunciation in Passiontide.
        assert_eq!(class(Passiontide, Violet, false), "season-passiontide");
        assert_eq!(class(Passiontide, White, false), "season-passiontide");
        // Paschaltide: Eastertide, and the Octave of Pentecost while the hour is still paschal.
        assert_eq!(class(Easter, White, true), "season-eastertide");
        assert_eq!(class(Pentecost, Red, true), "season-eastertide");
        assert_eq!(class(Pentecost, Red, false), "");
        // The penitential seasons, their feasts included; and any other violet day.
        for s in [Advent, Septuagesima, Lent] {
            assert_eq!(class(s, Violet, false), "season-quiet", "{s:?}");
            assert_eq!(class(s, White, false), "season-quiet", "{s:?}");
        }
        assert_eq!(class(Pentecost, Violet, false), "season-quiet", "an Ember day in September");
        assert_eq!(class(Easter, Violet, true), "season-quiet", "a Rogation day");
        // Rose lifts the quiet; black and the Office of the Dead keep the ordinary gold.
        assert_eq!(class(Lent, Rose, false), "");
        assert_eq!(class(Advent, Rose, false), "");
        assert_eq!(class(Pentecost, Black, false), "");
        for s in [Christmas, Epiphany, Pentecost] {
            assert_eq!(class(s, White, false), "", "{s:?}");
        }
        assert_eq!(gilding_class(None, None, false), "");
    }

    #[test]
    fn a_day_is_in_paschaltide_through_the_saturday_of_the_pentecost_octave() {
        let m = MoveableDates::compute(2026);
        let day = |date: Date, season| CalendarDay { date, season, ..bare_day(season, "") };
        assert!(day_in_paschaltide(&day(Date::new(2026, 4, 12), Season::Easter), &m));
        assert!(day_in_paschaltide(&day(Date::new(2026, 5, 31), Season::Pentecost), &m));
        assert!(day_in_paschaltide(&day(Date::new(2026, 6, 6), Season::Pentecost), &m));
        assert!(!day_in_paschaltide(&day(Date::new(2026, 6, 7), Season::Pentecost), &m));
        assert!(!day_in_paschaltide(&day(Date::new(2026, 4, 11), Season::Passiontide), &m));
    }

    #[test]
    fn rank_class_frames_only_first_class_feasts() {
        assert_eq!(rank_class(Some(Rank::Double1stClass), Some(Color::White), false), "rank-first-class");
        assert_eq!(rank_class(Some(Rank::Double1stClass), Some(Color::Red), false), "rank-first-class");
        // The penitential first-class days (Lent's Sundays, Ash Wednesday, Good Friday, Laetare) are not framed.
        assert_eq!(rank_class(Some(Rank::Double1stClass), Some(Color::Violet), false), "");
        assert_eq!(rank_class(Some(Rank::Double1stClass), Some(Color::Black), false), "");
        assert_eq!(rank_class(Some(Rank::Double1stClass), Some(Color::Rose), false), "");
        // Nor a bare hour: Maundy Thursday's and Holy Saturday's white Hours are Tenebrae's.
        assert_eq!(rank_class(Some(Rank::Double1stClass), Some(Color::White), true), "");
        assert_eq!(rank_class(Some(Rank::Double2ndClass), Some(Color::White), false), "");
        assert_eq!(rank_class(Some(Rank::Simple), Some(Color::White), false), "");
        assert_eq!(rank_class(None, None, false), "");
    }

    #[test]
    fn home_keeps_first_class_feasts_but_not_the_triduum_or_penitential_days() {
        use calendar::{Category, Feast};
        use std::sync::Arc;
        // 2027: Pascha (Julian) is 2 May, so the Triduum is 29 April to 1 May.
        let m = MoveableDates::compute(2027);
        let day = |date: Date, rank, color| CalendarDay {
            date,
            celebration: Some(Arc::new(Feast::synthetic("x", "X", rank, color, Category::Lord))),
            color,
            ..bare_day(Season::Pentecost, "")
        };
        assert!(home_first_class(&day(Date::new(2027, 1, 7), Rank::Double1stClass, Color::White), &m));
        assert!(home_first_class(&day(Date::new(2027, 6, 20), Rank::Double1stClass, Color::Red), &m));
        assert!(!home_first_class(&day(Date::new(2027, 1, 7), Rank::Double2ndClass, Color::White), &m));
        // Maundy Thursday and Holy Saturday are white, Good Friday black: all bare at home.
        assert!(!home_first_class(&day(Date::new(2027, 4, 29), Rank::Double1stClass, Color::White), &m));
        assert!(!home_first_class(&day(Date::new(2027, 4, 30), Rank::Double1stClass, Color::Black), &m));
        assert!(!home_first_class(&day(Date::new(2027, 5, 1), Rank::Double1stClass, Color::White), &m));
        assert!(!home_first_class(&day(Date::new(2027, 3, 14), Rank::Double1stClass, Color::Violet), &m));
        assert!(!home_first_class(&bare_day(Season::Pentecost, ""), &m));
    }

    #[test]
    fn titles_and_dates() {
        assert_eq!(title_case("advent"), "Advent");
        assert_eq!(title_case(""), "");
        let d = Date::new(2026, 3, 15);
        assert_eq!(long_date(d), "Sunday, March 15, 2026");
        assert_eq!(date_slug(d), "2026-03-15");
        assert_eq!(date_slug(Date::new(812, 1, 2)), "0812-01-02");
        assert_eq!(date_slug(Date::new(-1, 1, 1)), "-0001-01-01");
        assert_eq!(date_slug(Date::new(10000, 1, 1)), "10000-01-01");
        assert_eq!(long_date(Date::new(2026, 3, 11)), "Wednesday, March 11, 2026");
        assert_eq!(month_name(d), "March");
    }

    #[test]
    fn current_hour_entry_at_every_boundary() {
        for (start, slug, label, offset) in CURRENT_HOUR_SCHEDULE {
            assert_eq!(current_hour_entry(start), (slug, label, offset), "{start:02}:00");
        }
        assert_eq!(current_hour_entry(1), ("compline", "Compline", -1));
        assert_eq!(current_hour_entry(16), ("none", "None", 0));
        assert_eq!(current_hour_entry(23), ("compline", "Compline", 0));
    }

    #[test]
    fn an_hour_is_prayed_only_when_read_at_a_praying_pace() {
        let total = 1200.0;
        // Scrolled to the end in three seconds, the first screen and the last read.
        let quick = Reading::default().advance(0.0, 80.0, 1.0).advance(500.0, 600.0, 1.0).advance(1130.0, 1200.0, 1.0);
        assert!(!quick.prayed(total, true));
        // Left at the end: only the end's own words are read, however long.
        let parked = (0..60).fold(Reading::default().advance(1130.0, 1200.0, 1.0), |r, _| r.advance(1130.0, 1200.0, 5.0));
        assert_eq!(parked.read(), 70.0);
        assert!(!parked.prayed(total, true));
        // A screen at a time, with a minute on each: prayed, but only once at the end.
        let mut slow = Reading::default();
        for screen in 0..12 {
            let first = f64::from(screen) * 100.0;
            for _ in 0..12 {
                slow = slow.advance(first, first + 100.0, 5.0);
            }
        }
        assert_eq!(slow.read(), total);
        assert_eq!(slow.spans, vec![(0.0, total)]);
        assert!(slow.prayed(total, true) && !slow.prayed(total, false));
        // A whole hour on one screen still takes reading time; a sleeping device counts five seconds.
        let tall = Reading::default().advance(0.0, total, 3600.0);
        assert_eq!(tall.read(), PRAYED_LONGEST_STEP * PRAYED_WORDS_PER_SECOND);
        assert!(!Reading::default().prayed(0.0, true));
    }

    #[test]
    fn words_passed_over_are_read_when_the_reader_scrolls_back_to_them() {
        let total = 1200.0;
        // Each page turn overshoots by a screen and is scrolled back three seconds later: the
        // screen passed over is read when it is said, not lost.
        let mut reading = Reading::default();
        for screen in 0..12 {
            let first = f64::from(screen) * 100.0;
            let beyond = (first + 100.0).min(total - 100.0);
            for _ in 0..3 {
                reading = reading.advance(beyond, beyond + 100.0, 1.0);
            }
            for _ in 0..12 {
                reading = reading.advance(first, first + 100.0, 5.0);
            }
        }
        assert_eq!(reading.spans, vec![(0.0, total)]);
        assert!(reading.prayed(total, true));
        // Each word is read once: back and forth over one screen reads that screen and no more.
        let sway =
            (0..60).fold(Reading::default(), |r, i| if i % 2 == 0 { r.advance(0.0, 100.0, 5.0) } else { r.advance(50.0, 150.0, 5.0) });
        assert_eq!(sway.read(), 150.0);
        // Reading resumes at the first unread word on screen, between stretches already read.
        let holes = Reading { spans: vec![(0.0, 10.0), (20.0, 30.0)] }.advance(0.0, 40.0, 2.0);
        assert_eq!(holes.spans, vec![(0.0, 36.0)]);
        // A remainder too small to move past a word far into the hour ends the step.
        let far = Reading { spans: vec![(0.0, 1000.0)] }.advance(1000.0, 1200.0, 1e-15);
        assert_eq!(far.spans.len(), 1);
        let ahead = Reading { spans: vec![(50.0, 60.0)] }.advance(0.0, 100.0, 1.0);
        assert_eq!(ahead.spans, vec![(0.0, 8.0), (50.0, 60.0)]);
        // A stretch past the end (a section folded away after it was read) counts to the end.
        assert!(!Reading { spans: vec![(0.0, 50.0), (100.0, 200.0)] }.prayed(150.0, true));
        assert!(Reading { spans: vec![(0.0, 60.0), (100.0, 200.0)] }.prayed(150.0, true));
    }

    #[test]
    fn a_kept_reading_comes_back_only_when_whole() {
        let reading = Reading { spans: vec![(0.0, 40.0), (90.0, 120.5)] };
        assert_eq!(Reading::from_flat(&reading.flat()), reading);
        for bad in [&[1.0][..], &[5.0, 5.0], &[10.0, 20.0, 15.0, 30.0], &[f64::NAN, 3.0], &[-1.0, 3.0]] {
            assert_eq!(Reading::from_flat(bad), Reading::default(), "{bad:?}");
        }
    }

    #[test]
    fn an_hour_ends_bare_when_it_is_bare_or_its_last_section_is() {
        let section = |bare| OfficeSection { label: String::new(), collapsible: false, bare, elements: Vec::new() };
        assert!(!ends_bare(false, &[]));
        assert!(!ends_bare(false, &[section(false), section(false)]));
        assert!(ends_bare(true, &[section(false)]));
        // Vespers of the Dead said after the day's Vespers: the hour ends bare.
        assert!(ends_bare(false, &[section(false), section(true)]));
        // A bare section that does not close the hour does not make its end bare.
        assert!(!ends_bare(false, &[section(true), section(false)]));
    }

    #[test]
    fn the_end_cross_takes_its_gold_once_prayed_and_wholly_shown() {
        use EndLeaf::*;
        // A first visit: paint until the hour is marked and the cross stands wholly on screen.
        let open = EndLeaf::opens(false, false);
        assert_eq!(open, Paint);
        assert_eq!(open.next(false, false, true), Paint, "not yet prayed");
        assert_eq!(open.next(false, true, false), Paint, "marked as the cross peeps in: no gold yet");
        assert_eq!(open.next(false, true, true), Gilding);
        // Once gilding it stays so, wherever the reader scrolls: it happens once.
        assert_eq!(Gilding.next(false, true, false), Gilding);
        // An hour prayed before is gilt from the first paint, and never gilds again.
        assert_eq!(EndLeaf::opens(false, true), Gilt);
        assert_eq!(Gilt.next(false, true, true), Gilt);
        // A bare hour takes no leaf, prayed or not.
        assert_eq!(EndLeaf::opens(true, true), Paint);
        assert_eq!(EndLeaf::opens(true, false).next(true, true, true), Paint);
    }

    #[test]
    fn an_interrupted_hour_reopens_at_its_place_only_within_the_limit() {
        let limit = f64::from(PLACE_KEPT_MINUTES) * 60.0;
        // The door answered at the third psalm, back ten minutes later: the place.
        assert!(reopens_at_place(true, false, 600.0));
        assert!(reopens_at_place(true, false, 0.0));
        assert!(reopens_at_place(true, false, limit));
        // Past the limit, the hour begins again.
        assert!(!reopens_at_place(true, false, limit + 1.0));
        assert!(!reopens_at_place(true, false, 6.0 * 3600.0));
        // Another hour, or the same hour of another day: its own top.
        assert!(!reopens_at_place(false, false, 600.0));
        // Prayed to its end: the next opening is a new office.
        assert!(!reopens_at_place(true, true, 600.0));
        // A clock set back, or no time at all, is no evidence of a short absence.
        assert!(!reopens_at_place(true, false, -60.0));
        assert!(!reopens_at_place(true, false, f64::NAN));
        // Long enough to answer the door; shorter than the two hours between Terce and Sext.
        const { assert!(PLACE_KEPT_MINUTES >= 15 && PLACE_KEPT_MINUTES < 120) };
    }

    #[test]
    fn every_hour_has_a_gloss_for_newcomers() {
        assert_eq!(hour_gloss("vespers"), "Evening prayer");
        assert!(["lauds", "prime", "terce", "sext", "none", "vespers", "compline"].iter().all(|h| !hour_gloss(h).is_empty()));
    }

    #[test]
    fn the_invitation_is_to_the_hour_being_prayed_only_today() {
        let today = Date::new(2026, 3, 15);
        let evening = invitation(today, today, 18);
        assert_eq!((evening.hour, evening.label.as_str(), evening.date, evening.current), ("vespers", "Pray Vespers", today, "vespers"));
        assert_eq!(evening.gloss, "Evening prayer");
        // Compline after midnight marks no hour today, but the invitation still says what it is.
        let late = invitation(today, today, 1);
        assert_eq!(
            (late.hour, late.date, late.current, late.gloss.as_str()),
            ("compline", Date::new(2026, 3, 14), "", "Prayer before sleep")
        );
        let other = invitation(today.add_days(1), today, 18);
        assert_eq!(
            (other.hour, other.label.as_str(), other.date, other.current, other.gloss.as_str()),
            ("lauds", "Open Lauds", today.add_days(1), "", "")
        );
    }

    #[test]
    fn an_evening_that_keeps_the_morrow_says_so_under_pray_vespers() {
        let eve = Date::new(2026, 12, 24);
        let vespers = invitation(eve, eve, 18).on_eve(Some("The Nativity of Our Lord"));
        assert_eq!((vespers.label.as_str(), vespers.gloss.as_str()), ("Pray Vespers", "First Vespers of the Nativity of Our Lord"));
        assert!(vespers.eve);
        assert!(!invitation(eve, eve, 21).on_eve(Some("The Nativity of Our Lord")).eve);
        assert!(!invitation(eve, eve, 18).on_eve(None).eve);
        // Only Vespers says it: Compline that evening, None that afternoon and another day's
        // "Open Lauds" keep their own words, and an evening of the day's own Vespers is unchanged.
        assert_eq!(invitation(eve, eve, 21).on_eve(Some("The Nativity of Our Lord")).gloss, "Prayer before sleep");
        assert_eq!(invitation(eve, eve, 14).on_eve(Some("The Nativity of Our Lord")).gloss, "Afternoon prayer");
        assert_eq!(invitation(eve.add_days(1), eve, 18).on_eve(Some("The Nativity of Our Lord")).gloss, "");
        assert_eq!(invitation(eve, eve, 18).on_eve(None).gloss, "Evening prayer");
        let gloss = |name| first_vespers_gloss(name);
        assert_eq!(gloss("I Sunday of Advent"), "First Vespers of I Sunday of Advent");
        assert_eq!(gloss("III Sunday of Advent (Gaudete)"), "First Vespers of III Sunday of Advent");
        assert_eq!(gloss("VI Sunday after Epiphany (Resumed)"), "First Vespers of VI Sunday after Epiphany");
        assert_eq!(gloss("The Feast of the Most Holy Body of Christ (Corpus Christi)"), "First Vespers of Corpus Christi");
        assert_eq!(gloss("The Feast of Our Lord Jesus Christ the King"), "First Vespers of Our Lord Jesus Christ the King");
        assert_eq!(gloss("Office of the XXII Sunday after Pentecost"), "First Vespers of XXII Sunday after Pentecost");
        // A saint's titles stay in the hour; the gloss names the saint.
        assert_eq!(gloss("St Cyril of Alexandria, Confessor, Bishop & Doctor"), "First Vespers of St Cyril of Alexandria");
        assert_eq!(gloss("Ss Fabian (Bishop) & Sebastian, Martyrs"), "First Vespers of Ss Fabian (Bishop) & Sebastian");
        assert_eq!(gloss("Solemnity of St Joseph, Spouse of the Blessed Virgin Mary"), "First Vespers of the Solemnity of St Joseph");
        // A mystery or a day takes "the"; a feast named for itself does not.
        assert_eq!(gloss("Epiphany of Our Lord"), "First Vespers of the Epiphany of Our Lord");
        assert_eq!(gloss("Sunday of the Resurrection"), "First Vespers of the Sunday of the Resurrection");
        assert_eq!(gloss("Saturday Office of the B.V.M."), "First Vespers of the Saturday Office of the Blessed Virgin Mary");
        assert_eq!(gloss("All Saints"), "First Vespers of All Saints");
        assert_eq!(gloss("Palm Sunday"), "First Vespers of Palm Sunday");
        assert_eq!(gloss("Our Lady of Walsingham"), "First Vespers of Our Lady of Walsingham");
    }

    #[test]
    fn compline_night_ends_at_lauds_even_when_the_next_compline_is_already_prayed() {
        let day = Date::new(2026, 10, 7);
        let next = Date::new(2026, 10, 8);
        // Evening on the day itself belongs to that day's Compline; unrelated dates stay unaffected.
        for hour in 20..24 {
            assert_eq!(compline_night_day(day, day, hour), Some(day), "evening at {hour}");
        }
        assert_eq!(compline_night_day(day.add_days(-1), day, 21), None);
        assert_eq!(compline_night_day(next, day, 21), None);
        // After midnight until Lauds (2:00), the night still belongs to the previous evening's Compline,
        // both on today's home and on a foreground home still showing the evening before.
        for hour in [0, 1] {
            assert_eq!(compline_night_day(next, next, hour), Some(day), "today at {hour}");
            assert_eq!(compline_night_day(day, next, hour), Some(day), "evening tab at {hour}");
            assert_eq!(compline_night_day(day.add_days(-1), next, hour), None, "unrelated at {hour}");
            assert_eq!(compline_night_day(next.add_days(1), next, hour), None, "tomorrow at {hour}");
        }
        // Neither day's mark counts from Lauds through Vespers.
        for hour in 2..20 {
            assert_eq!(compline_night_day(next, next, hour), None, "today at {hour}");
            assert_eq!(compline_night_day(day, next, hour), None, "evening tab at {hour}");
        }
        // Year boundary: after midnight on January 1 belongs to December 31 of the prior year until 2:00.
        let dec31 = Date::new(2026, 12, 31);
        let jan1 = Date::new(2027, 1, 1);
        assert_eq!(compline_night_day(jan1, jan1, 0), Some(dec31));
        assert_eq!(compline_night_day(dec31, jan1, 1), Some(dec31));
        assert_eq!(compline_night_day(jan1, jan1, 2), None);
    }

    #[test]
    fn hour_heading_separates_first_vespers_from_compline_eve_and_excludes_holy_saturday() {
        let make_hour = |name: &str, season: Option<Season>, feast: &str| OfficeHour {
            hour: name.into(),
            date: Date::new(2026, 12, 24),
            form: liturgy::PrayerForm::Private,
            title: name.into(),
            season,
            feast: feast.into(),
            rank: None,
            color: None,
            paschaltide: false,
            bare: false,
            sections: Vec::new(),
            decisions: Vec::new(),
        };
        let mut christmas_eve = bare_day(Season::Advent, "Vigil of the Nativity");
        christmas_eve.date = Date::new(2026, 12, 24);
        let v = hour_heading(&make_hour("Vespers", Some(Season::Christmas), "The Nativity of Our Lord"), &christmas_eve, true);
        let c = hour_heading(&make_hour("Compline", Some(Season::Christmas), "The Nativity of Our Lord"), &christmas_eve, true);
        let l = hour_heading(&make_hour("Lauds", Some(Season::Advent), "Vigil of the Nativity"), &christmas_eve, true);
        assert_eq!(v.season, FIRST_VESPERS);
        assert_eq!(c.season, COMPLINE_EVE);
        assert_eq!(l.season, "Advent");

        let mut holy_sat = bare_day(Season::Passiontide, "Holy Saturday");
        holy_sat.date = Date::new(2026, 4, 11);
        holy_sat.celebration = Some(std::sync::Arc::new(calendar::Feast::synthetic(
            "holy-saturday",
            "Holy Saturday",
            calendar::Rank::Double1stClass,
            calendar::Color::Violet,
            calendar::Category::Feria,
        )));
        let hs_v = hour_heading(&make_hour("Vespers", Some(Season::Easter), "Sunday of the Resurrection"), &holy_sat, true);
        let hs_c = hour_heading(&make_hour("Compline", Some(Season::Easter), "Sunday of the Resurrection"), &holy_sat, true);
        assert_eq!(hs_v.season, "Eastertide");
        assert_eq!(hs_c.season, "Eastertide");
    }
}
