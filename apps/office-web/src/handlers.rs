//! Page handlers: resolve the request to a liturgical day, drive the engine, and fill the view
//! models.

use axum::body::Body;
use axum::http::{HeaderMap, Method, Response, StatusCode, header};
use calendar::{Date, MoveableDates};
use jiff::tz::TimeZone;
use liturgy::{ElementType, OfficeElement, OfficeHour, PrayerForm};
use office::day::Day;
use office::prime::reads_martyrology;
use office::summary::{CommSummary, ordo_day};
use office::{ComposeOptions, Engine, HOUR_NAMES};
use presentation::feast::{FeastIndex, is_feast_id};
use presentation::rails::Rail;
use render_html::chant;
use render_html::links::{
    calendar_all_link, calendar_link, calendar_month_link, calendar_year_link, feast_from, feast_link, home_link, hour_link,
    preview_hour_link,
};
use render_html::view::{
    AboutData, CalendarData, Chrome, CommemorationRow, CourseRunView, DayRow, ErrorData, HomeData, HomeHourLink, HourData, HourHeader,
    LeaderForm, LinkRow, MonasticRow, MonthData, MonthLink, MonthStep, NotFoundData, PrivacyData, ReminderDay, ReminderHour,
    ReminderPeriod, ReminderRulePhrase, RemindersData, TabulaData, TabulaRow,
};

use crate::Server;
use crate::http::{Query, cookie, redirect, response, set};
use crate::web_time::{days_in, load_location, local, now_in, parse_date, unpadded_date};
use presentation::{
    MONTHS, REMINDER_DEFAULTS, Versicle, date_slug, day_heading, day_in_paschaltide, day_name, gilding_class, home_first_class,
    home_shows_versicle, hour_gloss, hour_versicle, invitation, long_date, month_name, rank_class, report_url, split_alias, title_case,
};

/// What a page handler reads from the request.
pub struct Req<'a> {
    pub method: &'a Method,
    pub headers: &'a HeaderMap,
    /// The decoded path (`r.URL.Path`).
    pub path: &'a str,
    pub query: &'a Query,
    /// The site's origin (`https://host`): the canonical host's when one is set.
    pub site: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HourView {
    Published,
    MatinsPreview,
    MatinsLessons,
}

fn missing_matins_reading(element: &OfficeElement) -> Option<&'static str> {
    match element.source_ref.as_str() {
        "ordinary/matins/lesson-placeholder" => Some("This lesson is not yet available."),
        "ordinary/matins/responsory-placeholder" => Some("This responsory is not yet available."),
        _ => None,
    }
}

/// Keep each gap in its place, without the full office's instruction to
/// end a lesson with the closing exchange. The separate Gospel is a Lesson too.
fn keep_matins_reading(element: &mut OfficeElement) -> bool {
    if let Some(notice) = missing_matins_reading(element) {
        element.text = notice.into();
        return true;
    }
    (element.kind == ElementType::Lesson && element.slot_ref != "matins-gospel")
        || matches!(element.kind, ElementType::Responsory | ElementType::ShortResponsory)
}

/// Home's hours. Vespers on an evening that already keeps the morrow carries the invitation's
/// gloss for it ("First Vespers of …"), which the page's script sets under "Pray Vespers" by the
/// reader's clock; its own note in the table stays "Evening prayer".
fn build_home_hours(date_slug: &str, current: &str, first_vespers: Option<&str>) -> Vec<HomeHourLink> {
    HOUR_NAMES
        .iter()
        .map(|slug| HomeHourLink {
            name: title_case(slug),
            slug: slug.to_string(),
            url: hour_link(slug, date_slug),
            is_current: *slug == current,
            note: hour_gloss(slug).to_string(),
            eve: match (*slug, first_vespers) {
                ("vespers", Some(feast)) => presentation::first_vespers_gloss(feast),
                _ => String::new(),
            },
        })
        .collect()
}

/// The hours either side of `hour`. Compline's next is the morrow's Lauds, so the last
/// page of the day does not end in a blank.
fn adjacent_hours(hour: &str, date: &str, tomorrow: &str) -> (String, String, String, String) {
    let mut out = (String::new(), String::new(), String::new(), String::new());
    if let Some(i) = HOUR_NAMES.iter().position(|slug| *slug == hour) {
        if i > 0 {
            out.0 = title_case(HOUR_NAMES[i - 1]);
            out.1 = hour_link(HOUR_NAMES[i - 1], date);
        }
        if i + 1 < HOUR_NAMES.len() {
            out.2 = title_case(HOUR_NAMES[i + 1]);
            out.3 = hour_link(HOUR_NAMES[i + 1], date);
        } else {
            out.2 = title_case(HOUR_NAMES[0]);
            out.3 = hour_link(HOUR_NAMES[0], tomorrow);
        }
    }
    out
}

/// An HTML page that revalidates on every request.
pub(crate) fn html(status: StatusCode, body: String) -> Response<Body> {
    let mut resp = response(status, body);
    set(&mut resp, header::CONTENT_TYPE, "text/html; charset=utf-8");
    set(&mut resp, header::CACHE_CONTROL, "no-cache");
    resp
}

/// Engrave at the column chant.js last measured, so a score need not change height on arrival.
pub(crate) fn chant_page(headers: &HeaderMap, body: String) -> Response<Body> {
    let body = match cookie(headers, chant::WIDTH_COOKIE).as_deref().and_then(chant::column_em) {
        Some(steps) => chant::at_width(&body, steps),
        None => body,
    };
    let mut resp = html(StatusCode::OK, body);
    set(&mut resp, header::VARY, "Cookie");
    resp
}

pub(crate) fn render_failed(e: &str) -> Response<Body> {
    eprintln!("render error: {e}");
    crate::http::http_error(presentation::FAILED_MESSAGE, StatusCode::INTERNAL_SERVER_ERROR)
}

/// The page of the feast a day keeps or commemorates as `id` and `name`, or empty, with the way
/// back to `from` (see `links::feast_from`).
pub fn feast_href(feasts: &FeastIndex, id: &str, name: &str, date: Date, from: &str) -> String {
    feasts.find(id, name, date).map(|e| feast_from(&e.id, from)).unwrap_or_default()
}

/// The `from` a feast link on the ordo carries: the ordo's row for `date`.
pub fn ordo_from(date: Date) -> String {
    format!("ordo-{}", date_slug(date))
}

fn comm_rows(comms: &[CommSummary], feasts: &FeastIndex, date: Date) -> Vec<CommemorationRow> {
    comms
        .iter()
        .map(|c| CommemorationRow {
            name: c.name.clone(),
            incipit: c.incipit.clone(),
            href: feast_href(feasts, "", &c.name, date, &ordo_from(date)),
        })
        .collect()
}

/// One month of the ordo: each day's row with the composed Lauds, Hours,
/// and Vespers digest. `days` are the month's days in order, `rails` their rails.
pub fn build_month(days: &[Day], rails: &[Rail], engine: &Engine, moveable: &MoveableDates, feasts: &FeastIndex) -> MonthData {
    let name = days.first().map(|d| month_name(d.date)).unwrap_or_default();
    let mut month = MonthData { name: name.to_string(), slug: name.to_lowercase(), days: Vec::new() };
    for (i, d) in days.iter().enumerate() {
        let o = ordo_day(d, engine, moveable);
        let rail = rails.get(i).copied().unwrap_or_else(|| Rail::alone(o.color));
        let mut row = DayRow {
            day_num: d.date.day(),
            weekday: d.date.weekday().name()[..3].to_string(),
            date_slug: date_slug(d.date),
            rank: o.rank,
            rank_full: o.rank_full,
            color: o.color.as_str().to_string(),
            color_class: format!("day-color-{}", rail.color.as_str()),
            rail_inset: rail.inset.map(|c| c.as_str().to_string()).unwrap_or_default(),
            bound_above: rail.above,
            bound_below: rail.below,
            lead_to: rail.lead_to.map(|c| c.as_str().to_string()).unwrap_or_default(),
            lead_from: rail.lead_from.map(|c| c.as_str().to_string()).unwrap_or_default(),
            feast_name: day_name(d),
            feast_href: d.celebration.as_ref().map(|c| feast_href(feasts, &c.id, &c.name, d.date, &ordo_from(d.date))).unwrap_or_default(),
            fast: o.fast,
            abstinence: o.abstinence,
            commemoration_hrefs: d.commemorations.iter().map(|c| feast_href(feasts, &c.id, &c.name, d.date, &ordo_from(d.date))).collect(),
            commemorations: o.commemorations,
            monastic: d
                .monastic
                .iter()
                .map(|m| MonasticRow {
                    heading: m.heading(),
                    rank: m.rank.abbrev().to_string(),
                    rank_full: m.rank.display_name().to_string(),
                    office: m.office.clone().unwrap_or_default(),
                })
                .collect(),
            hours_preces: o.hours_preces,
            vespers_note: o.vespers_note,
            ..DayRow::default()
        };
        if let Some(lauds) = o.lauds {
            row.benedictus_antiphon = lauds.gospel_ant;
            row.lauds_preces = lauds.preces;
            row.lauds_suffrage = lauds.suffrage;
            row.lauds_cross = lauds.cross;
            row.lauds_comms = comm_rows(&lauds.comms, feasts, d.date);
        }
        if let Some(vespers) = o.vespers {
            row.magnificat_antiphon = vespers.gospel_ant;
            row.vespers_preces = vespers.preces;
            row.vespers_suffrage = vespers.suffrage;
            row.vespers_cross = vespers.cross;
            row.vespers_comms = comm_rows(&vespers.comms, feasts, d.date);
        }
        // The day's commemorations open its office details; one its Lauds or Vespers names with
        // an antiphon is not named twice.
        let named = |c: &String| row.lauds_comms.iter().chain(&row.vespers_comms).any(|r| &r.name == c);
        let keep: Vec<bool> = row.commemorations.iter().map(|c| !named(c)).collect();
        let mut keep_href = keep.iter();
        row.commemoration_hrefs.retain(|_| *keep_href.next().unwrap_or(&true));
        let mut keep_name = keep.iter();
        row.commemorations.retain(|_| *keep_name.next().unwrap_or(&true));
        month.days.push(row);
    }
    month
}

/// The offline notice's words (`offline_page`), which sw.js's plain fallback repeats.
const OFFLINE_TITLE: &str = "You’re offline";
const OFFLINE_MESSAGE: &str = "This page hasn’t been saved on this device. The hours of the next two weeks, and the pages you’ve opened lately, are here without a connection.";
const OFFLINE_HOME: &str = "Go to today’s hours";

/// What the notice says of a date in an address that names no day: an impossible day of a
/// real month says so ("There is no February 30, 2026."); anything else says how an address
/// writes a date, by `today`'s. (A real day written without its zeros is sent on to its
/// address, [`unpadded_date`], and never reaches here.)
fn invalid_date(s: &str, today: Date) -> String {
    let parts: Vec<&str> = s.split('-').collect();
    let number = |p: &str, len: std::ops::RangeInclusive<usize>| {
        (len.contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<u32>().ok()).flatten()
    };
    if let [y, m, d] = parts[..]
        && let (Some(year), Some(month @ 1..=12), Some(day @ 1..=99)) = (number(y, 4..=4), number(m, 1..=2), number(d, 1..=2))
        && day > days_in(month, year as i32)
    {
        let name = month_name(Date::new(year as i32, month as i32, 1));
        return format!("There is no {name} {day}, {year}.");
    }
    let shown: String = s.chars().take(60).collect();
    let shown = if shown.len() < s.len() { format!("{shown}…") } else { shown };
    format!("“{shown}” is not a date. Dates in an address are written year-month-day, like {}.", date_slug(today))
}

/// Which ordo page a URL names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OrdoView {
    Year,
    Month(u32),
    All,
}

impl OrdoView {
    fn name(self) -> &'static str {
        match self {
            OrdoView::Year => "year",
            OrdoView::Month(_) => "month",
            OrdoView::All => "all",
        }
    }
}

/// A month path segment: exactly two digits, "01" to "12".
fn month_segment(s: &str) -> Option<u32> {
    if s.len() != 2 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok().filter(|m| (1..=12).contains(m))
}

/// A month named the way a reader might type it, "9" or "September", for a
/// redirect to its canonical two-digit page.
fn loose_month(s: &str) -> Option<u32> {
    if let Ok(m) = s.parse::<u32>()
        && s.len() == 1
        && m >= 1
    {
        return Some(m);
    }
    MONTHS.iter().zip(1..).find(|(name, _)| name.eq_ignore_ascii_case(s) || name[..3].eq_ignore_ascii_case(s)).map(|(_, m)| m)
}

/// The Tabula Temporaria (presentation::tabula), each date leading to its row and each moveable
/// feast leading directly to its feast overview page.
fn tabula(year: i32, feasts: &FeastIndex) -> TabulaData {
    let from = format!("ordo-{year}");
    let rows = |rows: Vec<presentation::TabulaRow>| {
        rows.into_iter()
            .map(|r| {
                let feast_href = r
                    .date
                    .filter(|_| !r.feast_id.is_empty())
                    .map(|d| feast_href(feasts, r.feast_id, r.label, d, &from))
                    .unwrap_or_default();
                let (gloss_title, gloss_note) =
                    presentation::gloss::tabula_figure_gloss(r.label).map(|g| (g.title.into(), g.note.into())).unwrap_or_default();
                TabulaRow {
                    label: r.label.into(),
                    value: r.value,
                    href: r.date.map(|d| calendar_link(&date_slug(d))).unwrap_or_default(),
                    feast_href,
                    gloss_title,
                    gloss_note,
                }
            })
            .collect()
    };
    let t = presentation::tabula(year);
    TabulaData { figures: rows(t.figures), moveable: rows(t.moveable), ember: rows(t.ember) }
}

impl Server {
    /// The zone in the browser's `tz` cookie, else the host zone.
    pub(crate) fn user_location(&self, req: &Req) -> TimeZone {
        match cookie(req.headers, "tz") {
            Some(name) => load_location(&name).unwrap_or_else(local),
            None => local(),
        }
    }

    /// Local today, for chrome links on pages without a liturgical day.
    fn nav_date_now(&self, req: &Req) -> String {
        date_slug(now_in(&self.user_location(req)).0)
    }

    /// The styled page for a 4xx or 5xx condition, titled in a reader's words: a 400 here is
    /// always a day an address cannot name. A server's failure is logged, and the reader is told
    /// only that something went wrong.
    pub fn error_page(&self, req: &Req, status: StatusCode, message: &str) -> Response<Body> {
        if status.is_server_error() {
            eprintln!("error: {}: {message}", req.path);
            return self.notice(req, status, presentation::FAILED_TITLE, presentation::FAILED_MESSAGE);
        }
        let title = if status == StatusCode::BAD_REQUEST { "No such day" } else { "Page not found" };
        self.notice(req, status, title, message)
    }

    /// The notice page: a title, a verse and a message, with the way back.
    fn notice(&self, req: &Req, status: StatusCode, title: &str, message: &str) -> Response<Body> {
        let data = ErrorData {
            chrome: Chrome { page: "notice".into(), nav_date: self.nav_date_now(req), noindex: true, ..Chrome::default() },
            title: title.to_string(),
            message: message.to_string(),
            home_label: String::new(),
            report_url: if status.is_server_error() { presentation::REPORT_ISSUE_URL.into() } else { String::new() },
        };
        match self.pages.error_page(&data) {
            Ok(body) => html(status, body),
            // Preserve the response status if the error page itself cannot render.
            Err(_) => html(status, String::new()),
        }
    }

    /// The page the service worker shows for a page it has not saved while the reader has no
    /// connection (sw.js `offlineResponse`): saved with the shell, so it wears the reader's theme
    /// and menu. Undated, since the copy outlives the day it was saved.
    fn offline_page(&self) -> Response<Body> {
        let data = ErrorData {
            chrome: Chrome { page: "notice".into(), noindex: true, ..Chrome::default() },
            title: OFFLINE_TITLE.into(),
            message: OFFLINE_MESSAGE.into(),
            home_label: OFFLINE_HOME.into(),
            report_url: String::new(),
        };
        match self.pages.error_page(&data) {
            Ok(body) => html(StatusCode::OK, body),
            Err(e) => render_failed(&e),
        }
    }

    /// A real day in a year the Office here does not reach (`presentation::offered_years`).
    fn beyond_the_years(&self, req: &Req) -> Response<Body> {
        let offered = presentation::offered_years(Server::local_year());
        let message = format!("The Office here covers the years {} to {}.", offered.start(), offered.end());
        self.notice(req, StatusCode::NOT_FOUND, "Beyond these years", &message)
    }

    pub fn about(&self, req: &Req) -> Response<Body> {
        let (now, now_hour) = now_in(&self.user_location(req));
        let course = self.cache.get(now.year()).map(|entry| presentation::course::year_course(entry.days.iter().map(|d| &**d))).ok();
        let mut data = AboutData::new(
            Chrome {
                page: "about".into(),
                nav_date: date_slug(now),
                site: req.site.into(),
                canonical: "/about".into(),
                ..Chrome::default()
            },
            now,
            now_hour,
        );
        if let Some(course) = course {
            data = data.with_course(now, &course);
        }
        match self.pages.about(&data) {
            Ok(body) => html(StatusCode::OK, body),
            Err(e) => render_failed(&e),
        }
    }

    pub fn privacy(&self, req: &Req) -> Response<Body> {
        let data = PrivacyData {
            chrome: Chrome {
                page: "privacy".into(),
                nav_date: self.nav_date_now(req),
                site: req.site.into(),
                canonical: "/privacy".into(),
                ..Chrome::default()
            },
        };
        match self.pages.privacy(&data) {
            Ok(body) => html(StatusCode::OK, body),
            Err(e) => render_failed(&e),
        }
    }

    /// The date picker's marks for a year (#953): `{"year":2026,"days":"wwwW…"}`, a letter a day
    /// from the first of January (`presentation::course::day_marks_code`). The calendar alone, no
    /// office resolved or hour composed, in its own small cache; only the offered years, as the
    /// picker offers.
    pub fn day_marks(&self, method: &Method, year: &str) -> Response<Body> {
        if method != Method::GET && method != Method::HEAD {
            return crate::http::http_error("405 method not allowed", StatusCode::METHOD_NOT_ALLOWED);
        }
        let Some(year) = (year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit())).then(|| year.parse::<i32>().ok()).flatten() else {
            return crate::http::not_found();
        };
        let Ok(code) = self.cache.day_marks(year) else { return crate::http::not_found() };
        let body = format!(r#"{{"year":{year},"days":"{code}"}}"#);
        // Axum strips HEAD bodies after compression has selected the GET headers.
        let mut resp = response(StatusCode::OK, body);
        set(&mut resp, header::CONTENT_TYPE, "application/json");
        set(&mut resp, header::X_CONTENT_TYPE_OPTIONS, "nosniff");
        // A deploy may move a feast; a day's old marks do no harm meanwhile.
        set(&mut resp, header::CACHE_CONTROL, "public, max-age=86400");
        resp
    }

    pub fn not_found_page(&self, req: &Req) -> Response<Body> {
        let data =
            NotFoundData { chrome: Chrome { page: "notice".into(), nav_date: self.nav_date_now(req), noindex: true, ..Chrome::default() } };
        match self.pages.not_found(&data) {
            Ok(body) => html(StatusCode::NOT_FOUND, body),
            Err(e) => render_failed(&e),
        }
    }

    /// "/" is the day page, "/{hour}" and "/{hour}/{date}" are hours.
    pub fn root(&self, req: &Req) -> Response<Body> {
        let path = req.path.trim_matches('/');
        if path.is_empty() {
            return self.home(req);
        }
        let parts: Vec<&str> = path.split('/').collect();
        match parts.as_slice() {
            ["offline"] => self.offline_page(),
            [hour] => self.hour(req, hour, ""),
            [hour, date] => self.hour(req, hour, date),
            _ => self.not_found_page(req),
        }
    }

    fn home(&self, req: &Req) -> Response<Body> {
        let loc = self.user_location(req);
        let ds = req.query.get("date");
        let date = if ds.is_empty() {
            now_in(&loc).0
        } else {
            match parse_date(ds) {
                Some(d) => d,
                None => match unpadded_date(ds) {
                    Some(d) if !crate::cache::offered_year(d.year()) => return self.beyond_the_years(req),
                    Some(d) => return redirect(&format!("/?{}", req.query.with("date", &date_slug(d))), StatusCode::MOVED_PERMANENTLY),
                    None => return self.error_page(req, StatusCode::BAD_REQUEST, &invalid_date(ds, now_in(&loc).0)),
                },
            }
        };
        if !crate::cache::offered_year(date.year()) {
            return self.beyond_the_years(req);
        }
        let slug = date_slug(date);
        let entry = match self.cache.get(date.year()) {
            Ok(e) => e,
            Err(e) => return self.error_page(req, StatusCode::INTERNAL_SERVER_ERROR, &format!("error building calendar: {e}")),
        };
        let Some(day) = entry.days.get(date.ordinal() as usize - 1) else {
            return self.error_page(req, StatusCode::INTERNAL_SERVER_ERROR, "date out of range");
        };

        let heading = day_heading(day);
        let (now, now_hour) = now_in(&loc);
        let now_slug = date_slug(now);
        let first_vespers = day.vespers.first_vespers_of();
        let invite = invitation(date, now, now_hour).on_eve(first_vespers);
        let versicle = if home_shows_versicle(day) {
            self.engine.compose_hour("lauds", day, &entry.moveable, PrayerForm::Private).ok().and_then(|h| hour_versicle(&h))
        } else {
            None
        };
        let Versicle { versicle, response } = versicle.unwrap_or(Versicle { versicle: String::new(), response: String::new() });
        let hours = build_home_hours(&slug, invite.current, first_vespers);
        let (feast_name, feast_alias) = split_alias(&heading.feast);
        let feasts = self.cache.feasts();
        let from = req.query.get("from");
        let from_feast =
            is_feast_id(from).then(|| feasts.get(from)).flatten().map(|e| LinkRow { label: e.name.clone(), href: feast_link(&e.id) });
        let offered = presentation::offered_years(Server::local_year());
        let data = HomeData {
            chrome: Chrome {
                page: "home".into(),
                nav_date: slug.clone(),
                usage_when: slug.clone(),
                // The ornament follows the day itself, not the display season.
                season_class: gilding_class(Some(day.season), Some(day.color), day_in_paschaltide(day, &entry.moveable)).into(),
                // Home keeps a first-class feast too: its cross gilt by day, its stars larger by night.
                rank_class: if home_first_class(day, &entry.moveable) { "rank-first-class".into() } else { String::new() },
                bare: false,
                show_today: slug != now_slug,
                // Today's page is the one to find; each dated day is one tap from it.
                site: req.site.into(),
                canonical: home_link(if ds.is_empty() { "" } else { &slug }),
                noindex: !ds.is_empty(),
            },
            first_year: *offered.start(),
            last_year: *offered.end(),
            date_str: long_date(date),
            date_slug: slug.clone(),
            prev_link: home_link(&date_slug(date.add_days(-1))),
            next_link: home_link(&date_slug(date.add_days(1))),
            today_link: home_link(&now_slug),
            feast_name: feast_name.into(),
            feast_alias: feast_alias.into(),
            feast_href: day.celebration.as_ref().map(|c| feast_href(feasts, &c.id, &c.name, date, &slug)).unwrap_or_default(),
            commemorations: day.commemorations.iter().map(|c| c.name.clone()).collect(),
            commemoration_hrefs: day.commemorations.iter().map(|c| feast_href(feasts, &c.id, &c.name, date, &slug)).collect(),
            from_feast,
            color: day.color.as_str().into(),
            season: heading.season,
            octave_note: heading.octave_note,
            penitential: day.penitential.labels().into_iter().map(String::from).collect(),
            versicle,
            response,
            calendar_link: calendar_link(&slug),
            pray_now_label: invite.label,
            pray_now_gloss: invite.gloss,
            pray_now_eve: invite.eve,
            pray_now_link: hour_link(invite.hour, &date_slug(invite.date)),
            hours,
            night: Default::default(),
        };
        match self.pages.home(&data) {
            Ok(body) => html(StatusCode::OK, body),
            Err(e) => render_failed(&e),
        }
    }

    /// Both full Matins and its devotional readings stay inside the unlisted preview.
    pub fn matins_preview(&self, req: &Req) -> Response<Body> {
        let path = req.path.trim_matches('/');
        let parts: Vec<&str> = path.split('/').collect();
        let (date_str, view) = match parts.as_slice() {
            ["preview", "matins"] => ("", HourView::MatinsPreview),
            ["preview", "matins", "lessons"] => ("", HourView::MatinsLessons),
            ["preview", "matins", "lessons", date] => (*date, HourView::MatinsLessons),
            ["preview", "matins", date] => (*date, HourView::MatinsPreview),
            _ => return self.not_found_page(req),
        };
        let mut resp = self.render_hour(req, "matins", date_str, view);
        set(&mut resp, header::HeaderName::from_static("x-robots-tag"), "noindex, nofollow");
        // Kept out of every cache, the service worker's included (sw.js skips /preview/ too).
        set(&mut resp, header::CACHE_CONTROL, "no-store");
        resp
    }

    fn hour(&self, req: &Req, hour_name: &str, date_str: &str) -> Response<Body> {
        if !HOUR_NAMES.contains(&hour_name) {
            return self.not_found_page(req);
        }
        self.render_hour(req, hour_name, date_str, HourView::Published)
    }

    fn render_hour(&self, req: &Req, hour_name: &str, date_str: &str, view: HourView) -> Response<Body> {
        let preview = view != HourView::Published;
        let matins_lessons = view == HourView::MatinsLessons;
        let preview_name = if matins_lessons { "matins/lessons" } else { hour_name };
        let link_for = |d: &str| if preview { preview_hour_link(preview_name, d) } else { hour_link(hour_name, d) };
        let dated = !date_str.is_empty() || !req.query.get("date").is_empty();
        let loc = self.user_location(req);
        let (date, date_str) = if date_str.is_empty() {
            let ds = req.query.get("date");
            if ds.is_empty() {
                let d = now_in(&loc).0;
                (d, date_slug(d))
            } else {
                match parse_date(ds) {
                    Some(d) => (d, ds.to_string()),
                    None => match unpadded_date(ds) {
                        Some(d) if !crate::cache::offered_year(d.year()) => return self.beyond_the_years(req),
                        Some(d) => {
                            let to = format!("{}?{}", link_for(""), req.query.with("date", &date_slug(d)));
                            return redirect(&to, StatusCode::MOVED_PERMANENTLY);
                        }
                        None => return self.error_page(req, StatusCode::BAD_REQUEST, &invalid_date(ds, now_in(&loc).0)),
                    },
                }
            }
        } else {
            match parse_date(date_str) {
                Some(d) => (d, date_str.to_string()),
                None => match unpadded_date(date_str) {
                    Some(d) if !crate::cache::offered_year(d.year()) => return self.beyond_the_years(req),
                    Some(d) => {
                        let query = req.query.encoded();
                        let query = if query.is_empty() { String::new() } else { format!("?{query}") };
                        return redirect(&format!("{}{query}", link_for(&date_slug(d))), StatusCode::MOVED_PERMANENTLY);
                    }
                    None => return self.error_page(req, StatusCode::BAD_REQUEST, &invalid_date(date_str, now_in(&loc).0)),
                },
            }
        };
        // Years beyond the ones every front offers are not built (see `YearCache::get`).
        if !crate::cache::offered_year(date.year()) {
            return self.beyond_the_years(req);
        }
        let entry = match self.cache.get(date.year()) {
            Ok(e) => e,
            Err(e) => return self.error_page(req, StatusCode::INTERNAL_SERVER_ERROR, &format!("error building calendar: {e}")),
        };
        let Some(day) = entry.days.get(date.ordinal() as usize - 1) else {
            return self.beyond_the_years(req);
        };
        let compose = |form, martyrology| {
            self.engine.compose_hour_with_options(hour_name, day, &entry.moveable, &ComposeOptions { form, martyrology }).map(|mut h| {
                if matins_lessons {
                    h.sections.retain_mut(|section| {
                        section.elements.retain_mut(keep_matins_reading);
                        !section.elements.is_empty()
                    });
                }
                h
            })
        };
        let hour = match compose(PrayerForm::Private, false) {
            Ok(h) => h,
            Err(e) => return self.error_page(req, StatusCode::INTERNAL_SERVER_ERROR, &format!("error composing hour: {e}")),
        };
        let mut composed = vec![(PrayerForm::Private, hour.clone())];
        for form in [PrayerForm::Deacon, PrayerForm::Priest] {
            match compose(form, false) {
                Ok(h) => composed.push((form, h)),
                Err(_) => return self.error_page(req, StatusCode::INTERNAL_SERVER_ERROR, "Unable to compose the selected office form."),
            }
        }
        // Prime also carries the Martyrology for readers who turned it on in
        // Settings, so the page (and the offline copy) is the same for everyone.
        let mut martyrology = Vec::new();
        if hour_name == "prime" {
            for form in PrayerForm::ALL {
                match compose(form, true) {
                    Ok(h) if reads_martyrology(&h) => martyrology.push((form, h)),
                    Ok(_) => break,
                    Err(_) => {
                        return self.error_page(req, StatusCode::INTERNAL_SERVER_ERROR, "Unable to compose the selected office form.");
                    }
                }
            }
        }

        let (previous_hour_name, previous_hour_link, next_hour_name, next_hour_link) = if preview {
            (String::new(), String::new(), "Lauds".to_string(), hour_link("lauds", &date_str))
        } else {
            adjacent_hours(hour_name, &date_str, &date_slug(date.add_days(1)))
        };
        // A report names the page the reader is on, the unlisted preview's path included.
        let preview_path = format!("preview/{preview_name}");
        let report_path = if preview { preview_path.as_str() } else { hour_name };
        let today_slug = date_slug(now_in(&loc).0);
        let offered = presentation::offered_years(Server::local_year());
        let heading = presentation::hour_heading(&hour, day, day.vespers.first_vespers_of().is_some());
        let mut data = HourData {
            chrome: Chrome {
                page: hour_name.into(),
                nav_date: date_str.clone(),
                // The preview counts as Matins: whether readers find it, and how often.
                usage_when: date_str.clone(),
                // The hour's own season: I Vespers of Easter on Holy Saturday
                // is unveiled while that day's Lauds is still veiled.
                season_class: gilding_class(hour.season, hour.color, hour.paschaltide).into(),
                rank_class: rank_class(hour.rank, hour.color, hour.bare).into(),
                bare: hour.bare,
                show_today: date_str != today_slug,
                site: if preview { String::new() } else { req.site.into() },
                canonical: if preview {
                    String::new()
                } else if dated {
                    hour_link(hour_name, &date_slug(date))
                } else {
                    hour_link(hour_name, "")
                },
                noindex: preview || dated,
            },
            first_year: *offered.start(),
            last_year: *offered.end(),
            leader_forms: composed
                .iter()
                .map(|(form, h)| LeaderForm {
                    form: form.as_str().into(),
                    label: form.label().into(),
                    phrase: form.phrase().into(),
                    report_url: report_url(h, report_path, &date_str),
                })
                .collect(),
            hour_name: hour_name.into(),
            prayers_open: presentation::prayers_open_by_default(hour_name),
            date_str: long_date(date),
            date_slug: date_str.clone(),
            date_jump_action: if preview { preview_hour_link(preview_name, "") } else { String::new() },
            matins_lessons,
            matins_view_link: match view {
                HourView::MatinsPreview => preview_hour_link("matins/lessons", &date_str),
                HourView::MatinsLessons => preview_hour_link("matins", &date_str),
                HourView::Published => String::new(),
            },
            preview_notice: if !preview {
                String::new()
            } else if hour.sections.iter().flat_map(|s| &s.elements).any(|e| missing_matins_reading(e).is_some()) {
                "Unlisted preview — Some of today’s lessons or responsories are not yet available.".into()
            } else {
                "Preview — Matins is under review and unlisted.".into()
            },
            prev_link: link_for(&date_slug(date.add_days(-1))),
            next_link: link_for(&date_slug(date.add_days(1))),
            today_link: link_for(&today_slug),
            day_link: home_link(&date_str),
            previous_hour_name,
            previous_hour_link,
            next_hour_name,
            next_hour_link,
            hour: HourHeader {
                title: hour.title.clone(),
                color: hour.color.map(|c| c.as_str()).unwrap_or("").into(),
                feast_href: if hour.feast.is_empty() {
                    String::new()
                } else {
                    let from = match view {
                        HourView::Published => format!("{hour_name}-{date_str}"),
                        HourView::MatinsPreview => format!("preview-matins-{date_str}"),
                        HourView::MatinsLessons => format!("preview-matins-lessons-{date_str}"),
                    };
                    feast_href(self.cache.feasts(), "", &hour.feast, date, &from)
                },
                feast: heading.feast,
                season: heading.season,
            },
            end_bare: presentation::ends_bare(hour.bare, &hour.sections),
            ends_with_alleluia: presentation::ends_with_alleluia(&hour),
            ..HourData::default()
        };
        let forms: Vec<(PrayerForm, &OfficeHour)> = composed.iter().map(|(f, h)| (*f, h)).collect();
        let martyrology: Vec<(PrayerForm, &OfficeHour)> =
            if martyrology.len() == forms.len() { martyrology.iter().map(|(f, h)| (*f, h)).collect() } else { Vec::new() };
        match self.pages.hour(&mut data, &forms, &martyrology) {
            Ok(body) => chant_page(req.headers, body),
            Err(e) => render_failed(&e),
        }
    }

    /// The ordo: "/calendar" leads to today's month; "/calendar/{year}" is
    /// the year's frontispiece; "/calendar/{year}/{MM}" one month; and
    /// "/calendar/{year}/all" the whole year on one page.
    pub fn calendar(&self, req: &Req) -> Response<Body> {
        let path = req.path.trim_matches('/');
        let parts: Vec<&str> = path.split('/').collect();
        if parts.len() > 3 {
            return self.not_found_page(req);
        }
        if parts.get(1) == Some(&"find") {
            return if parts.len() == 2 { self.find(req) } else { self.not_found_page(req) };
        }
        let now = now_in(&self.user_location(req)).0;
        if parts.len() == 1 {
            // No year: today's row in the current month.
            let form = req.query.get("form");
            let form_query = match PrayerForm::parse(form) {
                Ok(f) if !form.is_empty() => format!("?form={}", f.as_str()),
                _ => String::new(),
            };
            let target = format!("{}{form_query}#d-{}", calendar_month_link(now.year(), now.month()), date_slug(now));
            return redirect(&target, StatusCode::FOUND);
        }
        let year = match data_format::atoi(parts[1]) {
            // Years beyond the ones every front offers are not built (see `YearCache::get`).
            Ok(y) if i32::try_from(y).is_ok_and(crate::cache::offered_year) => y as i32,
            Ok(_) if parts.len() == 2 || month_segment(parts[2]).is_some() || loose_month(parts[2]).is_some() || parts[2] == "all" => {
                return self.beyond_the_years(req);
            }
            Ok(_) => return self.not_found_page(req),
            // Beneath a year that is not one, there is no page at all.
            _ if parts.len() == 3 => return self.not_found_page(req),
            _ => {
                let shown: String = parts[1].chars().take(40).collect();
                let message = format!(
                    "“{shown}” is not a year. The ordo’s address is {}.",
                    calendar_year_link(now_in(&self.user_location(req)).0.year())
                );
                return self.notice(req, StatusCode::BAD_REQUEST, "No such year", &message);
            }
        };
        let view = match parts.get(2) {
            None => OrdoView::Year,
            Some(&"all") => OrdoView::All,
            Some(m) => match month_segment(m) {
                Some(m) => OrdoView::Month(m),
                // "9" or "september" is the reader's way of naming a month.
                None => match loose_month(m) {
                    Some(m) => return redirect(&calendar_month_link(year, m), StatusCode::MOVED_PERMANENTLY),
                    None => return self.not_found_page(req),
                },
            },
        };
        let (months, current) = match view {
            OrdoView::Year => (Ok(Vec::new()), None),
            OrdoView::Month(m) => (self.cache.month(year, m, &self.engine).map(|m| vec![m]), Some(m)),
            OrdoView::All => (self.cache.months(year, &self.engine), None),
        };
        let months = match months {
            Ok(m) => m,
            Err(e) => return self.error_page(req, StatusCode::INTERNAL_SERVER_ERROR, &format!("error building calendar: {e}")),
        };
        let same_view = |y: i32| match view {
            OrdoView::Year => calendar_year_link(y),
            OrdoView::Month(m) => calendar_month_link(y, m),
            OrdoView::All => calendar_all_link(y),
        };
        // The year's course under the strip: each month's runs of the rows' own colours.
        let course = match self.cache.get(year) {
            Ok(entry) => presentation::course::year_course(entry.days.iter().map(|d| &**d)),
            Err(e) => return self.error_page(req, StatusCode::INTERNAL_SERVER_ERROR, &format!("error building calendar: {e}")),
        };
        let rare = render_html::view::rare_colors_in(&course);
        let span = f64::from(presentation::course::COURSE_SPAN);
        // Search needs only this year's ordo and the next.
        let indexed = |y: i32| (now.year()..=now.year() + 1).contains(&y);
        let step = |y: i32, m: u32| MonthStep {
            name: if y == year { MONTHS[m as usize - 1].to_string() } else { format!("{} {y}", MONTHS[m as usize - 1]) },
            href: calendar_month_link(y, m),
            follow: indexed(y),
        };
        let data = CalendarData {
            chrome: Chrome {
                page: "calendar".into(),
                nav_date: date_slug(now),
                usage_when: year.to_string(),
                site: req.site.into(),
                canonical: same_view(year),
                // Every year has an ordo; search needs only this one and the next.
                noindex: !indexed(year),
                ..Chrome::default()
            },
            year,
            view: view.name().into(),
            year_roman: presentation::year_roman(year),
            prev_year: year - 1,
            next_year: year + 1,
            prev_year_link: same_view(year - 1),
            next_year_link: same_view(year + 1),
            prev_year_follow: indexed(year - 1),
            next_year_follow: indexed(year + 1),
            has_prev_year: crate::cache::offered_year(year - 1),
            has_next_year: crate::cache::offered_year(year + 1),
            year_link: calendar_year_link(year),
            all_link: calendar_all_link(year),
            month_links: MONTHS
                .iter()
                .zip(1..)
                .map(|(name, m)| {
                    let today = (year, m) == (now.year(), now.month());
                    let runs = &course[m as usize - 1];
                    let rare_pins = if view == OrdoView::Year {
                        runs.iter()
                            .filter(|r| rare.contains(&r.color))
                            .map(|r| {
                                let mid = f64::from(r.start) + f64::from(r.days) * 0.5;
                                render_html::view::AboutRibbonPin {
                                    color: r.color.as_str().to_string(),
                                    left_pct: format!("{:.3}%", mid / span * 100.0),
                                }
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    MonthLink {
                        name: if today { format!("{name}, this month") } else { name.to_string() },
                        abbr: name[..3].to_string(),
                        // The whole year jumps within itself; other views lead to month pages.
                        href: if view == OrdoView::All { format!("#{}", name.to_lowercase()) } else { calendar_month_link(year, m) },
                        month: format!("{year:04}-{m:02}"),
                        current: current == Some(m),
                        today,
                        today_x: if today { presentation::course::course_place_percent(now.day()) } else { String::new() },
                        course: runs
                            .iter()
                            .map(|r| CourseRunView { start: r.start, days: r.days, color: r.color.as_str().to_string() })
                            .collect(),
                        rare_pins,
                    }
                })
                .collect(),
            ordo_colors: if view == OrdoView::Year { render_html::view::build_ordo_colors(year, Some(&course)) } else { Vec::new() },
            months,
            prev_month: current.and_then(|m| match m {
                1 if crate::cache::offered_year(year - 1) => Some(step(year - 1, 12)),
                1 => None,
                m => Some(step(year, m - 1)),
            }),
            next_month: current.and_then(|m| match m {
                12 if crate::cache::offered_year(year + 1) => Some(step(year + 1, 1)),
                12 => None,
                m => Some(step(year, m + 1)),
            }),
            tabula: (view == OrdoView::Year).then(|| tabula(year, self.cache.feasts())),
        };
        match self.pages.calendar(&data) {
            Ok(body) => html(StatusCode::OK, body),
            Err(e) => render_failed(&e),
        }
    }

    pub fn reminders(&self, req: &Req) -> Response<Body> {
        let data = RemindersData {
            chrome: Chrome {
                page: "reminders".into(),
                nav_date: self.nav_date_now(req),
                site: req.site.into(),
                canonical: "/reminders".into(),
                ..Chrome::default()
            },
            // The hours in home's three periods, as home and About group them.
            periods: presentation::about::ABOUT_HOURS
                .iter()
                .map(|(label, hours)| ReminderPeriod {
                    key: label.to_lowercase(),
                    label: label.to_string(),
                    hours: hours
                        .iter()
                        .filter_map(|(slug, _)| REMINDER_DEFAULTS.iter().find(|d| d.0 == *slug))
                        .map(|&(slug, name, hh, mm, checked)| ReminderHour {
                            name: name.into(),
                            gloss: hour_gloss(slug).into(),
                            slug: slug.into(),
                            default: format!("{hh:02}:{mm:02}"),
                            checked,
                        })
                        .collect(),
                })
                .collect(),
            // Sunday first, as every calendar in the app sets its week.
            days: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                .iter()
                .map(|d| ReminderDay { name: d.to_string(), slug: d.to_lowercase() })
                .collect(),
            rule: reminder_rule_at_first(),
            rule_words: render_html::view::reminder_rule_words(),
        };
        match self.pages.reminders(&data) {
            Ok(body) => html(StatusCode::OK, body),
            Err(e) => render_failed(&e),
        }
    }

    /// The civil date of now in the host zone, for the startup pre-warm.
    pub fn local_year() -> i32 {
        now_in(&local()).0.year()
    }
}

/// The reminder rule for the page's default choices, with times as an American browser shows
/// them ("6:45 AM"); app.js rewrites it in the reader's own clock, leaving alike phrases alone.
fn reminder_rule_at_first() -> Vec<ReminderRulePhrase> {
    use presentation::reminders::{RuleHour, RuleTime, rule};
    let times: Vec<(&str, String)> = REMINDER_DEFAULTS
        .iter()
        .filter(|d| d.4)
        .map(|&(slug, _, hh, mm, _)| (slug, format!("{}:{mm:02}\u{a0}{}", (hh + 11) % 12 + 1, if hh < 12 { "AM" } else { "PM" })))
        .collect();
    let hours: Vec<RuleHour> = times.iter().map(|(slug, t)| RuleHour { hour: slug, time: RuleTime::Clock(t) }).collect();
    rule(&hours, [true; 7], Some(10)).into_iter().map(|p| ReminderRulePhrase { key: p.key, text: p.text }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentation::CURRENT_HOUR_SCHEDULE;

    #[test]
    fn matins_devotion_marks_gaps_without_instructions_for_the_full_office() {
        // Let a missing text be supplied without breaking this test.
        for item in ["lesson", "responsory"] {
            let mut gap = OfficeElement::new(ElementType::Rubric, "A rubric from the full office");
            gap.source_ref = format!("ordinary/matins/{item}-placeholder");
            assert!(keep_matins_reading(&mut gap));
            assert_eq!(gap.text, format!("This {item} is not yet available."));
        }
        assert!(!keep_matins_reading(&mut OfficeElement::new(ElementType::Rubric, "Sit.")));
    }

    // app.js mirrors the schedule so a cached home page can update itself.
    #[test]
    fn client_office_schedule_matches_server() {
        let src = std::str::from_utf8(crate::pwa::file("static/app.js").unwrap()).unwrap();
        let client: Vec<(i8, String, String, i32)> = src
            .split("{ start: ")
            .skip(1)
            .map(|rest| {
                let entry = &rest[..rest.find(" }").unwrap()];
                let field = |name: &str| {
                    let at = entry.find(&format!("{name}: ")).unwrap() + name.len() + 2;
                    entry[at..].split(',').next().unwrap().trim_matches('"').to_string()
                };
                let start = entry.split(',').next().unwrap().parse().unwrap();
                (start, field("slug"), field("label"), field("offset").parse().unwrap())
            })
            .collect();
        assert_eq!(client.len(), CURRENT_HOUR_SCHEDULE.len(), "client and server boundaries");
        for (got, want) in client.iter().zip(CURRENT_HOUR_SCHEDULE) {
            assert_eq!((got.0, got.1.as_str(), got.2.as_str(), got.3), want);
        }
    }

    #[test]
    fn crown_carries_the_dated_sky_even_offline() {
        for day in [5, 6, 13, 14] {
            let (status, _, body) = get(&format!("/?date=2026-01-{day:02}"));
            assert_eq!(status, StatusCode::OK);
            assert_eq!(body.contains(" data-epiphany"), (6..=13).contains(&day));
            for (attr, to_dark) in [("data-dawn", false), ("data-dusk", true)] {
                let data = body.split_once(&format!("{attr}=\"")).unwrap().1.split('"').next().unwrap();
                let frame = presentation::crown::twilight_frame(to_dark, 1, day, 7000.);
                assert!(data.starts_with(&format!("[[{:.6},{:.6},{}],[0,", frame.origin, frame.halo, frame.seed)));
                assert!(data.contains(&format!(",[{},", frame.duration)));
                let row = data.split_once(",[7000,").unwrap().1.split(']').next().unwrap();
                let values: Vec<u32> = row.split(',').map(|s| s.parse().unwrap()).collect();
                assert_eq!(values.len(), 52);
                assert_eq!(values[3], (1000. * frame.ink).round() as u32);
                assert_eq!(values[9], (1000. * frame.arch_ink).round() as u32);
                assert_eq!(values[10], (1000. * frame.epiphany).round() as u32);
                assert_eq!(values[20], (1000. * frame.rise).round() as u32);
                assert_eq!(values[22], (1000. * frame.clouds).round() as u32);
                assert_eq!(values[24], frame.sky_ms.round() as u32);
                assert_eq!(values[25..], frame.sky.into_iter().flatten().map(u32::from).collect::<Vec<_>>());
            }
        }
    }

    // app.js reads an hour at presentation::Reading's pace before home marks it prayed.
    #[test]
    fn client_prayed_pace_matches_server() {
        let src = std::str::from_utf8(crate::pwa::file("static/app.js").unwrap()).unwrap();
        let constant = |name: &str| -> f64 {
            let at = src.find(&format!("var {name} = ")).unwrap() + name.len() + 7;
            src[at..].split(';').next().unwrap().parse().unwrap()
        };
        assert_eq!(constant("PRAYED_WORDS_PER_SECOND"), presentation::PRAYED_WORDS_PER_SECOND);
        assert_eq!(constant("PRAYED_SHARE"), presentation::PRAYED_SHARE);
        assert_eq!(constant("PRAYED_LONGEST_STEP"), presentation::PRAYED_LONGEST_STEP);
    }

    // app.js writes the browser's beacon by hand in presentation::usage's vocabulary: every
    // "family:value" it can send is one the server reads, and it names every family a browser
    // reports (new-client and offices are the server's own). The test reads the code from usageVisitToken to
    // the next top-level IIFE, takes each double-quoted string that opens " family:", and finds
    // the prayer forms as one array literal; keep app.js's beacon code in that shape.
    #[test]
    fn client_beacon_tokens_match_server() {
        use presentation::usage::{DIMENSIONS, PRAYER_FORMS};
        let src = std::str::from_utf8(crate::pwa::file("static/app.js").unwrap()).unwrap();
        let start = src.find("function usageVisitToken").unwrap();
        let beacon = &src[start..start + src[start..].find("\n(function () {").unwrap()];
        let tokens: Vec<(&str, &str)> = beacon
            .split('"')
            .skip(1)
            .step_by(2)
            .filter_map(|s| s.strip_prefix(' ')?.split_once(':'))
            .filter(|(key, value)| !key.contains(' ') && !value.contains(' '))
            .collect();
        for (key, value) in &tokens {
            let family = DIMENSIONS.iter().find(|d| d.key == *key).unwrap_or_else(|| panic!("app.js sends unknown family {key}"));
            assert!(value.is_empty() || family.values.contains(value), "app.js sends {key}:{value}");
        }
        // The server derives four; the web cannot see its reminders, which live in a calendar.
        for family in DIMENSIONS.iter().filter(|d| !["new-client", "offices", "reported", "new-offices", "reminder"].contains(&d.key)) {
            assert!(tokens.iter().any(|(key, _)| *key == family.key), "app.js never sends {}", family.key);
        }
        assert!(beacon.contains(&format!("\" version:{}\"", presentation::usage::VERSION)), "app.js's version");
        // The hour schedule, and the day first days were kept from, as presentation has them.
        let starts = presentation::CURRENT_HOUR_SCHEDULE
            .iter()
            .map(|(start, slug, _, offset)| format!("[{start}, \"{slug}\", {offset}]"))
            .collect::<Vec<_>>()
            .join(", ");
        assert!(beacon.contains(&format!("var USAGE_HOUR_STARTS = [{starts}];")), "app.js's hour starts are [{starts}]");
        let (y, m, d) = presentation::usage::FIRST_DAYS_KEPT_SINCE;
        assert!(beacon.contains(&format!("var USAGE_FIRST_KEPT = \"{y}-{m:02}-{d:02}\";")), "app.js's first days kept");
        let forms = format!("[{}]", PRAYER_FORMS.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(", "));
        assert!(beacon.contains(&forms), "app.js's prayer forms are {forms}");
    }

    use axum::http::Uri;

    use crate::test_server;

    /// A GET through the whole server, as the mux dispatches it.
    fn get(path: &str) -> (StatusCode, HeaderMap, String) {
        get_with_cookie(path, "")
    }

    fn get_with_cookie(path: &str, cookie: &str) -> (StatusCode, HeaderMap, String) {
        use tower::ServiceExt;
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let mut request = axum::extract::Request::builder().uri(path.parse::<Uri>().unwrap());
        if !cookie.is_empty() {
            request = request.header(header::COOKIE, cookie);
        }
        let request = request.body(Body::empty()).unwrap();
        let resp = runtime.block_on(test_server().router().oneshot(request)).unwrap();
        let (parts, body) = resp.into_parts();
        let bytes = runtime.block_on(axum::body::to_bytes(body, usize::MAX)).unwrap();
        (parts.status, parts.headers, String::from_utf8(bytes.to_vec()).unwrap())
    }

    // Reminders sets its rule for the default choices at once, and sends app.js the words it
    // rewrites the rule from; the hours stand in home's three periods.
    #[test]
    fn reminders_writes_out_the_rule_and_sends_its_words() {
        let (status, _, body) = get("/reminders");
        assert_eq!(status, StatusCode::OK);
        let at = body.find("id=\"reminder-rule\"").expect("the rule");
        let rule = &body[at..at + body[at..].find("</p>").unwrap()];
        assert!(rule.contains("<span data-key=\"lauds-time\"> at 6:45\u{a0}AM</span>"), "{rule}");
        assert!(rule.contains("<span data-key=\"lead\">, ten minutes before.</span>"), "{rule}");
        let at = body.find("id=\"reminder-rule-words\">").expect("the words") + "id=\"reminder-rule-words\">".len();
        let words = &body[at..at + body[at..].find("</script>").unwrap()];
        assert!(words.contains("\"none\":\"with no alert\"") && words.contains("\"Sundays\""), "{words}");
        assert_eq!(body.matches("class=\"reminder-period\"").count(), 3);
    }

    // The app comes first on Reminders, and the calendar feed is the fallback: a fold served open
    // (so a reader with no app to get, or no script, has the feed as the page), which a phone
    // whose store has the app shuts before it is painted. About names the apps once, before its
    // closing invitation.
    #[test]
    fn reminders_offers_the_app_before_the_calendar() {
        let (_, _, body) = get("/reminders");
        let app = body.find("class=\"reminders-app app-offer").expect("the app's offer");
        let fold = body.find("<details class=\"reminder-calendar").expect("the calendar's fold");
        let form = body.find("id=\"reminders-form\"").unwrap();
        assert!(app < fold && fold < form);
        assert!(
            body[fold..].starts_with("<details class=\"reminder-calendar\" open>")
                || body[fold..].starts_with("<details class=\"reminder-calendar has-ios\" open>")
        );
        assert!(body[app..fold].contains(presentation::stores::PLAY_LABEL));
        assert!(body[fold..form].contains("removeAttribute(\"open\")"));
        let (_, _, about) = get("/about");
        let apps = about.find("class=\"about-apps").expect("the apps");
        assert!(apps < about.find("about-door").unwrap());
        assert!(!about.contains("orthodoxwestbreviary.com</a>"), "the web does not point to itself");
    }

    // Home's head carries the day's versicle from Lauds on a plain day, and is
    // stripped on a violet day and through Passiontide; a day with
    // commemorations has them there instead.
    #[test]
    fn home_sets_the_days_versicle_on_a_plain_day() {
        let versicle = |date: &str| {
            let (status, _, body) = get(&format!("/?date={date}"));
            assert_eq!(status, StatusCode::OK, "{date}");
            body.find("<p class=\"home-versicle\">").map(|at| body[at..at + body[at..].find("</p>").unwrap()].to_string())
        };
        // St Placidus: the martyrs' versicle, each half with its sigil.
        let placidus = versicle("2026-10-05").expect("a plain day's versicle");
        assert!(
            placidus.contains(r#">℣.</span><span class="sr-only">Versicle.</span></span> Let the Saints be joyful with glory."#),
            "{placidus}"
        );
        assert!(
            placidus.contains(r#">℟.</span><span class="sr-only">Response.</span></span> Let them rejoice in their beds."#),
            "{placidus}"
        );
        assert!(placidus.contains(r#"class="home-versicle-line gloss-quiet""#), "{placidus}");
        // Laetare, in rose, keeps it.
        assert!(versicle("2026-03-22").is_some_and(|v| v.contains("God shall give his Angels charge over thee.")));
        // A Lenten feria (violet), Passion Sunday, Maundy Thursday, and a day with a commemoration.
        for date in ["2026-03-11", "2026-03-29", "2026-04-09", "2026-10-12"] {
            assert_eq!(versicle(date), None, "{date}");
        }
    }

    // Prime carries both the rubric and tomorrow's reading for the reader's
    // setting to choose between; nothing in the URL changes the page.
    #[test]
    fn prime_carries_the_martyrology_for_the_setting() {
        let (status, _, body) = get("/prime/2026-09-07");
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("Martyrology for tomorrow, September\u{a0}8"), "a month keeps its day");
        let raw = body.clone();
        let body = body.replace('\u{a0}', " ");
        let off = body
            .find("<div data-martyrology-variant=\"off\"><p class=\"rubric\">Then the <span class=\"gloss-term\"")
            .expect("rubric variant");
        assert!(body[off..off + 400].contains(">Martyrology</span> is read"));
        let on = body
            .find("<div data-martyrology-variant=\"on\"><h2 class=\"section-heading\">Martyrology for tomorrow, September 8</h2>")
            .expect("reading");
        assert!(off < on);
        assert_eq!(body.matches("data-martyrology-variant=").count(), 2, "only the Martyrology section varies");
        assert_eq!(get("/prime/2026-09-07?preview=martyrology").2, raw, "the retired preview flag is ignored");
        // Other hours, and a Prime without the Martyrology (Good Friday), carry no choice.
        for path in ["/lauds/2026-09-07", "/prime/2026-04-10"] {
            assert!(!get(path).2.contains("data-martyrology-variant=\""), "{path}");
        }
    }

    /// The page ends with the continuation links and each form's report
    /// link; no review metadata, source keys, or local paths.
    #[test]
    fn hour_page_ends_with_reporting_not_review_metadata() {
        let (status, _, body) = get("/lauds/2026-06-07");
        assert_eq!(status, StatusCode::OK);
        for want in [r#"<details class="site-menu">"#, r#"class="today-link""#, r#"class="hour-continuation""#, "Report a problem"] {
            assert!(body.contains(want), "hour page missing {want:?}");
        }
        assert_eq!(body.matches(r#"class="report-issue""#).count(), 3, "one report link per prayer form");
        for unwanted in ["assurance", "Text dependencies", "Composition decisions", "SOURCE:", ".txt", "/home/", "../resources"] {
            assert!(!body.contains(unwanted) && !body.contains(&unwanted.replace('/', "&#x2f;")), "hour page contains {unwanted:?}");
        }
    }

    /// An hour keeps the reader's place by presentation's rule: the page names its own hour and
    /// day for the place, the limit is presentation's, and the place is found before the hour is
    /// first painted (the head) and kept from the foot, after every line it may name.
    #[test]
    fn hour_page_keeps_the_place_by_the_shared_rule() {
        let (_, _, body) = get("/vespers/2026-06-07");
        let head = &body[..body.find("<body").unwrap()];
        assert!(head.contains(r#"var hour = "vespers", day = "2026-06-07";"#), "the head finds the place for this hour");
        // The head block renders once, in the head: not again inside the page's content.
        assert_eq!(body.matches(r##"expect.href = "#hour-place""##).count(), 1, "the finder runs once");
        let limit = format!("away <= {} * 60", presentation::PLACE_KEPT_MINUTES);
        assert!(head.contains(&limit), "the head keeps presentation's limit, {limit}");
        assert!(head.contains("office-prayed"), "a prayed hour opens at its top");
        let foot = body.find(r#"<span id="hour-place" hidden></span>"#).expect("the foot marks where Chromium may paint");
        assert!(foot > body.find(r#"class="hour-epilogue""#).unwrap(), "the place is set once every line is in");
        assert_eq!(body.matches(r#"localStorage.setItem(KEY"#).count(), 1, "one keeper");
        // Other pages neither keep nor find one.
        assert!(!get("/").2.contains("office-place"));
        // The ordo month's hold, likewise, renders once and in the head.
        let month = get("/calendar/2026/11").2;
        assert_eq!(month.matches(r##"expect.href = "#ordo-place""##).count(), 1, "the ordo's hold runs once");
        assert!(month.find(r##"expect.href = "#ordo-place""##).unwrap() < month.find("<body").unwrap());
    }

    /// On an evening that keeps the morrow, Vespers carries "First Vespers of …" for the
    /// invitation to set under "Pray Vespers" by the reader's clock (#951); other evenings none.
    #[test]
    fn home_marks_first_vespers_on_the_eve_of_a_feast() {
        let eve = get("/?date=2026-12-24").2;
        assert!(eve.contains(r#"data-hour="vespers" data-eve="First Vespers of the Nativity of Our Lord""#), "{eve}");
        assert!(get("/?date=2026-11-28").2.contains(r#"data-eve="First Vespers of I Sunday of Advent""#));
        assert!(!get("/?date=2026-12-23").2.contains("data-eve=\""));
    }

    /// A notice speaks a reader's words: an impossible day is named, anything else is told how
    /// an address writes a date, and a year beyond the Office's says which years it covers.
    #[test]
    fn notices_name_the_day_an_address_cannot() {
        let today = Date::new(2026, 12, 22);
        assert_eq!(invalid_date("2026-02-30", today), "There is no February 30, 2026.");
        assert_eq!(invalid_date("2026-2-31", today), "There is no February 31, 2026.");
        assert!(invalid_date("2026-2-28", today).starts_with("“2026-2-28” is not a date."));
        assert_eq!(
            invalid_date("garbage", today),
            "“garbage” is not a date. Dates in an address are written year-month-day, like 2026-12-22."
        );
        assert!(invalid_date("2026-13-01", today).starts_with("“2026-13-01” is not a date."));
        let (status, _, body) = get("/?date=2026-02-30");
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body.contains("<h1>No such day</h1>") && !body.contains("Bad Request"), "{body}");
        let (status, _, body) = get("/lauds/1900-01-01");
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(body.contains("<h1>Beyond these years</h1>") && body.contains("The Office here covers the years"), "{body}");
        assert!(get("/calendar/3000").2.contains("Beyond these years"));
        assert!(get("/calendar/abc").2.contains("“abc” is not a year. The ordo’s address is &#x2f;calendar&#x2f;"));
        // A real day written without its zeros is sent on to its address, the rest of the query kept.
        for (from, to) in [
            ("/?date=2026-1-5", "/?date=2026-01-05"),
            ("/?date=2026-2-28&form=priest", "/?date=2026-02-28&form=priest"),
            ("/lauds/2026-12-1", "/lauds/2026-12-01"),
            ("/lauds/2026-1-5/", "/lauds/2026-01-05"),
            ("/vespers/2026-2-5?form=priest", "/vespers/2026-02-05?form=priest"),
            ("/lauds?date=2026-02-5", "/lauds?date=2026-02-05"),
            // Encoded leading slashes must never produce protocol-relative external redirects.
            ("/%2Flauds?date=2026-1-5", "/lauds?date=2026-01-05"),
            ("/%2Flauds/2026-1-5", "/lauds/2026-01-05"),
        ] {
            let (status, headers, _) = get(from);
            assert_eq!((status, headers[header::LOCATION].to_str().unwrap()), (StatusCode::MOVED_PERMANENTLY, to), "{from}");
        }
        assert_eq!(get("/lauds/2026-2-30").0, StatusCode::BAD_REQUEST);
        // Unpadded dates outside the offered years return 404 directly, never a 301 to a 404.
        for path in ["/?date=1900-1-5", "/lauds/1900-1-5", "/lauds?date=1900-1-5", "/calendar/1900/9"] {
            let (status, headers, body) = get(path);
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            assert!(!headers.contains_key(header::LOCATION), "{path}");
            assert!(body.contains("Beyond these years"), "{path}");
        }
    }

    /// Server-side 500 error notices hide internal engine errors and offer a link to report a problem.
    #[test]
    fn server_error_notice_hides_details_and_links_report_problem() {
        let headers = HeaderMap::new();
        let query = crate::http::Query::parse("");
        let req = Req { method: &Method::GET, path: "/lauds", query: &query, headers: &headers, site: "" };
        let resp = test_server().error_page(&req, StatusCode::INTERNAL_SERVER_ERROR, "secret engine failure");
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let bytes = runtime.block_on(axum::body::to_bytes(resp.into_body(), usize::MAX)).unwrap();
        let body = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(body.contains(presentation::FAILED_TITLE));
        assert!(body.contains(presentation::FAILED_MESSAGE));
        assert!(!body.contains("secret engine failure"));
        assert!(body.contains("Report a problem"));
        assert!(body.replace("&#x2f;", "/").contains(presentation::REPORT_ISSUE_URL));
        // render_failed also hides raw template errors.
        let rf = render_failed("raw minijinja error");
        assert_eq!(rf.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let rf_bytes = runtime.block_on(axum::body::to_bytes(rf.into_body(), usize::MAX)).unwrap();
        let rf_body = String::from_utf8(rf_bytes.to_vec()).unwrap();
        assert!(!rf_body.contains("raw minijinja error"));
        assert!(rf_body.contains(presentation::FAILED_MESSAGE));
    }

    /// An hour's header says why today's date stands over the morrow's feast: at First Vespers
    /// Vespers says "First Vespers" and Compline says "Eve", both glossed; Holy Saturday keeps its
    /// own season; a feria names its day as home does.
    #[test]
    fn the_hour_header_names_first_vespers_and_the_feria() {
        let meta = |path: &str| {
            let body = get(path).2;
            let start = body.find(r#"<p class="hour-meta">"#).expect(path);
            let end = start + body[start..].find("</p>").unwrap();
            body[start..end].to_string()
        };
        let eve = meta("/vespers/2026-12-24");
        assert!(eve.contains(r#"data-gloss-title="First Vespers""#) && eve.contains(">First Vespers</span>"), "{eve}");
        assert!(!eve.contains("Christmastide"), "{eve}");
        assert!(meta("/vespers/2027-03-20").contains(">First Vespers</span>"));
        // Compline on that evening follows First Vespers of tomorrow and says "Eve".
        for path in ["/compline/2026-12-24", "/compline/2026-12-19"] {
            let night = meta(path);
            assert!(night.contains(r#"data-gloss-title="Eve""#) && night.contains(">Eve</span>"), "{night}");
            assert!(
                !night.contains(">First Vespers</span>")
                    && !night.contains(r#"data-gloss-title="First Vespers""#)
                    && !night.contains("Christmastide")
                    && !night.contains(">Advent<"),
                "{night}"
            );
        }
        // Holy Saturday is excluded from both First Vespers and Eve.
        for path in ["/vespers/2026-04-11", "/compline/2026-04-11"] {
            let sat = meta(path);
            assert!(!sat.contains("First Vespers") && !sat.contains(">Eve</span>"), "{path}: {sat}");
            assert!(sat.contains("Eastertide"), "{path}: {sat}");
        }
        for path in ["/compline/2026-12-23", "/vespers/2026-12-25", "/compline/2026-12-25", "/lauds/2026-12-24"] {
            let m = meta(path);
            assert!(!m.contains("First Vespers") && !m.contains(">Eve</span>"), "{path}");
        }
        assert!(meta("/sext/2026-12-22").contains("Tuesday after Advent IV"));
    }

    /// The service worker's plain fallback says what the server's offline notice says.
    #[test]
    fn the_service_workers_offline_words_are_the_servers() {
        let sw = String::from_utf8(crate::pwa::file("static/sw.js").unwrap().to_vec()).unwrap();
        // Its strings joined as the script joins them.
        let joined = sw.replace("\" +\n    \"", "");
        for words in [OFFLINE_TITLE, OFFLINE_MESSAGE, OFFLINE_HOME] {
            assert!(joined.contains(words), "sw.js does not say {words:?}");
        }
    }

    /// Compline's opening reading is headed "Short Lesson", as the Monastic Diurnal heads it
    /// (p. 147), glossed; its later chapter keeps "Chapter".
    #[test]
    fn compline_heads_its_short_lesson() {
        let body = get("/compline/2026-12-22").2;
        let lesson = body.find(r#"data-gloss-title="Short Lesson""#).expect("the Short Lesson's heading");
        let chapter = body.find(r#"data-gloss-title="Chapter""#).expect("the later Chapter's heading");
        assert!(lesson < chapter);
    }

    /// 1 January is the Nativity's eighth day (#833; the 2026 ordo's "(Octave Day of the
    /// Nativity)"), so home names the octave under the Circumcision, as it does under St Stephen
    /// and St Sylvester; 2 January is past it.
    #[test]
    fn home_names_the_nativity_octave_on_the_first_of_january() {
        for date in ["2026-12-26", "2026-12-31", "2027-01-01"] {
            let body = get(&format!("/?date={date}")).2;
            assert!(
                body.contains(r#"<p class="octave-note"><span class="gloss-quiet""#) && body.contains(">Octave of Christmas</span></p>"),
                "{date}"
            );
        }
        assert!(!get("/?date=2027-01-02").2.contains("octave-note"));
    }

    /// Days bound together (presentation::rails; needs ruling #838): the Nativity's rail runs
    /// from 25 December across the year's turn to 1 January, St Stephen's red standing beside its
    /// white, and the days outside it keep their lone bars and their markup.
    #[test]
    fn the_ordo_binds_the_nativity_octave_across_the_new_year() {
        let row = |body: &str, date: &str| {
            let at = body.find(&format!(r#"id="d-{date}""#)).unwrap();
            let start = body[..at].rfind("<tr").unwrap();
            body[start..start + body[start..].find("</td>").unwrap()].to_string()
        };
        let december = get("/calendar/2026/12").2;
        assert!(row(&december, "2026-12-24").starts_with(r#"<tr class="day day-color-violet lead-to" id="d-2026-12-24""#));
        assert!(row(&december, "2026-12-25").starts_with(r#"<tr class="day day-color-white bound-below lead-from" "#));
        let stephen = row(&december, "2026-12-26");
        assert!(stephen.starts_with(r#"<tr class="day day-color-white bound-above bound-below" "#), "{stephen}");
        assert!(stephen.contains(r#"<span class="day-inset day-color-red" aria-hidden="true"></span>"#), "{stephen}");
        assert!(row(&december, "2026-12-31").starts_with(r#"<tr class="day day-color-white bound-above bound-below" "#));
        let january = get("/calendar/2027/01").2;
        let circumcision = row(&january, "2027-01-01");
        assert!(circumcision.starts_with(r#"<tr class="day day-color-white bound-above" "#), "{circumcision}");
        assert!(!circumcision.contains("day-inset"));
        assert!(row(&january, "2027-01-02").starts_with(r#"<tr class="day day-color-red" id="d-2027-01-02""#));
    }

    /// A vigil leads into its feast (presentation::rails; needs ruling #838, question 3(d)): on
    /// Christmas Eve and the Vigil of St Laurence a thread runs from the vigil's rail into the
    /// feast's, carried in the date's cell for the table and in the feast's for the phone's card.
    /// St Andrew's vigil, anticipated over Advent Sunday, and the Vigil of Ss Peter & Paul,
    /// commemorated within the Baptist's octave, have none.
    #[test]
    fn the_ordo_leads_a_vigil_into_its_feast() {
        let row = |body: &str, date: &str| {
            let at = body.find(&format!(r#"id="d-{date}""#)).unwrap();
            let start = body[..at].rfind("<tr").unwrap();
            body[start..start + body[start..].find("</tr>").unwrap()].to_string()
        };
        let thread = |own: &str, dir: &str, other: &str| {
            format!(
                r#"<span class="day-lead day-color-{own}" aria-hidden="true"><span class="day-thread {dir} day-color-{other}"></span></span>"#
            )
        };
        for (month, vigil, feast, (v, f)) in
            [("2026/12", "2026-12-24", "2026-12-25", ("violet", "white")), ("2027/08", "2027-08-09", "2027-08-10", ("violet", "red"))]
        {
            let body = get(&format!("/calendar/{month}")).2;
            let (vigil, feast) = (row(&body, vigil), row(&body, feast));
            assert!(vigil.starts_with(&format!(r#"<tr class="day day-color-{v} lead-to" "#)), "{vigil}");
            assert_eq!(vigil.matches(&thread(v, "to-feast", f)).count(), 2, "{vigil}");
            assert!(feast.contains(r#" lead-from" id="#), "{feast}");
            assert_eq!(feast.matches(&thread(f, "from-vigil", v)).count(), 2, "{feast}");
        }
        for (month, days) in
            [("2026/11", ["2026-11-28", "2026-11-29", "2026-11-30"]), ("2028/06", ["2028-06-27", "2028-06-28", "2028-06-29"])]
        {
            let body = get(&format!("/calendar/{month}")).2;
            for day in days {
                assert!(!row(&body, day).contains("day-lead"), "{day}");
            }
        }
    }

    /// A browser that has laid a score out names its column's width, and the hour's scores come
    /// engraved at it, so chant.js has nothing to lay out again and no score changes height under
    /// the reader; a width that is not one leaves the page's own.
    #[test]
    fn an_hours_scores_are_engraved_at_the_column_the_browser_named() {
        let units = |body: &str| body.matches(" data-chant-units=\"").count();
        let at = |body: &str, em: f32| body.matches(&format!(" data-chant-units=\"{:.3}\"", em * 2.45 * 6.0)).count();
        // Every request names the same zone, so "today" (and with it the page's
        // links back to today) is the same day in each, whatever the hour in UTC.
        let (_, headers, plain) = get_with_cookie("/compline/2026-10-27", "tz=America/New_York");
        assert_eq!(headers[header::VARY], "Cookie");
        assert!(units(&plain) > 0 && at(&plain, 17.0) == units(&plain), "the scores at the fallback's width");
        let (status, headers, narrow) = get_with_cookie("/compline/2026-10-27", "tz=America/New_York; chant-width=17.875");
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::VARY], "Cookie");
        assert_eq!(at(&narrow, 17.875), units(&plain), "every score at the reader's column");
        // A width between sixteenths of an em is engraved at the nearest.
        assert_eq!(get_with_cookie("/compline/2026-10-27", "tz=America/New_York; chant-width=17.900").2, narrow);
        // Only the scores differ.
        let words = |body: &str| {
            body.split("<div class=\"chant-width\"")
                .map(|s| s.split_once("</div>").map_or(s, |(_, rest)| rest).to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(words(&narrow), words(&plain));
        for odd in ["chant-width=wide", "chant-width=900", "chant-width="] {
            assert_eq!(get_with_cookie("/compline/2026-10-27", &format!("tz=America/New_York; {odd}")).2, plain, "{odd}");
        }
    }

    #[test]
    fn adjacent_hours_keep_date() {
        let s = |v: (String, String, String, String)| v;
        assert_eq!(
            s(adjacent_hours("sext", "2026-06-07", "2026-06-08")),
            ("Terce".into(), "/terce/2026-06-07".into(), "None".into(), "/none/2026-06-07".into())
        );
        let (prev, prev_link, _, _) = adjacent_hours("lauds", "2026-06-07", "2026-06-08");
        assert!(prev.is_empty() && prev_link.is_empty());
        let (_, _, next, next_link) = adjacent_hours("compline", "2026-06-07", "2026-06-08");
        assert_eq!((next.as_str(), next_link.as_str()), ("Lauds", "/lauds/2026-06-08"));
    }

    #[test]
    fn calendar_rejects_extra_path_segments() {
        for path in [
            "/calendar/2026/extra",
            "/calendar/not-a-year/extra",
            "/calendar/not-a-year/09",
            "/calendar/2026/0",
            "/calendar/2026/00",
            "/calendar/2026/13",
            "/calendar/2026/+9",
            "/calendar/2026/09/extra",
        ] {
            assert_eq!(get(path).0, StatusCode::NOT_FOUND, "{path}");
        }
        assert_eq!(get("/calendar/not-a-year").0, StatusCode::BAD_REQUEST);
    }

    /// A month typed as a reader would name it finds its page.
    #[test]
    fn loose_months_redirect_to_their_page() {
        for path in ["/calendar/2026/9", "/calendar/2026/september", "/calendar/2026/SEPTEMBER", "/calendar/2026/Sep"] {
            let (status, headers, _) = get(path);
            assert_eq!(status, StatusCode::MOVED_PERMANENTLY, "{path}");
            assert_eq!(headers[header::LOCATION], "/calendar/2026/09", "{path}");
        }
        assert_eq!(get("/calendar/2026/may").1[header::LOCATION], "/calendar/2026/05");
    }

    /// An ordo page with its attribute-escaped slashes restored.
    fn ordo(path: &str) -> String {
        let (status, headers, body) = get(path);
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
        body.replace("&#x2f;", "/")
    }

    #[test]
    fn ordo_month_page_holds_one_month_between_its_neighbours() {
        let body = ordo("/calendar/2026/09");
        assert!(body.contains("<title>September 2026 — Ordo — Daily Office</title>"));
        assert_eq!(body.matches(r#"<tr class="day "#).count(), 30);
        assert!(body.contains(r#"id="d-2026-09-01""#) && body.contains(r#"id="d-2026-09-30""#));
        assert!(!body.contains(r#"id="d-2026-08-31""#) && !body.contains(r#"id="d-2026-10-01""#));
        // The strip leads to each month, naming this one as the current page.
        let strip = body.split(r#"<nav class="month-jump""#).nth(1).and_then(|s| s.split("</nav>").next()).unwrap();
        assert_eq!(strip.matches(r#"<a href="/calendar/2026/"#).count(), 12);
        assert!(
            strip.contains(r#"<a href="/calendar/2026/09" aria-label="September"#)
                && strip.contains(r#"aria-current="page">Sep<span class="month-course""#)
        );
        assert_eq!(strip.matches(r#"aria-current="page""#).count(), 1);
        assert!(strip.contains(r#"data-month="2026-09""#));
        assert_eq!(body.matches(r#"aria-current="page""#).count(), 2, "the month and the Ordo menu item");
        // (Whether a crawler follows them depends on the year it is; see
        // search_engines_find_the_undated_pages_on_the_canonical_host.)
        assert!(body.contains(r#"href="/calendar/2025/09""#) && body.contains(r#"aria-label="Previous year, 2025""#));
        assert!(body.contains(r#"href="/calendar/2027/09""#) && body.contains(r#"aria-label="Next year, 2027""#));
        // The month links, whichever a crawler follows this year.
        let unruled = |page: String| page.replace(r#" rel="nofollow""#, "");
        let body = unruled(body);
        for want in [
            r#"href="/calendar/2026/08"><span class="continuation-label" aria-hidden="true">Previous month</span><span aria-hidden="true">&larr;&nbsp;August</span><span class="sr-only">Previous month: August</span>"#,
            r#"href="/calendar/2026/10"><span class="continuation-label" aria-hidden="true">Next month</span><span aria-hidden="true">October&nbsp;&rarr;</span><span class="sr-only">Next month: October</span>"#,
            r#"<a class="day-hours-link" href="/calendar/2026">2026 Ordo</a>"#,
        ] {
            assert!(body.contains(want), "month continuation missing {want:?}");
        }
        // Neighbours across the year name their year.
        assert!(
            unruled(ordo("/calendar/2026/12"))
                .contains(r#"href="/calendar/2027/01"><span class="continuation-label" aria-hidden="true">Next month</span><span aria-hidden="true">January 2027&nbsp;&rarr;</span><span class="sr-only">Next month: January 2027</span>"#)
        );
        assert!(unruled(ordo("/calendar/2026/01")).contains(
            r#"href="/calendar/2025/12"><span class="continuation-label" aria-hidden="true">Previous month</span><span aria-hidden="true">&larr;&nbsp;December 2025</span><span class="sr-only">Previous month: December 2025</span>"#
        ));
        // The ordo runs over the years every front offers, and stops at their ends.
        let years = presentation::offered_years(Server::local_year());
        let (first, last) = (*years.start(), *years.end());
        let opening = ordo(&format!("/calendar/{first}/01"));
        let next = format!("Next year, {}", first + 1);
        assert!(!opening.contains("Previous month") && !opening.contains("Previous year") && opening.contains(&next));
        let closing = ordo(&format!("/calendar/{last}/12"));
        let previous = format!("Previous year, {}", last - 1);
        assert!(!closing.contains("Next month") && !closing.contains("Next year") && closing.contains(&previous));
    }

    /// An observance kept by monastics and oblates only is the ordo's bracketed line under the
    /// parish office, never the day itself.
    #[test]
    fn ordo_brackets_monastic_observances_under_the_day() {
        // Names keep their short words with no-break spaces; read them as plain spaces here.
        let body = ordo("/calendar/2026/07").replace('\u{a0}', " ");
        let row = |slug: &str| body.split(&format!(r#"id="d-{slug}""#)).nth(1).and_then(|r| r.split("</tr>").next()).unwrap().to_string();
        let benedict = row("2026-07-11");
        assert!(benedict.contains("Saturday Office of the B.V.M."), "{benedict}");
        assert!(benedict.contains(r#"<div class="day-monastic"><p><span class="gloss-quiet""#), "{benedict}");
        assert!(benedict.contains(r#">[Solemnity of St Benedict (Monastics &amp; Oblates Only)]</span> <abbr tabindex="0" title="Greater Double">gd</abbr> <span class="day-monastic-office">Proper Office, Monastic Diurnal pp. 560–564</span></p></div>"#), "{benedict}");
        assert!(row("2026-07-16").contains("[Our Lady of Einsiedeln (Monastics &amp; Oblates Only)]"));
        assert_eq!(body.matches(r#"class="day-monastic""#).count(), 2);
    }

    /// Today's month carries the strip's lozenge and says so, in its own
    /// year only; the client moves both at midnight.
    #[test]
    fn ordo_strip_marks_this_month() {
        let now = now_in(&local()).0;
        let this_month = format!("data-month=\"{}-{:02}\"", now.year(), now.month());
        let body = ordo(&format!("/calendar/{}", now.year()));
        assert_eq!(body.matches("is-today-month").count(), 1);
        let link = body.split("<a ").find(|a| a.contains(&this_month)).unwrap();
        assert!(link.contains(r#"class="is-today-month""#) && link.contains(", this month\""), "{link}");
        // Its lozenge hangs at today's place along the course.
        assert!(link.contains(&format!(r#"style="--today-x: {}""#, presentation::course::course_place_percent(now.day()))), "{link}");
        assert!(!ordo(&format!("/calendar/{}", now.year() - 1)).contains("is-today-month"));
        assert!(!ordo(&format!("/calendar/{}", now.year() + 1)).contains("this month"));
    }

    /// The year's course under the strip spells, day by day, the days' own colours, on
    /// the frontispiece and every month page alike, and is drawn for the eye alone.
    #[test]
    fn ordo_strip_lays_the_years_course_in_the_rows_colours() {
        let strip =
            |body: &str| body.split(r#"<nav class="month-jump""#).nth(1).and_then(|s| s.split("</nav>").next()).unwrap().to_string();
        let bands =
            |strip: &str| -> Vec<String> { strip.split("<svg").skip(1).map(|s| s.split("</svg>").next().unwrap().to_string()).collect() };
        let year = strip(&ordo("/calendar/2026"));
        let bands_of_year = bands(&year);
        assert_eq!(bands_of_year.len(), 12);
        assert_eq!(year.matches(r#"<span class="month-course" aria-hidden="true">"#).count(), 12);
        assert!(bands_of_year.iter().all(|b| b.starts_with(r#" viewBox="0 0 31 1" preserveAspectRatio="none" focusable="false">"#)));
        // The days' own colours, from the whole year: a row's rail, or, where an octave's strand
        // runs through a day of another colour (presentation::rails), that day's own inset.
        let all = ordo("/calendar/2026/all");
        let mut rows = vec![Vec::new(); 12];
        for row in all.split(r#"<tr class="day day-color-"#).skip(1) {
            let row = row.split("</tr>").next().unwrap();
            let colour = match row.split(r#"<span class="day-inset day-color-"#).nth(1) {
                Some(inset) => inset.split('"').next().unwrap(),
                None => row.split(' ').next().unwrap().trim_end_matches('"'),
            };
            let month: usize = row.split(r#"id="d-2026-"#).nth(1).unwrap()[..2].parse().unwrap();
            rows[month - 1].push(colour.to_string());
        }
        for (m, band) in bands_of_year.iter().enumerate() {
            let mut days = Vec::new();
            for rect in band.split("<rect ").skip(1) {
                let attr = |name: &str| rect.split(&format!(r#"{name}=""#)).nth(1).unwrap().split('"').next().unwrap().to_string();
                assert_eq!(attr("x").parse::<usize>().unwrap(), days.len(), "month {}: runs abut", m + 1);
                let colour = attr("class").strip_prefix("day-color-").unwrap().to_string();
                days.extend(std::iter::repeat_n(colour, attr("width").parse().unwrap()));
            }
            assert_eq!(days, rows[m], "month {}", m + 1);
        }
        // February ends early: 28 of the 31.
        assert_eq!(rows[1].len(), 28);
        // A month page and the whole year carry the same course.
        assert_eq!(bands(&strip(&ordo("/calendar/2026/09"))), bands_of_year);
        assert_eq!(bands(&strip(&all)), bands_of_year);
    }

    #[test]
    fn ordo_whole_year_keeps_every_day_and_jumps_within_itself() {
        let body = ordo("/calendar/2026/all");
        assert!(body.contains("<title>2026 Ordo — Whole year — Daily Office</title>"));
        assert_eq!(body.matches(r#"<tr class="day "#).count(), 365);
        assert!(body.contains(r##"<a href="#january" aria-label="January""##));
        assert!(body.contains(r#"<section class="month" id="december">"#));
        assert!(body.contains(r#"href="/calendar/2027/all" aria-label="Next year, 2027""#));
        assert!(!body.contains("Previous month") && !body.contains("Tabula Temporaria"));
    }

    /// A feria still names the day before its commemorations.
    #[test]
    fn home_names_feria_before_commemorations() {
        let (status, headers, body) = get("/?date=2026-09-22");
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
        let feast = body.find(r#"<p class="feast">"#).expect("names the feria");
        let feast_end = body[feast..].find("</p>").expect("closes feast");
        assert!(body[feast..feast + feast_end].contains(">Feria</span>"), "names the feria with a quiet gloss");
        let also = body.find(r#"class="commemorations-label""#).expect("commemorations");
        assert!(feast < also);
        assert!(!body.contains(r#"class="home-season""#), "the season is not repeated");
    }

    /// The Triduum's days are their own ferias: home lists no feria beside them.
    #[test]
    fn triduum_commemorates_no_feria() {
        for date in ["2026-04-09", "2026-04-10", "2026-04-11"] {
            let (_, _, body) = get(&format!("/?date={date}"));
            assert!(!body.contains("after Palm Sunday"), "{date}");
        }
    }

    fn body_classes(path: &str) -> Vec<String> {
        let (status, _, body) = get(path);
        assert_eq!(status, StatusCode::OK, "{path}");
        let after = body.split_once(r#"<body class=""#).expect("body class").1;
        after[..after.find('"').unwrap()].split_whitespace().map(String::from).collect()
    }

    /// Dates come from the Julian paschalion, not hand-written Easter dates.
    #[test]
    fn seasonal_ornament_class_follows_the_paschalion() {
        let m = MoveableDates::compute(2026);
        for (what, date, want) in [
            // Veiled: Passion Sunday through Holy Saturday.
            ("Passion Sunday", m.passion_sunday, "season-passiontide"),
            ("mid-Passiontide", m.passion_sunday.add_days(3), "season-passiontide"),
            ("Palm Sunday", m.passion_sunday.add_days(7), "season-passiontide"),
            ("Good Friday", m.good_friday, "season-passiontide"),
            ("Holy Saturday", m.holy_saturday, "season-passiontide"),
            // Quiet: Septuagesima, Lent and Advent, and the violet days elsewhere.
            ("Septuagesima", m.septuagesima, "season-quiet"),
            ("Ash Wednesday", m.ash_wednesday, "season-quiet"),
            ("Saturday before Passion Sunday", m.passion_sunday.add_days(-1), "season-quiet"),
            ("Rogation Monday", m.ascension.add_days(-3), "season-quiet"),
            ("Advent Sunday", m.advent1, "season-quiet"),
            // Rose lifts the quiet for the day.
            ("Laetare", m.passion_sunday.add_days(-7), ""),
            ("Gaudete", m.advent3, ""),
            // Bright: Easter Sunday through the Saturday of the Pentecost octave.
            ("Easter Sunday", m.easter, "season-eastertide"),
            ("Easter Monday", m.easter.add_days(1), "season-eastertide"),
            ("Low Sunday", m.easter.add_days(7), "season-eastertide"),
            ("Ascension", m.ascension, "season-eastertide"),
            ("eve of Pentecost", m.pentecost.add_days(-1), "season-eastertide"),
            ("Pentecost", m.pentecost, "season-eastertide"),
            ("Ember Saturday in Pentecost", m.pentecost.add_days(6), "season-eastertide"),
            ("Trinity Sunday", m.pentecost.add_days(7), ""),
            ("Corpus Christi", m.pentecost.add_days(11), ""),
        ] {
            let slug = date_slug(date);
            for path in [format!("/lauds/{slug}"), format!("/?date={slug}")] {
                let classes = body_classes(&path);
                for class in ["season-passiontide", "season-quiet", "season-eastertide"] {
                    assert_eq!(classes.iter().any(|c| c == class), class == want, "{what} ({path}): {class} in {classes:?}");
                }
            }
        }
        // Holy Saturday's Vespers is I Vespers of Easter, and the Ember Saturday's I Vespers of
        // Trinity ends Paschaltide: the ornament follows the hour on hour pages and the day on home.
        let classes = body_classes(&format!("/vespers/{}", date_slug(m.holy_saturday)));
        assert!(classes.iter().any(|c| c == "season-eastertide"), "{classes:?}");
        let classes = body_classes(&format!("/vespers/{}", date_slug(m.pentecost.add_days(6))));
        assert!(!classes.iter().any(|c| c == "season-eastertide"), "{classes:?}");
    }

    /// The cross under the last Amen takes no leaf where the hour ends bare: a bare hour, and
    /// Vespers of All Saints followed by Vespers of the Dead, which is not a bare hour.
    #[test]
    fn an_hour_ending_bare_marks_its_end_cross() {
        let end = |path: &str| {
            let (status, _, body) = get(path);
            assert_eq!(status, StatusCode::OK, "{path}");
            let at = body.find(r#"<span class="hour-end-mark"#).expect("end mark");
            body[at..at + body[at..].find('>').unwrap()].to_string()
        };
        assert!(end("/vespers/2026-11-01").contains(r#"class="hour-end-mark is-bare""#));
        assert!(!body_classes("/vespers/2026-11-01").iter().any(|c| c == "hour-bare"));
        assert!(end("/lauds/2026-11-02").contains("is-bare"));
        for path in ["/vespers/2026-10-31", "/lauds/2026-11-01", "/compline/2026-10-07"] {
            assert!(!end(path).contains("is-bare"), "{path}");
        }
    }

    /// A bare hour (the Triduum's, the Office of the Dead's) is stamped `hour-bare` and never
    /// framed; the days around it are not.
    #[test]
    fn bare_hours_take_off_their_leaf() {
        let m = MoveableDates::compute(2026);
        let bare = |path: &str| body_classes(path).iter().any(|c| c == "hour-bare");
        let framed = |path: &str| body_classes(path).iter().any(|c| c == "rank-first-class");
        for (what, date) in
            [("Maundy Thursday", m.good_friday.add_days(-1)), ("Good Friday", m.good_friday), ("Holy Saturday", m.holy_saturday)]
        {
            for hour in ["lauds", "prime", "none"] {
                let path = format!("/{hour}/{}", date_slug(date));
                assert!(bare(&path) && !framed(&path), "{what}: {path}");
            }
        }
        // All Souls' Day is bare without the veil; Holy Saturday's Vespers is Easter's, framed.
        assert!(bare("/lauds/2026-11-02") && !framed("/lauds/2026-11-02"));
        let easter_eve = format!("/vespers/{}", date_slug(m.holy_saturday));
        assert!(!bare(&easter_eve) && framed(&easter_eve));
        for path in [format!("/lauds/{}", date_slug(m.good_friday.add_days(-2))), "/lauds/2026-10-07".into(), "/?date=2026-04-10".into()] {
            assert!(!bare(&path), "{path}");
        }
        // Laetare and the Annunciation in Lent: first class, but rose and violet are not framed,
        // and a white feast in a penitential season is.
        assert!(!framed(&format!("/lauds/{}", date_slug(m.passion_sunday.add_days(-7)))));
        assert!(framed("/lauds/2026-03-25"));
    }

    #[test]
    fn newcomer_guidance_and_feast_links() {
        // Hour page: collapsed-by-default How to read disclosure + quiet header feast link.
        let (status, _, lauds) = get("/lauds/2026-03-25");
        assert_eq!(status, StatusCode::OK);
        assert!(lauds.contains(r#"<details class="reading-key" name="hour-controls">"#));
        assert!(lauds.contains("<summary>How to read</summary>"));
        assert!(lauds.contains(r#"<a href="/about">About the Office</a>"#));
        assert!(lauds.contains(r#"class="feast-link hour-feast-link""#));
        assert!(lauds.contains("?from=lauds-2026-03-25"));

        // Reminders page: plain-English hour glosses beneath each hour name.
        let (status, _, reminders) = get("/reminders");
        assert_eq!(status, StatusCode::OK);
        assert!(reminders.contains(r#"<span class="reminder-hour-gloss">Morning praise</span>"#));
        assert!(reminders.contains(r#"<span class="reminder-hour-gloss">Prayer before sleep</span>"#));

        // Tabula Temporaria: figure & Ember days glosses + moveable feast overview links.
        let (status, _, year) = get("/calendar/2026");
        assert_eq!(status, StatusCode::OK);
        let year = year.replace("&#x2f;", "/");
        assert!(year.contains(r#"data-gloss-title="Golden Number""#));
        assert!(year.contains(r#"data-gloss-title="Dominical Letter""#));
        assert!(year.contains(r#"data-gloss-title="Ember days""#));
        assert!(
            year.contains(r#"<a class="feast-link" href="/feast/ash-wednesday?from=ordo-2026" title="About this feast">Ash Wednesday</a>"#)
        );
        assert!(year.contains(
            r#"<a class="feast-link" href="/feast/easter-sunday?from=ordo-2026" title="About this feast">Easter (Pascha) Day</a>"#
        ));

        // Month Ordo: inline feast link on feast days + Office details abbreviation glosses.
        let (status, _, march) = get("/calendar/2026/03");
        assert_eq!(status, StatusCode::OK);
        let march = march.replace("&#x2f;", "/");
        assert!(march.contains(r#"href="/feast/annunciation?from=ordo-2026-03-25" title="About this feast""#));
        assert!(march.contains(r#"data-gloss-title="Benedictus antiphon""#));
        assert!(march.contains(r#"data-gloss-title="Magnificat antiphon""#));
        assert!(march.contains(r#"data-gloss-title="Commemoration""#));
    }
}
