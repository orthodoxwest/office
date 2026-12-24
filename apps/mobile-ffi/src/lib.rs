//! The Office engine for the native apps. The data directory is compiled in, so the apps work
//! offline and every build prays exactly the corpus it was built from. Hours arrive as
//! `render-blocks` layouts, so Kotlin and Swift set styled text and never parse the corpus grammar.

mod data;
mod feasts;
#[cfg(test)]
mod pack;

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use calendar::{CalendarData, Date, MoveableDates, build_calendar};
use corpus::typography::typeset;

/// A name or a heading as every front sets it: typeset, its short words kept with what follows
/// (`corpus::typography::keep_together`, the web's `name` filter).
pub(crate) fn name(s: &str) -> String {
    corpus::typography::keep_together(&typeset(s))
}
use liturgy::{OfficeHour, PrayerForm};
use office::prime::reads_martyrology;
use office::summary::{CommSummary, HourSummary, ordo_day};
use office::{ComposeOptions, Day, Engine, HOUR_NAMES, resolve_office_days};
use presentation::{
    MONTHS, REMINDER_DEFAULTS, compline_night_day, current_hour_entry, date_slug, day_heading, day_in_paschaltide, day_name, gilding_class,
    home_first_class, home_shows_versicle, hour_gloss, hour_versicle, invitation, long_date, rank_class, reminder_description,
    reminder_summary, report_url, season_label, split_alias, title_case,
};

pub use data::EmbeddedData;
pub use feasts::*;
use presentation::feast::{FeastIndex, YearIndex};
use presentation::rails::{Rail, octave_rails};
use presentation::sun;
// neuma's own bindings (namespace `neuma`) ride in this library, so the apps engrave a
// `BlockKind::Score` block with the one native library they already load.
use neuma_mobile as _;

uniffi::setup_scaffolding!();

#[derive(Debug, uniffi::Error)]
pub enum OfficeError {
    Failed { detail: String },
}

impl fmt::Display for OfficeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OfficeError::Failed { detail } => f.write_str(detail),
        }
    }
}

impl std::error::Error for OfficeError {}

fn failed(message: impl Into<String>) -> OfficeError {
    OfficeError::Failed { detail: message.into() }
}

/// One year's office days: the most recent year composed, kept for paging
/// between days and hours.
struct Year {
    year: i32,
    days: Vec<Day>,
    /// Each day's rail, the octaves bound (`presentation::rails`).
    rails: Vec<Rail>,
    moveable: MoveableDates,
}

/// The loaded engine. Loading parses the whole corpus, so an app keeps one.
#[derive(uniffi::Object)]
pub struct OfficeCore {
    engine: Engine,
    calendar: CalendarData,
    /// The two years last composed: a feast's page reads its day and that of its eve, and the
    /// reader moves between this year's pages and a feast's next keeping.
    years: Mutex<Vec<Arc<Year>>>,
    /// Every feast a reader can look up, and each year's keeping of them.
    feasts: FeastIndex,
    keepings: Mutex<HashMap<i32, Arc<YearIndex>>>,
    /// Each year's course under the ordo's month strip, built from the calendar alone.
    courses: Mutex<HashMap<i32, Vec<CourseMonthView>>>,
    /// Each year's date-picker marks, built from the calendar alone.
    marks: Mutex<HashMap<i32, Arc<Vec<DayMarkView>>>>,
}

#[uniffi::export]
impl OfficeCore {
    #[uniffi::constructor]
    pub fn new() -> Result<Arc<OfficeCore>, OfficeError> {
        // Lyrics are measured in the app's own Garamond, as the web measures them.
        neuma_mobile::set_lyric_metrics(presentation::CHANT_LYRIC_METRICS.to_vec());
        let src = EmbeddedData::new().map_err(failed)?;
        let engine = Engine::load(&src).map_err(|e| failed(format!("creating office engine: {e}")))?;
        let calendar = CalendarData::load(&src).map_err(|e| failed(format!("loading calendar data: {e}")))?;
        let feasts = FeastIndex::new(&calendar);
        Ok(Arc::new(OfficeCore {
            engine,
            calendar,
            years: Mutex::new(Vec::new()),
            feasts,
            keepings: Mutex::new(HashMap::new()),
            courses: Mutex::new(HashMap::new()),
            marks: Mutex::new(HashMap::new()),
        }))
    }

    /// Composes `hour` (a name from `hour_names`) for the civil date in the
    /// prayer form "private", "deacon", or "priest"; `martyrology` is the
    /// reader's setting for reading the Martyrology at Prime; `chant` the reader's Chant setting,
    /// which shows a scored hymn or Marian antiphon as its score (`BlockKind::Score`) in place of
    /// the words it sets.
    #[uniffi::method(default(martyrology = false, chant = false))]
    // The reader's settings stay plain arguments with defaults, so each app passes only its own.
    #[allow(clippy::too_many_arguments)]
    pub fn compose(
        &self,
        hour: String,
        year: i32,
        month: i32,
        day: i32,
        form: String,
        martyrology: bool,
        chant: bool,
    ) -> Result<HourView, OfficeError> {
        // The engine composes Matins for the CLI; the apps show only the hours the fronts publish.
        if !HOUR_NAMES.contains(&hour.as_str()) {
            return Err(failed(format!("unknown hour: {hour}")));
        }
        let date =
            Date::parse(&format!("{year:04}-{month:02}-{day:02}")).ok_or_else(|| failed(format!("invalid date {year}-{month}-{day}")))?;
        let form = PrayerForm::parse(&form).map_err(failed)?;
        let year = self.year(date.year())?;
        let office_day = year.days.get(date.ordinal() as usize - 1).ok_or_else(|| failed(format!("no office day for {date}")))?;
        let compose = |martyrology| {
            self.engine.compose_hour_with_options(&hour, office_day, &year.moveable, &ComposeOptions { form, martyrology }).map_err(failed)
        };
        let composed = compose(martyrology)?;
        let mut view = HourView::new(&hour, &composed, chant);
        if !composed.feast.is_empty() {
            view.feast_id = self.feast_id("", &composed.feast, date);
        }
        // The header as the web's: "First Vespers" after the date on the eve, a feria's name.
        let heading = presentation::hour_heading(&composed, office_day, office_day.vespers.first_vespers_of().is_some());
        view.feast = name(&heading.feast);
        view.season_label = heading.season;
        // Whether the setting had a reading to show or hide, as the usage beacon reports it.
        let has_reading = if martyrology { reads_martyrology(&composed) } else { hour == "prime" && reads_martyrology(&compose(true)?) };
        view.martyrology = has_reading.then_some(martyrology);
        Ok(view)
    }

    /// Whether any hymn or Marian antiphon has a score: until one does, the apps keep the Chant
    /// setting out of sight, as the web does.
    pub fn offers_chant(&self) -> bool {
        office::chant::offers_chant(&self.engine.texts)
    }

    /// Home for a civil date, as the web's home handler builds it. `today`
    /// and `clock_hour` are the device's, which decide the invitation.
    pub fn home(&self, date: CivilDate, today: CivilDate, clock_hour: i32) -> Result<HomeView, OfficeError> {
        let shown = date.parse()?;
        let now = today.parse()?;
        let year = self.year(shown.year())?;
        let day = year.days.get(shown.ordinal() as usize - 1).ok_or_else(|| failed(format!("no office day for {shown}")))?;
        let heading = day_heading(day);
        let invite = invitation(shown, now, clock_hour_i8(clock_hour)).on_eve(day.vespers.first_vespers_of());
        let versicle = if home_shows_versicle(day) {
            self.engine.compose_hour("lauds", day, &year.moveable, PrayerForm::Private).ok().and_then(|h| hour_versicle(&h))
        } else {
            None
        };
        let (feast_name, feast_alias) = split_alias(&heading.feast);
        Ok(HomeView {
            date_label: long_date(shown),
            feast: name(&heading.feast),
            feast_name: name(feast_name),
            feast_alias: typeset(feast_alias),
            octave_note: heading.octave_note,
            season: heading.season,
            color: day.color.as_str().to_string(),
            ornament: ornament(gilding_class(Some(day.season), Some(day.color), day_in_paschaltide(day, &year.moveable))),
            first_class: home_first_class(day, &year.moveable),
            penitential: day.penitential.labels().into_iter().map(String::from).collect(),
            commemorations: day.commemorations.iter().map(|c| name(&c.name)).collect(),
            feast_id: day.celebration.as_ref().map(|c| self.feast_id(&c.id, &c.name, shown)).unwrap_or_default(),
            commemoration_ids: day.commemorations.iter().map(|c| self.feast_id(&c.id, &c.name, shown)).collect(),
            versicle: versicle.as_ref().map(|v| typeset(&v.versicle)).unwrap_or_default(),
            response: versicle.as_ref().map(|v| typeset(&v.response)).unwrap_or_default(),
            is_today: shown == now,
            pray_now_label: invite.label,
            pray_now_hour: invite.hour.to_string(),
            pray_now_gloss: typeset(&invite.gloss),
            pray_now_eve: invite.eve,
            pray_now_date: CivilDate::from(invite.date),
            compline_night_date: compline_night_day(shown, now, clock_hour_i8(clock_hour)).map(CivilDate::from),
            current_hour: invite.current.to_string(),
        })
    }

    /// The reminders due over `days` days from `from`: each chosen hour at its
    /// time, on the chosen weekdays (`weekdays[0]` is Sunday), named as the
    /// web's calendar feed names its events. In date and time order. With a
    /// place, each time follows that day's sun ([`presentation::sun`]); a day
    /// without sunrise, or a place past the latitude limit, keeps the chosen
    /// times.
    pub fn reminders(
        &self,
        from: CivilDate,
        days: i32,
        choices: Vec<ReminderChoice>,
        weekdays: Vec<bool>,
        sun: Option<SunPlace>,
    ) -> Result<Vec<ReminderView>, OfficeError> {
        if let Some(place) = &sun
            && place.utc_offsets.len() < days.max(0) as usize
        {
            return Err(failed("a place needs the zone's offset for every day"));
        }
        let sun = sun.filter(|p| sun::available(p.latitude) && p.longitude.is_finite());
        if weekdays.len() != 7 {
            return Err(failed("weekdays must name all seven days, Sunday first"));
        }
        for c in &choices {
            if !HOUR_NAMES.contains(&c.hour.as_str()) {
                return Err(failed(format!("unknown hour: {}", c.hour)));
            }
            if !(0..24).contains(&c.hour_of_day) || !(0..60).contains(&c.minute) {
                return Err(failed(format!("invalid time {}:{} for {}", c.hour_of_day, c.minute, c.hour)));
            }
        }
        let mut chosen: Vec<&ReminderChoice> = choices.iter().collect();
        chosen.sort_by_key(|c| (c.hour_of_day, c.minute));
        let start = from.parse()?;
        let mut out = Vec::new();
        for i in 0..days.max(0) {
            let date = start.add_days(i);
            if !weekdays[date.weekday().number() as usize] {
                continue;
            }
            let year = self.year(date.year())?;
            let day = year.days.get(date.ordinal() as usize - 1).ok_or_else(|| failed(format!("no office day for {date}")))?;
            let today = sun.as_ref().and_then(|p| sun::sun_day(date, p.latitude, p.longitude, p.utc_offsets[i as usize]));
            let mut times: Vec<(&ReminderChoice, i32)> = chosen
                .iter()
                .map(|c| {
                    let fixed = (c.hour_of_day * 60 + c.minute) as u32;
                    (*c, today.as_ref().map_or(fixed, |t| sun::office_minute(&c.hour, t, fixed)) as i32)
                })
                .collect();
            times.sort_by_key(|&(_, m)| m);
            for (c, m) in times {
                out.push(ReminderView {
                    hour: c.hour.clone(),
                    date: CivilDate::from(date),
                    hour_of_day: m / 60,
                    minute: m % 60,
                    title: title_case(&c.hour),
                    feast: typeset(&day_name(day)),
                    summary: typeset(&reminder_summary(&c.hour, day)),
                    description: typeset(&reminder_description(day)),
                    silent: presentation::reminders::reminder_silent(&c.hour, date, &year.moveable),
                });
            }
        }
        Ok(out)
    }

    /// One month of the ordo, each day with its office digest. Compute the
    /// month's digests off the main thread.
    pub fn ordo_month(&self, year: i32, month: i32) -> Result<OrdoMonthView, OfficeError> {
        if !(1..=12).contains(&month) {
            return Err(failed(format!("invalid month {month}")));
        }
        let y = self.year(year)?;
        let days: Vec<OrdoDayView> = y
            .days
            .iter()
            .zip(&y.rails)
            .filter(|(d, _)| d.date.month() as i32 == month)
            .map(|(d, rail)| OrdoDayView::new(d, ordo_day(d, &self.engine, &y.moveable), *rail, self))
            .collect();
        Ok(OrdoMonthView { name: MONTHS[month as usize - 1].to_string(), year, month, days, course: self.ordo_course(year)? })
    }

    /// The year's course under the ordo's month strip, as the web's: for each month, January
    /// first, its runs of the rows' day colours (`presentation::course`). The calendar alone, no
    /// hour composed; kept per year.
    pub fn ordo_course(&self, year: i32) -> Result<Vec<CourseMonthView>, OfficeError> {
        if let Some(c) = self.courses.lock().map_err(|e| failed(e.to_string()))?.get(&year) {
            return Ok(c.clone());
        }
        let cal = build_calendar(year, &self.calendar).map_err(failed)?;
        let course: Vec<CourseMonthView> = presentation::course::year_course(&cal.days)
            .into_iter()
            .map(|runs| CourseMonthView {
                runs: runs
                    .into_iter()
                    .map(|r| CourseRunView { start: r.start as i32, days: r.days as i32, color: r.color.as_str().to_string() })
                    .collect(),
            })
            .collect();
        let mut courses = self.courses.lock().map_err(|e| failed(e.to_string()))?;
        if courses.len() >= MAX_COURSE_YEARS {
            courses.clear();
        }
        courses.insert(year, course.clone());
        Ok(course)
    }
}

#[uniffi::export]
impl OfficeCore {
    /// The date picker's marks for a month's days, the first first (#953): each day's colour, for
    /// the hairline under its figure, and whether home keeps it as a first-class feast, for the
    /// gilt lozenge on it (`presentation::course::day_marks`, as the web's /api/day-marks). The
    /// calendar alone, no hour composed; kept per year.
    pub fn day_marks(&self, year: i32, month: i32) -> Result<Vec<DayMarkView>, OfficeError> {
        if !(1..=12).contains(&month) {
            return Err(failed(format!("invalid month {month}")));
        }
        let cached = self.marks.lock().map_err(|e| failed(e.to_string()))?.get(&year).cloned();
        let marks = match cached {
            Some(m) => m,
            None => {
                let cal = build_calendar(year, &self.calendar).map_err(failed)?;
                let marks = presentation::course::day_marks(&cal.days, &MoveableDates::compute(year));
                let views: Vec<DayMarkView> = cal
                    .days
                    .iter()
                    .zip(marks)
                    .map(|(d, m)| DayMarkView {
                        month: d.date.month() as i32,
                        color: m.color.as_str().to_string(),
                        first_class: m.first_class,
                    })
                    .collect();
                let views = Arc::new(views);
                let mut all = self.marks.lock().map_err(|e| failed(e.to_string()))?;
                if all.len() >= MAX_COURSE_YEARS {
                    all.clear();
                }
                all.insert(year, Arc::clone(&views));
                views
            }
        };
        Ok(marks.iter().filter(|m| m.month == month).cloned().collect())
    }
}

/// How a screen reader names a first-class feast in the date picker, after the day's date (#953).
#[uniffi::export]
pub fn first_class_spoken() -> String {
    presentation::course::FIRST_CLASS_SPOKEN.to_string()
}

/// The years of course kept at once: a reader turning far through the years starts afresh.
const MAX_COURSE_YEARS: usize = 12;

/// The days each month's band of the year's course is drawn across, whatever the month's length,
/// so February is honestly short (`presentation::course::COURSE_SPAN`).
#[uniffi::export]
pub fn course_span() -> i32 {
    presentation::course::COURSE_SPAN as i32
}

/// Where today's lozenge hangs along its month's band, as a fraction of the band's width; `day`
/// is the day of the month.
#[uniffi::export]
pub fn course_place(day: i32) -> f64 {
    presentation::course::course_place(day.max(1) as u32)
}

impl OfficeCore {
    fn year(&self, year: i32) -> Result<Arc<Year>, OfficeError> {
        let mut cached = self.years.lock().map_err(|e| failed(e.to_string()))?;
        if let Some(at) = cached.iter().position(|y| y.year == year) {
            let y = cached.remove(at);
            cached.push(Arc::clone(&y));
            return Ok(y);
        }
        let cal = build_calendar(year, &self.calendar).map_err(failed)?;
        let rails = octave_rails(&cal, &self.calendar.feasts);
        let office = resolve_office_days(&cal);
        let days = cal.days.into_iter().zip(office).map(|(c, o)| Day::new(c, o)).collect();
        let y = Arc::new(Year { year, days, rails, moveable: MoveableDates::compute(year) });
        if cached.len() == 2 {
            cached.remove(0);
        }
        cached.push(Arc::clone(&y));
        Ok(y)
    }
}

/// The seven hours, in order.
#[uniffi::export]
pub fn hour_names() -> Vec<String> {
    HOUR_NAMES.iter().map(|h| h.to_string()).collect()
}

/// A prayer form as the hour's chooser offers it: its value, the control's label ("Private"),
/// and the chooser's phrase ("Praying privately").
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct PrayerFormChoice {
    pub value: String,
    pub label: String,
    pub phrase: String,
}

/// The prayer forms, in the chooser's order.
#[uniffi::export]
pub fn prayer_form_choices() -> Vec<PrayerFormChoice> {
    PrayerForm::ALL
        .into_iter()
        .map(|f| PrayerFormChoice { value: f.as_str().into(), label: f.label().into(), phrase: f.phrase().into() })
        .collect()
}

/// Whether `hour`'s prayers before and after the Office open until the reader chooses
/// (`presentation::prayers_open_by_default`).
#[uniffi::export]
pub fn prayers_open_by_default(hour: String) -> bool {
    presentation::prayers_open_by_default(&hour)
}

/// What a tap on home's crown leaves behind (`presentation::crown::after_crown_tap`): the theme
/// choice to save ("default", "nave" or "apse", the menu's values), and the one it turned away
/// from, kept in memory for the tap back and never saved.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CrownTap {
    pub choice: String,
    pub restore: Option<String>,
}

/// The theme choice after a tap on home's crown: the look always turns over, a look matching the
/// device's is saved as Default, and the tap back restores the choice the last tap turned from.
/// An unknown value reads as Default.
#[uniffi::export]
pub fn after_crown_tap(choice: String, device_dark: bool, restore: Option<String>) -> CrownTap {
    use presentation::crown::ThemeChoice;
    let parse = |s: &str| match s {
        "nave" => ThemeChoice::Nave,
        "apse" => ThemeChoice::Apse,
        _ => ThemeChoice::Default,
    };
    let name = |c: ThemeChoice| match c {
        ThemeChoice::Default => "default",
        ThemeChoice::Nave => "nave",
        ThemeChoice::Apse => "apse",
    };
    let tap = presentation::crown::after_crown_tap(parse(&choice), device_dark, restore.as_deref().map(parse));
    CrownTap { choice: name(tap.choice).into(), restore: tap.restore.map(|c| name(c).into()) }
}

/// A pigment of the crown's play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CrownRgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// The sky and its light on the page at one instant of dawn or dusk.
/// Daylight and ink both run from zero at night to one by day.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TwilightFrame {
    pub duration: u32,
    pub sky: Vec<CrownRgb>,
    pub opacity: f32,
    pub origin: f32,
    pub halo: f32,
    pub seed: u32,
    pub sky_ms: f32,
    pub rise: f32,
    pub horizon: f32,
    pub clouds: f32,
    pub reflection: f32,
    pub glow: f32,
    pub daylight: f32,
    pub ink: f32,
    pub arch_ink: f32,
    pub gild: f32,
    pub glint: f32,
    pub press: f32,
    pub star: f32,
    pub epiphany: f32,
    pub stars: Vec<f32>,
    pub shimmer: f32,
}

/// A day's relief is generated once, never on a display tick. Bytes are
/// straight-alpha sRGB, ordered RGBA, top row first. See app.js cloudMap.
#[derive(uniffi::Record)]
pub struct CrownClouds {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[uniffi::export]
pub fn twilight_clouds(seed: u32) -> CrownClouds {
    const W: usize = 306;
    const H: usize = 168;
    fn smooth(x: f32) -> f32 {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    }
    let mut state = seed.wrapping_mul(1777).wrapping_add(41);
    let field: Vec<_> = (0..256 * 256)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state as f32 / 4294967296.
        })
        .collect();
    let noise = |x: f32, y: f32| {
        let i = x.floor() as i32;
        let j = y.floor() as i32;
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let row = |n: i32| {
            let at = |k: i32| field[((n & 255) * 256 + (k & 255)) as usize];
            mix(at(i), at(i + 1), smooth(x - x.floor()))
        };
        mix(row(j), row(j + 1), smooth(y - y.floor()))
    };
    let mut relief = vec![0.; W * (H + 2)];
    for j in 0..H {
        let y = j as f32 / H as f32;
        let veil = smooth((y - 0.18) / 0.54) * smooth((1. - y) / 0.2);
        if veil == 0. {
            continue;
        }
        for i in 0..W {
            let x = i as f32 / W as f32;
            let bend = 0.23 * noise(x * 9. + 19., y * 8.) + 0.78 * noise(x * 4., y * 3.) + 0.12 * noise(x * 18., y * 16.);
            let mut u = 4. * x + 13.;
            let mut v = 16. * y - 2.8 * x + 1.8 * bend;
            let (mut sum, mut a) = (0., 0.55);
            for _ in 0..6 {
                sum += a * noise(u, v);
                a *= 0.49;
                u = 2.08 * u + 8.31;
                v = 2.02 * v + 1.27;
            }
            relief[j * W + i] = smooth((sum - 0.47) / 0.32) * veil;
        }
    }
    let mut rgba = Vec::with_capacity(W * H * 4);
    for n in 0..W * H {
        let edge = (relief[n] - relief[n + 2 * W]).max(0.);
        // A translucent peach rim on the underside catches the changing horizon.
        let rim = (3. * edge).min(1.);
        rgba.extend([185. + 70. * rim, 142. + 90. * rim, 142. + 56. * rim, 185. * relief[n] + 218. * edge].map(|c| c.round() as u8));
    }
    CrownClouds { width: W as u32, height: H as u32, rgba }
}

/// The existing star nearest the cross has a longer ray throughout the Epiphany octave.
#[uniffi::export]
pub fn epiphany_star(month: i32, day: i32) -> bool {
    presentation::crown::epiphany_star(month, day)
}

/// Use the civil month and day shown on the page and real milliseconds since the tap.
#[uniffi::export]
pub fn twilight_frame(to_dark: bool, month: i32, day: i32, ms: f32) -> TwilightFrame {
    let frame = presentation::crown::twilight_frame(to_dark, month, day, ms);
    let rgb = |[r, g, b]: [u8; 3]| CrownRgb { r, g, b };
    TwilightFrame {
        duration: frame.duration,
        sky: frame.sky.into_iter().map(rgb).collect(),
        opacity: frame.opacity,
        origin: frame.origin,
        halo: frame.halo,
        seed: frame.seed,
        sky_ms: frame.sky_ms,
        rise: frame.rise,
        horizon: frame.horizon,
        clouds: frame.clouds,
        reflection: frame.reflection,
        glow: frame.glow,
        daylight: frame.daylight,
        ink: frame.ink,
        arch_ink: frame.arch_ink,
        gild: frame.gild,
        glint: frame.glint,
        press: frame.press,
        star: frame.star,
        epiphany: frame.epiphany,
        stars: frame.stars.into(),
        shimmer: frame.shimmer,
    }
}

/// Remember this Pascha locally, then mark it seen at the first return to
/// today's home or an hour, even under reduced motion or a clock rollback.
#[derive(uniffi::Record)]
pub struct FirstLightVisit {
    pub easter: String,
    pub remember: bool,
    pub welcome: bool,
}

#[uniffi::export]
pub fn first_light_visit(today: CivilDate, page: Option<CivilDate>, hour: String, clock: i32) -> Result<FirstLightVisit, OfficeError> {
    let today = today.parse()?;
    let [lent, easter, _] = presentation::first_light::dates(today.year());
    let welcome =
        page.map(CivilDate::parse).transpose()?.is_some_and(|date| presentation::first_light::welcomes(today, date, &hour, clock as i8));
    Ok(FirstLightVisit { easter: date_slug(easter), remember: (lent..easter).contains(&today), welcome })
}

/// Native painters share the same two seconds as style.css's first-light
/// keyframes. The stars are staggered by distance from the cross.
#[derive(uniffi::Record)]
pub struct FirstLightFrame {
    pub glow: f32,
    pub reach: f32,
    pub light: f32,
    pub stars: f32,
}

#[uniffi::export]
pub fn first_light_at(ms: f32) -> FirstLightFrame {
    let ease = |from: f32, to: f32| {
        let t = ((ms - from) / (to - from)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    FirstLightFrame {
        glow: ease(0., 570.) * (1. - ease(680., 1900.)),
        reach: ease(180., 1880.),
        light: ease(180., 520.) * (1. - ease(1270., 1880.)),
        stars: (ms - 310.) / 650.,
    }
}

/// The lines under the menu's settings that need saying, as the web prints them
/// (`presentation::MARTYROLOGY_HINT`, `presentation::CHANT_HINT`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct PreferenceHints {
    pub martyrology: String,
    pub chant: String,
}

#[uniffi::export]
pub fn preference_hints() -> PreferenceHints {
    PreferenceHints { martyrology: presentation::MARTYROLOGY_HINT.into(), chant: presentation::CHANT_HINT.into() }
}

/// Change date's day links, as the web words them (`presentation::PREVIOUS_DAY`, `NEXT_DAY`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct DayNavWords {
    pub previous: String,
    pub next: String,
}

#[uniffi::export]
pub fn day_nav_words() -> DayNavWords {
    DayNavWords { previous: presentation::PREVIOUS_DAY.into(), next: presentation::NEXT_DAY.into() }
}

/// What a page that cannot be shown says, as the web's notice words it: its title
/// (`presentation::FAILED_TITLE`), what failed for an hour (`HOUR_FAILED`) or another page
/// (`FAILED_MESSAGE`), a missing feast (`FEAST_MISSING`), and where to report it. The engine's own
/// words go to the log, never to the reader.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FailureWords {
    pub title: String,
    pub hour: String,
    pub page: String,
    pub feast_missing: String,
    pub report_url: String,
}

#[uniffi::export]
pub fn failure_words() -> FailureWords {
    FailureWords {
        title: presentation::FAILED_TITLE.into(),
        hour: presentation::HOUR_FAILED.into(),
        page: presentation::FAILED_MESSAGE.into(),
        feast_missing: presentation::FEAST_MISSING.into(),
        report_url: presentation::REPORT_ISSUE_URL.into(),
    }
}

/// What the ordo's § and fish say in the note a tap opens, as the web's titles word them
/// (`presentation::FAST_DAY`, `ABSTINENCE_DAY`); a rank's letters say the day's `rank_full`.
/// With them, the link at the head of a day's opened details (`presentation::OPEN_THIS_DAY`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct OrdoMarkWords {
    pub fasting: String,
    pub abstinence: String,
    pub open_day: String,
}

#[uniffi::export]
pub fn ordo_mark_words() -> OrdoMarkWords {
    OrdoMarkWords {
        fasting: presentation::FAST_DAY.into(),
        abstinence: presentation::ABSTINENCE_DAY.into(),
        open_day: presentation::OPEN_THIS_DAY.into(),
    }
}

/// A reader's way through an hour's words, for home's mark of the hours prayed
/// (`presentation::Reading`): the stretches of the hour's words read, flat as start and end
/// pairs, and how many words they hold.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct PrayedReading {
    pub spans: Vec<f64>,
    pub read: f64,
}

impl From<presentation::Reading> for PrayedReading {
    fn from(reading: presentation::Reading) -> Self {
        PrayedReading { spans: reading.flat(), read: reading.read() }
    }
}

impl From<&PrayedReading> for presentation::Reading {
    fn from(reading: &PrayedReading) -> Self {
        presentation::Reading::from_flat(&reading.spans)
    }
}

/// The reading after `seconds` more on the page, with the hour's words from `first` to
/// `through` on screen.
#[uniffi::export]
pub fn prayed_reading_advance(reading: PrayedReading, first: f64, through: f64, seconds: f64) -> PrayedReading {
    presentation::Reading::from(&reading).advance(first, through, seconds).into()
}

/// Whether the reader, now at the hour's end (`at_end`), has prayed its `total` words.
#[uniffi::export]
pub fn prayed_reading_done(reading: PrayedReading, total: f64, at_end: bool) -> bool {
    presentation::Reading::from(&reading).prayed(total, at_end)
}

/// A reading kept with the reader's place, read back: its stretches when they are whole, else
/// none read.
#[uniffi::export]
pub fn prayed_reading_kept(spans: Vec<f64>) -> PrayedReading {
    presentation::Reading::from_flat(&spans).into()
}

/// Whether an hour the system closed opens again at the reader's place rather than its top
/// (`presentation::reopens_at_place`): the apps keep the place with the hour's own visit, so it
/// is always the same hour of the same day; it was left `seconds_away` ago, and `prayed` is
/// home's mark for it.
#[uniffi::export]
pub fn reopens_at_place(prayed: bool, seconds_away: f64) -> bool {
    presentation::reopens_at_place(true, prayed, seconds_away)
}

/// The leaf on the consecration cross that ends an hour (`presentation::EndLeaf`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum EndLeaf {
    /// In its paint, as every hour ends.
    Paint,
    /// The gold coming up in this visit, over `Tempo.gild`: the one time it moves.
    Gilding,
    /// Gilt from the first paint: prayed before this visit.
    Gilt,
}

impl From<presentation::EndLeaf> for EndLeaf {
    fn from(leaf: presentation::EndLeaf) -> Self {
        match leaf {
            presentation::EndLeaf::Paint => EndLeaf::Paint,
            presentation::EndLeaf::Gilding => EndLeaf::Gilding,
            presentation::EndLeaf::Gilt => EndLeaf::Gilt,
        }
    }
}

impl From<EndLeaf> for presentation::EndLeaf {
    fn from(leaf: EndLeaf) -> Self {
        match leaf {
            EndLeaf::Paint => presentation::EndLeaf::Paint,
            EndLeaf::Gilding => presentation::EndLeaf::Gilding,
            EndLeaf::Gilt => presentation::EndLeaf::Gilt,
        }
    }
}

/// The end cross as the hour opens: gilt at once if home already marks it `prayed`, unless the
/// hour is `bare` (`HourView::bare`, or its last section is).
#[uniffi::export]
pub fn end_leaf_opens(bare: bool, prayed: bool) -> EndLeaf {
    presentation::EndLeaf::opens(bare, prayed).into()
}

/// The end cross after a look at the page: it gilds once the hour is marked `prayed` and the cross
/// stands `wholly_shown` on the screen, and never goes back.
#[uniffi::export]
pub fn end_leaf_next(leaf: EndLeaf, bare: bool, prayed: bool, wholly_shown: bool) -> EndLeaf {
    presentation::EndLeaf::from(leaf).next(bare, prayed, wholly_shown).into()
}

/// The words of a block, as home's mark of the hours prayed counts them: those with a letter
/// or a figure.
#[uniffi::export]
pub fn block_words(block: BlockView) -> u32 {
    let text: String = block.runs.iter().map(|r| r.text.as_str()).collect();
    text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() as u32
}

/// How a dropped initial fits the text beside it (`render_blocks::InitialFit`): `gap`, `hang`
/// and `depth` in the declared initial's em (`initial_profile_em`), the tucks in the text's.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct InitialFit {
    pub gap: f32,
    pub tuck: f32,
    pub hang: f32,
    pub depth: f32,
    pub raised_tuck: f32,
}

/// The em of a fit's `gap`, `hang` and `depth`, in ems of the text.
#[uniffi::export]
pub fn initial_profile_em() -> f32 {
    render_blocks::initials::PROFILE_EM
}

/// The fit of a dropped initial's capital, as the web profiles it.
#[uniffi::export]
pub fn initial_fit(letter: String) -> InitialFit {
    let f = render_blocks::initial_fit(letter.chars().next().unwrap_or(' '));
    InitialFit { gap: f.gap, tuck: f.tuck, hang: f.hang, depth: f.depth, raised_tuck: f.raised_tuck }
}

/// The text face's cap height, in em: a two-line initial's ink top meets the first line's.
#[uniffi::export]
pub fn cap_height() -> f32 {
    render_blocks::initials::CAP_HEIGHT
}

/// A raised initial's size, in ems of the text on its line.
#[uniffi::export]
pub fn raised_initial_size() -> f32 {
    render_blocks::initials::RAISED_SIZE
}

/// The space after a raised initial, in its own em.
#[uniffi::export]
pub fn raised_initial_gap() -> f32 {
    render_blocks::initials::RAISED_GAP
}

/// A small inline illuminated initial's size (Great O Antiphons, `.o-initial`), in ems of the text.
#[uniffi::export]
pub fn illuminated_initial_size() -> f32 {
    render_blocks::initials::ILLUMINATED_INITIAL_SIZE
}

/// A two-line initial's size, in ems of the text beside it, for that text's line height in ems.
#[uniffi::export]
pub fn initial_size(line_height_em: f32) -> f32 {
    render_blocks::initial_size(line_height_em)
}

/// The office being prayed at a clock hour, and the day it belongs to
/// relative to the civil date (Compline after midnight is yesterday's).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CurrentOffice {
    pub hour: String,
    pub day_offset: i32,
}

/// The office being prayed at a clock hour (0–23), by the schedule the web shares.
#[uniffi::export]
pub fn current_office(clock_hour: i32) -> CurrentOffice {
    let (hour, _, day_offset) = current_hour_entry(clock_hour_i8(clock_hour));
    CurrentOffice { hour: hour.to_string(), day_offset }
}

/// A native app, as the usage report names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum UsageClient {
    Android,
    Ios,
}

/// What the apps count, as the web counts its pages: home and the reminders page count toward
/// the day's readers, an hour and the ordo in their own columns too, and turning reminders on
/// as the web counts a generated feed link.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum UsageEvent {
    Home { date: CivilDate },
    Hour { date: CivilDate, hour: String },
    Ordo { year: i32 },
    RemindersPage,
    RemindersOn,
}

/// The usage beacon for `event`, or none when it does not count: as on the web, only a page
/// for today or a day either side (the ordo: this year or either side) is counted, so reading
/// the archive leaves no trace. `dark` is the appearance on screen; `form` the prayer form;
/// `martyrology` and `chant` the hour's `HourView::martyrology` and `HourView::chant`; `first`
/// whether the installation is counted for the first time today; `week` and `month` whether
/// today is its first counted day of the week and of the month ([`usage_periods`]); `habits` what
/// else the installation kept and knows ([`UsageHabits`]).
#[uniffi::export(default(martyrology = None, first = None, chant = None, week = None, month = None, habits = None))]
// The page's facts stay plain arguments with defaults, so each app passes only what it knows.
#[allow(clippy::too_many_arguments)]
pub fn usage_beacon(
    event: UsageEvent,
    today: CivilDate,
    dark: bool,
    form: String,
    client: UsageClient,
    martyrology: Option<bool>,
    first: Option<bool>,
    chant: Option<bool>,
    week: Option<bool>,
    month: Option<bool>,
    habits: Option<UsageHabits>,
) -> Option<String> {
    use presentation::usage::{App, Habits, app_beacon, at_its_time, current_day, current_year, last_week, tally_parse, tenure};
    let local: Date = today.parse().ok()?;
    let today = local;
    let scope = match &event {
        UsageEvent::Home { date } => current_day(date.parse().ok()?, today).then_some("site")?,
        UsageEvent::Hour { date, hour } => current_day(date.parse().ok()?, today).then_some(hour.as_str())?,
        UsageEvent::Ordo { year } => current_year(*year, today).then_some("ordo")?,
        UsageEvent::RemindersPage => "site",
        UsageEvent::RemindersOn => "reminders",
    };
    let app = match client {
        UsageClient::Android => App::Android,
        UsageClient::Ios => App::Ios,
    };
    let habits = habits.map(|h| {
        let day = Date::parse(&h.reporting_day);
        let kept = h.tally.as_deref().and_then(tally_parse);
        Habits {
            tenure: day.and_then(|d| match h.first_day.as_deref() {
                Some("before") => tenure(None, d),
                Some(first) => Date::parse(first).and_then(|f| tenure(Some(f), d)),
                None => None,
            }),
            last_week: day.filter(|_| week == Some(true)).and_then(|d| last_week(kept, d)),
            timely: match (&event, h.clock_hour) {
                (UsageEvent::Hour { date, hour }, Some(clock)) => {
                    date.parse().ok().is_some_and(|page: Date| at_its_time(hour, page, local, clock_hour_i8(clock)))
                }
                _ => false,
            },
            prayed: h.prayed,
            offline: h.offline,
            reminders: h.reminders,
        }
    });
    app_beacon(scope, app, dark, &form, martyrology, chant, first, week, month, habits.as_ref())
}

/// What an installation kept and knows beside the page, for its beacon ([`usage_beacon`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct UsageHabits {
    /// Today's reporting day ("2026-11-18", America/New_York).
    pub reporting_day: String,
    /// The reporting day the installation was first counted, as kept: a day, or "before".
    #[uniffi(default = None)]
    pub first_day: Option<String>,
    /// The week's tally of counted days, as kept ([`usage_tally`]).
    #[uniffi(default = None)]
    pub tally: Option<String>,
    /// The phone clock's hour, 0–23, for whether an hour is opened at its own time.
    #[uniffi(default = None)]
    pub clock_hour: Option<i32>,
    /// Whether the hour shown is marked prayed (home's mark).
    #[uniffi(default = false)]
    pub prayed: bool,
    /// Whether an hour was opened that could not report since a beacon was last counted.
    #[uniffi(default = false)]
    pub offline: bool,
    /// Whether the app's reminders are on.
    #[uniffi(default = None)]
    pub reminders: Option<bool>,
}

/// The week's tally of counted days after a beacon is counted on the new reporting day `day`:
/// what the app keeps, and passes back as [`UsageHabits::tally`]. A garbled tally starts again.
#[uniffi::export]
pub fn usage_tally(kept: Option<String>, day: String) -> Option<String> {
    use presentation::usage::{tally_after, tally_parse, tally_text};
    Some(tally_text(tally_after(kept.as_deref().and_then(tally_parse), Date::parse(&day)?)))
}

/// Whether a reporting day opens the installation's week and month.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct UsagePeriods {
    pub week: bool,
    pub month: bool,
}

/// Whether the reporting day `today` ("2026-11-18") is the first this installation is counted in
/// its calendar week (Monday to Sunday) and month. `last` is the latest reporting day one of its
/// beacons counted and `previous` the counted day before that: the app keeps both, moving them on
/// when a beacon is counted on a new day, and sends only the answer. None when `today` is no date.
#[uniffi::export]
pub fn usage_periods(today: String, last: Option<String>, previous: Option<String>) -> Option<UsagePeriods> {
    use calendar::Date;
    let day = |s: Option<String>| s.as_deref().and_then(Date::parse);
    let (week, month) = presentation::usage::periods(day(last), day(previous), Date::parse(&today)?);
    Some(UsagePeriods { week, month })
}

/// Where a release build of the apps posts its beacons until the server names another.
#[uniffi::export]
pub fn usage_endpoint() -> String {
    presentation::usage::ENDPOINT.to_string()
}

/// The response header that names where to post from now on.
#[uniffi::export]
pub fn usage_endpoint_header() -> String {
    presentation::usage::ENDPOINT_HEADER.to_string()
}

/// The request header a beacon carries the app's build number on (its version code, or
/// `CFBundleVersion`): `presentation::usage::BUILD_HEADER`.
#[uniffi::export]
pub fn usage_build_header() -> String {
    presentation::usage::BUILD_HEADER.to_string()
}

/// The endpoint a beacon response's header names, if the app may post there.
#[uniffi::export]
pub fn usage_advertised_endpoint(value: String) -> Option<String> {
    presentation::usage::advertised_endpoint(&value)
}

/// An hour the reader asks to be reminded of, at a time of day.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ReminderChoice {
    pub hour: String,
    pub hour_of_day: i32,
    pub minute: i32,
}

/// Where the reader is, for reminders that follow the sun: degrees north and
/// east, and the zone's offset from UTC in minutes for each day asked for,
/// taken at that day's local noon.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SunPlace {
    pub latitude: f64,
    pub longitude: f64,
    pub utc_offsets: Vec<i32>,
}

/// Whether reminders can follow the sun at a latitude; past the limit the
/// setting is greyed out.
#[uniffi::export]
pub fn sun_available(latitude: f64) -> bool {
    sun::available(latitude)
}

/// What an hour is, for a newcomer: "Prayer as work begins" (`presentation::hour_gloss`). The
/// wide home's niche sets every hour's under its name; empty for an unknown slug.
#[uniffi::export]
pub fn hour_note(slug: String) -> String {
    hour_gloss(&slug).to_string()
}

/// An hour's time on the About page while the hours follow the sun, from today's time for it in
/// the phone's clock style: "sunrise · 6:48 am" (`presentation::about::about_sun_time`).
/// Empty for Compline, which keeps the page's own words.
#[uniffi::export]
pub fn about_sun_time(hour: String, clock: String) -> String {
    presentation::about::about_sun_time(&hour, &clock).unwrap_or_default()
}

/// What a screen reader says for an hour's time on the About page: "sunrise, 6:48 am".
#[uniffi::export]
pub fn about_time_spoken(time: String) -> String {
    presentation::about::about_time_spoken(&time)
}

/// Why the sun setting is greyed out, under its switch.
#[uniffi::export]
pub fn sun_unavailable_note() -> String {
    sun::UNAVAILABLE_NOTE.to_string()
}

/// A chosen hour as the reminder page's rule says it: its slug, its time in the phone's clock
/// style ("6:45 AM"), or `by_sun` while the hours follow the sun (never Compline).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RuleHourChoice {
    pub hour: String,
    pub time: String,
    pub by_sun: bool,
}

/// One phrase of the rule, keyed by what it says (`presentation::reminders::RulePhrase`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RulePhraseView {
    pub key: String,
    pub text: String,
}

/// The reminder page's rule, written out under the choices: "Lauds at 6:45 AM and Vespers at
/// 6:00 PM, every day, ten minutes before." The chosen hours in the day's order; `weekdays`
/// Sunday first, as the engine counts them; `lead` in minutes.
#[uniffi::export]
pub fn reminder_rule(hours: Vec<RuleHourChoice>, weekdays: Vec<bool>, lead: i32) -> Vec<RulePhraseView> {
    use presentation::reminders::{RuleHour, RuleTime, rule};
    let chosen: Vec<RuleHour> = hours
        .iter()
        .map(|h| RuleHour { hour: &h.hour, time: if h.by_sun && h.hour != "compline" { RuleTime::Sun } else { RuleTime::Clock(&h.time) } })
        .collect();
    // Monday first, as the page's Days row.
    let days: [bool; 7] = std::array::from_fn(|i| weekdays.get((i + 1) % 7).copied().unwrap_or(false));
    rule(&chosen, days, Some(lead.max(0) as u32)).into_iter().map(|p| RulePhraseView { key: p.key, text: p.text }).collect()
}

/// The reminder that will come next, under the rule: "Next: Vespers, today at 5:50 PM." `on`
/// is the day it rings and `time` when, in the phone's clock style.
#[uniffi::export]
pub fn reminder_next(hour: String, today: CivilDate, on: CivilDate, time: String) -> String {
    match (today.parse(), on.parse()) {
        (Ok(today), Ok(on)) => presentation::reminders::next_reminder(&hour, today, on, &time),
        _ => String::new(),
    }
}

/// One of home's three periods on the reminder page: its name ("Morning") and its hours' slugs.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ReminderPeriodView {
    pub label: String,
    pub hours: Vec<String>,
}

/// The reminder page's hours in home's three periods, as home and About group them.
#[uniffi::export]
pub fn reminder_periods() -> Vec<ReminderPeriodView> {
    presentation::about::ABOUT_HOURS
        .iter()
        .map(|(label, hours)| ReminderPeriodView { label: label.to_string(), hours: hours.iter().map(|(h, _)| h.to_string()).collect() })
        .collect()
}

/// One reminder: an office on a civil date at a local time, with its words.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ReminderView {
    pub hour: String,
    pub date: CivilDate,
    pub hour_of_day: i32,
    pub minute: i32,
    /// The office's name ("Vespers").
    pub title: String,
    /// The day it keeps ("III Sunday in Lent").
    pub feast: String,
    /// "Vespers — III Sunday in Lent", as the web's calendar feed names the event.
    pub summary: String,
    /// Rank, season, colour and commemorations, as the feed describes the event.
    pub description: String,
    /// Delivered without the bell: the bells are silent through the Triduum, from Vespers of
    /// Maundy Thursday through None of Holy Saturday (`presentation::reminders::reminder_silent`).
    #[uniffi(default = false)]
    pub silent: bool,
}

/// The reminder page's hours as the web offers them: the suggested time and
/// whether each starts chosen.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ReminderDefault {
    pub hour: String,
    pub name: String,
    #[uniffi(default = "")]
    pub gloss: String,
    pub hour_of_day: i32,
    pub minute: i32,
    pub chosen: bool,
}

/// One row of the Tabula Temporaria; `date` is the day a date leads to, and a figure has none.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct TabulaRowView {
    pub label: String,
    pub value: String,
    pub date: Option<CivilDate>,
    #[uniffi(default = "")]
    pub feast_id: String,
    #[uniffi(default = None)]
    pub gloss: Option<GlossView>,
}

/// A year's ordo frontispiece: its title and the Tabula Temporaria.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct OrdoYearView {
    pub year: i32,
    /// "MMXXVI", for "Anno Domini"; empty past the numerals' reach.
    pub roman: String,
    pub figures: Vec<TabulaRowView>,
    pub moveable: Vec<TabulaRowView>,
    pub ember: Vec<TabulaRowView>,
}

/// The year's frontispiece, as the web's /calendar/{year}. Arithmetic only: no engine needed.
#[uniffi::export]
pub fn ordo_year(year: i32) -> OrdoYearView {
    let rows = |rows: Vec<presentation::TabulaRow>| {
        rows.into_iter()
            .map(|r| TabulaRowView {
                label: r.label.into(),
                value: r.value,
                date: r.date.map(CivilDate::from),
                feast_id: r.feast_id.into(),
                gloss: presentation::gloss::tabula_figure_gloss(r.label).map(|g| GlossView::of(g, false)),
            })
            .collect()
    };
    let t = presentation::tabula(year);
    OrdoYearView { year, roman: presentation::year_roman(year), figures: rows(t.figures), moveable: rows(t.moveable), ember: rows(t.ember) }
}

/// One row of the in-hour "How to read" key (`presentation::gloss::READING_KEY_ITEMS`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ReadingKeyItemView {
    pub mark: String,
    /// What a screen reader says for the mark.
    pub spoken: String,
    /// "rubric", "titulus", "unsaid", or "psalm".
    pub style: String,
    pub text: String,
}

/// The in-hour "How to read" disclosure (`presentation::gloss`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ReadingKeyView {
    pub label: String,
    pub title: String,
    pub items: Vec<ReadingKeyItemView>,
    pub foot_before: String,
    pub foot_link: String,
    pub foot_after: String,
}

#[uniffi::export]
pub fn reading_key() -> ReadingKeyView {
    use presentation::gloss::{
        READING_KEY_FOOT_AFTER, READING_KEY_FOOT_BEFORE, READING_KEY_FOOT_LINK, READING_KEY_ITEMS, READING_KEY_LABEL, READING_KEY_TITLE,
    };
    ReadingKeyView {
        label: READING_KEY_LABEL.into(),
        title: READING_KEY_TITLE.into(),
        items: READING_KEY_ITEMS
            .iter()
            .map(|i| ReadingKeyItemView { mark: i.mark.into(), spoken: i.spoken.into(), style: i.style.name().into(), text: i.text.into() })
            .collect(),
        foot_before: READING_KEY_FOOT_BEFORE.into(),
        foot_link: READING_KEY_FOOT_LINK.into(),
        foot_after: READING_KEY_FOOT_AFTER.into(),
    }
}

/// The note opened by tapping "Ember days" on the Tabula Temporaria.
#[uniffi::export]
pub fn ember_days_gloss() -> GlossView {
    let g = &presentation::gloss::EMBER_DAYS_GLOSS;
    GlossView::of(g, false)
}

/// The notes opened by tapping abbreviations and headings on the Ordo and Tabula Temporaria.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct OrdoDetailGlosses {
    pub benedictus: GlossView,
    pub magnificat: GlossView,
    pub commemoration: GlossView,
    pub preces: GlossView,
    pub suffrage: GlossView,
    pub cross: GlossView,
    pub ordo: GlossView,
    pub tabula: GlossView,
    pub monastic: GlossView,
}

#[uniffi::export]
pub fn ordo_detail_glosses() -> OrdoDetailGlosses {
    let to_view = |g: &presentation::gloss::Gloss| GlossView::of(g, false);
    let quiet = |g: &presentation::gloss::Gloss| GlossView::of(g, true);
    OrdoDetailGlosses {
        benedictus: to_view(&presentation::gloss::ORDO_BENEDICTUS_GLOSS),
        magnificat: to_view(&presentation::gloss::ORDO_MAGNIFICAT_GLOSS),
        commemoration: to_view(&presentation::gloss::ORDO_COMMEMORATION_GLOSS),
        preces: to_view(&presentation::gloss::PRECES_GLOSS),
        suffrage: to_view(&presentation::gloss::SUFFRAGE_GLOSS),
        cross: to_view(&presentation::gloss::COMMEMORATION_OF_CROSS_GLOSS),
        ordo: quiet(&presentation::gloss::ORDO_GLOSS),
        tabula: quiet(&presentation::gloss::TABULA_TEMPORARIA_GLOSS),
        monastic: quiet(&presentation::gloss::MONASTIC_OBSERVANCE_GLOSS),
    }
}

/// The note for an Ordo Vespers note ("I Vespers of …", "II Vespers of preceding"), if it has one.
#[uniffi::export]
pub fn vespers_note_gloss(note: String) -> Option<GlossView> {
    presentation::gloss::vespers_note_gloss(&note).map(|g| GlossView::of(g, false))
}

/// Quiet glosses shown on Home's day block (Octave, day versicle sigils).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct HomeGlosses {
    pub octave: GlossView,
    pub versicle: GlossView,
}

#[uniffi::export]
pub fn home_glosses() -> HomeGlosses {
    let quiet = |g: &presentation::gloss::Gloss| GlossView::of(g, true);
    HomeGlosses { octave: quiet(&presentation::gloss::OCTAVE_GLOSS), versicle: quiet(&presentation::gloss::VERSICLE_GLOSS) }
}

/// Quiet gloss for one of Home's penitential badges ("Fasting", "Abstinence").
#[uniffi::export]
pub fn penitential_gloss(label: String) -> Option<GlossView> {
    presentation::gloss::penitential_gloss(&label).map(|g| GlossView::of(g, true))
}

/// Quiet gloss for a liturgical season label.
#[uniffi::export]
pub fn season_gloss(label: String) -> Option<GlossView> {
    presentation::gloss::season_gloss(&label).map(|g| GlossView::of(g, true))
}

/// Quiet gloss for a plain day name without a feast page ("Feria", "Advent feria", "Vigil of …").
#[uniffi::export]
pub fn day_name_gloss(name: String) -> Option<GlossView> {
    presentation::gloss::day_name_gloss(&name).map(|g| GlossView::of(g, true))
}

/// Rare-day threshold for the liturgical color ribbon (Rose, Black).
#[uniffi::export]
pub fn rare_color_max_days() -> u32 {
    presentation::course::RARE_COLOR_MAX_DAYS
}

/// Short parenthetical note for a liturgical color across `course` in `year`: dates for rare colors
/// ("Mar 15, Dec 13"), or day count for frequent ones ("92 days in 2026").
#[uniffi::export]
pub fn color_days_note(course: Vec<CourseMonthView>, color: String, year: i32) -> String {
    let Ok(parsed) = calendar::Color::parse(&color) else { return String::new() };
    let months: Vec<Vec<presentation::course::CourseRun>> = course
        .into_iter()
        .map(|m| {
            m.runs
                .into_iter()
                .filter_map(|r| {
                    let color = calendar::Color::parse(&r.color).ok()?;
                    Some(presentation::course::CourseRun { start: r.start.max(0) as u32, days: r.days.max(0) as u32, color })
                })
                .collect()
        })
        .collect();
    presentation::course::color_days_note(&months, parsed, year)
}

#[uniffi::export]
pub fn reminder_defaults() -> Vec<ReminderDefault> {
    REMINDER_DEFAULTS
        .iter()
        .map(|&(hour, name, hh, mm, chosen)| ReminderDefault {
            hour: hour.to_string(),
            name: name.to_string(),
            gloss: presentation::hour_gloss(hour).to_string(),
            hour_of_day: hh as i32,
            minute: mm as i32,
            chosen,
        })
        .collect()
}

/// A piece of an About paragraph: plain words, or a link's words and its target (a site path
/// such as `/calendar`, or an `https://` address). `link` is empty for plain words.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AboutRunView {
    pub text: String,
    pub link: String,
}

/// One block of the About page, as `presentation::about` words it: `kind` is verse, intro,
/// heading, paragraph, hours, note, specimen, key, era, ordo_ribbon or invitation. A paragraph's
/// words are its `runs`.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AboutBlockView {
    pub kind: String,
    pub id: String,
    pub text: String,
    pub runs: Vec<AboutRunView>,
    pub cite: String,
    pub period: String,
    pub mark: String,
    pub tail: String,
    /// What a screen reader says for a key's mark and tail.
    pub spoken: String,
    pub ink: String,
}

/// An hour on the About page's table and Horologium: its slug, name, what it is, when it is said,
/// its angle along the Horologium (degrees, 180 = dawn, 90 = noon, 0 = night; 270 = Matins, under
/// the horizon on the noon axis), and whether the Horologium marks it with the crescent moon.
/// `sign` is the Horologium's mark for it: `star` (Matins), `moon` or `sun`. `coming_soon` is an
/// hour shown but not yet prayed in the app (Matins): no link, and [`AboutView::coming_soon`]
/// set under it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AboutHourView {
    pub hour: String,
    pub name: String,
    pub gloss: String,
    pub time: String,
    pub angle: f64,
    pub night: bool,
    pub sign: String,
    pub coming_soon: bool,
}

/// One of the table's periods (Morning, Day, Evening, Night).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AboutPeriodView {
    pub label: String,
    pub hours: Vec<AboutHourView>,
}

/// The miniature office leaf shown in "Reading the page".
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AboutSpecimenView {
    pub label: String,
    pub alone_label: String,
    pub deacon_label: String,
    pub priest_label: String,
    pub rubric: String,
    pub opening_versicle: String,
    pub opening_response: String,
    pub alone_versicle: String,
    pub alone_response: String,
    pub priest_versicle: String,
    pub priest_response: String,
    pub deacon_note: String,
    pub priest_note: String,
    pub secret_voiced: String,
    pub secret_silent: String,
}

/// One liturgical color explained under the Ordo's year ribbon.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AboutOrdoColorView {
    pub slug: String,
    pub name: String,
    pub meaning: String,
}

/// The About page: its kicker, title, blocks, hours, specimen, liturgical color key, and the
/// menu's and home's names for it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AboutView {
    pub kicker: String,
    pub title: String,
    pub menu: String,
    pub introduction: String,
    pub blocks: Vec<AboutBlockView>,
    pub periods: Vec<AboutPeriodView>,
    pub specimen: AboutSpecimenView,
    pub ordo_colors: Vec<AboutOrdoColorView>,
    /// What a screen reader hears for the year's ribbon of colors, which is drawn and not read.
    pub ribbon_label: String,
    /// What an hour not yet prayed in the app says under its time ("coming soon").
    pub coming_soon: String,
    /// The Horologium's figure: 320 wide and `horologium_height` high (160), the horizon at 128,
    /// the day's arc 118 × 104 above it and the night's course 118 × `horologium_night_depth`
    /// (22) under it, where Matins stands (`presentation::about::about_horologium_point`).
    pub horologium_height: f64,
    pub horologium_night_depth: f64,
}

/// The hour it is now on the About page, as home has it: the hour its table lights (empty from
/// midnight to 2 am, as home's directory lights none then), and home's invitation at its foot,
/// with the hour and day it opens.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AboutNow {
    pub current: String,
    pub pray_now_label: String,
    pub pray_now_hour: String,
    pub pray_now_date: CivilDate,
}

/// About's hour now, for the device's `today` and `clock_hour` (0–23), as the web's /about and
/// home mark it (`presentation::about::about_current_hour`, `presentation::invitation`).
#[uniffi::export]
pub fn about_now(today: CivilDate, clock_hour: i32) -> Result<AboutNow, OfficeError> {
    let now = today.parse()?;
    let hour = clock_hour_i8(clock_hour);
    let invite = invitation(now, now, hour);
    Ok(AboutNow {
        current: presentation::about::about_current_hour(hour).into(),
        pray_now_label: invite.label,
        pray_now_hour: invite.hour.into(),
        pray_now_date: CivilDate::from(invite.date),
    })
}

/// The page for newcomers, as the web's /about.
#[uniffi::export]
pub fn about() -> AboutView {
    use presentation::about::{
        ABOUT, ABOUT_HOURS, ABOUT_INTRODUCTION, ABOUT_KICKER, ABOUT_MENU, ABOUT_ON_THE_WEB, ABOUT_SPECIMEN, ABOUT_TITLE, AboutBlock,
        AboutRun, about_horologium_angle, about_horologium_is_night, about_runs,
    };
    let block = |kind: &str| AboutBlockView {
        kind: kind.into(),
        id: String::new(),
        text: String::new(),
        runs: Vec::new(),
        cite: String::new(),
        period: String::new(),
        mark: String::new(),
        tail: String::new(),
        spoken: String::new(),
        ink: String::new(),
    };
    let paragraph = |text: &str| AboutBlockView {
        runs: about_runs(text)
            .into_iter()
            .map(|run| match run {
                AboutRun::Text(text) => AboutRunView { text, link: String::new() },
                AboutRun::Link { text, target } => AboutRunView { text, link: target },
            })
            .collect(),
        ..block("paragraph")
    };
    let blocks = ABOUT
        .iter()
        .map(|b| match *b {
            AboutBlock::Verse { text, cite } => AboutBlockView { text: text.into(), cite: cite.into(), ..block("verse") },
            AboutBlock::Intro(text) => AboutBlockView { text: text.into(), ..block("intro") },
            AboutBlock::Heading(text) => AboutBlockView { text: text.into(), ..block("heading") },
            AboutBlock::Paragraph(text) | AboutBlock::Fronted { apps: text, .. } => paragraph(text),
            // The apps' word on the other front is the website, set as any paragraph.
            AboutBlock::Elsewhere => paragraph(ABOUT_ON_THE_WEB),
            AboutBlock::Hours => block("hours"),
            AboutBlock::Specimen => block("specimen"),
            AboutBlock::Key { id, mark, tail, spoken, ink, text } => AboutBlockView {
                id: id.into(),
                text: text.into(),
                mark: mark.into(),
                tail: tail.into(),
                spoken: spoken.into(),
                ink: ink.name().into(),
                ..block("key")
            },
            AboutBlock::Era { period, text } => AboutBlockView { period: period.into(), text: text.into(), ..block("era") },
            AboutBlock::OrdoRibbon => block("ordo_ribbon"),
            AboutBlock::Invitation => block("invitation"),
        })
        .collect();
    // The seven, then Matins in the Night, as home reads.
    let periods = ABOUT_HOURS
        .iter()
        .chain(std::iter::once(&presentation::about::ABOUT_NIGHT))
        .map(|(label, hours)| AboutPeriodView {
            label: (*label).into(),
            hours: hours
                .iter()
                .map(|(slug, time)| AboutHourView {
                    hour: (*slug).into(),
                    name: presentation::title_case(slug),
                    gloss: presentation::hour_gloss(slug).into(),
                    time: (*time).into(),
                    angle: about_horologium_angle(slug),
                    night: about_horologium_is_night(slug),
                    sign: presentation::about::about_horologium_sign(slug).into(),
                    coming_soon: presentation::hour_coming_soon(slug),
                })
                .collect(),
        })
        .collect();
    let specimen = AboutSpecimenView {
        label: ABOUT_SPECIMEN.label.into(),
        alone_label: ABOUT_SPECIMEN.alone_label.into(),
        deacon_label: ABOUT_SPECIMEN.deacon_label.into(),
        priest_label: ABOUT_SPECIMEN.priest_label.into(),
        rubric: ABOUT_SPECIMEN.rubric.into(),
        opening_versicle: ABOUT_SPECIMEN.opening_versicle.into(),
        opening_response: ABOUT_SPECIMEN.opening_response.into(),
        alone_versicle: ABOUT_SPECIMEN.alone_versicle.into(),
        alone_response: ABOUT_SPECIMEN.alone_response.into(),
        priest_versicle: ABOUT_SPECIMEN.priest_versicle.into(),
        priest_response: ABOUT_SPECIMEN.priest_response.into(),
        deacon_note: ABOUT_SPECIMEN.deacon_note.into(),
        priest_note: ABOUT_SPECIMEN.priest_note.into(),
        secret_voiced: ABOUT_SPECIMEN.secret_voiced.into(),
        secret_silent: ABOUT_SPECIMEN.secret_silent.into(),
    };
    AboutView {
        kicker: ABOUT_KICKER.into(),
        title: ABOUT_TITLE.into(),
        menu: ABOUT_MENU.into(),
        introduction: ABOUT_INTRODUCTION.into(),
        blocks,
        periods,
        specimen,
        ordo_colors: ordo_colors(),
        ribbon_label: presentation::about::ABOUT_RIBBON_LABEL.into(),
        coming_soon: presentation::COMING_SOON.into(),
        horologium_height: presentation::about::ABOUT_HOROLOGIUM_HEIGHT,
        horologium_night_depth: presentation::about::ABOUT_HOROLOGIUM_NIGHT_DEPTH,
    }
}

/// Home's Night row, set after the day's three periods: Matins, which the app does not yet
/// pray, so it is no link and takes no part in the hour now. The web's home.html sets the same.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct HomeNightView {
    /// The period's name ("Night").
    pub label: String,
    /// The hour's slug ("matins") and name ("Matins").
    pub hour: String,
    pub name: String,
    /// What it is ("The night office"), which the wide layouts set under the name.
    pub gloss: String,
    /// "coming soon", set under the name in small capitals.
    pub coming_soon: String,
}

/// Home's Night row (Matins, coming soon).
#[uniffi::export]
pub fn home_night() -> HomeNightView {
    let (label, hours) = presentation::about::ABOUT_NIGHT;
    let hour = hours[0].0;
    HomeNightView {
        label: label.into(),
        hour: hour.into(),
        name: presentation::title_case(hour),
        gloss: presentation::hour_gloss(hour).into(),
        coming_soon: presentation::COMING_SOON.into(),
    }
}

/// The six liturgical colors in legend order, shared between About's ribbon and the Ordo frontispiece.
#[uniffi::export]
pub fn ordo_colors() -> Vec<AboutOrdoColorView> {
    presentation::about::ABOUT_ORDO_COLORS
        .iter()
        .map(|c| AboutOrdoColorView { slug: c.slug.into(), name: c.name.into(), meaning: c.meaning.into() })
        .collect()
}

/// Whether home offers the introduction: the app's first day is within the newcomer week.
/// `days_since_first` is negative for an installation from before first days were kept.
#[uniffi::export]
pub fn about_newcomer(days_since_first: i32) -> bool {
    presentation::about::about_newcomer((days_since_first >= 0).then_some(days_since_first.into()))
}

/// A device's clock hour, held to 0–23.
fn clock_hour_i8(hour: i32) -> i8 {
    hour.clamp(0, 23) as i8
}

/// A civil date across the bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CivilDate {
    pub year: i32,
    pub month: i32,
    pub day: i32,
}

impl CivilDate {
    fn parse(self) -> Result<Date, OfficeError> {
        let CivilDate { year, month, day } = self;
        Date::parse(&format!("{year:04}-{month:02}-{day:02}")).ok_or_else(|| failed(format!("invalid date {year}-{month}-{day}")))
    }
}

impl From<Date> for CivilDate {
    fn from(d: Date) -> CivilDate {
        CivilDate { year: d.year(), month: d.month() as i32, day: d.day() as i32 }
    }
}

/// The ornament season that retints the gilding (`presentation::gilding_class`): "quiet",
/// "passiontide", "eastertide", or empty for the ordinary gold.
fn ornament(class: &str) -> String {
    class.trim_start_matches("season-").to_string()
}

/// Home's frontispiece for one day.
#[derive(Clone, Debug, uniffi::Record)]
pub struct HomeView {
    pub date_label: String,
    /// The celebration, or the temporal title or feria when there is none.
    pub feast: String,
    /// The feast parted from the familiar name the ordo gives after it in parentheses, which home
    /// sets in italic on a line of its own when the two cannot share one: "The Feast of the Most
    /// Holy Body of Christ" and "(Corpus Christi)". The alias is empty when there is none.
    pub feast_name: String,
    pub feast_alias: String,
    pub octave_note: String,
    /// The season's name, empty when the celebration already names it.
    pub season: String,
    pub color: String,
    pub ornament: String,
    /// A first-class feast as home keeps it (`presentation::home_first_class`): by day the cross is
    /// gilt, by night the apse's stars stand a size larger and its leaf fillet is fully lit.
    pub first_class: bool,
    /// "Fasting", "Abstinence" and the like, set as red work.
    pub penitential: Vec<String>,
    pub commemorations: Vec<String>,
    /// The page id of the day's feast (`feast_page`), or empty when it has none.
    pub feast_id: String,
    /// Each commemoration's page id, in the same order, or empty.
    pub commemoration_ids: Vec<String>,
    /// The day's versicle from Lauds and its response, without ℣. and ℟., for the head on a plain
    /// day; both empty otherwise.
    pub versicle: String,
    pub response: String,
    pub is_today: bool,
    /// "Pray Vespers" today; "Open Lauds" on another day.
    pub pray_now_label: String,
    pub pray_now_hour: String,
    /// The day the invitation opens: yesterday for Compline after midnight.
    pub pray_now_date: CivilDate,
    /// The date whose prayed mark can darken Apse during Compline, including after midnight.
    /// `None` from Lauds through Vespers and on unrelated dates.
    pub compline_night_date: Option<CivilDate>,
    /// What the hour the invitation opens is, for a newcomer: "Evening prayer", which a phone
    /// sets in the invitation under its words (the wide niche glosses every hour in its table);
    /// empty for "Open Lauds". On an evening whose Vespers already keeps the morrow, "First Vespers
    /// of …" (`presentation::first_vespers_gloss`).
    pub pray_now_gloss: String,
    /// Whether that gloss is the eve's "First Vespers of …", which the wide niche sets under the
    /// invitation too, though its table glosses every hour (#959).
    pub pray_now_eve: bool,
    /// The hour the directory marks as now, or empty.
    pub current_hour: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct OrdoMonthView {
    pub name: String,
    pub year: i32,
    pub month: i32,
    pub days: Vec<OrdoDayView>,
    /// The year's course for the month strip above the days.
    pub course: Vec<CourseMonthView>,
}

/// One month's band of the year's course: its runs of day colours in order.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CourseMonthView {
    pub runs: Vec<CourseRunView>,
}

/// One day in the date picker: its `color` ("white", "red", "green", "violet", "rose", "black"),
/// drawn as a hairline under its figure, and whether it is a first-class feast, a gilt lozenge.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct DayMarkView {
    pub month: i32,
    pub color: String,
    pub first_class: bool,
}

/// `days` days of `color` ("white", "red", "green", "violet", "rose", "black"), from `start` days
/// after the month's first, on a band of `course_span()` days.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CourseRunView {
    pub start: i32,
    pub days: i32,
    pub color: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct CommemorationView {
    pub name: String,
    pub incipit: String,
    /// The commemorated feast's page id, or empty.
    pub feast_id: String,
}

/// An observance the ordo brackets for monastics and oblates (the web's `.day-monastic`).
#[derive(Clone, Debug, uniffi::Record)]
pub struct MonasticView {
    /// "Solemnity of St Benedict (Monastics & Oblates Only)", without the brackets.
    pub heading: String,
    pub rank: String,
    pub rank_full: String,
    /// Where its office is found, or empty.
    pub office: String,
}

/// One ordo row, as the web's month page sets it.
#[derive(Clone, Debug, uniffi::Record)]
pub struct OrdoDayView {
    pub date: CivilDate,
    /// "Sun".
    pub weekday: String,
    pub feast: String,
    /// Feast identifier for the day's principal celebration, or empty on plain ferias.
    #[uniffi(default = "")]
    pub feast_id: String,
    pub rank: String,
    pub rank_full: String,
    pub color: String,
    /// The rail's colour beside the date: within an octave's strand the octave's, else the day's
    /// own (the web's row `day-color-*`; `presentation::rails`).
    pub rail_color: String,
    /// Days bound together: the day's own colour as a lone bar beside the octave's strand, where
    /// it says another office or keeps another colour, or empty (the web's `.day-inset`).
    pub rail_inset: String,
    /// The rail runs up into the day before and down into the day after, through the hairline
    /// (the web's `.bound-above`, `.bound-below`).
    pub bound_above: bool,
    pub bound_below: bool,
    /// A vigil's thread (`presentation::rails::vigil_leads_into_feast`; needs ruling #838,
    /// question 3(d)): on the vigil's row the colour of the feast's rail below, into which a thin
    /// line runs from the foot of this rail through the hairline; on the feast's row the colour of
    /// the vigil's rail above, from which it comes into the top of this one; else empty (the web's
    /// `.day-thread.to-feast`, `.day-thread.from-vigil`).
    pub rail_lead_to: String,
    pub rail_lead_from: String,
    pub fast: bool,
    pub abstinence: bool,
    pub commemorations: Vec<String>,
    /// Each commemoration's page id, in the same order, or empty.
    pub commemoration_ids: Vec<String>,
    pub monastic: Vec<MonasticView>,
    pub benedictus_antiphon: String,
    pub lauds_preces: bool,
    pub lauds_suffrage: bool,
    /// The Commemoration of the Cross, said in Paschaltide in the Suffrage's place.
    pub lauds_cross: bool,
    pub lauds_comms: Vec<CommemorationView>,
    pub hours_preces: bool,
    pub magnificat_antiphon: String,
    pub vespers_preces: bool,
    pub vespers_suffrage: bool,
    pub vespers_cross: bool,
    pub vespers_comms: Vec<CommemorationView>,
    pub vespers_note: String,
}

impl OrdoDayView {
    fn new(d: &Day, o: office::summary::OrdoDay, rail: Rail, core: &OfficeCore) -> OrdoDayView {
        let comms = |c: &[CommSummary]| {
            c.iter()
                .map(|c| CommemorationView {
                    name: name(&c.name),
                    incipit: typeset(&c.incipit),
                    feast_id: core.feast_id("", &c.name, d.date),
                })
                .collect()
        };
        let lauds = o.lauds.unwrap_or_else(empty_summary);
        let vespers = o.vespers.unwrap_or_else(empty_summary);
        OrdoDayView {
            date: CivilDate::from(d.date),
            weekday: d.date.weekday().name()[..3].to_string(),
            feast: name(&day_name(d)),
            feast_id: d.celebration.as_ref().map(|c| core.feast_id(&c.id, &c.name, d.date)).unwrap_or_default(),
            rank: o.rank,
            rank_full: o.rank_full,
            color: o.color.as_str().to_string(),
            rail_color: rail.color.as_str().to_string(),
            rail_inset: rail.inset.map(|c| c.as_str().to_string()).unwrap_or_default(),
            bound_above: rail.above,
            bound_below: rail.below,
            rail_lead_to: rail.lead_to.map(|c| c.as_str().to_string()).unwrap_or_default(),
            rail_lead_from: rail.lead_from.map(|c| c.as_str().to_string()).unwrap_or_default(),
            fast: o.fast,
            abstinence: o.abstinence,
            commemorations: o.commemorations.iter().map(|c| name(c)).collect(),
            commemoration_ids: d.commemorations.iter().map(|c| core.feast_id(&c.id, &c.name, d.date)).collect(),
            monastic: d
                .monastic
                .iter()
                .map(|m| MonasticView {
                    heading: typeset(&m.heading()),
                    rank: m.rank.abbrev().to_string(),
                    rank_full: m.rank.display_name().to_string(),
                    office: m.office.as_deref().map(typeset).unwrap_or_default(),
                })
                .collect(),
            benedictus_antiphon: lauds.gospel_ant.clone(),
            lauds_preces: lauds.preces,
            lauds_suffrage: lauds.suffrage,
            lauds_cross: lauds.cross,
            lauds_comms: comms(&lauds.comms),
            hours_preces: o.hours_preces,
            magnificat_antiphon: vespers.gospel_ant.clone(),
            vespers_preces: vespers.preces,
            vespers_suffrage: vespers.suffrage,
            vespers_cross: vespers.cross,
            vespers_comms: comms(&vespers.comms),
            vespers_note: typeset(&o.vespers_note),
        }
    }
}

fn empty_summary() -> HourSummary {
    HourSummary {
        color: None,
        gospel_ant: String::new(),
        gospel_ant_full: String::new(),
        preces: false,
        suffrage: false,
        cross: false,
        comms: Vec::new(),
    }
}

/// A composed hour, laid out for native text.
#[derive(Clone, Debug, uniffi::Record)]
pub struct HourView {
    /// The hour's name, as passed to `compose`.
    pub hour: String,
    pub title: String,
    /// "Wednesday, September 30, 2026".
    pub date_label: String,
    /// The day's celebration, or on a feria the day's name as home gives it.
    pub feast: String,
    /// Feast identifier for the hour's celebration, or empty when none.
    #[uniffi(default = "")]
    pub feast_id: String,
    /// The season in lower case ("pentecost"), empty when none.
    pub season: String,
    /// The season as the hour header names it ("Lent", "Eastertide"), or "First Vespers" on an
    /// evening whose Vespers keeps the morrow, at its Vespers and Compline
    /// (`presentation::hour_heading`), glossed by
    /// `season_gloss` as a season is; empty after Pentecost.
    pub season_label: String,
    /// The ornament season: "quiet", "passiontide", "eastertide", or empty.
    pub ornament: String,
    /// The liturgical color ("green"), empty when none.
    pub color: String,
    /// Whether the hour belongs to a first-class feast (a following feast's at its I Vespers; not
    /// a violet, black or rose first-class day, nor a bare hour), which the web frames between
    /// two painted lines (`rank-first-class`).
    pub first_class: bool,
    /// A bare hour, stripped of its hymn and Gloria Patri (the Triduum, the Office of the Dead):
    /// the page takes off its leaf, as the web's `hour-bare` does. Its initials are set in the
    /// muted ink, the headpiece carries no sun or moon and its rule closes, and on the Apse a
    /// veiled bare hour's vault goes dark.
    pub bare: bool,
    /// Whether the hour ends bare (`presentation::ends_bare`), so the cross under its last Amen
    /// takes no leaf: a bare hour, or one whose last section is said bare.
    pub end_bare: bool,
    /// Two gilt points flank the cross when the dismissal carries the double Alleluia.
    pub ends_with_alleluia: bool,
    pub sections: Vec<SectionView>,
    /// A prefilled GitHub issue naming this hour, date, and form, as the web's "Report a problem".
    pub report_url: String,
    /// Prime's Martyrology: whether the reader's setting shows the day's reading, or none when
    /// there is no reading to show (another hour, the Triduum, a date not yet transcribed).
    pub martyrology: Option<bool>,
    /// Whether the reader's Chant setting shows the hour's scores, or none when it has none to
    /// show, as the usage beacon reports it.
    pub chant: Option<bool>,
}

fn select_chant(blocks: &mut Vec<render_blocks::Block>, chant: bool) {
    let hidden = if chant { render_blocks::ChantVariant::Off } else { render_blocks::ChantVariant::On };
    blocks.retain(|b| b.chant != hidden);
}

impl HourView {
    /// The hour's view, each scored piece shown as its score with `chant` on and as its words
    /// with it off.
    fn new(hour_name: &str, hour: &OfficeHour, chant: bool) -> HourView {
        let d = hour.date;
        let mut blocks = render_blocks::hour_sections(hour);
        let scored = blocks.iter().flat_map(|s| &s.blocks).any(|b| b.chant == render_blocks::ChantVariant::On);
        // Each block's space follows the block shown above it, the other setting's left out.
        for s in &mut blocks {
            select_chant(&mut s.blocks, chant);
        }
        render_blocks::space_blocks(blocks.iter_mut().flat_map(|s| &mut s.blocks));
        HourView {
            hour: hour_name.to_string(),
            title: hour.title.clone(),
            date_label: long_date(d),
            feast: name(&hour.feast),
            feast_id: String::new(),
            season: hour.season.map(|s| s.as_str().to_string()).unwrap_or_default(),
            season_label: hour.season.map(|s| season_label(s.as_str())).unwrap_or_default(),
            ornament: ornament(gilding_class(hour.season, hour.color, hour.paschaltide)),
            color: hour.color.map(|c| c.as_str().to_string()).unwrap_or_default(),
            first_class: !rank_class(hour.rank, hour.color, hour.bare).is_empty(),
            bare: hour.bare,
            end_bare: presentation::ends_bare(hour.bare, &hour.sections),
            ends_with_alleluia: presentation::ends_with_alleluia(hour),
            sections: blocks.into_iter().map(SectionView::from).collect(),
            report_url: report_url(hour, hour_name, &date_slug(d)),
            martyrology: None,
            chant: scored.then_some(chant),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct SectionView {
    pub label: String,
    pub collapsible: bool,
    /// A bare section in a gilt hour (Vespers of the Dead after the day's Vespers on the eve of
    /// All Souls): its initials take the muted ink, as a bare hour's do (the web's
    /// `section-bare`).
    #[uniffi(default = false)]
    pub bare: bool,
    pub blocks: Vec<BlockView>,
}

impl From<render_blocks::SectionBlocks> for SectionView {
    fn from(s: render_blocks::SectionBlocks) -> SectionView {
        SectionView {
            label: s.label,
            collapsible: s.collapsible,
            bare: s.bare,
            blocks: s.blocks.into_iter().map(BlockView::from).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct BlockView {
    pub kind: BlockKind,
    pub marker: String,
    pub drop_cap: bool,
    pub starts_element: bool,
    pub runs: Vec<RunView>,

    /// A `Score` block's GABC, for neuma to engrave (the runs are the words it sets), the
    /// opening score's with its mode's figure as the annotation over the initial; empty for
    /// every other kind.
    #[uniffi(default = "")]
    pub score: String,
    /// A hymn's score, set a line of verse to a staff (neuma's phrase lines).
    #[uniffi(default = false)]
    pub phrases: bool,
    /// The space above the block, after the block shown before it; [`space_lines`] sizes it.
    pub space: Space,
    /// A quiet note opened by tapping `marker` (e.g. "Ant."), with no underline at rest.
    #[uniffi(default = None)]
    pub marker_gloss: Option<GlossView>,
}

impl From<render_blocks::Block> for BlockView {
    fn from(b: render_blocks::Block) -> BlockView {
        BlockView {
            kind: b.kind.into(),
            marker: b.marker,
            marker_gloss: b.marker_gloss.map(|g| GlossView::of(g, true)),
            drop_cap: b.drop_cap,
            starts_element: b.starts_element,
            space: b.space.into(),
            score: b.score,
            phrases: b.phrases,
            runs: b
                .runs
                .into_iter()
                .map(|r| RunView { text: r.text, style: r.style.into(), gloss: r.gloss.map(|g| GlossView::of(g, r.quiet_gloss)) })
                .collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct RunView {
    pub text: String,
    pub style: RunStyle,
    /// A rubric term's note, opened by a tap on the term (presentation::gloss).
    #[uniffi(default = None)]
    pub gloss: Option<GlossView>,
}

/// The reverse-order acrostic shown inside O Emmanuel’s note (23 December).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AcrosticView {
    /// The seven Latin titles in reverse order, whose opening initials spell `phrase`.
    pub titles: Vec<String>,
    /// The Latin answer ("Ero cras"), set in italic.
    pub phrase: String,
    /// The English response to the antiphons’ “Come.”
    pub translation: String,
    /// Spoken form for screen readers, spelling out the initials without relying on colour.
    pub spoken: String,
}

impl From<&presentation::gloss::Acrostic> for AcrosticView {
    fn from(a: &presentation::gloss::Acrostic) -> Self {
        AcrosticView {
            titles: a.titles.iter().map(|s| (*s).into()).collect(),
            phrase: a.phrase.into(),
            translation: a.translation.into(),
            spoken: a.spoken.into(),
        }
    }
}

/// A rubric term's or structural label's note: its heading, its words, and whether it stays
/// un-underlined at rest (`quiet`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GlossView {
    pub title: String,
    pub note: String,
    #[uniffi(default = false)]
    pub quiet: bool,
    /// The words the note explains, as the web prints them ("Ben.", "Golden Number").
    #[uniffi(default = "")]
    pub term: String,
    /// Optional structured acrostic shown beneath `note` (O Emmanuel, 23 December).
    #[uniffi(default = None)]
    pub acrostic: Option<AcrosticView>,
}

impl GlossView {
    fn of(g: &presentation::gloss::Gloss, quiet: bool) -> Self {
        GlossView { title: g.title.into(), note: g.note.into(), quiet, term: g.term.into(), acrostic: g.acrostic.map(AcrosticView::from) }
    }
}

/// `render_blocks::BlockKind`, for the bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum BlockKind {
    Heading,
    CommemorationHeading,
    ItemLabel,
    LatinTitle,
    ChapterRef,
    ScriptureRef,
    CanticleSection,
    Rubric,
    AntiphonNote,
    AnnouncementNote,
    Antiphon,
    AnnouncedAntiphon,
    Verse,
    GloriaPatri,
    Paragraph,
    ChantLine,
    Versicle,
    Blessing,
    Response,
    All,
    Speaker,
    Stanza,
    HymnRubric,
    Score,
    Gap,
}

impl From<render_blocks::BlockKind> for BlockKind {
    fn from(k: render_blocks::BlockKind) -> BlockKind {
        use render_blocks::BlockKind as K;
        match k {
            K::Heading => BlockKind::Heading,
            K::CommemorationHeading => BlockKind::CommemorationHeading,
            K::ItemLabel => BlockKind::ItemLabel,
            K::LatinTitle => BlockKind::LatinTitle,
            K::ChapterRef => BlockKind::ChapterRef,
            K::ScriptureRef => BlockKind::ScriptureRef,
            K::CanticleSection => BlockKind::CanticleSection,
            K::Rubric => BlockKind::Rubric,
            K::AntiphonNote => BlockKind::AntiphonNote,
            K::AnnouncementNote => BlockKind::AnnouncementNote,
            K::Antiphon => BlockKind::Antiphon,
            K::AnnouncedAntiphon => BlockKind::AnnouncedAntiphon,
            K::Verse => BlockKind::Verse,
            K::GloriaPatri => BlockKind::GloriaPatri,
            K::Paragraph => BlockKind::Paragraph,
            K::ChantLine => BlockKind::ChantLine,
            K::Versicle => BlockKind::Versicle,
            K::Blessing => BlockKind::Blessing,
            K::Response => BlockKind::Response,
            K::All => BlockKind::All,
            K::Speaker => BlockKind::Speaker,
            K::Stanza => BlockKind::Stanza,
            K::HymnRubric => BlockKind::HymnRubric,
            K::Score => BlockKind::Score,
            K::Gap => BlockKind::Gap,
        }
    }
}

/// `render_blocks::Space`, a step of the hour's vertical rhythm, for the bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Space {
    None,
    Line,
    Bind,
    Stanza,
    Group,
    Section,
}

impl From<render_blocks::Space> for Space {
    fn from(s: render_blocks::Space) -> Space {
        use render_blocks::Space as S;
        match s {
            S::None => Space::None,
            S::Line => Space::Line,
            S::Bind => Space::Bind,
            S::Stanza => Space::Stanza,
            S::Group => Space::Group,
            S::Section => Space::Section,
        }
    }
}

impl From<Space> for render_blocks::Space {
    fn from(s: Space) -> render_blocks::Space {
        use render_blocks::Space as S;
        match s {
            Space::None => S::None,
            Space::Line => S::Line,
            Space::Bind => S::Bind,
            Space::Stanza => S::Stanza,
            Space::Group => S::Group,
            Space::Section => S::Section,
        }
    }
}

/// A step of the rhythm as a fraction of the prayer's body line: the apps multiply it by the
/// line they set, so the space grows with the reader's text as the web's does.
#[uniffi::export]
pub fn space_lines(space: Space) -> f32 {
    render_blocks::Space::from(space).lines()
}

/// `render_blocks::LightFrame`: home's light moving from one hour to the next, at one instant.
/// Each figure is an opacity or a progress from 0 to 1 (`render_blocks::hour_light`).
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct LightFrame {
    pub leaving_pool: f32,
    pub coming_pool: f32,
    pub ink: f32,
    pub words: f32,
    pub seated: bool,
    pub done: bool,
}

/// The light's pass `ms` milliseconds after it began, which the apps draw each frame: the web
/// plays the same figures as Web Animations (app.js's `HOUR_LIGHT`).
#[uniffi::export]
pub fn hour_light_at(ms: f32) -> LightFrame {
    let f = render_blocks::light_at(ms);
    LightFrame { leaving_pool: f.leaving_pool, coming_pool: f.coming_pool, ink: f.ink, words: f.words, seated: f.seated, done: f.done }
}

/// The whole pass, in milliseconds.
#[uniffi::export]
pub fn hour_light_total_ms() -> u32 {
    render_blocks::HourLight::TOTAL
}

/// `render_blocks::RunStyle`, for the bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum RunStyle {
    Plain,
    Mediant,
    Flex,
    Cross,
    Prayed,
    Secret,
    Latin,
    Kicker,
    Posture,
    Break,
    Numeral,
    HebrewNumeral,
    IlluminatedInitial,
}

impl From<render_blocks::RunStyle> for RunStyle {
    fn from(s: render_blocks::RunStyle) -> RunStyle {
        use render_blocks::RunStyle as S;
        match s {
            S::Plain => RunStyle::Plain,
            S::Mediant => RunStyle::Mediant,
            S::Flex => RunStyle::Flex,
            S::Cross => RunStyle::Cross,
            S::Prayed => RunStyle::Prayed,
            S::Secret => RunStyle::Secret,
            S::Latin => RunStyle::Latin,
            S::Kicker => RunStyle::Kicker,
            S::Posture => RunStyle::Posture,
            S::Break => RunStyle::Break,
            S::Numeral => RunStyle::Numeral,
            S::HebrewNumeral => RunStyle::HebrewNumeral,
            S::IlluminatedInitial => RunStyle::IlluminatedInitial,
        }
    }
}

#[cfg(test)]
mod tests;
