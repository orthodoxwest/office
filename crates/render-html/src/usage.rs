//! The usage report's view model.

use std::collections::BTreeMap;

use calendar::Date;
use data_format::json::{Json, Obj};
use presentation::about::{about_horologium_angle, about_horologium_sign};
use presentation::usage::week_start;
use serde::Serialize;

use crate::escape::format_float;
use crate::view::Chrome;

pub use presentation::usage::{Dimension, HOURS};

/// Plain liturgical metadata for one reporting day, filled by the web server from its calendar
/// cache (`YearEntry`) so `render-html` stays independent of the office engine.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UsageLiturgy {
    /// Display feast or feria name (`presentation::day_name`), empty when unavailable.
    pub feast: String,
    /// Liturgical color slug ("white", "red", "violet", "green", "rose", "black"), empty when unavailable.
    pub color: String,
    /// Abbreviated rank ("1cl", "2cl", "gd", "d", "sd", "f2", "s", ""), empty for ferias.
    pub rank: String,
    /// Octave-bound rail color (`presentation::rails::Rail::color`), or the day's own color.
    pub rail_color: String,
    /// Impeding day's inset color beside an octave rail (`Rail::inset`), empty when none.
    pub rail_inset: String,
    /// Chronologically earlier day belongs to the same bound octave (`Rail::above`).
    pub bound_prev: bool,
    /// Chronologically later day belongs to the same bound octave (`Rail::below`).
    pub bound_next: bool,
}

/// One reporting day's counts, newest first in a window.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UsageDay {
    pub day: String,
    pub users: i64,
    pub hours: [i64; 7],
    /// Matins, counted beside the seven ([`presentation::usage::OFFICE_SCOPES`]).
    pub matins: i64,
    pub ordo: i64,
    pub reminders: i64,
    /// Readers counted for the first time that day, filled by the view model: none on a day
    /// before new and returning readers were told apart.
    pub new_readers: Option<i64>,
    /// A day test devices swamped ([`Corrections::test_days`]), and why: shown, but left out of
    /// every average, total and scale.
    pub excluded: bool,
    pub note: String,
    /// Display date and short weekday, filled by the view model.
    pub label: String,
    pub weekday: String,
    /// A Monday: newest first, the week before begins under this row.
    pub week_start: bool,
    /// Liturgical context for this day, optional (empty in unit tests without a calendar).
    pub liturgy: UsageLiturgy,
    /// Width percentage (0–100) for the inlaid readers filament in the daily table.
    pub readers_pct: u8,
    /// Per-hour share heat intensity (0–100, mapped onto 0–50% of the day's readers).
    pub hour_heat: [u8; 7],
    /// Index of the day's peak canonical hour (0..7); none on Today, excluded days, or zero days.
    pub peak_hour: Option<usize>,
    /// Visual octave-rail continuity in the newest-first daily table.
    pub rail_up: bool,
    pub rail_down: bool,
    /// Counts by qualified dimension scope ("appearance:apse").
    #[serde(skip)]
    pub dimensions: BTreeMap<String, i64>,
}

/// Counts the report knows were not readers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Corrections<'a> {
    /// Days store test devices swamped, and why, as (day, reason).
    pub test_days: &'a [(&'a str, &'a str)],
    /// A client's first day in readers' hands, as (client, day, what counted before it): every
    /// earlier count of that client was a test device, and is taken out of the day's readers.
    pub released: &'a [(&'a str, &'a str, &'a str)],
}

/// A row of a horizontal bar list.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageShare {
    pub name: String,
    /// The figure beside the bar ("33%", "23", "5 of 12").
    pub value: String,
    /// A second, quieter figure (a count, or what the share is of).
    pub detail: String,
    /// The bar, 0–100.
    pub width: String,
}

/// One segment in a 6px woven ribbon strip.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageRibbonSeg {
    pub label: String,
    /// Display share ("54%") or raw count ("7") when total < FEW.
    pub share: String,
    /// Width percentage (0–100) for the rendered segment.
    pub width: String,
    /// Pigment tone key ("ord-0".."ord-3" or "ink-1".."ink-4").
    pub tone: String,
}

/// A proportional woven ribbon strip with a header and diamond-keyed legend.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageRibbon {
    pub title: String,
    pub stat: String,
    pub note: String,
    pub segments: Vec<UsageRibbonSeg>,
}

/// A single-value architectural filament row (no background track, just a fine rule).
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageFilament {
    pub title: String,
    pub value: String,
    pub note: String,
    /// Fill width 0–100; empty when low-N (< FEW) so small counts don't render an overstated bar.
    pub width: String,
    /// Tone key ("ink-1", "ink-2", "ink-3", "ink-4").
    pub tone: String,
}

/// A client's row in "Where they read".
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageClient {
    pub key: String,
    pub name: String,
    /// Optional release qualifier when released inside the window ("since Nov 16").
    pub since_note: String,
    /// Canonical pigment tone ("ink-1".."ink-4").
    pub tone: String,
    /// Active-day average in the current period, and share of period client visits.
    pub period_avg: String,
    pub period_share: String,
    pub period_width: String,
    /// Readers a day over the last seven completed days, and the seven before.
    pub now: String,
    pub before: String,
    /// "up", "down" or "" against the week before (using the unified significance rule).
    pub direction: String,
    pub width: String,
    /// Where the week before falls on the bar, 0–100; empty without one.
    pub mark: String,
    /// New readers in the week, and share of the period's new readers.
    pub new: i64,
    pub of_new: String,
}

/// A build's row in "App builds".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UsageBuild {
    pub build: u32,
    /// First non-excluded day counted ("Nov 23"), or "by Nov 1" at the edge of the loaded record.
    pub first: String,
    /// True when first seen today (`all[0]`) with 0 readers on `builds_day`.
    pub today_only: bool,
    /// Share of the app's readers on `builds_day` on *this exact build* ("51%", or "5 of 12").
    pub exact: String,
    /// Share of the app's readers on `builds_day` on this build *or a newer one* ("62%", or "7 of 12").
    pub now: String,
    /// Days from `first` until half / nine in ten were on it or newer ("4 days"); empty on testing rows or until reached.
    pub half: String,
    pub most: String,
}

/// One segment of an app's 100%-wide fleet composition bar on `builds_day`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UsageBuildSegment {
    pub title: String,
    pub label: String,
    /// "testing", "fleet-0", "fleet-1", "fleet-2", "earlier", "older".
    pub kind: String,
    /// Percentage width (0..100), formatted float.
    pub width: String,
}

/// A native app's builds in readers' hands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UsageBuilds {
    pub name: String,
    /// Total readers of this app on `builds_day`.
    pub readers: i64,
    /// Collapsed drawer KPI, e.g. "Android #2290+ 62% (+4 testing)" or "iOS #2364+ 30%, #2242+ 67%".
    pub summary: String,
    /// Main production/fleet table rows, newest first (up to `BUILD_ROWS`).
    pub builds: Vec<UsageBuild>,
    /// Newer pre-rollout / testing builds strictly above `builds[0]`, newest first.
    pub testing: Vec<UsageBuild>,
    /// Disclosure label for `testing`, e.g. "4 builds (#2367–#2477) · 10% combined"; empty when none.
    pub testing_summary: String,
    /// Minor builds sitting between `builds[0]` and `builds.last()` on `builds_day`; empty/0 when none.
    pub between: String,
    pub between_count: usize,
    /// Numbered builds older than `builds.last()` on `builds_day`; empty/0 when none.
    pub earlier: String,
    pub earlier_count: usize,
    /// Builds too old to send `X-Office-Build` on `builds_day`; empty when none.
    pub older: String,
    /// 100%-wide segmented bar of `builds_day`'s fleet composition, newest (left) to oldest (right).
    pub segments: Vec<UsageBuildSegment>,
}

/// An hour's row in "How they keep the hours": of the readers whose client says so, the share who
/// opened it at its own time, and who prayed it to the end.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageKeep {
    pub name: String,
    /// Readers whose client reports, who opened the hour.
    pub reported: i64,
    pub timely: String,
    pub prayed: String,
}

/// One hour station on the Horologium of Practice and its paired Hours Directory row.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageHoroStop {
    pub slug: String,
    pub name: String,
    pub init: String,
    pub clock: String,
    pub angle: String,
    pub sign: String,
    pub is_matins: bool,
    pub left_pct: String,
    pub top_pct: String,
    pub x: String,
    pub y: String,
    pub init_x: String,
    pub init_y: String,
    pub count: i64,
    pub open_pct: i64,
    pub open_str: String,
    pub open_width: String,
    pub avg_day: String,
    pub reported: i64,
    pub low_n: bool,
    pub timely_pct: Option<i64>,
    pub timely_str: String,
    pub timely_width: String,
    pub prayed_pct: Option<i64>,
    pub prayed_str: String,
    pub prayed_width: String,
    pub prayed_highlight: bool,
    /// Initial SSR lancet plume path (for the default `opened` lens).
    pub plume_path: String,
    pub plume_axis: String,
    pub tip_x: String,
    pub tip_y: String,
}

/// One period group (Morning / Day / Evening / Night) in the About-style Hours Directory.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageHourGroup {
    pub key: String,
    pub label: String,
    pub hours: Vec<UsageHoroStop>,
}

/// Server-rendered Horologium of Practice state (About's dome geometry + zero-based lancet corona).
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageHorologium {
    pub open_ceil: i64,
    pub cal_val: i64,
    pub cal_arc_path: String,
    pub cal_label_x: String,
    pub cal_label_y: String,
    pub active_slug: String,
    pub active_name: String,
    pub active_clock: String,
    pub active_sign: String,
    pub active_x: String,
    pub active_y: String,
    pub active_cx_pct: String,
    pub active_cy_pct: String,
    pub lit_arc_path: String,
    pub active_figure: String,
    pub active_unit: String,
    pub active_sub: String,
    pub stops: Vec<UsageHoroStop>,
    pub groups: Vec<UsageHourGroup>,
}

/// A summary figure in the Open Book-Ruled Register.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageTile {
    pub label: String,
    pub value: String,
    pub note: String,
    pub sub_note: String,
    pub is_today: bool,
    /// Small bars under the figure, oldest first: heights 0–100.
    pub bars: Vec<String>,
}

/// A period reach figure currently waiting for the 90% reporting threshold.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageWithheld {
    pub label: String,
    pub pct: i64,
}

/// One release milestone vertical rule on the Chronicle chart.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageMilestone {
    pub label: String,
    pub x: String,
    pub x_pct: String,
    /// "left" or "right" label placement relative to the rule.
    pub side: String,
}

/// One notable liturgical observance surfaced by the detrended ±7d detector.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageObservance {
    pub day: String,
    pub label: String,
    pub feast: String,
    pub color: String,
    pub detail: String,
    pub bar_index: usize,
}

/// The quiet Liturgical Rhythm strip beneath the Chronicle chart.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageLiturgicalRhythm {
    pub has_content: bool,
    /// Single-line note used for the 7-day window.
    pub compact_kicker: String,
    pub compact_note: String,
    /// Paired week-by-week Sunday rhythm across completed weeks.
    pub sunday_kicker: String,
    pub sunday_copy: String,
    /// Detrended ±7d notable observances (clickable to pin the Chronicle or jump to the table).
    pub observances: Vec<UsageObservance>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageBar {
    /// The bar's spoken value ("Nov 14: 76 readers, 36 new").
    pub title: String,
    pub day: String,
    pub label: String,
    pub weekday: String,
    pub x: String,
    pub cx: String,
    pub cx_pct: String,
    pub width: String,
    /// The whole bar, and the part of it that is new readers (zero height when not told apart).
    pub y: String,
    pub height: String,
    pub new_height: String,
    pub users: i64,
    pub returning: Option<i64>,
    pub new_readers: Option<i64>,
    pub rolling_avg: Option<i64>,
    pub hours: [i64; 7],
    pub ordo: i64,
    pub feast: String,
    pub color: String,
    pub rank: String,
    pub is_sunday: bool,
    pub is_major_feast: bool,
    /// Whether new and returning readers were told apart that day.
    pub split: bool,
    pub today: bool,
    pub excluded: bool,
}

/// A gridline and its label, or a date under the axis: `at` is 0–100 along its axis.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageTick {
    pub at: String,
    pub label: String,
    pub is_sunday: bool,
    pub near_end: bool,
}

/// A reporting window's tab.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageTab {
    pub days: i64,
    pub label: String,
    pub current: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TrendPoint {
    pub day: String,
    pub counts: Vec<i64>,
    /// Daily total readers (used when `overlap` is true so Share % divides by readers).
    #[serde(skip)]
    pub users: i64,
    #[serde(skip)]
    pub excluded: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TrendGroup {
    pub key: String,
    pub label: String,
    pub series: Vec<String>,
    pub points: Vec<TrendPoint>,
    /// True for overlapping groups (e.g. canonical hours) whose Share % divides by daily readers.
    #[serde(skip)]
    pub overlap: bool,
    /// Optional per-series release start dates (empty string = always available) for zero-gap breaks.
    #[serde(skip)]
    pub starts: Vec<String>,
    /// Optional canonical CSS color token names per series ("ink-1".."ink-4").
    #[serde(skip)]
    pub tones: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct UsageData {
    #[serde(flatten)]
    pub chrome: Chrome,
    pub trend_groups: Vec<TrendGroup>,
    /// The trend groups encoded into the page (includes canonical hours and excluded flags).
    pub trend_json: String,
    /// Chronicle bars encoded for progressive hover/click-to-pin enhancement.
    pub chronicle_json: String,
    /// Horologium stations encoded for progressive arc drag and 3-lens switching.
    pub horologium_json: String,
    pub tabs: Vec<UsageTab>,
    /// Days in the window since records began; fewer than `days` when the
    /// window reaches back before collection.
    pub recorded_days: i64,
    pub first_date: String,
    pub last_date: String,
    pub today_long_date: String,
    pub today_feast: String,
    /// The report in a sentence: its figure, the rest of the sentence, and a returning/new gloss.
    pub headline_figure: String,
    pub headline_rest: String,
    pub headline_sub: String,
    pub tiles: Vec<UsageTile>,
    /// Readers in a calendar week and month, once any client reports them.
    pub period_tiles: Vec<UsageTile>,
    pub withheld_periods: Vec<UsageWithheld>,
    pub period_partial_note: String,
    pub period_note: String,
    /// The highest daily count the chart is scaled to.
    pub max: i64,
    /// No reader on any day of the window, a day set aside included.
    pub empty: bool,
    pub chart: Vec<UsageBar>,
    pub default_readout_index: usize,
    pub has_liturgy: bool,
    pub sunday_washes: Vec<(String, String)>,
    pub milestones: Vec<UsageMilestone>,
    pub ticks: Vec<UsageTick>,
    /// The ticks' gridlines, as an SVG path in the chart's coordinates.
    pub grid_path: String,
    pub dates: Vec<UsageTick>,
    /// The trailing seven-day average across the chart, as an SVG path in its
    /// coordinates; empty when fewer than two days have one.
    pub rolling_path: String,
    /// Whether any bar tells new readers from returning, or stands outside the scale.
    pub chart_split: bool,
    pub chart_plain: bool,
    pub chart_excluded: bool,
    pub rhythm: UsageLiturgicalRhythm,
    pub horologium: UsageHorologium,
    pub has_keeping: bool,
    pub keeping_coverage_note: String,
    pub clients: Vec<UsageClient>,
    pub installed_ribbon: Option<UsageRibbon>,
    pub clients_sub: String,
    pub clients_funnel_note: String,
    /// Matins and the hours, then the ordo and reminders, as shares of the window's readers.
    pub opens: Vec<UsageShare>,
    pub opens_extra: Vec<UsageShare>,
    pub ordo_extra_line: String,
    /// Readers in the window, the shares' denominator.
    pub readers: i64,
    /// How many readers opened an hour, and how many hours; empty until the server counts it.
    pub offices_note: String,
    pub offices_ribbon: Option<UsageRibbon>,
    pub settings: Vec<UsageShare>,
    /// Structured Pastoral Portrait & Display widgets.
    pub faithfulness_ribbons: Vec<UsageRibbon>,
    pub new_reader_filament: Option<UsageFilament>,
    pub prayer_form_ribbon: Option<UsageRibbon>,
    pub practice_filaments: Vec<UsageFilament>,
    pub display_ribbons: Vec<UsageRibbon>,
    /// Each hour opened at its time and prayed, by readers whose client says so.
    pub keeping: Vec<UsageKeep>,
    /// The readers' habits, as shares: how long they have read, last week's days, a new reader's
    /// first day, an hour that went uncounted, reminders in the apps.
    pub habits: Vec<UsageShare>,
    /// The share of readers whose client reports these.
    pub habits_note: String,
    pub hours: Vec<String>,
    /// Each native app's builds, newest first; empty until a build reports.
    pub builds: Vec<UsageBuilds>,
    /// The completed day the builds' shares are read from ("Dec 2"); empty when none had a reader.
    pub builds_day: String,
    /// Compact KPI summary shown on the collapsed Release & Telemetry drawer header.
    pub release_drawer_kpi: String,
    pub telemetry_v2_note: String,
    pub telemetry_offline_note: String,
    /// The newest days, then the rest of the window.
    pub rows: Vec<UsageDay>,
    pub more_rows: Vec<UsageDay>,
    /// What the report left out, in sentences.
    pub corrections: Vec<String>,
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

const WEEKDAY_NAMES: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Days before a window that its summary reads: four weeks for the weekly averages, back to
/// the start of last month for the month's readers, and 60 days for window-invariant build selection.
pub const LOOKBACK: usize = 62;

/// The windows offered, in days.
pub const WINDOWS: [i64; 4] = [7, 30, 90, 365];

/// The room a date under the chart takes, as a share of the plot's width on a phone.
const DATE_GAP: f64 = 14.0;
const TODAY_GAP: f64 = 11.0;

/// Rows of the daily table shown before the rest are folded away.
const TABLE_ROWS: usize = 14;

/// Tenths of a period's readers whose client must report the period before its readers are
/// shown: below it the figure counts the updated clients more than the readers.
const REPORTING: i64 = 9;

/// Minimum relative change (10%) required alongside the 2.5σ Poisson z-test before calling a
/// week-on-week move "up" or "down".
const MIN_REL_CHANGE: f64 = 0.10;
const MIN_Z_SCORE: f64 = 2.5;

/// Under this many, a share is given as its counts: 0% of 8 reads as a finding, 0 of 8 does not.
const FEW: i64 = 20;

/// Builds shown in the main production fleet table for each app, newest first.
const BUILD_ROWS: usize = 6;

/// A build enters the main fleet table once it has carried at least one in ten (10%)
/// AND at least 3 readers on any non-excluded completed day within `FLEET_LOOKBACK`.
const FLEET_TENTHS: i64 = 1;
const FLEET_MIN_READERS: i64 = 3;
const FLEET_LOOKBACK: usize = 60;

/// Horologium SVG geometry (viewBox `0 -8 360 220`, matching About's 118×104 arc).
const H_CX: f64 = 180.0;
const H_CY: f64 = 158.0;
const H_RX: f64 = 118.0;
const H_RY: f64 = 104.0;
const H_NRY: f64 = 24.0;
const H_U0: f64 = 7.2;
const H_LMAX: f64 = 34.0;

fn whole(n: f64) -> String {
    if n > 0.0 && n < 0.5 { "<1".into() } else { format!("{}", n.round() as i64) }
}

fn percent(part: i64, of: i64) -> String {
    if of > 0 { format!("{}%", (100.0 * part as f64 / of as f64).round() as i64) } else { "—".into() }
}

fn pct_int(part: i64, of: i64) -> i64 {
    if of > 0 { (100.0 * part as f64 / of as f64).round() as i64 } else { 0 }
}

fn small_share(part: i64, of: i64) -> String {
    if of > 0 && of < FEW { format!("{part} of {of}") } else { percent(part, of) }
}

/// Hamilton's largest-remainder rounding so non-overlapping shares always sum to exactly 100%.
/// Ties break deterministically by larger raw count, then earlier index.
fn hamilton_pct(counts: &[i64]) -> Vec<i64> {
    let sum: i64 = counts.iter().sum();
    if sum <= 0 {
        return vec![0; counts.len()];
    }
    let exact: Vec<f64> = counts.iter().map(|&c| 100.0 * c as f64 / sum as f64).collect();
    let mut floored: Vec<i64> = exact.iter().map(|&v| v.floor() as i64).collect();
    let mut rem: i64 = 100 - floored.iter().sum::<i64>();
    let mut order: Vec<usize> = (0..counts.len()).collect();
    order.sort_by(|&a, &b| {
        let fa = exact[a] - floored[a] as f64;
        let fb = exact[b] - floored[b] as f64;
        fb.total_cmp(&fa).then_with(|| counts[b].cmp(&counts[a])).then_with(|| a.cmp(&b))
    });
    for idx in order {
        if rem <= 0 {
            break;
        }
        floored[idx] += 1;
        rem -= 1;
    }
    floored
}

/// Unified sample-size-aware significance rule shared by the Headline and Where they read.
/// Uses the exact Poisson standard error on the underlying totals (`now_mean * n_now` vs
/// `before_mean * n_before`) so equal-length weeks reduce to `|A - B| >= 2.5 * sqrt(A + B)`.
fn significant_change(now_mean: f64, n_now: usize, before_mean: f64, n_before: usize) -> Option<&'static str> {
    if n_now == 0 || n_before == 0 || whole(now_mean) == whole(before_mean) {
        return None;
    }
    let diff = (now_mean - before_mean).abs();
    let se = (now_mean / n_now as f64 + before_mean / n_before as f64).sqrt();
    let z = if se > 0.0 { diff / se } else { 0.0 };
    let rel_ok = before_mean <= 0.0 || diff / before_mean >= MIN_REL_CHANGE;
    if z >= MIN_Z_SCORE && rel_ok { Some(if now_mean > before_mean { "up" } else { "down" }) } else { None }
}

fn dim(row: &UsageDay, scope: &str) -> i64 {
    row.dimensions.get(scope).copied().unwrap_or(0)
}

fn family(row: &UsageDay, key: &str) -> i64 {
    row.dimensions.iter().filter(|(k, _)| k.strip_prefix(key).is_some_and(|r| r.starts_with(':'))).map(|(_, v)| v).sum()
}

fn date_label(day: &str, year: &str) -> String {
    match Date::parse(day) {
        None => day.to_string(),
        Some(t) if &day[..4] != year => format!("{} {}, {}", MONTHS[t.month() as usize - 1], t.day(), t.year()),
        Some(t) => format!("{} {}", MONTHS[t.month() as usize - 1], t.day()),
    }
}

/// The mean of `f` over the counted days of `rows`, with the count of included days.
fn mean_with_n(rows: &[UsageDay], f: impl Fn(&UsageDay) -> Option<i64>) -> Option<(f64, usize)> {
    let values: Vec<i64> = rows.iter().filter(|r| !r.excluded).filter_map(f).collect();
    (!values.is_empty()).then(|| (values.iter().sum::<i64>() as f64 / values.len() as f64, values.len()))
}

/// The mean of `f` over the counted days of `rows`; none when no day counts.
fn mean(rows: &[UsageDay], f: impl Fn(&UsageDay) -> Option<i64>) -> Option<f64> {
    mean_with_n(rows, f).map(|(m, _)| m)
}

fn total(rows: &[UsageDay], f: impl Fn(&UsageDay) -> i64) -> i64 {
    rows.iter().filter(|r| !r.excluded).map(f).sum()
}

fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 { values[mid] } else { 0.5 * (values[mid - 1] + values[mid]) }
}

/// Takes out the counts [`Corrections`] names and marks the days it sets aside.
fn correct(rows: &mut [UsageDay], corrections: &Corrections) {
    for row in rows {
        for (client, since, _) in corrections.released {
            if row.day.as_str() >= *since {
                continue;
            }
            let all = row.dimensions.remove(&format!("client:{client}")).unwrap_or(0);
            let new = row.dimensions.remove(&format!("new-client:{client}")).unwrap_or(0).min(all);
            row.users = (row.users - all).max(0);
            for (scope, n) in [("visit:first", new), ("visit:returning", all - new)] {
                if let Some(v) = row.dimensions.get_mut(scope) {
                    *v = (*v - n).max(0);
                }
            }
        }
        if let Some((_, why)) = corrections.test_days.iter().find(|(day, _)| *day == row.day) {
            row.excluded = true;
            row.note = why.to_string();
        }
    }
}

/// A scale's top and step for counts up to `max`: at most four round steps.
fn scale(max: i64) -> (i64, i64) {
    let mut unit = 1;
    loop {
        for step in [unit, 2 * unit, 5 * unit] {
            if step * 4 >= max {
                return ((max.max(1) + step - 1) / step * step, step);
            }
        }
        unit *= 10;
    }
}

/// Escapes `<` inside embedded JSON script blocks so no string can close `<script>` or open `<!--`.
fn safe_script_json(raw: String) -> String {
    raw.replace('<', "\\u003c")
}

/// Builds a proportional woven ribbon strip using Hamilton largest-remainder rounding when
/// `total >= FEW`, or raw counts when `total < FEW`.
fn make_ribbon(title: &str, stat: String, note: String, items: &[(&str, i64, &str)]) -> Option<UsageRibbon> {
    let counts: Vec<i64> = items.iter().map(|i| i.1).collect();
    let sum: i64 = counts.iter().sum();
    if sum <= 0 {
        return None;
    }
    let pcts = hamilton_pct(&counts);
    let segments = items
        .iter()
        .enumerate()
        .map(|(i, &(label, count, tone))| UsageRibbonSeg {
            label: label.to_string(),
            share: if sum < FEW { count.to_string() } else { format!("{}%", pcts[i]) },
            width: format_float(100.0 * count as f64 / sum as f64),
            tone: tone.to_string(),
        })
        .collect();
    Some(UsageRibbon { title: title.to_string(), stat, note, segments })
}

/// Builds the report from `rows`, newest first: the window's `days`, then up to [`LOOKBACK`] older
/// days that feed only the summary. Days before `since`, the first recorded day, predate
/// collection: they are dropped rather than counted as quiet days, and today always remains.
pub fn usage_data(
    mut rows: Vec<UsageDay>,
    days: i64,
    since: Option<&str>,
    dimensions: &[Dimension],
    corrections: &Corrections,
) -> UsageData {
    let recorded = rows.iter().take_while(|r| since.is_some_and(|s| r.day.as_str() >= s)).count();
    rows.truncate(recorded.max(1).min(rows.len()));
    let mut d = UsageData {
        chrome: Chrome { page: "usage".into(), ..Chrome::default() },
        hours: HOURS.iter().map(|h| h.to_string()).collect(),
        ..UsageData::default()
    };
    if rows.is_empty() {
        d.headline_rest = "No visits recorded yet.".into();
        d.trend_groups = explorer_groups(&rows, dimensions, corrections.released);
        d.trend_json = safe_script_json(explorer_json(&d.trend_groups));
        d.chronicle_json = "[]".into();
        d.horologium_json = "null".into();
        return d;
    }
    correct(&mut rows, corrections);
    // A year-long window can reach into last year.
    let year = rows[0].day[..4].to_string();
    let label = |day: &str| date_label(day, &year);
    // New and returning readers are told apart from the first day either was counted.
    let told = rows.iter().rposition(|r| family(r, "visit") > 0);
    for (i, row) in rows.iter_mut().enumerate() {
        row.new_readers = told.filter(|&t| i <= t).map(|_| dim(row, "visit:first"));
        row.label = label(&row.day);
        if let Some(t) = Date::parse(&row.day) {
            row.weekday = WEEKDAYS[t.weekday().number() as usize].to_string();
            row.week_start = t.weekday().number() == 1;
        }
    }
    if let Some(today_date) = Date::parse(&rows[0].day) {
        d.today_long_date = presentation::long_date(today_date);
    }
    d.today_feast = rows[0].liturgy.feast.clone();

    let all = rows;
    let window = &all[..all.len().min(days.max(1) as usize)];
    d.recorded_days = window.len() as i64;
    d.last_date = label(&window[0].day);
    d.first_date = label(&window[window.len() - 1].day);
    d.tabs = tabs(days, since, &all[0].day, &year);

    d.trend_groups = explorer_groups(window, dimensions, corrections.released);
    d.trend_json = safe_script_json(explorer_json(&d.trend_groups));

    summary(&mut d, &all);
    periods(&mut d, &all, &year);
    chart(&mut d, &all, window, corrections.released);
    d.rhythm = liturgical_rhythm(&all, window, &d.chart);
    d.clients = clients(&all, window, corrections.released, &year);
    breakdowns(&mut d, &all, window, &year);
    habits(&mut d, &all, window);
    build_horologium(&mut d, window);
    build_pastoral_and_platforms(&mut d, window);
    (d.builds_day, d.builds) = builds(&all, &year);
    build_release_summary(&mut d, window);

    for (day, why) in corrections.test_days {
        if window.iter().any(|r| r.day == *day) {
            d.corrections.push(format!("{}: {why}. The day is shown, but left out of every average, share and scale.", label(day)));
        }
    }
    for (client, day, why) in corrections.released {
        if window.iter().any(|r| r.day.as_str() < *day) {
            let name = CLIENT_NAMES.iter().find(|(key, ..)| key == client).map_or(*client, |c| c.1);
            d.corrections.push(format!(
                "{name} before {}: {why}. Those installs are left out of the reader counts; the hours and settings they reported stay in, as they cannot be told from readers’.",
                label(day)
            ));
        }
    }

    let mut table = enrich_table_rows(window);
    d.more_rows = table.split_off(table.len().min(TABLE_ROWS));
    d.rows = table;
    d.chronicle_json = safe_script_json(chronicle_json(&d.chart));
    d.horologium_json = safe_script_json(horologium_json(&d.horologium, d.has_keeping));
    d
}

/// Fills inlaid readers bar widths, row-relative hour heat tints, peak hours, and properly
/// reversed octave rail continuity for the newest-first daily table.
fn enrich_table_rows(window: &[UsageDay]) -> Vec<UsageDay> {
    let max_readers = window.iter().filter(|r| !r.excluded).map(|r| r.users).max().unwrap_or(0).max(1);
    let mut out = window.to_vec();
    for (idx, row) in out.iter_mut().enumerate() {
        row.readers_pct =
            if row.excluded { 0 } else { ((100.0 * row.users as f64 / max_readers as f64).round() as i64).clamp(0, 100) as u8 };
        let peak_val = if row.excluded || idx == 0 { 0 } else { row.hours.iter().copied().max().unwrap_or(0) };
        row.peak_hour = if peak_val > 0 { row.hours.iter().position(|&v| v == peak_val) } else { None };
        for (h, &v) in row.hours.iter().enumerate() {
            let share = if row.excluded || row.users <= 0 { 0.0 } else { ((v as f64 / row.users as f64) / 0.50).clamp(0.0, 1.0) };
            row.hour_heat[h] = (share * 100.0).round() as u8;
        }
        // Day-by-day is newest first: visual upward continuity connects to the chronologically
        // *later* day (`bound_next`), suppressed on row 0 (Today), across the `TABLE_ROWS` table
        // split, and whenever either day lacks a liturgical rail color.
        let has_color = !row.liturgy.rail_color.is_empty();
        row.rail_up = has_color && idx > 0 && idx != TABLE_ROWS && !window[idx - 1].liturgy.rail_color.is_empty() && row.liturgy.bound_next;
        row.rail_down = has_color
            && idx + 1 < window.len()
            && idx + 1 != TABLE_ROWS
            && !window[idx + 1].liturgy.rail_color.is_empty()
            && row.liturgy.bound_prev;
    }
    out
}

/// The window tabs: each window the record fills, then one for the whole record.
fn tabs(days: i64, since: Option<&str>, today: &str, year: &str) -> Vec<UsageTab> {
    let recorded = match (since.and_then(Date::parse), Date::parse(today)) {
        (Some(first), Some(today)) => i64::from(today.days_since(first)) + 1,
        _ => 0,
    };
    let whole = WINDOWS.iter().copied().find(|&n| n >= recorded);
    WINDOWS
        .iter()
        .filter(|&&n| n < recorded || Some(n) == whole)
        .map(|&n| UsageTab {
            days: n,
            label: match since {
                Some(first) if Some(n) == whole => format!("Since {}", date_label(first, year)),
                _ => format!("{n} days"),
            },
            current: n == days || (Some(n) == whole && days > n),
        })
        .collect()
}

/// The sentence and the four figures: the last seven completed days against the weeks before.
fn summary(d: &mut UsageData, all: &[UsageDay]) {
    let completed = &all[1..];
    let week = &completed[..completed.len().min(7)];
    let before = completed.get(7..14);
    let users = |r: &UsageDay| Some(r.users);
    let returning = |r: &UsageDay| r.new_readers.map(|_| dim(r, "visit:returning"));
    let today_sub = if !all[0].liturgy.feast.is_empty() && all[0].liturgy.feast != "Feria" {
        format!("{} · in progress", all[0].liturgy.feast)
    } else {
        "In progress".into()
    };
    let today = UsageTile {
        label: "Today so far".into(),
        value: all[0].users.to_string(),
        note: {
            let mut parts = Vec::new();
            if let Some(y) = all.get(1).filter(|r| !r.excluded) {
                parts.push(format!("Yesterday {}", y.users));
            }
            if let (Some(w), Some(t)) = (all.get(7).filter(|r| !r.excluded), Date::parse(&all[0].day)) {
                parts.push(format!("last {} {}", WEEKDAY_NAMES[t.weekday().number() as usize], w.users));
            }
            parts.join(" · ")
        },
        sub_note: today_sub,
        is_today: true,
        bars: Vec::new(),
    };
    let Some((now, n_now)) = mean_with_n(week, users) else {
        d.headline_rest = "No completed days yet.".into();
        d.tiles = vec![today];
        return;
    };
    d.headline_figure = format!("{} readers a day", whole(now));
    d.headline_rest = match before.and_then(|b| mean_with_n(b, users)) {
        _ if week.len() < 7 => format!(" over {} completed day{}.", week.len(), if week.len() == 1 { "" } else { "s" }),
        None => " over the last 7 days.".into(),
        Some((b, n_b)) => match significant_change(now, n_now, b, n_b) {
            Some("up") => format!(" over the last 7 days, up from {} the 7 before.", whole(b)),
            Some("down") => format!(" over the last 7 days, down from {} the 7 before.", whole(b)),
            _ => format!(" over the last 7 days, about level with the 7 before ({}).", whole(b)),
        },
    };
    // Up to four weeks, oldest first, for the first figure's small bars.
    let weeks: Vec<f64> = (0..4).rev().filter_map(|k| completed.get(7 * k..7 * k + 7).and_then(|w| mean(w, users))).collect();
    let peak = weeks.iter().copied().fold(1.0, f64::max);
    let mut first = UsageTile { label: "A day, last 7 days".into(), value: whole(now), ..UsageTile::default() };
    if week.len() < 7 {
        first.label = "A day".into();
        first.note = format!("Over {} completed day{}", week.len(), if week.len() == 1 { "" } else { "s" });
    } else if weeks.len() > 1 {
        first.note = format!("{} weeks: {}", weeks.len(), weeks.iter().map(|&w| whole(w)).collect::<Vec<_>>().join(" · "));
        first.bars = weeks.iter().map(|w| format_float((100.0 * w / peak).round())).collect();
    }
    let mut tiles = vec![first];
    let told = week.iter().all(|r| r.new_readers.is_some()) && week.len() == 7;
    let before_told = before.filter(|b| b.iter().all(|r| r.new_readers.is_some()));
    if told {
        let new_tot = total(week, |r| r.new_readers.unwrap_or(0));
        let (new_avg, _) = mean_with_n(week, |r| r.new_readers).unwrap_or((0.0, 0));
        let (back, n_back) = mean_with_n(week, returning).unwrap_or((0.0, 0));
        let back_before = before_told.and_then(|b| mean_with_n(b, returning));
        let new_before_tot = before_told.map(|b| total(b, |r| r.new_readers.unwrap_or(0)));
        let new_before_avg = before_told.and_then(|b| mean_with_n(b, |r| r.new_readers));
        let ret_share = percent(total(week, |r| dim(r, "visit:returning")), total(week, |r| r.users));
        tiles.push(UsageTile {
            label: "Returning, a day".into(),
            value: whole(back),
            note: back_before.map_or_else(|| "Counted before that day".into(), |(b, _)| format!("{} the 7 days before", whole(b))),
            sub_note: format!("{ret_share} of daily visits"),
            ..UsageTile::default()
        });
        tiles.push(UsageTile {
            label: "New, a day".into(),
            value: whole(new_avg),
            note: format!("{new_tot} in 7 days"),
            sub_note: new_before_tot.map_or_else(|| "First counted in the week".into(), |b| format!("{b} the 7 days before")),
            ..UsageTile::default()
        });
        // Compose the quiet returning/new diagnostic line when both weeks have a split.
        if let (Some((bb, n_bb)), Some((nb, n_nb))) = (back_before, new_before_avg) {
            let ret_dir = significant_change(back, n_back, bb, n_bb);
            let new_dir = significant_change(new_avg, n_now, nb, n_nb);
            let ret_clause = match ret_dir {
                Some("up") => format!("Returning readers rose ({} vs. {}/day)", whole(back), whole(bb)),
                Some("down") => format!("Returning readers eased ({} vs. {}/day)", whole(back), whole(bb)),
                _ => format!("Returning readers held steady ({} vs. {}/day)", whole(back), whole(bb)),
            };
            let new_clause = match new_dir {
                Some("up") => format!("while new arrivals grew ({} vs. {}/day).", whole(new_avg), whole(nb)),
                Some("down") => format!("while new arrivals cooled ({} vs. {}/day).", whole(new_avg), whole(nb)),
                _ => format!("while new arrivals held level ({} vs. {}/day).", whole(new_avg), whole(nb)),
            };
            d.headline_sub = format!("{ret_clause} {new_clause}");
        }
    }
    tiles.push(today);
    d.tiles = tiles;
}

/// Readers in a calendar week and month: the sum of each day's `week:first`, and `month:first`.
/// The last completed period leads once every day of it was reported; until then, the period
/// in progress.
fn periods(d: &mut UsageData, all: &[UsageDay], year: &str) {
    let Some(today) = Date::parse(&all[0].day) else { return };
    let reported = |r: &&UsageDay, key: &str| family(r, key) > 0;
    let mut partial = false;
    let mut withheld: Vec<(String, String, (i64, i64))> = Vec::new();
    for (key, noun, this_start, last_start) in [
        ("week", "week", week_start(today), week_start(today).add_days(-7)),
        ("month", "month", Date::new(today.year(), today.month() as i32, 1), {
            let end = Date::new(today.year(), today.month() as i32, 1).add_days(-1);
            Date::new(end.year(), end.month() as i32, 1)
        }),
    ] {
        let first = format!("{key}:first");
        let again = format!("{key}:again");
        let span = |from: Date, to: Date| -> Vec<&UsageDay> {
            all.iter().filter(|r| Date::parse(&r.day).is_some_and(|t| t.days_since(from) >= 0 && to.days_since(t) > 0)).collect()
        };
        // Newest first: the period in progress runs from its first reported day.
        let mut this = span(this_start, today.add_days(1));
        this.truncate(this.iter().rposition(|r| reported(r, key)).map_or(0, |i| i + 1));
        // A day with no reader had nothing to report: the period is whole without it.
        let began_reading = all.iter().filter(|r| r.users > 0).filter_map(|r| Date::parse(&r.day)).rfind(|t| t.days_since(this_start) >= 0);
        let last = span(last_start, this_start);
        let last_whole = last.len() as i32 == this_start.days_since(last_start) && last.iter().all(|r| reported(r, key) || r.users == 0);
        let sum = |rows: &[&UsageDay]| rows.iter().map(|r| dim(r, &first)).sum::<i64>();
        let avg_days_note = |rows: &[&UsageDay]| -> Option<String> {
            if key != "week" {
                return None;
            }
            let uniq: i64 = rows.iter().map(|r| dim(r, &first)).sum();
            let visits: i64 = rows.iter().map(|r| dim(r, &first) + dim(r, &again)).sum();
            (uniq >= FEW && visits >= uniq).then(|| format!("~{:.1} of {} days each", visits as f64 / uniq as f64, rows.len().min(7)))
        };
        let range = |rows: &[&UsageDay]| match (rows.last(), rows.first()) {
            (Some(a), Some(b)) if a.day != b.day => format!("{} – {}", date_label(&a.day, year), date_label(&b.day, year)),
            (Some(a), _) => date_label(&a.day, year),
            _ => String::new(),
        };
        // The counted days' readers whose client said either word, and all of them.
        let said = |rows: &[&UsageDay]| rows.iter().fold((0, 0), |(said, of), r| (said + family(r, key).min(r.users), of + r.users));
        let coverage = |rows: &[&UsageDay]| {
            let (said, of) = said(rows);
            (of > 0 && said * 20 < of * 19).then(|| format!("{} of its readers reporting", percent(said, of)))
        };
        let enough = |rows: &[&UsageDay]| {
            let (said, of) = said(rows);
            of == 0 || said * 10 >= of * REPORTING
        };
        if !this.is_empty() && !enough(&this) {
            withheld.push((format!("this {noun}"), format!("Different readers, this {noun}"), said(&this)));
        }
        let so_far = (!this.is_empty() && enough(&this)).then(|| sum(&this));
        let (mut tile, counted): (UsageTile, Option<String>) = if last_whole && last.iter().any(|r| reported(r, key)) && enough(&last) {
            let tile = UsageTile {
                label: format!("Different readers, last {noun}"),
                value: sum(&last).to_string(),
                note: [Some(range(&last)), avg_days_note(&last), coverage(&last), so_far.map(|n| format!("this {noun} so far {n}"))]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · "),
                ..UsageTile::default()
            };
            partial |= coverage(&last).is_some();
            (tile, None)
        } else if let (Some(n), Some(began)) = (so_far, this.last()) {
            // A period whose first days went unreported is counted from the day reports began.
            let whole = Date::parse(&began.day) == Some(this_start) || Date::parse(&began.day) == began_reading;
            let mut note = if whole { range(&this) } else { format!("Not the whole {noun}: {}", range(&this)) };
            if let Some(avg) = avg_days_note(&this) {
                note.push_str(&format!(" · {avg}"));
            }
            let tile = UsageTile {
                label: if whole {
                    format!("Different readers, this {noun} so far")
                } else {
                    format!("Different readers since {}", date_label(&began.day, year))
                },
                value: n.to_string(),
                note,
                ..UsageTile::default()
            };
            (tile, coverage(&this))
        } else {
            // A last period too few reported, with nothing of this one to show in its place.
            if last_whole && last.iter().any(|r| reported(r, key)) && !withheld.iter().any(|(n, ..)| n.ends_with(noun)) {
                withheld.push((format!("last {noun}"), format!("Different readers, last {noun}"), said(&last)));
            }
            continue;
        };
        if let Some(c) = counted {
            tile.note.push_str(&format!(" · {c}"));
            partial = true;
        }
        d.period_tiles.push(tile);
    }
    if partial {
        d.period_partial_note =
            "A figure with a share beside it counts only the readers whose browser or app reports it, so it runs low.".into();
        d.period_note = d.period_partial_note.clone();
    }
    if !withheld.is_empty() {
        for (_, heading, (said, of)) in &withheld {
            let pct = if *of > 0 { 100 * said / of } else { 0 };
            d.withheld_periods.push(UsageWithheld { label: heading.clone(), pct });
        }
        let many = withheld.len() > 1;
        let names = withheld.iter().map(|(name, ..)| format!("{name}’s")).collect::<Vec<_>>().join(" and ");
        let mut shares =
            withheld.iter().map(|(_, _, (said, of))| format!("{}%", if *of > 0 { 100 * said / of } else { 0 })).collect::<Vec<_>>();
        shares.dedup();
        let note = format!(
            "{}{} {} until {}0% of {} readers have a browser or app that reports {}: {} so far.",
            names[..1].to_uppercase(),
            &names[1..],
            if many { "figures wait" } else { "figure waits" },
            REPORTING,
            if many { "their" } else { "its" },
            if many { "them" } else { "it" },
            shares.join(" and "),
        );
        d.period_note = if d.period_note.is_empty() { note } else { format!("{} {note}", d.period_note) };
    }
}

/// The daily bars, their scale, liturgical overlays, release milestones, and trailing average.
fn chart(d: &mut UsageData, all: &[UsageDay], window: &[UsageDay], released: &[(&str, &str, &str)]) {
    let peak = window.iter().filter(|r| !r.excluded).map(|r| r.users).max().unwrap_or(0);
    d.max = peak;
    d.empty = window.iter().all(|r| r.users == 0);
    let (top, step) = scale(peak);
    let n = window.len();
    let width = 720.0 / n as f64;
    let gap = width * 0.18;
    let y = |value: f64| 160.0 - 160.0 * value.min(top as f64) / top as f64;
    d.ticks = (0..=top / step)
        .map(|k| UsageTick {
            at: format_float(100.0 * (k * step) as f64 / top as f64),
            label: (k * step).to_string(),
            ..UsageTick::default()
        })
        .collect();
    d.grid_path = (0..=top / step)
        .map(|k| format!("M0 {}H720", format_float((100.0 * y((k * step) as f64)).round() / 100.0)))
        .collect::<Vec<_>>()
        .join(" ");

    // Trailing 7-day average per chronological bar index.
    let mut roll_by_bar: BTreeMap<usize, f64> = BTreeMap::new();
    let rolling: Vec<(usize, f64)> = (1..n)
        .filter_map(|i| {
            all.get(i..i + 7).and_then(|week| mean(week, |r| Some(r.users))).map(|avg| {
                let bar_idx = n - 1 - i;
                roll_by_bar.insert(bar_idx, avg);
                (bar_idx, avg)
            })
        })
        .collect();
    if rolling.len() >= 2 {
        d.rolling_path = rolling
            .iter()
            .rev()
            .enumerate()
            .map(|(k, &(x, avg))| {
                format!("{}{} {}", if k == 0 { "M" } else { "L" }, format_float((x as f64 + 0.5) * width), format_float(y(avg)))
            })
            .collect::<Vec<_>>()
            .join(" ");
    }

    let show_sunday_wash = n <= 35;
    d.has_liturgy = window.iter().any(|r| !r.liturgy.color.is_empty());

    for i in (0..n).rev() {
        let bar_idx = n - 1 - i;
        let row = &window[i];
        let height = 160.0 - y(row.users as f64);
        let new = row.new_readers.unwrap_or(0).clamp(0, row.users);
        let returning = row.new_readers.map(|_| (row.users - new).max(0));
        let mut title = format!("{}: {} reader{}", row.label, row.users, if row.users == 1 { "" } else { "s" });
        if row.new_readers.is_some() {
            title.push_str(&format!(", {new} new"));
        }
        if !row.liturgy.feast.is_empty() && row.liturgy.feast != "Feria" {
            title.push_str(&format!(" — {}", row.liturgy.feast));
        }
        if row.excluded {
            title.push_str(&format!(" ({})", row.note));
        }
        d.chart_split |= row.new_readers.is_some() && !row.excluded;
        d.chart_plain |= row.new_readers.is_none() && !row.excluded;
        d.chart_excluded |= row.excluded;

        let x_left = bar_idx as f64 * width;
        let cx = (bar_idx as f64 + 0.5) * width;
        let cx_pct = 100.0 * cx / 720.0;
        let is_sunday = row.weekday == "Sun";
        if show_sunday_wash && is_sunday {
            d.sunday_washes.push((format_float(x_left), format_float(width)));
        }

        let rank = row.liturgy.rank.as_str();
        let color = row.liturgy.color.as_str();
        let is_major_feast = !color.is_empty()
            && (rank == "1cl"
                || color == "black"
                || color == "rose"
                || (rank == "2cl" && (n <= 35 || row.liturgy.feast.contains("Advent") || row.liturgy.feast.contains("Lent"))));

        // Release milestones from `corrections.released` inside the window (when >= 20 days).
        if n >= 20 {
            for (client, since_day, _) in released {
                if row.day == *since_day {
                    let m_label = match *client {
                        "ios" => "iOS App Store".to_string(),
                        "android" => "Android release".to_string(),
                        other => format!("{other} release"),
                    };
                    let side = if cx_pct > 55.0 { "left" } else { "right" };
                    d.milestones.push(UsageMilestone {
                        label: if side == "left" { format!("{m_label} →") } else { format!("← {m_label}") },
                        x: format_float(cx),
                        x_pct: format_float(cx_pct),
                        side: side.into(),
                    });
                }
            }
        }

        d.chart.push(UsageBar {
            title,
            day: row.day.clone(),
            label: row.label.clone(),
            weekday: row.weekday.clone(),
            x: format_float(x_left + gap / 2.0),
            cx: format_float(cx),
            cx_pct: format_float(cx_pct),
            width: format_float(width - gap),
            y: format_float(160.0 - height),
            height: format_float(height),
            new_height: format_float(if row.users > 0 { height * new as f64 / row.users as f64 } else { 0.0 }),
            users: row.users,
            returning,
            new_readers: row.new_readers,
            rolling_avg: roll_by_bar.get(&bar_idx).map(|v| v.round() as i64),
            hours: row.hours,
            ordo: row.ordo,
            feast: row.liturgy.feast.clone(),
            color: row.liturgy.color.clone(),
            rank: row.liturgy.rank.clone(),
            is_sunday,
            is_major_feast,
            split: row.new_readers.is_some(),
            today: i == 0,
            excluded: row.excluded,
        });
    }

    // Default initial readout: latest completed non-excluded day, falling back to Today.
    d.default_readout_index = d.chart.iter().rposition(|b| !b.today && !b.excluded).unwrap_or(d.chart.len().saturating_sub(1));

    // Dates beneath the axis: first day, each month's first (clear of both ends), and Today.
    let at = |i: usize| 100.0 * ((n - 1 - i) as f64 + 0.5) / n as f64;
    d.dates.push(UsageTick {
        at: format_float(at(n - 1)),
        label: window[n - 1].label.clone(),
        is_sunday: window[n - 1].weekday == "Sun",
        near_end: false,
    });
    let room = |label: &str| if label.contains(',') { 1.7 * DATE_GAP } else { DATE_GAP };
    let mut last = room(&window[n - 1].label);
    for (i, row) in window.iter().enumerate().rev() {
        let half = room(&row.label) / 2.0;
        let pos = at(i);
        if row.day.ends_with("-01") && pos >= last + half && pos <= 100.0 - TODAY_GAP - half {
            d.dates.push(UsageTick {
                at: format_float(pos),
                label: row.label.clone(),
                is_sunday: row.weekday == "Sun",
                near_end: pos > 80.0,
            });
            last = pos + half;
        }
    }
    if n > 1 {
        d.dates.push(UsageTick { at: format_float(at(0)), label: "Today".into(), is_sunday: window[0].weekday == "Sun", near_end: false });
    }
}

/// Statistically guarded Liturgical Rhythm strip beneath the Chronicle chart:
/// 1) Paired week-by-week Sunday rhythm (immune to platform growth confounding).
/// 2) Detrended ±7d Notable Observances detector with Anti-Launch and ±3d crawl-aftershock guards.
fn liturgical_rhythm(all: &[UsageDay], window: &[UsageDay], bars: &[UsageBar]) -> UsageLiturgicalRhythm {
    let mut out = UsageLiturgicalRhythm::default();
    let comp: Vec<&UsageDay> = window.iter().skip(1).filter(|r| !r.excluded).collect();
    if comp.is_empty() {
        return out;
    }

    // 7-day window: dynamic compact single-line liturgical note (no hardcoded text).
    if window.len() <= 10 {
        if !window.iter().any(|r| !r.liturgy.feast.is_empty()) {
            return out;
        }
        let first_comp = comp.last().map(|r| r.label.as_str()).unwrap_or("");
        let last_comp = comp.first().map(|r| r.label.as_str()).unwrap_or("");
        let avg_u = (comp.iter().map(|r| r.users).sum::<i64>() as f64 / comp.len() as f64).round() as i64;
        let mut sentences = Vec::new();
        // Prefer a 1st-class feast over a 2nd-class feast inside the completed week.
        let feast_day = comp
            .iter()
            .find(|r| r.liturgy.rank == "1cl" && !r.liturgy.feast.is_empty())
            .or_else(|| comp.iter().find(|r| r.liturgy.rank == "2cl" && !r.liturgy.feast.is_empty()));
        if let Some(feast_day) = feast_day {
            sentences.push(format!(
                "{} ({}) drew {} readers against a {}/day weekly pace.",
                feast_day.liturgy.feast, feast_day.weekday, feast_day.users, avg_u
            ));
        } else {
            sentences.push(format!("Completed days averaged {avg_u} readers a day."));
        }
        // Check the latest completed Sunday in the last 10 days against this week's weekdays.
        let last_sun = all.iter().skip(1).take(10).find(|r| !r.excluded && r.weekday == "Sun" && r.users >= FEW);
        let wkdays: Vec<&UsageDay> = comp.iter().copied().filter(|r| r.weekday != "Sun" && r.weekday != "Sat").collect();
        if let Some(sun) = last_sun
            && wkdays.len() >= 3
        {
            let wk_users: i64 = wkdays.iter().map(|r| r.users).sum();
            if wk_users >= FEW {
                let s_mid = pct_int(sun.hours[2] + sun.hours[3] + sun.hours[4], 3 * sun.users);
                let w_mid = pct_int(wkdays.iter().map(|r| r.hours[2] + r.hours[3] + r.hours[4]).sum(), 3 * wk_users);
                let s_com = pct_int(sun.hours[6], sun.users);
                let w_com = pct_int(wkdays.iter().map(|r| r.hours[6]).sum(), wk_users);
                let sun_title = if !sun.liturgy.feast.is_empty() && sun.liturgy.feast != "Feria" {
                    format!("{} ({})", sun.liturgy.feast, sun.label)
                } else {
                    format!("Sunday ({})", sun.label)
                };
                if s_mid < w_mid && s_com > w_com {
                    sentences.push(format!(
                        "On last Sunday, {sun_title}, midday Little Hours dipped to {s_mid}% (vs. {w_mid}% weekdays) while Compline rose to {s_com}% (vs. {w_com}%)."
                    ));
                } else if s_mid < w_mid {
                    sentences.push(format!("On last Sunday, {sun_title}, midday Little Hours dipped to {s_mid}% (vs. {w_mid}% weekdays)."));
                }
            }
        }
        out.has_content = true;
        out.compact_kicker = if first_comp == last_comp {
            format!("Liturgical note · {first_comp}")
        } else {
            format!("Liturgical note · {first_comp} – {last_comp}")
        };
        out.compact_note = sentences.join(" ");
        return out;
    }

    // 1. Paired Week-by-Week Sunday Rhythm (immune to growth confounding).
    let mut by_week: BTreeMap<Date, Vec<&UsageDay>> = BTreeMap::new();
    for r in &comp {
        if let Some(dt) = Date::parse(&r.day) {
            by_week.entry(week_start(dt)).or_default().push(r);
        }
    }
    let mut total_wks = 0usize;
    let mut mid_dip_wks = 0usize;
    let mut comp_rise_wks = 0usize;
    let mut paired_sun: Vec<&UsageDay> = Vec::new();
    let mut paired_wk: Vec<&UsageDay> = Vec::new();
    for wdays in by_week.values() {
        let Some(sun) = wdays.iter().copied().find(|r| r.weekday == "Sun" && r.users > 0) else { continue };
        let wk: Vec<&UsageDay> = wdays.iter().copied().filter(|r| r.weekday != "Sun" && r.weekday != "Sat").collect();
        let wk_u: i64 = wk.iter().map(|r| r.users).sum();
        if wk.len() < 4 || wk_u <= 0 {
            continue;
        }
        total_wks += 1;
        paired_sun.push(sun);
        paired_wk.extend(wk.iter().copied());
        let sun_mid = (sun.hours[2] + sun.hours[3] + sun.hours[4]) as f64 / (3.0 * sun.users as f64);
        let wk_mid = wk.iter().map(|r| r.hours[2] + r.hours[3] + r.hours[4]).sum::<i64>() as f64 / (3.0 * wk_u as f64);
        if sun_mid < wk_mid {
            mid_dip_wks += 1;
        }
        let sun_c = sun.hours[6] as f64 / sun.users as f64;
        let wk_c = wk.iter().map(|r| r.hours[6]).sum::<i64>() as f64 / wk_u as f64;
        if sun_c > wk_c {
            comp_rise_wks += 1;
        }
    }
    if total_wks >= 2 {
        let s_u: i64 = paired_sun.iter().map(|r| r.users).sum();
        let w_u: i64 = paired_wk.iter().map(|r| r.users).sum();
        if s_u > 0 && w_u > 0 {
            let s_mid = pct_int(paired_sun.iter().map(|r| r.hours[2] + r.hours[3] + r.hours[4]).sum(), 3 * s_u);
            let w_mid = pct_int(paired_wk.iter().map(|r| r.hours[2] + r.hours[3] + r.hours[4]).sum(), 3 * w_u);
            let s_com = pct_int(paired_sun.iter().map(|r| r.hours[6]).sum(), s_u);
            let w_com = pct_int(paired_wk.iter().map(|r| r.hours[6]).sum(), w_u);
            let mid_phrase = if mid_dip_wks * 2 > total_wks && s_mid < w_mid {
                format!("Midday Little Hours (T · S · N) dipped on {mid_dip_wks} of {total_wks} Sundays ({s_mid}% vs. {w_mid}% weekdays)")
            } else {
                format!("Midday Little Hours averaged {s_mid}% on Sundays vs. {w_mid}% on weekdays")
            };
            let com_phrase = if comp_rise_wks * 2 > total_wks && s_com > w_com {
                format!("while Compline rose on {comp_rise_wks} of {total_wks} Sundays ({s_com}% vs. {w_com}%).")
            } else {
                format!("and Compline averaged {s_com}% on Sundays vs. {w_com}% on weekdays.")
            };
            out.sunday_kicker = format!("Sunday rhythm ({total_wks} completed weeks)");
            out.sunday_copy = format!("{mid_phrase}, {com_phrase}");
        }
    }

    // 2. Detrended ±7d Notable Observances Detector (only when liturgical data is present).
    if window.iter().any(|r| !r.liturgy.color.is_empty()) {
        // Chronological array of `all` for symmetric ±7d local baselines.
        let chrono: Vec<&UsageDay> = all.iter().rev().collect();
        let chrono_idx: BTreeMap<&str, usize> = chrono.iter().enumerate().map(|(i, r)| (r.day.as_str(), i)).collect();
        let mut hits: Vec<(f64, UsageObservance)> = Vec::new();

        for (bar_idx, bar) in bars.iter().enumerate() {
            if bar.today || bar.excluded || bar.color.is_empty() {
                continue;
            }
            if bar.feast == "Feria" && bar.color == "green" {
                continue;
            }
            let is_major =
                matches!(bar.rank.as_str(), "1cl" | "2cl" | "gd") || bar.color == "black" || bar.color == "rose" || bar.is_sunday;
            let eligible = if is_major { bar.users >= 25 } else { bar.rank == "d" && bar.users >= 60 };
            if !eligible {
                continue;
            }
            let Some(&gi) = chrono_idx.get(bar.day.as_str()) else { continue };
            let r_day = chrono[gi];
            // Reject days within ±3d of an excluded crawl/launch day.
            let lo3 = gi.saturating_sub(3);
            let hi3 = (gi + 3).min(chrono.len() - 1);
            if chrono[lo3..=hi3].iter().any(|x| x.excluded) {
                continue;
            }
            let lo7 = gi.saturating_sub(7);
            let hi7 = (gi + 7).min(chrono.len() - 1);
            let base: Vec<&UsageDay> = (lo7..=hi7)
                .filter(|&j| j != gi)
                .map(|j| chrono[j])
                .filter(|b| b.day != all[0].day && !b.excluded && b.liturgy.rank != "1cl" && b.liturgy.color != "black")
                .collect();
            if base.len() < 8 {
                continue;
            }
            let base_med_u = median(base.iter().map(|b| b.users as f64).collect());
            if base_med_u < 20.0 {
                continue;
            }
            let hours_sum: i64 = r_day.hours.iter().sum();
            let depth = hours_sum as f64 / r_day.users as f64;
            let base_med_d = median(base.iter().map(|b| b.hours.iter().sum::<i64>() as f64 / b.users.max(1) as f64).collect());

            let day_has_split = r_day.new_readers.is_some();
            let split_base: Vec<&UsageDay> = base.iter().copied().filter(|b| b.new_readers.is_some()).collect();
            let has_split = day_has_split && split_base.len() >= 4;
            let ret = r_day.new_readers.map(|n| (r_day.users - n).max(0));
            let base_med_ret = if has_split {
                median(split_base.iter().map(|b| (b.users - b.new_readers.unwrap_or(0)).max(0) as f64).collect())
            } else {
                base_med_u
            };
            let new_share = r_day.new_readers.map_or(0.0, |n| n as f64 / r_day.users as f64);
            let base_med_new_share = if has_split {
                median(split_base.iter().map(|b| b.new_readers.unwrap_or(0) as f64 / b.users.max(1) as f64).collect())
            } else {
                0.35
            };
            let base_med_ordo = median(base.iter().map(|b| b.ordo as f64).collect());
            let base_med_ordo_rate = median(base.iter().map(|b| b.ordo as f64 / b.users.max(1) as f64).collect());

            let depth_lift = depth / base_med_d.max(0.01);
            let reach_lift = r_day.users as f64 / base_med_u.max(1.0);
            let ret_lift = if has_split { ret.unwrap_or(0) as f64 / base_med_ret.max(1.0) } else { 1.0 };
            let ordo_lift = if base_med_ordo > 0.0 { r_day.ordo as f64 / base_med_ordo } else { 0.0 };
            let ordo_rate_lift = if base_med_ordo_rate > 0.0 { (r_day.ordo as f64 / r_day.users as f64) / base_med_ordo_rate } else { 0.0 };

            // Anti-launch guard: reject days overwhelmed by first-time arrivals.
            let launch_surge = day_has_split && new_share > base_med_new_share + 0.15;
            let reach_z = (r_day.users as f64 - base_med_u) / (r_day.users as f64 + base_med_u).sqrt();

            let sig1 = !launch_surge && base_med_d >= 0.1 && depth_lift >= 1.35 && hours_sum >= 60 && ret_lift >= 0.95;
            let sig2 = has_split
                && !launch_surge
                && reach_lift >= 1.15
                && reach_z >= MIN_Z_SCORE
                && (r_day.users as f64 - base_med_u) >= 8.0
                && ret_lift >= 1.12;
            let sig3 = !launch_surge
                && r_day.ordo >= 20
                && r_day.users >= 50
                && ordo_lift >= 1.40
                && ordo_rate_lift >= 1.30
                && (matches!(bar.rank.as_str(), "1cl" | "2cl") || bar.is_sunday);

            if sig1 || sig2 || sig3 {
                let mut parts = Vec::new();
                let weight = (r_day.users.max(10) as f64).log10();
                let mut score = 0.0;
                if sig1 {
                    parts.push(format!(
                        "{depth:.2} hrs/reader (+{}% depth vs. {base_med_d:.2} pace)",
                        ((depth_lift - 1.0) * 100.0).round() as i64
                    ));
                    score += weight * (depth_lift - 1.0) * 2.2;
                }
                if sig2 {
                    parts.push(format!(
                        "{} readers (+{}%, {} returning)",
                        r_day.users,
                        ((reach_lift - 1.0) * 100.0).round() as i64,
                        ret.unwrap_or(0)
                    ));
                    score += weight * (reach_lift - 1.0) * 2.0;
                }
                if sig3 {
                    if !sig2 && reach_lift >= 1.12 {
                        parts.push(format!("{} readers (+{}%)", r_day.users, ((reach_lift - 1.0) * 100.0).round() as i64));
                    }
                    parts.push(format!(
                        "Ordo +{}% ({} vs. {} pace)",
                        ((ordo_lift - 1.0) * 100.0).round() as i64,
                        r_day.ordo,
                        base_med_ordo.round() as i64
                    ));
                    score += weight * (ordo_lift - 1.0) * 1.4;
                }
                let short_feast = if bar.feast.contains("All Souls") { "All Souls’ Day".to_string() } else { bar.feast.clone() };
                hits.push((
                    score,
                    UsageObservance {
                        day: bar.day.clone(),
                        label: bar.label.clone(),
                        feast: short_feast,
                        color: bar.color.clone(),
                        detail: parts.join(" · "),
                        bar_index: bar_idx,
                    },
                ));
            }
        }

        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        let cap = if window.len() <= 35 { 2 } else { 3 };
        out.observances = hits.into_iter().take(cap).map(|(_, o)| o).collect();
    }

    out.has_content = !out.sunday_copy.is_empty() || !out.observances.is_empty();
    out
}

/// The clients as the report names them: stored value, name, and canonical pigment tone.
/// Kept in `DIMENSIONS` order (`browser`, `pwa`, `android`, `ios`) for tests and Explorer parity,
/// while sharing one faithful pigment per platform across the whole page.
const CLIENT_NAMES: [(&str, &str, &str); 4] = [
    ("browser", "Browser tab", "ink-4"),
    ("pwa", "Home-screen web app", "ink-2"),
    ("android", "Android app", "ink-3"),
    ("ios", "iOS app", "ink-1"),
];

/// Each client's readers a day over the last seven completed days, against the seven before,
/// plus active-day period averages. A client released partway through is averaged over the days
/// since its release, never diluted by zeros before launch.
fn clients(all: &[UsageDay], window: &[UsageDay], released: &[(&str, &str, &str)], year: &str) -> Vec<UsageClient> {
    let completed = &all[1..];
    let week = &completed[..completed.len().min(7)];
    let before = completed.get(7..14);
    let win_comp = &window[1.min(window.len())..];
    let reported = |rows: &[UsageDay]| rows.iter().any(|r| family(r, "client") > 0);
    if week.len() < 7 || !reported(week) {
        return Vec::new();
    }
    let before = before.filter(|b| reported(b));
    let period_client_total: i64 = CLIENT_NAMES.iter().map(|(k, ..)| total(win_comp, |r| dim(r, &format!("client:{k}")))).sum();
    let period_new_total: i64 = CLIENT_NAMES.iter().map(|(k, ..)| total(win_comp, |r| dim(r, &format!("new-client:{k}")))).sum();

    let rows: Vec<_> = CLIENT_NAMES
        .iter()
        .map(|&(key, name, tone)| {
            let since = released.iter().find(|(client, ..)| client == &key).map_or("", |c| c.1);
            let count = |r: &UsageDay| (r.day.as_str() >= since).then(|| dim(r, &format!("client:{key}")));
            let display_name = if !since.is_empty() && week.iter().any(|r| r.day.as_str() < since) {
                format!("{name}, since {}", date_label(since, year))
            } else {
                name.to_string()
            };
            let since_note = if !since.is_empty() && !display_name.contains(", since ") && win_comp.iter().any(|r| r.day.as_str() < since) {
                format!("since {}", date_label(since, year))
            } else {
                String::new()
            };
            let (now, n_now) = mean_with_n(week, count).unwrap_or((0.0, 0));
            let bef = before.and_then(|b| mean_with_n(b, count));
            let period_sum = total(win_comp, |r| dim(r, &format!("client:{key}")));
            let period_avg = mean(win_comp, count).unwrap_or(0.0);
            let period_new = total(win_comp, |r| dim(r, &format!("new-client:{key}")));
            let week_new = total(week, |r| dim(r, &format!("new-client:{key}")));
            (key, display_name, since_note, tone, now, n_now, bef, week_new, period_sum, period_avg, period_new)
        })
        .collect();

    let peak = rows.iter().map(|r| r.4.max(r.6.map_or(0.0, |b| b.0))).fold(0.0, f64::max).max(1.0);
    let new_pcts = hamilton_pct(&rows.iter().map(|r| r.10).collect::<Vec<_>>());
    let share_pcts = hamilton_pct(&rows.iter().map(|r| r.8).collect::<Vec<_>>());

    rows.into_iter()
        .enumerate()
        .map(|(idx, (key, name, since_note, tone, now, n_now, bef, new, period_sum, period_avg, period_new))| {
            let direction = bef.and_then(|(b, n_b)| significant_change(now, n_now, b, n_b)).unwrap_or("").to_string();
            UsageClient {
                key: key.to_string(),
                name,
                since_note,
                tone: tone.to_string(),
                period_avg: whole(period_avg),
                period_share: if period_client_total >= FEW {
                    format!("{}%", share_pcts[idx])
                } else {
                    small_share(period_sum, period_client_total)
                },
                period_width: if period_client_total >= FEW { share_pcts[idx].to_string() } else { String::new() },
                now: whole(now),
                before: bef.map_or(String::new(), |(b, _)| whole(b)),
                direction,
                width: format_float((100.0 * now / peak).round()),
                mark: bef.map_or(String::new(), |(b, _)| format_float((100.0 * b / peak).round())),
                new,
                of_new: if period_new_total >= FEW {
                    format!("{}%", new_pcts[idx])
                } else if period_new_total > 0 {
                    small_share(period_new, period_new_total)
                } else {
                    "—".into()
                },
            }
        })
        .collect()
}

/// Each native app's builds in readers' hands, selected by **fleet relevance** rather than raw
/// recency so rapid Closed-testing Android uploads never crowd out production releases:
///
/// - Anchored on the latest completed non-excluded day `day` with native app readers, using a
///   fixed `FLEET_LOOKBACK` (60 days) so the build table is invariant across `7d/30d/90d/365d` tabs.
/// - Dead historical builds with 0 readers on `day` (and not newer than `max_active`) are omitted.
/// - A build enters the main fleet table once it has carried >= 10% (`FLEET_TENTHS`) AND >= 3
///   readers (`FLEET_MIN_READERS`) on any non-excluded completed day in the last 60 days.
/// - Newer builds strictly above the newest fleet build (plus today-only uploads) are grouped
///   cleanly into `testing` (shown as one collapsible band above the main table).
/// - Guarantees exact integer conservation:
///   `testing + fleet + between + earlier + older == of` AND `on_or_after(oldest) + earlier + older == of`.
fn builds(all: &[UsageDay], year: &str) -> (String, Vec<UsageBuilds>) {
    let counts = |row: &UsageDay, client: &str| -> Vec<(u32, i64)> {
        row.dimensions
            .iter()
            .filter_map(|(k, &n)| presentation::usage::build_of(k).filter(|(c, _)| *c == client).map(|(_, b)| (b, n)))
            .collect()
    };
    let exact_on =
        |row: &UsageDay, client: &str, build: u32| -> i64 { row.dimensions.get(&format!("build:{client}:{build}")).copied().unwrap_or(0) };
    let readers = |row: &UsageDay, client: &str| dim(row, &format!("client:{client}")).max(counts(row, client).iter().map(|c| c.1).sum());
    // The newest completed day in the last week that counts and had a native app reader.
    let day = all.iter().skip(1).take(7).find(|r| !r.excluded && ["android", "ios"].iter().any(|c| readers(r, c) > 0));

    let apps = [("android", "Android app", "Android"), ("ios", "iOS app", "iOS")]
        .iter()
        .filter_map(|&(client, name, short_name)| {
            let app_readers = |row: &UsageDay| readers(row, client);
            let on_or_after = |row: &UsageDay, build: u32| counts(row, client).iter().filter(|c| c.0 >= build).map(|c| c.1).sum::<i64>();
            let of = day.map_or(0, app_readers);
            let share = |part: i64| if of > 0 { small_share(part, of) } else { String::new() };

            // Active builds on `day` (strictly > 0), newest first.
            let mut active: Vec<(u32, i64)> = day.map(|r| counts(r, client).into_iter().filter(|c| c.1 > 0).collect()).unwrap_or_default();
            active.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
            let max_active = active.first().map(|c| c.0);

            // Today-only uploads strictly newer than anything active on `day`.
            let mut today_only: Vec<u32> =
                counts(&all[0], client).into_iter().filter(|&(b, n)| n > 0 && max_active.is_none_or(|m| b > m)).map(|(b, _)| b).collect();
            today_only.sort_unstable_by_key(|&b| std::cmp::Reverse(b));
            today_only.dedup();

            if active.is_empty() && today_only.is_empty() {
                return None;
            }

            // Fleet qualification across fixed 60-day lookback (exact per-build share >= 10% and >= 3).
            let is_fleet = |build: u32| -> bool {
                all.iter().skip(1).take(FLEET_LOOKBACK).any(|r| {
                    if r.excluded {
                        return false;
                    }
                    let r_of = app_readers(r);
                    let c = exact_on(r, client, build);
                    r_of > 0 && c >= FLEET_MIN_READERS && 10 * c >= r_of * FLEET_TENTHS
                })
            };

            let (testing_ids, fleet_ids): (Vec<u32>, Vec<u32>) = if active.is_empty() {
                // First day ever: only today_only exists, show directly so main table is non-empty.
                (Vec::new(), today_only.iter().copied().take(BUILD_ROWS).collect())
            } else if let Some(lead_idx) = active.iter().position(|&(b, _)| is_fleet(b)) {
                let mut t_ids = today_only.clone();
                t_ids.extend(active[..lead_idx].iter().map(|c| c.0));
                let f_ids = active[lead_idx..].iter().filter(|&&(b, _)| is_fleet(b)).map(|c| c.0).take(BUILD_ROWS).collect();
                (t_ids, f_ids)
            } else {
                // Small / fragmented fleet fallback: no build reached 10% && >= 3 yet.
                (today_only.clone(), active.iter().map(|c| c.0).take(BUILD_ROWS).collect())
            };

            let make_build_row = |build: u32, with_pace: bool| -> UsageBuild {
                let is_today_only = today_only.contains(&build);
                let first = all
                    .iter()
                    .rposition(|r| !r.excluded && exact_on(r, client, build) > 0)
                    .or_else(|| all.iter().rposition(|r| exact_on(r, client, build) > 0))
                    .unwrap_or(0);
                let edge = first + 1 == all.len();
                let reached = |tenths: i64| -> String {
                    if !with_pace || edge || is_today_only {
                        return String::new();
                    }
                    (1..=first)
                        .rev()
                        .find(|&i| {
                            let r = &all[i];
                            !r.excluded && app_readers(r) > 0 && 10 * on_or_after(r, build) >= tenths * app_readers(r)
                        })
                        .map_or(String::new(), |i| match first - i {
                            0 => "Same day".into(),
                            1 => "1 day".into(),
                            n => format!("{n} days"),
                        })
                };
                let ex = day.map_or(0, |r| exact_on(r, client, build));
                let cum = day.map_or(0, |r| on_or_after(r, build));
                UsageBuild {
                    build,
                    first: if edge { format!("by {}", date_label(&all[first].day, year)) } else { date_label(&all[first].day, year) },
                    today_only: is_today_only,
                    exact: share(ex),
                    now: share(cum),
                    half: reached(5),
                    most: reached(9),
                }
            };

            let testing: Vec<UsageBuild> = testing_ids.iter().map(|&b| make_build_row(b, false)).collect();
            let fleet: Vec<UsageBuild> = fleet_ids.iter().map(|&b| make_build_row(b, true)).collect();

            let lead_b = fleet_ids.first().copied().unwrap_or(0);
            let oldest_b = fleet_ids.last().copied().unwrap_or(0);

            let testing_readers: i64 = active.iter().filter(|&&(b, _)| b > lead_b).map(|c| c.1).sum();
            let between_items: Vec<(u32, i64)> =
                active.iter().copied().filter(|&(b, _)| b < lead_b && b > oldest_b && !fleet_ids.contains(&b)).collect();
            let between_readers: i64 = between_items.iter().map(|c| c.1).sum();
            let earlier_items: Vec<(u32, i64)> = active.iter().copied().filter(|&(b, _)| b < oldest_b).collect();
            let earlier_readers: i64 = earlier_items.iter().map(|c| c.1).sum();
            let reporting: i64 = active.iter().map(|c| c.1).sum();
            let older_readers = (of - reporting).max(0);

            let testing_share = if testing_readers > 0 { share(testing_readers) } else { String::new() };
            let testing_summary = if testing.is_empty() {
                String::new()
            } else {
                let newest_t = testing[0].build;
                let oldest_t = testing[testing.len() - 1].build;
                let head = if testing.len() == 1 {
                    format!("#{newest_t}")
                } else {
                    format!("{} builds (#{oldest_t}–#{newest_t})", testing.len())
                };
                if testing_readers > 0 {
                    if testing.len() == 1 { format!("{head} · {testing_share}") } else { format!("{head} · {testing_share} combined") }
                } else {
                    format!("{head} · seen today")
                }
            };

            // Collapsed drawer summary KPI: lead fleet build + majority milestone if lead < 50% + testing count.
            let summary = if of == 0 {
                format!("{short_name} #{lead_b} (today)")
            } else if let Some(lead) = fleet.first() {
                let lead_cum = day.map_or(0, |r| on_or_after(r, lead.build));
                let mut s = if 2 * lead_cum >= of {
                    format!("{short_name} #{}+ {}", lead.build, lead.now)
                } else if let Some(maj) = fleet.iter().skip(1).find(|b| 2 * day.map_or(0, |r| on_or_after(r, b.build)) >= of) {
                    format!("{short_name} #{}+ {}, #{}+ {}", lead.build, lead.now, maj.build, maj.now)
                } else {
                    format!("{short_name} #{}+ {}", lead.build, lead.now)
                };
                if !testing.is_empty() {
                    s.push_str(&format!(" (+{} testing)", testing.len()));
                }
                s
            } else {
                String::new()
            };

            // 100%-wide fleet composition bar segments on `builds_day`.
            let mut segments = Vec::new();
            if of > 0 {
                let seg_w = |n: i64| format_float(100.0 * n as f64 / of as f64);
                if testing_readers > 0 {
                    segments.push(UsageBuildSegment {
                        title: format!("In testing or rollout: {}", share(testing_readers)),
                        label: format!("Testing {}", share(testing_readers)),
                        kind: "testing".into(),
                        width: seg_w(testing_readers),
                    });
                }
                let mut rest_fleet: i64 = 0;
                for (i, b) in fleet.iter().enumerate() {
                    let n = day.map_or(0, |r| exact_on(r, client, b.build));
                    if n <= 0 {
                        continue;
                    }
                    if i < 3 {
                        segments.push(UsageBuildSegment {
                            title: format!("#{}: {}", b.build, b.exact),
                            label: format!("#{} {}", b.build, b.exact),
                            kind: format!("fleet-{i}"),
                            width: seg_w(n),
                        });
                    } else {
                        rest_fleet += n;
                    }
                }
                let other_numbered = rest_fleet + between_readers + earlier_readers;
                if other_numbered > 0 {
                    segments.push(UsageBuildSegment {
                        title: format!("Older numbered builds: {}", share(other_numbered)),
                        label: format!("Older {}", share(other_numbered)),
                        kind: "earlier".into(),
                        width: seg_w(other_numbered),
                    });
                }
                if older_readers > 0 {
                    segments.push(UsageBuildSegment {
                        title: format!("Unnumbered builds: {}", share(older_readers)),
                        label: format!("Unnumbered {}", share(older_readers)),
                        kind: "older".into(),
                        width: seg_w(older_readers),
                    });
                }
            }

            Some(UsageBuilds {
                name: name.to_string(),
                readers: of,
                summary,
                builds: fleet,
                testing,
                testing_summary,
                between: if between_readers > 0 { share(between_readers) } else { String::new() },
                between_count: between_items.len(),
                earlier: if earlier_readers > 0 { share(earlier_readers) } else { String::new() },
                earlier_count: earlier_items.len(),
                older: if older_readers > 0 { share(older_readers) } else { String::new() },
                segments,
            })
        })
        .collect();
    (day.map_or(String::new(), |r| date_label(&r.day, year)), apps)
}

/// Builds the collapsed Release & Telemetry drawer header KPI and telemetry strip notes.
fn build_release_summary(d: &mut UsageData, window: &[UsageDay]) {
    let comp: Vec<&UsageDay> = window.iter().skip(1).filter(|r| !r.excluded).collect();
    let v2_key = format!("version:{}", presentation::usage::VERSION);
    let recent7: Vec<&UsageDay> = comp.iter().copied().take(7).collect();
    let r7_v2: i64 = recent7.iter().map(|r| dim(r, &v2_key)).sum();
    let r7_u: i64 = recent7.iter().map(|r| r.users).sum();
    let tot_v2: i64 = comp.iter().map(|r| dim(r, &v2_key)).sum();
    let tot_off: i64 = comp.iter().map(|r| dim(r, "offline:yes")).sum();

    let mut kpi_parts: Vec<String> = d.builds.iter().filter(|b| !b.summary.is_empty()).map(|b| b.summary.clone()).collect();
    if r7_u > 0 && r7_v2 > 0 {
        let v2_pct = percent(r7_v2, r7_u);
        kpi_parts.push(format!("{v2_pct} v2"));
        d.telemetry_v2_note = format!("{v2_pct} in last {} days", recent7.len());
    }
    if tot_v2 > 0 {
        let off_str = small_share(tot_off, tot_v2);
        kpi_parts.push(format!("{off_str} offline"));
        d.telemetry_offline_note = format!("{off_str} of reporting daily visits");
    }
    d.release_drawer_kpi = kpi_parts.join(" · ");
}

/// What the window's readers opened, and the settings they read with.
fn breakdowns(d: &mut UsageData, all: &[UsageDay], window: &[UsageDay], year: &str) {
    let readers = total(window, |r| r.users);
    d.readers = readers;
    let share = |name: &str, count: i64, peak: i64| UsageShare {
        name: name.into(),
        value: percent(count, readers),
        detail: count.to_string(),
        width: format_float(if peak > 0 { (100.0 * count as f64 / peak as f64).round() } else { 0.0 }),
    };
    let matins = total(window, |r| r.matins);
    let counts: Vec<i64> = std::iter::once(matins).chain((0..HOURS.len()).map(|h| total(window, |r| r.hours[h]))).collect();
    let (ordo, reminders) = (total(window, |r| r.ordo), total(window, |r| r.reminders));
    let peak = counts.iter().copied().chain([ordo, reminders]).max().unwrap_or(0);
    d.opens = presentation::usage::OFFICE_SCOPES.iter().zip(&counts).map(|(name, &count)| share(name, count, peak)).collect();
    d.opens_extra = vec![share("ordo", ordo, peak), share("reminders", reminders, peak)];

    let comp: Vec<&UsageDay> = window.iter().skip(1).filter(|r| !r.excluded).collect();
    let comp_u: i64 = comp.iter().map(|r| r.users).sum();
    if comp_u > 0 {
        let c_ordo: i64 = comp.iter().map(|r| r.ordo).sum();
        let c_rem: i64 = comp.iter().map(|r| r.reminders).sum();
        let ordo_day = whole(c_ordo as f64 / comp.len().max(1) as f64);
        d.ordo_extra_line =
            format!("Ordo {} ({c_ordo} · {ordo_day}/day) · Web reminders {} ({c_rem})", percent(c_ordo, comp_u), percent(c_rem, comp_u));
    }

    // Hours per reader, over completed days, from the day after the server began keeping them.
    let began = all.iter().rposition(|r| family(r, "offices") > 0).filter(|&i| i + 1 < all.len()).map(|i| all[i].day.as_str());
    let kept: Vec<&UsageDay> =
        window.iter().skip(1).filter(|r| !r.excluded && family(r, "offices") > 0 && Some(r.day.as_str()) != began).collect();
    let a_week = all.iter().rposition(|r| family(r, "offices") > 0).is_some_and(|i| i > 7);
    if let Some(first) = kept.last().filter(|_| a_week) {
        let by = |n: usize| kept.iter().map(|r| dim(r, &format!("offices:{n}"))).sum::<i64>();
        let opened: i64 = (1..=7).map(by).sum();
        let hours: i64 = (1..=7).map(|n| n as i64 * by(n)).sum();
        let of = kept.iter().map(|r| r.users).sum::<i64>();
        let avg = hours as f64 / opened.max(1) as f64;
        d.offices_note = format!(
            "Since {}, {} of readers opened an hour, {:.1} each on average: one hour {}, two {}, three {}, four or more {}.",
            date_label(&first.day, year),
            percent(opened, of),
            avg,
            percent(by(1), opened),
            percent(by(2), opened),
            percent(by(3), opened),
            percent((4..=7).map(by).sum(), opened),
        );
        let since_tag = if window.len() > 35 { format!(" · since {}", date_label(&first.day, year)) } else { String::new() };
        d.offices_ribbon = make_ribbon(
            "Hours opened in a day",
            format!("{} opened an hour · avg {avg:.1} each{since_tag}", percent(opened, of)),
            String::new(),
            &[
                ("1 hour", by(1), "ord-0"),
                ("2 hours", by(2), "ord-1"),
                ("3 hours", by(3), "ord-2"),
                ("4–7 hours", (4..=7).map(by).sum(), "ord-3"),
            ],
        );
    }

    let sum = |scope: &str| total(window, |r| dim(r, scope));
    let mut setting = |name: &str, part: i64, of: i64, detail: String| {
        if of > 0 {
            d.settings.push(UsageShare {
                name: name.into(),
                value: percent(part, of),
                detail,
                width: format_float((100.0 * part as f64 / of as f64).round()),
            });
        }
    };
    let (nave, apse) = (sum("appearance:nave"), sum("appearance:apse"));
    setting("Appearance", apse, nave + apse, "Apse (dark)".into());
    let (desktop, mobile) = (sum("screen:desktop"), sum("screen:mobile"));
    setting("Screen", mobile, desktop + mobile, "phone or tablet".into());
    let (on, off) = (sum("chant:on"), sum("chant:off"));
    setting("Chant notation", on, on + off, "turned on, where an hour has a score".into());
    let (shown, hidden, chapter) = (sum("martyrology:shown"), sum("martyrology:hidden"), sum("martyrology:chapter"));
    setting(
        "Martyrology at Prime",
        shown + chapter,
        shown + hidden + chapter,
        format!(
            "read: alone {}, in the Chapter Office {}",
            percent(shown, shown + hidden + chapter),
            percent(chapter, shown + hidden + chapter)
        ),
    );
    let (private, deacon, priest) = (sum("prayer-form:private"), sum("prayer-form:deacon"), sum("prayer-form:priest"));
    let forms = private + deacon + priest;
    setting(
        "Prayer form",
        deacon + priest,
        forms,
        format!("clerical: priest {}, deacon {}", percent(priest, forms), percent(deacon, forms)),
    );
}

/// The families the newer clients report, read over the window's completed days.
fn habits(d: &mut UsageData, all: &[UsageDay], window: &[UsageDay]) {
    let days: Vec<&UsageDay> = window.iter().skip(1).filter(|r| !r.excluded).collect();
    let sum = |scope: &str| days.iter().map(|r| dim(r, scope)).sum::<i64>();
    let reporting = sum(&format!("version:{}", presentation::usage::VERSION));
    if reporting == 0 {
        return;
    }
    d.has_keeping = true;
    let readers: i64 = days.iter().map(|r| r.users).sum();
    d.habits_note = format!(
        "Reported by {} of the period’s readers{}.",
        percent(reporting, readers),
        if reporting * 20 < readers * 19 { ": a browser or app says these once it has the version that counts them" } else { "" }
    );
    d.keeping = HOURS
        .iter()
        .map(|h| {
            let reported = sum(&format!("reported:{h}"));
            UsageKeep {
                name: h.to_string(),
                reported,
                timely: small_share(sum(&format!("timely:{h}")), reported),
                prayed: small_share(sum(&format!("prayed:{h}")), reported),
            }
        })
        .collect();
    let mut row = |name: &str, part: i64, of: i64, detail: String| {
        if of > 0 {
            d.habits.push(UsageShare {
                name: name.into(),
                value: percent(part, of),
                detail,
                width: format_float((100.0 * part as f64 / of as f64).round()),
            });
        }
    };
    let tenure: Vec<i64> = presentation::usage::TENURES.iter().map(|t| sum(&format!("tenure:{t}"))).collect();
    let told: i64 = tenure.iter().sum();
    row(
        "In their first week",
        tenure[0],
        told,
        format!("of {told} who said; {} in their first month, {} longer", percent(tenure[1], told), percent(tenure[2], told)),
    );
    let weeks: Vec<i64> = presentation::usage::LAST_WEEK.iter().map(|n| sum(&format!("last-week:{n}"))).collect();
    let back: i64 = weeks.iter().sum();
    row(
        "Four or more days last week",
        weeks[2] + weeks[3],
        back,
        format!(
            "of {back} back for a new week; one day {}, two or three {}, all seven {}",
            percent(weeks[0], back),
            percent(weeks[1], back),
            percent(weeks[3], back)
        ),
    );
    let began = all.iter().rposition(|r| family(r, "version") > 0).filter(|&i| i + 1 < all.len()).map(|i| all[i].day.as_str());
    let kept: Vec<&&UsageDay> = days.iter().filter(|r| family(r, "version") > 0 && began.is_none_or(|b| r.day.as_str() > b)).collect();
    let new: i64 = kept.iter().map(|r| dim(r, "visit:first")).sum();
    let by = |n: usize| kept.iter().map(|r| dim(r, &format!("new-offices:{n}"))).sum::<i64>();
    let opened: i64 = (1..=7).map(by).sum();
    let hours: i64 = (1..=7).map(|n| n as i64 * by(n)).sum();
    row(
        "New readers who opened an hour",
        opened,
        new,
        format!("of {new} on their first day, {:.1} hours each", hours as f64 / opened.max(1) as f64),
    );
    row("Opened an hour that went uncounted", sum("offline:yes"), reporting, "since their last report: no network, or no answer".into());
    let (on, off) = (sum("reminder:on"), sum("reminder:off"));
    row("Reminders on, in the apps", on, on + off, format!("of {} app readers", on + off));

    // Structured Faithfulness & Roots ribbons + New-reader filament.
    if told > 0 {
        let t_pcts = hamilton_pct(&[tenure[0], tenure[1], tenure[2]]);
        let past_week = t_pcts[1] + t_pcts[2];
        let stat = if told >= FEW { format!("{past_week}% past first week · {told} visits") } else { format!("{told} visits") };
        if let Some(r) = make_ribbon(
            "Reader tenure",
            stat,
            String::new(),
            &[("First week", tenure[0], "ord-0"), ("First month", tenure[1], "ord-1"), ("Over a month", tenure[2], "ord-2")],
        ) {
            d.faithfulness_ribbons.push(r);
        }
    }
    if back > 0 {
        let w_pcts = hamilton_pct(&[weeks[0], weeks[1], weeks[2], weeks[3]]);
        let kept4 = w_pcts[2] + w_pcts[3];
        let stat = if back >= FEW { format!("{kept4}% kept 4+ days · {back} returning") } else { format!("{back} returning") };
        if let Some(r) = make_ribbon(
            "Days prayed the week before",
            stat,
            String::new(),
            &[
                ("1 day", weeks[0], "ord-0"),
                ("2–3 days", weeks[1], "ord-1"),
                ("4–6 days", weeks[2], "ord-2"),
                ("All 7 days", weeks[3], "ord-3"),
            ],
        ) {
            d.faithfulness_ribbons.push(r);
        }
    }
    if new > 0 {
        let avg = hours as f64 / opened.max(1) as f64;
        d.new_reader_filament = Some(UsageFilament {
            title: "New readers who opened an hour".into(),
            value: small_share(opened, new),
            note: format!("Of {new} first-day devices · {avg:.1} hours each"),
            width: if new >= FEW { format_float((100.0 * opened as f64 / new as f64).round()) } else { String::new() },
            tone: "ink-1".into(),
        });
    }
}

/// Computes the Horologium of Practice geometry (using About's exact angles & signs) and the
/// grouped Morning / Day / Evening / Night Hours Directory.
fn build_horologium(d: &mut UsageData, window: &[UsageDay]) {
    let comp: Vec<&UsageDay> = window.iter().skip(1).filter(|r| !r.excluded).collect();
    // Fall back to `window` (Today) when no completed day exists yet.
    let scope: Vec<&UsageDay> = if !comp.is_empty() { comp } else { window.iter().filter(|r| !r.excluded).collect() };
    let total_users: i64 = scope.iter().map(|r| r.users).sum();
    let day_count = scope.len().max(1) as f64;
    let sum = |k: &str| scope.iter().map(|r| dim(r, k)).sum::<i64>();

    let meta: [(&str, &str, &str, &str, Option<usize>); 8] = [
        ("lauds", "Lauds", "L", "2–7 am", Some(0)),
        ("prime", "Prime", "P", "7–9 am", Some(1)),
        ("terce", "Terce", "T", "9–11 am", Some(2)),
        ("sext", "Sext", "S", "11–1 pm", Some(3)),
        ("none", "None", "N", "1–5 pm", Some(4)),
        ("vespers", "Vespers", "V", "5–8 pm", Some(5)),
        ("compline", "Compline", "C", "8 pm–2 am", Some(6)),
        ("matins", "Matins", "M", "web preview", None),
    ];

    let raw_opens: Vec<i64> = meta
        .iter()
        .map(|(_, _, _, _, idx)| match idx {
            Some(h) => pct_int(scope.iter().map(|r| r.hours[*h]).sum(), total_users),
            None => 0,
        })
        .collect();
    let max_open = raw_opens.iter().copied().max().unwrap_or(0).max(30);
    let open_ceil = (((max_open + 9) / 10) * 10).max(40);

    let pt = |deg: f64, scale: f64| -> (f64, f64) {
        let rad = deg.to_radians();
        let (sin, cos) = rad.sin_cos();
        let ry = if sin >= 0.0 { H_RY } else { H_NRY };
        (H_CX + cos * H_RX * scale, H_CY - sin * ry * scale)
    };
    let normal = |deg: f64| -> (f64, f64) {
        let rad = deg.to_radians();
        let (sin, cos) = rad.sin_cos();
        let gx = cos / H_RX;
        let gy = -sin / H_RY;
        let len = (gx * gx + gy * gy).sqrt().max(1e-9);
        (gx / len, gy / len)
    };

    let cal_val = open_ceil / 2;
    let cal_r = H_U0 + (cal_val as f64 / open_ceil as f64) * H_LMAX;
    let rx_c = H_RX + cal_r;
    let ry_c = H_RY + cal_r;
    let (clx, cly) = pt(79.0, 1.0);
    let (cnx, cny) = normal(79.0);

    let mut stops = Vec::with_capacity(8);
    for (i, &(slug, name, init, clock, h_idx)) in meta.iter().enumerate() {
        let angle = about_horologium_angle(slug);
        let sign = about_horologium_sign(slug);
        let (x, y) = pt(angle, 1.0);
        let (ix, iy) = pt(angle, 0.87);
        let count: i64 = match h_idx {
            Some(h) => scope.iter().map(|r| r.hours[h]).sum(),
            None => scope.iter().map(|r| r.matins).sum(),
        };
        let open_pct = raw_opens[i];
        let open_str = if total_users > 0 { format!("{open_pct}%") } else { "—".into() };
        let open_width = format_float((100.0 * open_pct as f64 / open_ceil as f64).clamp(0.0, 100.0));
        let avg_day = whole(count as f64 / day_count);

        let (reported, low_n, timely_pct, timely_str, timely_width, prayed_pct, prayed_str, prayed_width, prayed_highlight) =
            if h_idx.is_some() && d.has_keeping {
                let rep = sum(&format!("reported:{slug}"));
                let tim = sum(&format!("timely:{slug}"));
                let pra = sum(&format!("prayed:{slug}"));
                let low = rep < FEW;
                let t_p = (rep > 0).then(|| pct_int(tim, rep));
                let p_p = (rep > 0).then(|| pct_int(pra, rep));
                (
                    rep,
                    low,
                    t_p,
                    small_share(tim, rep),
                    if !low { t_p.map_or(String::new(), |v| v.to_string()) } else { String::new() },
                    p_p,
                    small_share(pra, rep),
                    if !low { p_p.map_or(String::new(), |v| v.to_string()) } else { String::new() },
                    !low && p_p.is_some_and(|v| v >= 45),
                )
            } else {
                (0, false, None, "—".into(), String::new(), None, "—".into(), String::new(), false)
            };

        let (plume_path, plume_axis, tip_x, tip_y) = if h_idx.is_some() {
            let (nx, ny) = normal(angle);
            let (tx, ty) = (-ny, nx);
            let len = (open_pct as f64 / open_ceil as f64) * H_LMAX;
            let w = (1.35 + len * 0.06).min(3.2);
            let q = |u: f64, v: f64| format!("{:.1},{:.1}", x + u * nx + v * tx, y + u * ny + v * ty);
            let d_path = format!(
                "M {} Q {} {} Q {} {} Z",
                q(H_U0, -0.7),
                q(H_U0 + 0.25 * len, -w),
                q(H_U0 + len, 0.0),
                q(H_U0 + 0.25 * len, w),
                q(H_U0, 0.7)
            );
            let axis = format!("M {:.1} {:.1} L {:.1} {:.1}", x + H_U0 * nx, y + H_U0 * ny, x + (H_U0 + len) * nx, y + (H_U0 + len) * ny);
            let tx_c = (x + (H_U0 + len + 8.0) * nx).clamp(16.0, 344.0);
            let ty_c = y + (H_U0 + len + 8.0) * ny + 2.5;
            (d_path, axis, format!("{tx_c:.1}"), format!("{ty_c:.1}"))
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };

        stops.push(UsageHoroStop {
            slug: slug.into(),
            name: name.into(),
            init: init.into(),
            clock: clock.into(),
            angle: format_float(angle),
            sign: sign.into(),
            is_matins: h_idx.is_none(),
            left_pct: format!("{:.2}%", 100.0 * x / 360.0),
            top_pct: format!("{:.2}%", 100.0 * (y + 8.0) / 220.0),
            x: format!("{x:.1}"),
            y: format!("{y:.1}"),
            init_x: format!("{ix:.1}"),
            init_y: format!("{:.1}", iy + 2.6),
            count,
            open_pct,
            open_str,
            open_width,
            avg_day,
            reported,
            low_n,
            timely_pct,
            timely_str,
            timely_width,
            prayed_pct,
            prayed_str,
            prayed_width,
            prayed_highlight,
            plume_path,
            plume_axis,
            tip_x,
            tip_y,
        });
    }

    let (dx, dy) = pt(about_horologium_angle("lauds"), 1.0);
    let act = &stops[0];
    let active_sub = if d.has_keeping {
        format!("{}/day · {} timely · {} prayed", act.avg_day, act.timely_str, act.prayed_str)
    } else {
        format!("{}/day · {} opens", act.avg_day, act.count)
    };

    let by_slug = |slug: &str| stops.iter().find(|s| s.slug == slug).cloned().unwrap_or_default();
    let groups = [
        ("morning", "Morning", &["lauds", "prime"][..]),
        ("day", "Day", &["terce", "sext", "none"][..]),
        ("evening", "Evening", &["vespers", "compline"][..]),
        ("night", "Night", &["matins"][..]),
    ]
    .iter()
    .map(|&(key, label, slugs)| UsageHourGroup { key: key.into(), label: label.into(), hours: slugs.iter().map(|s| by_slug(s)).collect() })
    .collect();

    // Dynamic keeping coverage & Little Hours contrast note.
    if d.has_keeping {
        let v2_key = format!("version:{}", presentation::usage::VERSION);
        let v2_days: Vec<&UsageDay> = scope.iter().copied().filter(|r| dim(r, &v2_key) > 0).collect();
        let v2_sum: i64 = v2_days.iter().map(|r| dim(r, &v2_key)).sum();
        let v2_denom: i64 = v2_days.iter().map(|r| r.users).sum();
        let v2_start = v2_days.last().map(|r| r.label.as_str()).unwrap_or("");
        let r7: Vec<&UsageDay> = scope.iter().copied().take(7).collect();
        let r7_v2: i64 = r7.iter().map(|r| dim(r, &v2_key)).sum();
        let r7_u: i64 = r7.iter().map(|r| r.users).sum();
        let cov = if window.len() > 10 && r7_u > 0 && r7_v2 > 0 {
            format!(
                "At time & Prayed reported by {} of readers since {v2_start} ({} in last 7 days).",
                percent(v2_sum, v2_denom),
                percent(r7_v2, r7_u)
            )
        } else {
            format!("At time & Prayed reported by {} of readers in this period.", percent(v2_sum, v2_denom))
        };
        let little_opens = [stops[2].open_pct, stops[3].open_pct, stops[4].open_pct];
        let l_min = *little_opens.iter().min().unwrap_or(&0);
        let l_max = *little_opens.iter().max().unwrap_or(&0);
        let l_range = if l_min == l_max { format!("{l_min}%") } else { format!("{l_min}–{l_max}%") };
        let little_rep = stops[2].reported + stops[3].reported + stops[4].reported;
        let major_rep = stops[0].reported + stops[5].reported;
        let contrast = if little_rep >= FEW && major_rep >= FEW {
            let l_prayed = pct_int(sum("prayed:terce") + sum("prayed:sext") + sum("prayed:none"), little_rep);
            let m_prayed = pct_int(sum("prayed:lauds") + sum("prayed:vespers"), major_rep);
            if l_prayed > m_prayed && l_max < stops[0].open_pct.min(stops[5].open_pct) {
                format!(
                    " Fewer open the Little Hours ({l_range}), yet {l_prayed}% pray them to the end (vs. {m_prayed}% for Lauds & Vespers); Lauds’ clock window closes at 7 am."
                )
            } else {
                " At its time follows the reader’s own clock; Prayed marks an hour read unhurriedly to its end.".into()
            }
        } else {
            " At its time follows the reader’s own clock; Prayed marks an hour read unhurriedly to its end.".into()
        };
        d.keeping_coverage_note = format!("{cov}{contrast}");
    }

    d.horologium = UsageHorologium {
        open_ceil,
        cal_val,
        cal_arc_path: format!("M {:.1} {:.1} A {:.1} {:.1} 0 0 1 {:.1} {:.1}", H_CX - rx_c, H_CY, rx_c, ry_c, H_CX + rx_c, H_CY),
        cal_label_x: format!("{:.1}", clx + cnx * (cal_r + 6.0)),
        cal_label_y: format!("{:.1}", cly + cny * (cal_r + 6.0)),
        active_slug: act.slug.clone(),
        active_name: act.name.clone(),
        active_clock: act.clock.clone(),
        active_sign: act.sign.clone(),
        active_x: act.x.clone(),
        active_y: act.y.clone(),
        active_cx_pct: format!("{:.0}%", 100.0 * dx / 360.0),
        active_cy_pct: format!("{:.0}%", 100.0 * (dy + 8.0) / 220.0),
        lit_arc_path: format!("M {dx:.1} {dy:.1} A {H_RX:.0} {H_RY:.0} 0 0 1 {dx:.1} {dy:.1}"),
        active_figure: act.open_str.clone(),
        active_unit: "of visits".into(),
        active_sub,
        stops,
        groups,
    };
}

/// Builds the Liturgical Practice, Platforms, and Display ribbons/filaments from the window.
fn build_pastoral_and_platforms(d: &mut UsageData, window: &[UsageDay]) {
    let comp: Vec<&UsageDay> = window.iter().skip(1).filter(|r| !r.excluded).collect();
    let scope: Vec<&UsageDay> = if !comp.is_empty() { comp } else { window.iter().filter(|r| !r.excluded).collect() };
    let sum = |k: &str| scope.iter().map(|r| dim(r, k)).sum::<i64>();

    // Liturgical practice
    let (priv_c, deac_c, prst_c) = (sum("prayer-form:private"), sum("prayer-form:deacon"), sum("prayer-form:priest"));
    let forms = priv_c + deac_c + prst_c;
    if forms > 0 {
        let clerical = deac_c + prst_c;
        let p_pcts = hamilton_pct(&[priv_c, prst_c, deac_c]);
        let clerical_pct = p_pcts[1] + p_pcts[2];
        let rec7: Vec<&UsageDay> = scope.iter().copied().take(7).collect();
        let r7_n = rec7.len().max(1) as f64;
        let r7_prst = whole(rec7.iter().map(|r| dim(r, "prayer-form:priest")).sum::<i64>() as f64 / r7_n);
        let r7_deac = whole(rec7.iter().map(|r| dim(r, "prayer-form:deacon")).sum::<i64>() as f64 / r7_n);
        let note =
            if clerical > 0 { format!("~{r7_prst} Priest & ~{r7_deac} Deacon daily hour-visits (recent pace)") } else { String::new() };
        let stat = if forms >= FEW { format!("{clerical_pct}% clerical · {forms} hour-visits") } else { format!("{forms} hour-visits") };
        d.prayer_form_ribbon = make_ribbon(
            "Prayer form",
            stat,
            note,
            &[("Private", priv_c, "ink-1"), ("Priest", prst_c, "ink-3"), ("Deacon", deac_c, "ink-2")],
        );
    }

    let (m_on, m_off) = (sum("martyrology:shown") + sum("martyrology:chapter"), sum("martyrology:hidden"));
    let m_tot = m_on + m_off;
    if m_tot > 0 {
        d.practice_filaments.push(UsageFilament {
            title: "Martyrology at Prime".into(),
            value: if m_tot >= FEW { format!("{} shown", percent(m_on, m_tot)) } else { small_share(m_on, m_tot) },
            note: format!("Of {m_tot} Prime reports on days with a Martyrology"),
            width: if m_tot >= FEW { format_float((100.0 * m_on as f64 / m_tot as f64).round()) } else { String::new() },
            tone: "ink-3".into(),
        });
    }

    let (c_on, c_off) = (sum("chant:on"), sum("chant:off"));
    let c_tot = c_on + c_off;
    if c_tot > 0 {
        d.practice_filaments.push(UsageFilament {
            title: "Chant notation".into(),
            value: if c_tot >= FEW { format!("{} turned on", percent(c_on, c_tot)) } else { small_share(c_on, c_tot) },
            note: format!("Of {c_tot} reports on hours with a scored hymn or antiphon"),
            width: if c_tot >= FEW { format_float((100.0 * c_on as f64 / c_tot as f64).round()) } else { String::new() },
            tone: "ink-2".into(),
        });
    }

    let (r_on, r_off) = (sum("reminder:on"), sum("reminder:off"));
    let r_tot = r_on + r_off;
    let web_rem: i64 = scope.iter().map(|r| r.reminders).sum();
    if r_tot > 0 {
        d.practice_filaments.push(UsageFilament {
            title: "Prayer reminders (apps & web)".into(),
            value: if r_tot >= FEW { format!("{} in apps", percent(r_on, r_tot)) } else { small_share(r_on, r_tot) },
            note: format!("Of {r_tot} native app visits · plus {web_rem} web calendar feed visits"),
            width: if r_tot >= FEW { format_float((100.0 * r_on as f64 / r_tot as f64).round()) } else { String::new() },
            tone: "ink-1".into(),
        });
    }

    // Platforms installed-vs-browser ribbon & funnel note.
    let (c_ios, c_and, c_pwa, c_web) = (sum("client:ios"), sum("client:android"), sum("client:pwa"), sum("client:browser"));
    let c_tot_all = c_ios + c_and + c_pwa + c_web;
    if c_tot_all > 0 {
        let c_pcts = hamilton_pct(&[c_ios, c_and, c_pwa, c_web]);
        let inst_pct = c_pcts[0] + c_pcts[1] + c_pcts[2];
        let web_pct = c_pcts[3];
        let first_l = scope.last().map(|r| r.label.as_str()).unwrap_or("");
        let last_l = scope.first().map(|r| r.label.as_str()).unwrap_or("");
        let span_lbl = if first_l == last_l { first_l.to_string() } else { format!("{first_l} – {last_l}") };
        d.clients_sub = if c_tot_all >= FEW {
            format!("{span_lbl} · {inst_pct}% in installed apps vs. {web_pct}% browser")
        } else {
            format!("{span_lbl} · {c_tot_all} daily visits")
        };
        d.installed_ribbon = make_ribbon(
            "Installed apps vs. browser",
            if c_tot_all >= FEW { format!("{inst_pct}% installed") } else { format!("{c_tot_all} visits") },
            String::new(),
            &[("iOS", c_ios, "ink-1"), ("Android", c_and, "ink-3"), ("PWA", c_pwa, "ink-2"), ("Browser", c_web, "ink-4")],
        );
        let nc_web = sum("new-client:browser");
        let nc_all = nc_web + sum("new-client:pwa") + sum("new-client:android") + sum("new-client:ios");
        if nc_all >= FEW && c_tot_all >= FEW {
            d.clients_funnel_note = format!(
                "Browser tabs bring {} of new readers while installed apps hold {inst_pct}% of daily visits. A reader who moves from the browser to an app is new there, and one fewer here.",
                percent(nc_web, nc_all)
            );
        } else {
            d.clients_funnel_note = "A reader who moves from the browser to an app is new there, and one fewer here.".into();
        }
    }

    // Display & Device ribbons
    let (nave, apse) = (sum("appearance:nave"), sum("appearance:apse"));
    let ap_tot = nave + apse;
    if ap_tot > 0 {
        let ap_pcts = hamilton_pct(&[apse, nave]);
        let stat = if ap_tot >= FEW { format!("{}% Apse · {ap_tot} reports", ap_pcts[0]) } else { format!("{ap_tot} reports") };
        if let Some(r) = make_ribbon("Appearance", stat, String::new(), &[("Apse (dark)", apse, "ink-1"), ("Nave (light)", nave, "ink-2")])
        {
            d.display_ribbons.push(r);
        }
    }
    let (desk, mob) = (sum("screen:desktop"), sum("screen:mobile"));
    let sc_tot = desk + mob;
    if sc_tot > 0 {
        let sc_pcts = hamilton_pct(&[mob, desk]);
        let web_readers = c_web + c_pwa;
        let note = if web_readers >= FEW && desk > 0 {
            format!(
                "Native apps always report mobile; among web readers alone, about {} read on desktop.",
                percent(desk.min(web_readers), web_readers)
            )
        } else {
            "Native apps always report mobile.".into()
        };
        let stat = if sc_tot >= FEW { format!("{}% mobile · {sc_tot} reports", sc_pcts[0]) } else { format!("{sc_tot} reports") };
        if let Some(r) = make_ribbon("Screen", stat, note, &[("Phone or tablet", mob, "ink-1"), ("Desktop", desk, "ink-4")]) {
            d.display_ribbons.push(r);
        }
    }
}

/// Each family's breakdown: its heading and its values' labels, in the store's value order.
/// The hours opened in a day are drawn as four series, [`OFFICES_FOLD`] and more as one.
/// The hours' own families (`timely`, `prayed`, `reported`) are read in "How they keep the hours".
pub const TREND_LABELS: [(&str, &str, &[&str]); 17] = [
    ("client", "Where they read", &["Browser tab", "Home-screen web app", "Android app", "iOS app"]),
    ("visit", "New or returning", &["New", "Returning"]),
    ("new-client", "New readers, by where they read", &["Browser tab", "Home-screen web app", "Android app", "iOS app"]),
    ("week", "First day of their week", &["First this week", "Again this week"]),
    ("month", "First day of their month", &["First this month", "Again this month"]),
    ("offices", "Hours opened in a day", &["One", "Two", "Three", "Four or more"]),
    ("prayer-form", "Prayer form", &["Private", "Deacon", "Priest"]),
    ("chant", "Chant notation", &["On", "Off"]),
    ("martyrology", "Martyrology at Prime", &["Shown", "Hidden", "Chapter Office"]),
    ("appearance", "Appearance", &["Nave", "Apse"]),
    ("screen", "Screen", &["Desktop", "Mobile"]),
    ("version", "Clients that report how they keep the hours", &["Reporting"]),
    ("tenure", "How long they have read", &["First week", "First month", "Longer"]),
    ("last-week", "Days read the week before", &["One", "Two or three", "Four to six", "All seven"]),
    ("new-offices", "Hours a new reader opened", &["One", "Two", "Three", "Four or more"]),
    ("offline", "Opened an hour that went uncounted", &["Yes"]),
    ("reminder", "Reminders, in the apps", &["On", "Off"]),
];

/// The families read in "How they keep the hours" rather than the explorer.
pub const HOUR_FAMILIES: [&str; 3] = ["timely", "prayed", "reported"];

/// The `offices` value from which the report draws one series.
pub const OFFICES_FOLD: usize = 4;

fn trend_groups(rows: &[UsageDay], dimensions: &[Dimension]) -> Vec<TrendGroup> {
    let points = |scopes: &[String]| -> Vec<TrendPoint> {
        rows.iter()
            .rev()
            .map(|r| TrendPoint {
                day: r.day.clone(),
                counts: scopes.iter().map(|s| r.dimensions.get(s).copied().unwrap_or(0)).collect(),
                users: r.users,
                excluded: r.excluded,
            })
            .collect()
    };
    let mut groups = Vec::new();
    for (key, label, series) in TREND_LABELS {
        if key == "week" || key == "month" {
            continue;
        }
        let Some(dimension) = dimensions.iter().find(|d| d.key == key) else { continue };
        let scopes: Vec<String> = dimension.values.iter().map(|v| format!("{key}:{v}")).collect();
        let mut points = points(&scopes);
        if key == "offices" || key == "new-offices" {
            for point in &mut points {
                let rest: i64 = point.counts.drain(OFFICES_FOLD - 1..).sum();
                point.counts.push(rest);
            }
        }
        let tones: Vec<String> = match key {
            // Canonical client pigments matching "Where they read" (browser=sage, pwa=gold, android=terracotta, ios=blue).
            "client" | "new-client" => ["ink-4", "ink-2", "ink-3", "ink-1"].into_iter().map(String::from).collect(),
            "prayer-form" => ["ink-1", "ink-2", "ink-3"].into_iter().map(String::from).collect(),
            "appearance" => ["ink-2", "ink-1"].into_iter().map(String::from).collect(),
            "visit" => ["ink-2", "ink-1"].into_iter().map(String::from).collect(),
            _ => Vec::new(),
        };
        groups.push(TrendGroup {
            key: key.into(),
            label: label.into(),
            series: series.iter().map(|l| l.to_string()).collect(),
            points,
            overlap: false,
            starts: Vec::new(),
            tones,
        });
    }
    groups
}

/// Extends `trend_groups` with release-date gap starts and the two canonical-hour comparison
/// series ("Major hours" and "Little hours & Matins") bridged from the Horologium section.
fn explorer_groups(rows: &[UsageDay], dimensions: &[Dimension], released: &[(&str, &str, &str)]) -> Vec<TrendGroup> {
    let mut groups = trend_groups(rows, dimensions);
    let client_starts: Vec<String> = ["browser", "pwa", "android", "ios"]
        .iter()
        .map(|k| released.iter().find(|(c, ..)| c == k).map_or(String::new(), |c| c.1.to_string()))
        .collect();
    for g in &mut groups {
        if g.key == "client" || g.key == "new-client" {
            g.starts = client_starts.clone();
        }
    }
    if !rows.is_empty() {
        let major_pts = rows
            .iter()
            .rev()
            .map(|r| TrendPoint {
                day: r.day.clone(),
                counts: vec![r.hours[0], r.hours[1], r.hours[5], r.hours[6]],
                users: r.users,
                excluded: r.excluded,
            })
            .collect();
        let little_pts = rows
            .iter()
            .rev()
            .map(|r| TrendPoint {
                day: r.day.clone(),
                counts: vec![r.hours[2], r.hours[3], r.hours[4], r.matins],
                users: r.users,
                excluded: r.excluded,
            })
            .collect();
        let insert_at = groups.len().min(3);
        groups.insert(
            insert_at,
            TrendGroup {
                key: "major-hours".into(),
                label: "Major hours (Lauds · Prime · Vespers · Compline)".into(),
                series: ["Lauds", "Prime", "Vespers", "Compline"].into_iter().map(String::from).collect(),
                points: major_pts,
                overlap: true,
                starts: Vec::new(),
                tones: ["ink-1", "ink-2", "ink-3", "ink-4"].into_iter().map(String::from).collect(),
            },
        );
        groups.insert(
            insert_at + 1,
            TrendGroup {
                key: "little-hours".into(),
                label: "Little hours & Matins (Terce · Sext · None · Matins)".into(),
                series: ["Terce", "Sext", "None", "Matins"].into_iter().map(String::from).collect(),
                points: little_pts,
                overlap: true,
                starts: Vec::new(),
                tones: ["ink-1", "ink-2", "ink-3", "ink-4"].into_iter().map(String::from).collect(),
            },
        );
    }
    groups
}

/// The pure dimension trend groups as compact JSON (matches the legacy browser contract).
#[cfg(test)]
fn trend_json(groups: &[TrendGroup]) -> String {
    let nil_or = |items: Vec<Json>| if items.is_empty() { Json::Null } else { Json::Arr(items) };
    let value = Json::Arr(
        groups
            .iter()
            .map(|g| {
                Obj::new()
                    .str("Key", &g.key)
                    .str("Label", &g.label)
                    .field("Series", Json::strings(&g.series))
                    .field(
                        "Points",
                        nil_or(
                            g.points
                                .iter()
                                .map(|p| {
                                    Obj::new()
                                        .str("Day", &p.day)
                                        .field("Counts", nil_or(p.counts.iter().map(|&c| Json::Int(c)).collect()))
                                        .build()
                                })
                                .collect(),
                        ),
                    )
                    .build()
            })
            .collect(),
    );
    data_format::json::encode_compact(&value)
}

/// Encodes all Explorer groups (including canonical hours, canonical pigment tones, release start
/// dates, daily readers denominator for overlapping series, and excluded flags).
fn explorer_json(groups: &[TrendGroup]) -> String {
    let nil_or = |items: Vec<Json>| if items.is_empty() { Json::Null } else { Json::Arr(items) };
    let value = Json::Arr(
        groups
            .iter()
            .map(|g| {
                let mut obj = Obj::new()
                    .str("Key", &g.key)
                    .str("Label", &g.label)
                    .field("Series", Json::strings(&g.series))
                    .field("Overlap", Json::Bool(g.overlap));
                if !g.starts.is_empty() {
                    obj = obj.field("Starts", Json::strings(&g.starts));
                }
                if !g.tones.is_empty() {
                    obj = obj.field("Tones", Json::strings(&g.tones));
                }
                obj.field(
                    "Points",
                    nil_or(
                        g.points
                            .iter()
                            .map(|p| {
                                let mut pt =
                                    Obj::new().str("Day", &p.day).field("Counts", nil_or(p.counts.iter().map(|&c| Json::Int(c)).collect()));
                                if g.overlap {
                                    pt = pt.int("Users", p.users);
                                }
                                if p.excluded {
                                    pt = pt.field("Excluded", Json::Bool(true));
                                }
                                pt.build()
                            })
                            .collect(),
                    ),
                )
                .build()
            })
            .collect(),
    );
    data_format::json::encode_compact(&value)
}

/// Encodes Chronicle bars for progressive hover/click-to-pin enhancement.
fn chronicle_json(bars: &[UsageBar]) -> String {
    let value = Json::Arr(
        bars.iter()
            .map(|b| {
                let mut obj = Obj::new()
                    .str("day", &b.day)
                    .str("label", &b.label)
                    .str("weekday", &b.weekday)
                    .int("users", b.users)
                    .str("cx", &b.cx)
                    .str("feast", &b.feast)
                    .str("color", &b.color)
                    .int("ordo", b.ordo)
                    .field("hours", Json::Arr(b.hours.iter().map(|&h| Json::Int(h)).collect()))
                    .field("today", Json::Bool(b.today))
                    .field("excluded", Json::Bool(b.excluded));
                if let Some(ret) = b.returning {
                    obj = obj.int("ret", ret);
                }
                if let Some(new_r) = b.new_readers {
                    obj = obj.int("newR", new_r);
                }
                if let Some(avg) = b.rolling_avg {
                    obj = obj.int("avg", avg);
                }
                obj.build()
            })
            .collect(),
    );
    data_format::json::encode_compact(&value)
}

/// Encodes Horologium station data for smooth JS arc drag and 3-lens switching.
fn horologium_json(horo: &UsageHorologium, has_keeping: bool) -> String {
    let stops = Json::Arr(
        horo.stops
            .iter()
            .map(|s| {
                let mut obj = Obj::new()
                    .str("slug", &s.slug)
                    .str("name", &s.name)
                    .str("init", &s.init)
                    .str("clock", &s.clock)
                    .str("angle", &s.angle)
                    .str("sign", &s.sign)
                    .field("matins", Json::Bool(s.is_matins))
                    .int("count", s.count)
                    .int("openPct", s.open_pct)
                    .str("openStr", &s.open_str)
                    .str("avgDay", &s.avg_day)
                    .field("lowN", Json::Bool(s.low_n))
                    .str("timelyStr", &s.timely_str)
                    .str("prayedStr", &s.prayed_str);
                if let Some(t) = s.timely_pct {
                    obj = obj.int("timelyPct", t);
                }
                if let Some(p) = s.prayed_pct {
                    obj = obj.int("prayedPct", p);
                }
                obj.build()
            })
            .collect(),
    );
    let value = Obj::new().int("openCeil", horo.open_ceil).field("hasKeeping", Json::Bool(has_keeping)).field("stops", stops).build();
    data_format::json::encode_compact(&value)
}

#[cfg(test)]
mod tests {
    use super::*;

    use presentation::usage::{DIMENSIONS, PRAYER_FORMS};

    const NONE: Corrections = Corrections { test_days: &[], released: &[] };

    fn row(day: &str, users: i64) -> UsageDay {
        UsageDay { day: day.into(), users, ..UsageDay::default() }
    }

    fn with(mut row: UsageDay, dimensions: &[(&str, i64)]) -> UsageDay {
        row.dimensions.extend(dimensions.iter().map(|(k, v)| (k.to_string(), *v)));
        row
    }

    fn num(s: &str) -> f64 {
        s.parse().unwrap()
    }

    fn data(rows: Vec<UsageDay>, days: i64, since: &str) -> UsageData {
        usage_data(rows, days, Some(since), &DIMENSIONS, &NONE)
    }

    // Newest first: today (Tuesday 6 October 2026), then `completed` days counting back.
    fn days(today: i64, completed: &[i64]) -> Vec<UsageDay> {
        let start = Date::new(2026, 10, 6);
        std::iter::once(today)
            .chain(completed.iter().copied())
            .enumerate()
            .map(|(i, n)| row(&presentation::date_slug(start.add_days(-(i as i32))), n))
            .collect()
    }

    #[test]
    fn hamilton_percentages_sum_to_100() {
        for counts in [&[17, 6, 30, 46][..], &[1, 1, 1], &[544, 241, 101, 118], &[50, 50]] {
            let pcts = hamilton_pct(counts);
            assert_eq!(pcts.iter().sum::<i64>(), 100, "{counts:?} -> {pcts:?}");
        }
        assert_eq!(hamilton_pct(&[0, 0, 0]), [0, 0, 0]);
    }

    // Build 105 reaches Android's readers over five days beside 100, which was already out when
    // the record begins; a few readers keep a build too old to say its number.
    #[test]
    fn app_builds_say_how_soon_readers_had_them() {
        let builds: [(i64, i64); 10] = [(19, 0), (18, 0), (16, 0), (12, 4), (8, 8), (4, 12), (0, 16), (0, 16), (0, 16), (0, 16)];
        let rows = days(20, &[20; 9])
            .into_iter()
            .zip(builds)
            .map(|(r, (new, old))| {
                let mut dims = vec![("client:android", 20)];
                dims.extend([("build:android:105", new), ("build:android:100", old)].into_iter().filter(|d| d.1 > 0));
                with(r, &dims)
            })
            .collect();
        let d = data(rows, 30, "2026-09-01");
        assert_eq!(d.builds.len(), 1, "iOS reported no build");
        assert_eq!(d.builds_day, "Oct 5");
        let app = &d.builds[0];
        assert_eq!(app.name, "Android app");
        let shown: Vec<_> = app
            .builds
            .iter()
            .map(|b| (b.build, b.first.as_str(), b.exact.as_str(), b.now.as_str(), b.half.as_str(), b.most.as_str()))
            .collect();
        // On Oct 5, all 18 numbered readers had moved to 105 (100 had 0 active readers on Oct 5 so is omitted).
        assert_eq!(shown, [(105, "Oct 1", "90%", "90%", "2 days", "4 days")]);
        assert_eq!((app.earlier.as_str(), app.older.as_str()), ("", "10%"));
        assert_eq!(app.summary, "Android #105+ 90%");
        let html = crate::Pages::new(|name| crate::links::static_url(name, "test")).unwrap().usage(&d).unwrap();
        assert!(html.contains("Release &amp; telemetry health") && html.contains("Android app"), "{html}");
    }

    // Rapid Android closed-track builds (1-2 testers each, plus a today-only upload and dead
    // builds) must never evict the production majority builds from the main table.
    #[test]
    fn android_closed_track_builds_do_not_evict_production() {
        let mut rows = days(47, &[47; 20]);
        for (i, r) in rows.iter_mut().enumerate() {
            let mut dims = vec![("client:android", 47)];
            match i {
                0 => dims.extend([
                    ("build:android:2477", 1),
                    ("build:android:2437", 1),
                    ("build:android:2290", 24),
                    ("build:android:2240", 9),
                ]),
                1 => dims.extend([
                    // Dec 12 snapshot: 3 active closed-track builds (<10%), 3 production builds, 1 tiny older, 5 unnumbered.
                    ("build:android:2437", 1),
                    ("build:android:2375", 2),
                    ("build:android:2367", 2),
                    ("build:android:2290", 24),
                    ("build:android:2240", 9),
                    ("build:android:2180", 3),
                    ("build:android:2100", 1),
                ]),
                2 => dims.extend([
                    ("build:android:2379", 1),
                    ("build:android:2362", 1),
                    ("build:android:2290", 20),
                    ("build:android:2240", 15),
                ]),
                3..=10 => dims.extend([("build:android:2290", 10), ("build:android:2240", 25), ("build:android:2180", 7)]),
                _ => dims.extend([("build:android:2180", 30)]),
            }
            *r = with(r.clone(), &dims);
        }
        let d30 = data(rows.clone(), 30, "2026-09-01");
        let d7 = data(rows, 7, "2026-09-01");
        assert_eq!(d30.builds, d7.builds, "build fleet snapshot must be invariant across window tabs");

        let app = &d30.builds[0];
        let prod: Vec<u32> = app.builds.iter().map(|b| b.build).collect();
        let test_builds: Vec<u32> = app.testing.iter().map(|b| b.build).collect();
        assert_eq!(prod, [2290, 2240, 2180], "production builds stay in the main table");
        assert_eq!(test_builds, [2477, 2437, 2375, 2367], "dead builds 2379/2362 omitted; testing builds grouped");
        assert!(app.testing[0].today_only && app.testing[0].exact == "0%");
        assert_eq!(app.testing_summary, "4 builds (#2367–#2477) · 11% combined");
        assert_eq!(app.summary, "Android #2290+ 62% (+4 testing)");
        assert_eq!((app.earlier.as_str(), app.earlier_count, app.older.as_str()), ("2%", 1, "11%"));
        let seg_sum: f64 = app.segments.iter().map(|s| num(&s.width)).sum();
        assert!((seg_sum - 100.0).abs() < 0.2, "fleet segments must sum to 100%: {seg_sum}");
    }

    // Staged 20% rollout above intermediate 1-tester closed-track stragglers preserves main production
    // and accounts explicitly for intermediate builds in `between`.
    #[test]
    fn staged_rollout_and_intermediate_stragglers_preserve_main_production() {
        let mut rows = days(100, &[100; 10]);
        for (i, r) in rows.iter_mut().enumerate() {
            let mut dims = vec![("client:android", 100)];
            if i == 1 {
                dims.extend([
                    ("build:android:2437", 2),
                    ("build:android:2390", 15),
                    ("build:android:2385", 1),
                    ("build:android:2370", 1),
                    ("build:android:2320", 53),
                    ("build:android:2250", 11),
                ]);
            } else if i >= 2 {
                dims.extend([("build:android:2320", 70), ("build:android:2250", 15)]);
            }
            *r = with(r.clone(), &dims);
        }
        let d = data(rows, 30, "2026-09-01");
        let app = &d.builds[0];
        assert_eq!(app.testing.iter().map(|b| b.build).collect::<Vec<_>>(), [2437]);
        assert_eq!(app.builds.iter().map(|b| b.build).collect::<Vec<_>>(), [2390, 2320, 2250]);
        assert_eq!((app.between.as_str(), app.between_count), ("2%", 2));
        assert_eq!(app.summary, "Android #2390+ 17%, #2320+ 72% (+1 testing)");
    }

    // A tiny fleet where no build meets >= 3 && >= 10% still falls back cleanly without an empty table.
    #[test]
    fn tiny_fleet_falls_back_gracefully() {
        let rows: Vec<UsageDay> = days(4, &[4; 4])
            .into_iter()
            .map(|r| with(r, &[("client:android", 4), ("build:android:102", 2), ("build:android:101", 2)]))
            .collect();
        let d = data(rows, 7, "2026-09-01");
        let app = &d.builds[0];
        assert!(app.testing.is_empty());
        assert_eq!(app.builds.len(), 2);
        assert_eq!(app.builds[0].exact, "2 of 4");
        assert_eq!(app.builds[1].now, "4 of 4");
    }

    // A build first counted today (`208`) sits in `testing` with 0% on yesterday's snapshot so it
    // never mixes today's counts into yesterday's shares, while `207` (30%) leads the main table.
    #[test]
    fn app_build_shares_are_read_from_one_day() {
        let rows: Vec<UsageDay> = days(30, &[30; 9])
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                let mut dims = vec![("client:ios", 30)];
                match i {
                    0 => dims.extend([("build:ios:208", 5), ("build:ios:207", 9)]),
                    1 => dims.extend([
                        ("build:ios:207", 9),
                        ("build:ios:206", 1),
                        ("build:ios:205", 1),
                        ("build:ios:204", 1),
                        ("build:ios:203", 1),
                        ("build:ios:202", 1),
                        ("build:ios:201", 1),
                    ]),
                    2 => dims.extend([("build:ios:207", 3)]),
                    _ => {}
                }
                with(r, &dims)
            })
            .collect();
        let d = data(rows, 30, "2026-09-01");
        let app = &d.builds[0];
        assert_eq!(app.name, "iOS app");
        assert_eq!(app.testing.len(), 1);
        assert_eq!((app.testing[0].build, app.testing[0].now.as_str(), app.testing[0].today_only), (208, "0%", true));
        assert_eq!(app.builds.iter().map(|b| (b.build, b.exact.as_str(), b.now.as_str())).collect::<Vec<_>>(), [(207, "30%", "30%")]);
        // 206..201 (6 single-user older builds = 20%) and 15 of 30 unnumbered (50%).
        assert_eq!((app.earlier.as_str(), app.earlier_count, app.older.as_str()), ("20%", 6, "50%"));
    }

    #[test]
    fn chart_runs_oldest_first_on_a_round_scale() {
        let d = data(vec![row("2026-09-05", 3), row("2026-09-04", 12), row("2026-09-03", 0)], 7, "2026-09-01");
        assert_eq!(d.max, 12);
        assert!(d.chart[0].title.starts_with("Sep 3:") && d.chart[2].today && d.rows[0].day == "2026-09-05", "chart and table order");
        assert_eq!(d.ticks.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["0", "5", "10", "15"]);
        assert_eq!(d.grid_path, "M0 160H720 M0 106.67H720 M0 53.33H720 M0 0H720");
        for bar in &d.chart {
            let (x, width, height) = (num(&bar.x), num(&bar.width), num(&bar.height));
            assert!((0.0..=160.0).contains(&height) && x >= 0.0 && x + width <= 720.0, "bar outside plot: {bar:?}");
            assert!(!bar.split && bar.new_height == "0", "a split drawn before new readers were told apart: {bar:?}");
        }
        assert_eq!(d.chart[1].title, "Sep 4: 12 readers");
        assert_eq!(d.dates.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["Sep 3", "Today"]);
        for (max, want) in [(0, (1, 1)), (4, (4, 1)), (7, (8, 2)), (76, (80, 20)), (105, (150, 50)), (400, (400, 100)), (401, (600, 200))] {
            assert_eq!(scale(max), want, "{max}");
        }
        let empty = usage_data(vec![row("2026-09-05", 0)], 7, None, &DIMENSIONS, &NONE);
        assert!(empty.max == 0 && num(&empty.chart[0].height) == 0.0, "empty report implies activity");
        assert_eq!(usage_data(vec![], 7, None, &DIMENSIONS, &NONE).headline_rest, "No visits recorded yet.");
        let crossing = data(vec![row("2026-01-02", 1), row("2026-01-01", 1), row("2025-12-31", 1)], 7, "2025-12-31");
        assert_eq!((crossing.first_date.as_str(), crossing.last_date.as_str()), ("Dec 31, 2025", "Jan 2"));
    }

    #[test]
    fn days_before_collection_are_absent_not_quiet() {
        let rows = vec![row("2026-09-05", 2), row("2026-09-04", 10), row("2026-09-03", 6), row("2026-09-02", 0), row("2026-09-01", 0)];
        let d = data(rows, 7, "2026-09-03");
        assert_eq!((d.recorded_days, d.rows.len(), d.chart.len(), d.first_date.as_str()), (3, 3, 3, "Sep 3"));
        assert_eq!((d.headline_figure.as_str(), d.headline_rest.as_str()), ("8 readers a day", " over 2 completed days."));
        assert_eq!((d.rows[0].label.as_str(), d.rows[0].weekday.as_str()), ("Sep 5", "Sat"));
        assert!(d.rolling_path.is_empty(), "a seven-day line drawn from three days");
        let tabs: Vec<(i64, &str, bool)> = d.tabs.iter().map(|t| (t.days, t.label.as_str(), t.current)).collect();
        assert_eq!(tabs, [(7, "Since Sep 3", true)]);
        let d = data(days(0, &[1; 40]), 90, "2026-08-27");
        let tabs: Vec<(i64, &str, bool)> = d.tabs.iter().map(|t| (t.days, t.label.as_str(), t.current)).collect();
        assert_eq!(tabs, [(7, "7 days", false), (30, "30 days", false), (90, "Since Aug 27", true)]);
        let d = data(days(0, &[1; 29]), 30, "2026-09-07");
        let tabs: Vec<(i64, &str, bool)> = d.tabs.iter().map(|t| (t.days, t.label.as_str(), t.current)).collect();
        assert_eq!(tabs, [(7, "7 days", false), (30, "Since Sep 7", true)]);
        let d = data(days(0, &[1; 40]), 38, "2026-08-27");
        assert_eq!(d.dates.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["Aug 30", "Today"]);
        let d = data(days(0, &[1; 40]), 365, "2026-08-27");
        assert!(d.tabs[2].current, "a longer window than the record is the whole record");
    }

    #[test]
    fn the_headline_sets_last_week_against_the_week_before() {
        let headline = |rows: Vec<UsageDay>| {
            let d = data(rows, 7, "2026-01-01");
            format!("{}{}", d.headline_figure, d.headline_rest)
        };
        let weeks = |now: i64, before: i64| [vec![now; 7], vec![before; 7]].concat();
        assert_eq!(headline(days(500, &weeks(20, 10))), "20 readers a day over the last 7 days, up from 10 the 7 before.");
        assert_eq!(headline(days(0, &weeks(9, 15))), "9 readers a day over the last 7 days, down from 15 the 7 before.");
        // Sample-size-aware significance: 9 vs 12 (1.7σ) is noise, whereas 151 vs 183 (4.6σ, -17.5%) is a real drop.
        assert_eq!(headline(days(0, &weeks(9, 12))), "9 readers a day over the last 7 days, about level with the 7 before (12).");
        assert_eq!(headline(days(0, &weeks(151, 183))), "151 readers a day over the last 7 days, down from 183 the 7 before.");
        assert_eq!(headline(days(0, &weeks(36, 33))), "36 readers a day over the last 7 days, about level with the 7 before (33).");
        assert_eq!(headline(days(0, &weeks(4, 0))), "4 readers a day over the last 7 days, up from 0 the 7 before.");
        assert_eq!(headline(days(0, &weeks(0, 0))), "0 readers a day over the last 7 days, about level with the 7 before (0).");
        assert_eq!(headline(days(0, &[6; 9])), "6 readers a day over the last 7 days.");
        assert_eq!(headline(days(0, &[3, 5])), "4 readers a day over 2 completed days.");
        assert_eq!(headline(days(3, &[])), "No completed days yet.");
        let d = data(days(7, &[vec![40; 7], vec![30; 7], vec![20; 7], vec![10; 7], vec![99; 7]].concat()), 7, "2026-01-01");
        assert_eq!((d.tiles[0].value.as_str(), d.tiles[0].note.as_str()), ("40", "4 weeks: 10 · 20 · 30 · 40"));
        assert_eq!(d.tiles[0].bars, ["25", "50", "75", "100"]);
        let today = d.tiles.last().unwrap();
        assert_eq!(
            (today.label.as_str(), today.value.as_str(), today.note.as_str()),
            ("Today so far", "7", "Yesterday 40 · last Tuesday 40")
        );
    }

    #[test]
    fn returning_and_new_readers_over_the_last_week() {
        let mut rows = days(9, &[10; 16]);
        for (i, row) in rows.iter_mut().enumerate().take(15) {
            let new = if i <= 7 { 3 } else { 1 };
            row.dimensions.extend([("visit:first".to_string(), new), ("visit:returning".to_string(), 10 - new)]);
            row.dimensions.extend([("new-client:browser".to_string(), new - 1), ("new-client:android".to_string(), 1)]);
        }
        let d = data(rows, 7, "2026-01-01");
        let tiles: Vec<(&str, &str, &str)> = d.tiles.iter().map(|t| (t.label.as_str(), t.value.as_str(), t.note.as_str())).collect();
        assert_eq!(tiles[1], ("Returning, a day", "7", "9 the 7 days before"));
        assert_eq!(tiles[2], ("New, a day", "3", "21 in 7 days"));
        assert_eq!(d.tiles[2].sub_note, "7 the 7 days before");
        assert_eq!(d.rows.iter().map(|r| r.new_readers).collect::<Vec<_>>(), [Some(3); 7]);
        let d = data(days(0, &[5; 20]), 30, "2026-01-01");
        assert!(d.rows.iter().chain(&d.more_rows).all(|r| r.new_readers.is_none()) && d.tiles.len() == 2);
        assert!(d.chart_plain && !d.chart_split);
    }

    #[test]
    fn bars_split_into_returning_and_new() {
        let rows = vec![
            with(row("2026-10-06", 8), &[("visit:first", 2), ("visit:returning", 6)]),
            with(row("2026-10-05", 10), &[("visit:first", 5), ("visit:returning", 5)]),
            row("2026-10-04", 10),
        ];
        let d = data(rows, 7, "2026-10-04");
        let bars: Vec<(bool, &str, &str, &str)> =
            d.chart.iter().map(|b| (b.split, b.height.as_str(), b.new_height.as_str(), b.title.as_str())).collect();
        assert_eq!(bars[0], (false, "160", "0", "Oct 4: 10 readers"));
        assert_eq!(bars[1], (true, "160", "80", "Oct 5: 10 readers, 5 new"));
        assert_eq!(bars[2], (true, "128", "32", "Oct 6: 8 readers, 2 new"));
        assert!(d.chart_split && d.chart_plain && !d.chart_excluded);
    }

    #[test]
    fn test_devices_are_shown_but_never_averaged() {
        let corrections = Corrections { test_days: &[("2026-10-03", "a crawl")], released: &[("ios", "2026-10-05", "review devices")] };
        let mut rows = days(4, &[20; 14]);
        rows[3].users = 120;
        rows[3].hours = [90; 7];
        for row in &mut rows {
            row.dimensions.extend(
                [("client:ios", 6), ("new-client:ios", 4), ("client:browser", 14), ("visit:first", 5), ("visit:returning", 15)]
                    .map(|(k, v)| (k.to_string(), v)),
            );
        }
        let d = usage_data(rows, 7, Some("2026-01-01"), &DIMENSIONS, &corrections);
        let table: Vec<(i64, Option<i64>, bool)> = d.rows.iter().map(|r| (r.users, r.new_readers, r.excluded)).collect();
        assert_eq!(
            table[..5],
            [(4, Some(5), false), (20, Some(5), false), (14, Some(1), false), (114, Some(1), true), (14, Some(1), false)]
        );
        assert_eq!(d.headline_figure, "15 readers a day");
        assert_eq!(d.max, 20, "the crawl set the scale");
        let crawl = &d.chart[3];
        assert!(crawl.excluded && crawl.height == "160" && crawl.title == "Oct 3: 114 readers, 1 new (a crawl)", "{crawl:?}");
        assert!(d.chart_excluded);
        assert_eq!(d.readers, 4 + 20 + 14 * 4, "the period's readers");
        assert_eq!(d.opens[1].detail, "0", "the crawl's hours were counted");
        let ios = &d.clients[3];
        assert_eq!((ios.name.as_str(), ios.now.as_str(), ios.new), ("iOS app, since Oct 5", "6", 4));
        assert_eq!(d.tiles[2].note, "10 in 7 days");
        assert_eq!(d.corrections.len(), 2);
        assert!(
            d.corrections[0].starts_with("Oct 3: a crawl.") && d.corrections[1].starts_with("iOS app before Oct 5: review devices."),
            "{:?}",
            d.corrections
        );
        let d = usage_data(days(4, &[20; 3]), 7, Some("2026-10-05"), &DIMENSIONS, &corrections);
        assert!(d.corrections.is_empty());
    }

    #[test]
    fn seven_day_line_follows_the_bars() {
        let mut completed = vec![14; 7];
        completed.extend([7; 30]);
        let d = data(days(1, &completed), 30, "2026-01-01");
        let points: Vec<(f64, f64)> = d
            .rolling_path
            .split(['M', 'L'])
            .filter(|p| !p.trim().is_empty())
            .map(|p| {
                let mut xy = p.split_whitespace().map(num);
                (xy.next().unwrap(), xy.next().unwrap())
            })
            .collect();
        assert_eq!(points.len(), 29);
        assert!(points.windows(2).all(|w| w[0].0 < w[1].0), "line runs oldest to newest");
        let y = |avg: f64| 160.0 - 160.0 * avg / 15.0;
        assert_eq!(points[0].1, num(&format_float(y(7.0))));
        assert_eq!(points[28].1, num(&format_float(y(14.0))));
        let bar = &d.chart[28];
        assert_eq!(points[28].0, num(&bar.x) + num(&bar.width) / 2.0, "a point sits over its day's bar");
        assert_eq!((d.rows.len(), d.more_rows.len(), d.chart.len()), (14, 16, 30), "lookback days are not shown");
        assert_eq!(d.rows.iter().filter(|r| r.week_start).map(|r| r.label.as_str()).collect::<Vec<_>>(), ["Oct 5", "Sep 28"]);
        assert_eq!(d.dates.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["Sep 7", "Oct 1", "Today"]);
    }

    #[test]
    fn what_readers_open_is_a_share_of_readers() {
        let rows = vec![
            UsageDay { hours: [4, 1, 0, 0, 0, 0, 0], matins: 3, ordo: 2, reminders: 1, ..row("2026-09-05", 10) },
            with(
                UsageDay { hours: [4, 0, 0, 0, 0, 5, 0], ordo: 3, ..row("2026-09-04", 10) },
                &[
                    ("offices:1", 3),
                    ("offices:2", 2),
                    ("offices:5", 1),
                    ("appearance:apse", 6),
                    ("appearance:nave", 2),
                    ("prayer-form:private", 7),
                    ("prayer-form:priest", 2),
                    ("prayer-form:deacon", 1),
                ],
            ),
        ];
        let d = data(rows.clone(), 7, "2026-09-04");
        let opens: Vec<(&str, &str, &str, &str)> = d
            .opens
            .iter()
            .chain(&d.opens_extra)
            .map(|o| (o.name.as_str(), o.value.as_str(), o.detail.as_str(), o.width.as_str()))
            .collect();
        assert_eq!(opens[0], ("matins", "15%", "3", "38"));
        assert_eq!(opens[1], ("lauds", "40%", "8", "100"));
        assert_eq!(opens[6], ("vespers", "25%", "5", "63"));
        assert_eq!(opens[3], ("terce", "0%", "0", "0"));
        assert_eq!(opens[8..], [("ordo", "25%", "5", "63"), ("reminders", "5%", "1", "13")]);
        assert_eq!(d.readers, 20);
        assert!(d.offices_note.is_empty());
        let settings: Vec<(&str, &str, &str)> = d.settings.iter().map(|o| (o.name.as_str(), o.value.as_str(), o.detail.as_str())).collect();
        assert_eq!(settings, [("Appearance", "75%", "Apse (dark)"), ("Prayer form", "30%", "clerical: priest 20%, deacon 10%")]);
        let mut later =
            vec![with(row("2026-09-07", 4), &[("offices:1", 4)]), with(row("2026-09-06", 10), &[("offices:1", 1), ("offices:3", 4)])];
        later.extend(rows);
        later.push(row("2026-09-03", 0));
        assert!(data(later, 7, "2026-09-03").offices_note.is_empty());
        let mut week: Vec<UsageDay> = (0..9)
            .map(|i| with(row(&presentation::date_slug(Date::new(2026, 9, 13).add_days(-i)), 10), &[("offices:1", 1), ("offices:3", 4)]))
            .collect();
        week.push(row("2026-09-04", 0));
        assert_eq!(
            data(week, 7, "2026-09-04").offices_note,
            "Since Sep 7, 50% of readers opened an hour, 2.6 each on average: one hour 20%, two 0%, three 80%, four or more 0%."
        );
        let d = data(vec![row("2026-09-05", 0)], 7, "2026-09-05");
        assert!(d.empty && d.opens.iter().all(|o| o.width == "0" && o.value == "—") && d.offices_note.is_empty() && d.settings.is_empty());
    }

    #[test]
    fn where_they_read_sets_a_week_against_the_one_before() {
        let mut rows = days(0, &[30; 14]);
        for (i, row) in rows.iter_mut().enumerate() {
            let android = if (1..=7).contains(&i) { 20 } else { 5 };
            row.dimensions
                .extend([("client:browser", 10), ("client:android", android), ("new-client:android", 2)].map(|(k, v)| (k.to_string(), v)));
        }
        let d = data(rows.clone(), 7, "2026-01-01");
        let clients: Vec<(&str, &str, &str, &str, &str, &str, i64)> = d
            .clients
            .iter()
            .map(|c| (c.name.as_str(), c.now.as_str(), c.before.as_str(), c.direction.as_str(), c.width.as_str(), c.mark.as_str(), c.new))
            .collect();
        assert_eq!(clients[0], ("Browser tab", "10", "10", "", "50", "50", 0));
        assert_eq!(clients[2], ("Android app", "20", "5", "up", "100", "25", 14));
        assert_eq!(clients[3], ("iOS app", "0", "0", "", "0", "0", 0));
        rows.truncate(5);
        assert!(data(rows, 7, "2026-01-01").clients.is_empty());
    }

    #[test]
    fn a_weeks_readers_are_its_first_days_added_up() {
        let mut rows = days(10, &[10; 20]);
        let report = |row: &mut UsageDay, first: i64, month: i64| {
            row.dimensions.extend(
                [("week:first", first), ("week:again", 10 - first), ("month:first", month), ("month:again", 10 - month)]
                    .map(|(k, v)| (k.to_string(), v)),
            );
        };
        for (i, (first, month)) in [(4, 1), (9, 2), (1, 3), (1, 4), (2, 6), (3, 10), (5, 0)].into_iter().enumerate() {
            report(&mut rows[i], first, month);
        }
        let d = data(rows.clone(), 7, "2026-01-01");
        let tiles: Vec<(&str, &str, &str)> = d.period_tiles.iter().map(|t| (t.label.as_str(), t.value.as_str(), t.note.as_str())).collect();
        assert_eq!(
            tiles,
            [
                ("Different readers, this week so far", "13", "Oct 5 – Oct 6"),
                ("Different readers, this month so far", "26", "Oct 1 – Oct 6")
            ]
        );
        assert!(d.period_note.is_empty(), "every reader reported: {}", d.period_note);
        for row in &mut rows[7..9] {
            report(row, 6, 0);
        }
        let d = data(rows.clone(), 7, "2026-01-01");
        let week = &d.period_tiles[0];
        assert_eq!(
            (week.label.as_str(), week.value.as_str(), week.note.as_str()),
            ("Different readers, last week", "24", "Sep 28 – Oct 4 · ~2.9 of 7 days each · this week so far 13")
        );
        for row in &mut rows[..2] {
            row.users = 12;
        }
        let d = data(rows.clone(), 7, "2026-01-01");
        assert_eq!(d.period_tiles[1].note, "Oct 1 – Oct 6 · 94% of its readers reporting");
        assert_eq!(d.period_tiles[0].note, "Sep 28 – Oct 4 · ~2.9 of 7 days each");
        assert_eq!(
            d.period_note,
            "A figure with a share beside it counts only the readers whose browser or app reports it, so it runs low. This week’s \
             figure waits until 90% of its readers have a browser or app that reports it: 83% so far."
        );
        for key in ["month:first", "month:again"] {
            rows[5].dimensions.remove(key);
        }
        let d = data(rows.clone(), 7, "2026-01-01");
        let month = &d.period_tiles[1];
        assert_eq!(
            (month.label.as_str(), month.value.as_str(), month.note.as_str()),
            ("Different readers since Oct 2", "16", "Not the whole month: Oct 2 – Oct 6 · 93% of its readers reporting")
        );
        rows[5].users = 0;
        assert_eq!(data(rows.clone(), 7, "2026-01-01").period_tiles[1].label, "Different readers, this month so far");
        for row in &mut rows[2..9] {
            row.users = 11;
        }
        assert_eq!(
            data(rows.clone(), 7, "2026-01-01").period_tiles[0].note,
            "Sep 28 – Oct 4 · ~2.9 of 7 days each · 91% of its readers reporting"
        );
        for row in &mut rows[..9] {
            row.users = 30;
        }
        let d = data(rows.clone(), 7, "2026-01-01");
        assert!(d.period_tiles.is_empty());
        assert_eq!(
            d.period_note,
            "This week’s and this month’s figures wait until 90% of their readers have a browser or app that reports them: 33% \
             so far."
        );
        assert!(data(days(10, &[10; 20]), 7, "2026-01-01").period_tiles.is_empty());
    }

    #[test]
    fn a_withheld_periods_share_is_rounded_down_and_a_last_week_withheld_says_so() {
        let mut rows = days(100, &[100; 20]);
        rows[0].dimensions.insert("week:first".into(), 89);
        rows[1].dimensions.insert("week:first".into(), 90);
        let d = data(rows, 7, "2026-01-01");
        assert!(d.period_tiles.is_empty());
        assert_eq!(d.withheld_periods[0].pct, 89);
        assert_eq!(d.period_note, "This week’s figure waits until 90% of its readers have a browser or app that reports it: 89% so far.");
        let mut rows = days(10, &[10; 20]);
        for row in &mut rows[2..9] {
            row.dimensions.insert("week:first".into(), 5);
        }
        let d = data(rows, 7, "2026-01-01");
        assert!(d.period_tiles.is_empty());
        assert_eq!(d.period_note, "Last week’s figure waits until 90% of its readers have a browser or app that reports it: 50% so far.");
    }

    #[test]
    fn how_they_keep_the_hours() {
        let rows = vec![
            with(row("2026-11-20", 50), &[("version:2", 50), ("reported:lauds", 40), ("prayed:lauds", 40)]),
            with(
                row("2026-11-19", 20),
                &[
                    ("version:2", 10),
                    ("reported:lauds", 8),
                    ("timely:lauds", 6),
                    ("prayed:lauds", 2),
                    ("tenure:week", 2),
                    ("tenure:month", 3),
                    ("tenure:longer", 5),
                    ("last-week:1", 1),
                    ("last-week:7", 3),
                    ("visit:first", 4),
                    ("new-offices:1", 2),
                    ("new-offices:3", 1),
                    ("offline:yes", 1),
                    ("reminder:on", 1),
                    ("reminder:off", 3),
                ],
            ),
            with(row("2026-11-18", 10), &[("version:2", 2), ("reported:lauds", 2), ("visit:first", 2), ("new-offices:1", 2)]),
            row("2026-11-17", 0),
        ];
        let d = data(rows, 7, "2026-11-17");
        assert_eq!(
            d.habits_note,
            "Reported by 40% of the period’s readers: a browser or app says these once it has the version that counts them."
        );
        let lauds = &d.keeping[0];
        assert_eq!((lauds.reported, lauds.timely.as_str(), lauds.prayed.as_str()), (10, "6 of 10", "2 of 10"));
        assert_eq!(d.keeping[1].timely, "—");
        let habits: Vec<(&str, &str, &str)> = d.habits.iter().map(|o| (o.name.as_str(), o.value.as_str(), o.detail.as_str())).collect();
        assert_eq!(
            habits,
            [
                ("In their first week", "20%", "of 10 who said; 30% in their first month, 50% longer"),
                ("Four or more days last week", "75%", "of 4 back for a new week; one day 25%, two or three 0%, all seven 75%"),
                ("New readers who opened an hour", "75%", "of 4 on their first day, 1.7 hours each"),
                ("Opened an hour that went uncounted", "8%", "since their last report: no network, or no answer"),
                ("Reminders on, in the apps", "25%", "of 4 app readers"),
            ]
        );
        let d = data(days(0, &[5; 9]), 7, "2026-01-01");
        assert!(d.habits_note.is_empty() && d.keeping.is_empty() && d.habits.is_empty() && !d.has_keeping);
    }

    #[test]
    fn liturgical_rhythm_guards_against_launch_spikes_and_detects_depth_lift() {
        // 16 days ending Nov 10; Nov 2 is All Souls' Day with +80% prayer depth, Oct 31 is a launch surge.
        let start = Date::new(2026, 11, 10);
        let mut rows: Vec<UsageDay> = (0..18)
            .map(|i| {
                let dt = start.add_days(-i);
                let iso = presentation::date_slug(dt);
                let mut r = with(
                    UsageDay { day: iso.clone(), users: 40, hours: [12, 8, 5, 5, 5, 11, 12], ordo: 6, ..UsageDay::default() },
                    &[("visit:first", 6), ("visit:returning", 34)],
                );
                if iso == "2026-11-02" {
                    r.liturgy = UsageLiturgy {
                        feast: "Commemoration of All the Faithful Departed (All Souls’ Day)".into(),
                        color: "black".into(),
                        rank: "d".into(),
                        ..UsageLiturgy::default()
                    };
                    r.hours = [24, 15, 11, 12, 12, 20, 16]; // 110 / 40 = 2.75 hrs/reader vs 1.45 pace
                } else if iso == "2026-10-31" {
                    // Launch surge: 75% new arrivals -> rejected by anti-launch guard!
                    r.liturgy = UsageLiturgy {
                        feast: "Vigil of All Saints".into(),
                        color: "violet".into(),
                        rank: "2cl".into(),
                        ..UsageLiturgy::default()
                    };
                    r.users = 80;
                    r.dimensions.insert("visit:first".into(), 60);
                    r.dimensions.insert("visit:returning".into(), 20);
                } else {
                    r.liturgy = UsageLiturgy { feast: "Feria".into(), color: "green".into(), ..UsageLiturgy::default() };
                }
                r
            })
            .collect();
        // Mark today (index 0) normal.
        rows[0].users = 20;
        let d = data(rows, 30, "2026-09-01");
        assert!(d.rhythm.has_content);
        assert_eq!(d.rhythm.observances.len(), 1, "only All Souls qualifies; launch surge rejected: {:?}", d.rhythm.observances);
        assert_eq!(d.rhythm.observances[0].feast, "All Souls’ Day");
    }

    #[test]
    fn safe_script_json_escapes_script_and_comment_closers() {
        let escaped = safe_script_json(r#"{"a":"</script><!--"}"#.into());
        assert_eq!(escaped, r#"{"a":"\u003c/script>\u003c!--"}"#);
        assert!(!escaped.contains('<'));
    }

    #[test]
    fn enrich_table_rows_caps_octave_rails_at_fold_boundary() {
        let mut rows = days(10, &[10; 18]);
        for row in &mut rows {
            row.liturgy = UsageLiturgy {
                feast: "Octave".into(),
                color: "white".into(),
                rail_color: "white".into(),
                bound_prev: true,
                bound_next: true,
                ..UsageLiturgy::default()
            };
        }
        // Clear rail color on row 4 so neighbors 3 and 5 must not bind into an uncolored row.
        rows[4].liturgy.rail_color.clear();
        let enriched = enrich_table_rows(&rows);
        assert!(!enriched[0].rail_up, "Today must not extend rail upward into thead");
        assert!(enriched[0].rail_down);
        assert!(enriched[1].rail_up);
        assert!(!enriched[3].rail_down, "must not bind downward into uncolored row");
        assert!(!enriched[4].rail_up && !enriched[4].rail_down);
        assert!(!enriched[5].rail_up, "must not bind upward into uncolored row");
        assert!(!enriched[TABLE_ROWS - 1].rail_down, "last row before fold must cap downward rail");
        assert!(!enriched[TABLE_ROWS].rail_up, "first row inside fold must cap upward rail");
        assert!(!enriched[enriched.len() - 1].rail_down, "final row must cap downward rail");
    }

    #[test]
    fn liturgical_rhythm_rejects_crawl_aftershock_and_checks_strict_sunday_majority() {
        // 30 days ending Sunday 2026-11-15: 4 full Mon–Sun weeks (Oct 19..Nov 15), plus Today = Nov 16.
        let start = Date::new(2026, 11, 16);
        let build_weeks = |dip_weeks: usize| -> Vec<UsageDay> {
            (0..31)
                .map(|i| {
                    let dt = start.add_days(-i);
                    let iso = presentation::date_slug(dt);
                    let wd = dt.weekday().number(); // 0=Sun..6=Sat
                    let wk_idx = ((i - 1).max(0) / 7) as usize;
                    let mut r = with(
                        UsageDay { day: iso.clone(), users: 40, hours: [12, 8, 8, 8, 8, 12, 10], ordo: 6, ..UsageDay::default() },
                        &[("visit:first", 6), ("visit:returning", 34)],
                    );
                    r.liturgy = UsageLiturgy { feast: "Feria".into(), color: "green".into(), ..UsageLiturgy::default() };
                    if wd == 0 && i > 0 {
                        r.liturgy =
                            UsageLiturgy { feast: "Sunday".into(), color: "green".into(), rank: "2cl".into(), ..UsageLiturgy::default() };
                        if wk_idx < dip_weeks {
                            r.hours = [12, 8, 4, 4, 4, 12, 16]; // midday 10% < 20% weekdays; Compline 40% > 25%
                        } else {
                            r.hours = [12, 8, 10, 10, 10, 12, 8]; // midday 25% > 20%; Compline 20% < 25%
                        }
                    }
                    r
                })
                .collect()
        };

        // 2 of 4 weeks is a tie (not a strict majority): must use neutral "averaged" copy.
        let d_tie = data(build_weeks(2), 30, "2026-09-01");
        assert!(d_tie.rhythm.sunday_copy.contains("averaged"), "2/4 tie should not claim dipped: {}", d_tie.rhythm.sunday_copy);
        assert!(!d_tie.rhythm.sunday_copy.contains("dipped on 2 of 4"), "{}", d_tie.rhythm.sunday_copy);

        // 3 of 4 weeks is a strict majority with matching aggregate direction (14% vs 20% midday, 35% vs 25% Compline).
        let mut rows_maj = build_weeks(3);
        // Add a high-depth feast on 2026-11-02 right next to an excluded crawl on 2026-11-04 (2d apart -> rejected by ±3d guard).
        for r in &mut rows_maj {
            if r.day == "2026-11-02" {
                r.liturgy = UsageLiturgy {
                    feast: "Commemoration of All the Faithful Departed".into(),
                    color: "black".into(),
                    rank: "d".into(),
                    ..UsageLiturgy::default()
                };
                r.hours = [24, 15, 11, 12, 12, 20, 16];
            }
        }
        let corr = Corrections { test_days: &[("2026-11-04", "crawl")], released: &[] };
        let d_maj = usage_data(rows_maj, 30, Some("2026-09-01"), &DIMENSIONS, &corr);
        assert!(
            d_maj.rhythm.sunday_copy.contains("dipped on 3 of 4 Sundays") && d_maj.rhythm.sunday_copy.contains("rose on 3 of 4 Sundays"),
            "{}",
            d_maj.rhythm.sunday_copy
        );
        assert!(
            d_maj.rhythm.observances.iter().all(|o| o.day != "2026-11-02"),
            "±3d crawl-aftershock guard should suppress Nov 2 beside Nov 4 crawl: {:?}",
            d_maj.rhythm.observances
        );
    }

    #[test]
    fn builds_on_first_day_today_only_populates_main_table() {
        let rows = vec![with(row("2026-10-06", 5), &[("client:android", 5), ("build:android:101", 5)])];
        let d = data(rows, 7, "2026-10-06");
        assert_eq!(d.builds.len(), 1);
        let app = &d.builds[0];
        assert!(app.testing.is_empty());
        assert_eq!(app.builds.len(), 1);
        assert_eq!(app.builds[0].build, 101);
        assert!(app.builds[0].today_only);
        assert_eq!((app.builds[0].exact.as_str(), app.builds[0].now.as_str()), ("", ""));
        assert_eq!(app.summary, "Android #101 (today)");
        let html = crate::Pages::new(|name| crate::links::static_url(name, "test")).unwrap().usage(&d).unwrap();
        assert!(html.contains("Android #101 (today)") && html.contains("usage-today-pill") && html.contains("not yet"), "{html}");
    }

    #[test]
    fn trends_keep_scope_counts_and_chronological_dates() {
        let dimensions = [
            ("appearance:apse", 5),
            ("screen:mobile", 8),
            ("prayer-form:priest", 2),
            ("client:ios", 3),
            ("martyrology:hidden", 6),
            ("chant:on", 7),
            ("week:first", 9),
            ("offices:1", 4),
            ("offices:4", 2),
            ("offices:7", 1),
        ];
        let rows = vec![with(row("2026-09-14", 0), &dimensions), row("2026-09-13", 0)];
        let groups = trend_groups(&rows, &DIMENSIONS);
        assert_eq!(groups.len(), DIMENSIONS.len() - HOUR_FAMILIES.len() - 2);
        assert!(groups.iter().all(|g| g.key != "week" && g.key != "month"));
        for group in &groups {
            assert!(
                group.points[0].day == "2026-09-13"
                    && group.points[1].day == "2026-09-14"
                    && group.points.iter().all(|p| p.counts.len() == group.series.len()),
                "misaligned series: {group:?}"
            );
            assert!(group.points[0].counts.iter().all(|&c| c == 0), "missing observations invented: {group:?}");
        }
        let counts = |key: &str| groups.iter().find(|g| g.key == key).unwrap().points[1].counts.clone();
        assert_eq!(groups[0].key, "client", "the explorer opens on where they read");
        assert_eq!(counts("client"), [0, 0, 0, 3]);
        assert_eq!(counts("appearance"), [0, 5]);
        assert_eq!(counts("offices"), [4, 0, 0, 3]);
    }

    #[test]
    fn trend_json_matches_browser_contract() {
        let some = [Dimension { key: "appearance", values: &["nave", "apse"] }, Dimension { key: "prayer-form", values: PRAYER_FORMS }];
        let groups = trend_groups(&[row("2026-09-14", 0)], &some);
        assert_eq!(
            trend_json(&groups),
            r#"[{"Key":"prayer-form","Label":"Prayer form","Series":["Private","Deacon","Priest"],"Points":[{"Day":"2026-09-14","Counts":[0,0,0]}]},{"Key":"appearance","Label":"Appearance","Series":["Nave","Apse"],"Points":[{"Day":"2026-09-14","Counts":[0,0]}]}]"#
        );
        assert_eq!(
            trend_json(&trend_groups(&[], &DIMENSIONS[3..4])),
            r#"[{"Key":"client","Label":"Where they read","Series":["Browser tab","Home-screen web app","Android app","iOS app"],"Points":null}]"#
        );
    }
}
