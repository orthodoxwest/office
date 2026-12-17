//! Page templates with native MiniJinja HTML autoescaping and explicit URL filters
//! (see [`crate::escape`]).

use minijinja::syntax::SyntaxConfig;
use minijinja::value::{Serde, Value};
use minijinja::{AutoEscape, Environment};

use crate::escape::url_start;
use crate::html::{render_flowing_block, render_liturgical_block, render_section_heading_with_id, typeset};
use crate::leader::{LeaderSection, leader_sections};
use crate::links::{home_link, nav_link};
use crate::usage::UsageData;
use crate::view::{
    AboutData, CalendarData, ErrorData, FeastPageData, FindData, HomeData, HourData, NotFoundData, PrivacyData, RemindersData,
};
use presentation::{season_label, title_case};

const TEMPLATES: [(&str, &str); 13] = [
    ("layout.html", include_str!("../templates/layout.html")),
    ("macros.html", include_str!("../templates/macros.html")),
    ("home.html", include_str!("../templates/home.html")),
    ("hour.html", include_str!("../templates/hour.html")),
    ("calendar.html", include_str!("../templates/calendar.html")),
    ("find.html", include_str!("../templates/find.html")),
    ("feast.html", include_str!("../templates/feast.html")),
    ("reminders.html", include_str!("../templates/reminders.html")),
    ("privacy.html", include_str!("../templates/privacy.html")),
    ("about.html", include_str!("../templates/about.html")),
    ("404.html", include_str!("../templates/404.html")),
    ("error.html", include_str!("../templates/error.html")),
    ("usage.html", include_str!("../templates/usage.html")),
];

/// The web has no Rust runtime. Include both curves with the dated page for offline use.
/// Each row is real milliseconds, normalized intensities as thousandths, nine local
/// star intensities, sky time and nine sRGB stops. The window and cloud seed are constant.
/// The browser interpolates at display cadence. Sample the press and the ink change more
/// densely than the sky, where the fastest pigment moves just a few levels in 200 ms.
fn twilight_curve(slug: &str, to_dark: bool) -> String {
    use std::fmt::Write;
    let Some(date) = calendar::Date::parse(slug) else { return String::new() };
    let sample = |ms| presentation::crown::twilight_frame(to_dark, date.month() as i32, date.day() as i32, ms as f32);
    let start = sample(0);
    let mut curve = format!("[[{:.6},{:.6},{}]", start.origin, start.halo, start.seed);
    let mut ms = 0;
    loop {
        let f = sample(ms);
        write!(curve, ",[{ms}").expect("writing to a String cannot fail");
        for v in [f.opacity, f.glow, f.daylight, f.ink, f.gild, f.glint, f.press, f.star, f.shimmer, f.arch_ink, f.epiphany]
            .into_iter()
            .chain(f.stars)
            .chain([f.rise, f.horizon, f.clouds, f.reflection])
        {
            write!(curve, ",{}", (1000. * v).round() as u32).expect("writing to a String cannot fail");
        }
        write!(curve, ",{}", f.sky_ms.round() as u32).expect("writing to a String cannot fail");
        for channel in f.sky.into_iter().flatten() {
            write!(curve, ",{channel}").expect("writing to a String cannot fail");
        }
        curve.push(']');
        if ms == f.duration {
            break;
        }
        ms += match ms {
            0..400 => 25,
            400..1000 | 5800..11_400 => 100,
            _ => 200,
        };
    }
    curve.push(']');
    curve
}

/// The parsed page templates, shareable for the life of the process.
pub struct Pages {
    env: Environment<'static>,
}

impl Pages {
    /// Parses the embedded templates. `asset_url` maps a static file name to
    /// its stamped URL, so a deploy that changes CSS or JS produces new URLs
    /// and one that leaves them alone keeps them cached.
    pub fn new(asset_url: impl Fn(&str) -> String + Send + Sync + 'static) -> Result<Pages, String> {
        let mut env = Environment::new();
        env.set_syntax(SyntaxConfig::builder().keep_trailing_newline(true).build().map_err(|e| format!("building template syntax: {e}"))?);
        // Native HTML autoescaping also preserves trusted macro and fragment output.
        env.set_auto_escape_callback(|_| AutoEscape::Html);
        env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
        for (name, source) in TEMPLATES {
            env.add_template(name, source).map_err(|e| format!("parsing {name} template: {e}"))?;
        }
        env.add_filter("url", |s: String| url_start(&s));
        env.add_filter("typeset", |s: String| typeset(&s));
        // A JSON string literal that stays inside its <script> (the home's WebSite data).
        env.add_filter("script_string", |s: String| Value::from_safe_string(script_string(&s)));
        env.add_filter("titlecase", |s: String| title_case(&s));
        env.add_filter("season_label", |s: String| season_label(&s));
        // A feast's antiphon, versicle or collect, set as the hours set it (℣/℟, the mediant).
        env.add_filter("feast_text", |s: String| Value::from_safe_string(render_liturgical_block(&s)));
        // A feast's collect, flowing as the hours set it.
        env.add_filter("feast_prayer", |s: String| Value::from_safe_string(render_flowing_block(&s)));
        let w = &presentation::feast::FEAST_WORDS;
        env.add_global(
            "feast_words",
            Value::from_pairs([
                ("find_title", w.find_title),
                ("find_prompt", w.find_prompt),
                ("every_year", w.every_year),
                ("days_hours", w.days_hours),
                ("texts_heading", w.texts_heading),
                ("common_mark", w.common_mark),
                ("whole_office", w.whole_office),
                ("everyone_keeps", w.everyone_keeps),
                ("monastic_heading", w.monastic_heading),
                ("todays_hours", w.todays_hours),
            ]),
        );
        env.add_function("nav_link", |base: String, date: String| nav_link(&base, &date));
        env.add_function("home_link", |date: String| home_link(&date));
        env.add_function("static", move |name: String| asset_url(&name));
        env.add_function("section_heading", |label: String, bare: Option<bool>, id: Option<String>| {
            Value::from_safe_string(render_section_heading_with_id(&label, bare.unwrap_or(false), id.as_deref()))
        });
        env.add_global("chant", false);
        env.add_global("first_light_dates", "");
        env.add_global("martyrology_hint", presentation::MARTYROLOGY_HINT);
        env.add_global("chant_hint", presentation::CHANT_HINT);
        env.add_global("previous_day", presentation::PREVIOUS_DAY);
        env.add_global("next_day", presentation::NEXT_DAY);
        // The ordo's § and fish, named in the note they open, as the apps name them.
        env.add_global("fast_day", presentation::FAST_DAY);
        env.add_global("abstinence_day", presentation::ABSTINENCE_DAY);
        env.add_global("open_this_day", presentation::OPEN_THIS_DAY);
        // How long an hour keeps the reader's place (hour.html's head).
        env.add_global("place_kept_minutes", presentation::PLACE_KEPT_MINUTES);
        // The About page's names in the menu and on home, as the apps set them.
        env.add_global("about_menu", presentation::about::ABOUT_MENU);
        env.add_global("about_introduction", presentation::about::ABOUT_INTRODUCTION);
        // The colophon's line on the native apps (presentation::stores); iOS joins it once
        // APP_STORE_ID is set.
        env.add_global("apps_lead", presentation::stores::APPS_LEAD);
        env.add_global("apps_apple", presentation::stores::APPS_APPLE);
        env.add_global("play_url", presentation::stores::PLAY_URL);
        env.add_global("app_store_id", presentation::stores::APP_STORE_ID.unwrap_or(""));
        env.add_global("app_store_url", presentation::stores::app_store_url().unwrap_or_default());
        env.add_global("play_label", presentation::stores::PLAY_LABEL);
        env.add_global("app_store_label", presentation::stores::APP_STORE_LABEL);
        env.add_global("about_apps", presentation::stores::ABOUT_APPS);
        env.add_global("reminders_app", presentation::stores::REMINDERS_APP);
        env.add_global("reminders_calendar", presentation::stores::REMINDERS_CALENDAR);
        env.add_global("reminders_calendar_lead", presentation::stores::REMINDERS_CALENDAR_LEAD);
        env.add_global("reminders_calendar_intro", presentation::stores::REMINDERS_CALENDAR_INTRO);
        // The office being prayed from each clock hour, as a script literal for home's pre-paint mark
        // of the hour ([start, slug, name, day offset], home.html).
        env.add_filter("twilight", twilight_curve);
        env.add_filter("epiphany_star", |slug: &str| {
            calendar::Date::parse(slug).is_some_and(|d| presentation::crown::epiphany_star(d.month() as i32, d.day() as i32))
        });
        env.add_global("hour_schedule", Value::from_safe_string(hour_schedule_literal()));
        // The in-hour "How to read" key and screen gloss notes (`presentation::gloss`).
        env.add_global("reading_key", reading_key_value(false));
        env.add_global("matins_lessons_key", reading_key_value(true));
        env.add_global("ordo_gloss", gloss_value(&presentation::gloss::ORDO_GLOSS));
        env.add_global("tabula_temporaria_gloss", gloss_value(&presentation::gloss::TABULA_TEMPORARIA_GLOSS));
        env.add_global("ember_days_gloss", gloss_value(&presentation::gloss::EMBER_DAYS_GLOSS));
        env.add_global("ordo_gloss_ben", gloss_value(&presentation::gloss::ORDO_BENEDICTUS_GLOSS));
        env.add_global("ordo_gloss_mag", gloss_value(&presentation::gloss::ORDO_MAGNIFICAT_GLOSS));
        env.add_global("ordo_gloss_com", gloss_value(&presentation::gloss::ORDO_COMMEMORATION_GLOSS));
        env.add_global("ordo_gloss_preces", gloss_value(&presentation::gloss::PRECES_GLOSS));
        env.add_global("ordo_gloss_suffrage", gloss_value(&presentation::gloss::SUFFRAGE_GLOSS));
        env.add_global("ordo_gloss_cross", gloss_value(&presentation::gloss::COMMEMORATION_OF_CROSS_GLOSS));
        env.add_global("monastic_gloss", gloss_value(&presentation::gloss::MONASTIC_OBSERVANCE_GLOSS));
        env.add_global("proper_gloss", gloss_value(&presentation::gloss::PROPER_GLOSS));
        env.add_global("common_gloss", gloss_value(&presentation::gloss::COMMON_GLOSS));
        env.add_global("octave_gloss", gloss_value(&presentation::gloss::OCTAVE_GLOSS));
        env.add_global("versicle_gloss", gloss_value(&presentation::gloss::VERSICLE_GLOSS));
        env.add_filter("vespers_note_gloss", |s: String| presentation::gloss::vespers_note_gloss(&s).map(gloss_value));
        env.add_filter("season_gloss", |s: String| presentation::gloss::season_gloss(&s).map(gloss_value));
        env.add_filter("day_name_gloss", |s: String| presentation::gloss::day_name_gloss(&s).map(gloss_value));
        env.add_filter("penitential_gloss", |s: String| presentation::gloss::penitential_gloss(&s).map(gloss_value));
        env.add_filter("rank_gloss", |s: String| presentation::gloss::rank_gloss(&s).map(gloss_value));
        env.add_filter("feast_text_gloss", |s: String| presentation::gloss::feast_text_gloss(&s).map(gloss_value));
        Ok(Pages { env })
    }

    /// The device clock, independent of the page being browsed. Include
    /// neighbouring years for offline pages and a server running over New Year.
    #[must_use]
    pub fn with_first_light(mut self, year: i32) -> Pages {
        let seasons =
            (year - 1..=year + 1).map(|y| presentation::first_light::dates(y).map(presentation::date_slug).join(" ")).collect::<Vec<_>>();
        self.env.add_global("first_light_dates", seasons.join(","));
        self
    }

    /// Offers the Chant setting in the menu: the data holds a score for a hymn or Marian
    /// antiphon (office::chant::offers_chant).
    #[must_use]
    pub fn with_chant(mut self, offered: bool) -> Pages {
        self.env.add_global("chant", offered);
        self
    }

    fn render<T: serde::Serialize>(&self, template: &str, data: &T) -> Result<String, String> {
        let tmpl = self.env.get_template(template).map_err(|e| e.to_string())?;
        tmpl.render(Value::from(Serde(data))).map_err(|e| format!("rendering {template}: {e:#}"))
    }

    pub fn home(&self, data: &HomeData) -> Result<String, String> {
        self.render("home.html", data)
    }

    /// A composed hour. With leader forms, the forms' sections are aligned
    /// into one page.
    /// At Prime the full composition carries the optional reading and Chapter
    /// Office. The same page serves all three choices, including offline.
    pub fn hour(
        &self,
        data: &mut HourData,
        forms: &[(liturgy::PrayerForm, &liturgy::OfficeHour)],
        after_prime: &[(liturgy::PrayerForm, &liturgy::OfficeHour)],
    ) -> Result<String, String> {
        let mut sections = leader_sections(forms)?;
        if !after_prime.is_empty() {
            let full = leader_sections(after_prime)?;
            after_prime_sections(&mut sections, full, after_prime[0].1)?;
        }
        data.leader_sections = sections;
        self.render("hour.html", data)
    }

    pub fn calendar(&self, data: &CalendarData) -> Result<String, String> {
        self.render("calendar.html", data)
    }

    pub fn find(&self, data: &FindData) -> Result<String, String> {
        self.render("find.html", data)
    }

    pub fn feast(&self, data: &FeastPageData) -> Result<String, String> {
        self.render("feast.html", data)
    }

    pub fn reminders(&self, data: &RemindersData) -> Result<String, String> {
        self.render("reminders.html", data)
    }

    pub fn about(&self, data: &AboutData) -> Result<String, String> {
        self.render("about.html", data)
    }

    pub fn privacy(&self, data: &PrivacyData) -> Result<String, String> {
        self.render("privacy.html", data)
    }

    pub fn not_found(&self, data: &NotFoundData) -> Result<String, String> {
        self.render("404.html", data)
    }

    pub fn error_page(&self, data: &ErrorData) -> Result<String, String> {
        self.render("error.html", data)
    }

    pub fn usage(&self, data: &UsageData) -> Result<String, String> {
        self.render("usage.html", data)
    }
}

/// The full office changes only the closing versicle and adds a contiguous
/// run of sections. On All Souls only the reading is inserted, before the
/// concluding versicle. Match the unchanged ends before wrapping the middle.
fn after_prime_sections(base: &mut Vec<LeaderSection>, full: Vec<LeaderSection>, hour: &liturgy::OfficeHour) -> Result<(), String> {
    let prefix = base.iter().zip(&full).take_while(|(a, b)| a == b).count();
    let suffix = base[prefix..].iter().rev().zip(full[prefix..].iter().rev()).take_while(|(a, b)| a == b).count();
    let mut start = prefix;
    if prefix + suffix < base.len() {
        let len = base.len();
        let closing = &mut base[prefix];
        if prefix + suffix + 1 != len || closing.label != "Blessing" || full.get(prefix).is_none_or(|s| s.label != closing.label) {
            return Err("after-prime closing mismatch".into());
        }
        closing.html =
            after_prime_variant(&closing.html, &["off", "on"], prefix) + &after_prime_variant(&full[prefix].html, &["chapter"], prefix);
        start += 1;
    }
    for i in start..full.len() - suffix {
        let mut section = full[i].clone();
        let reading = hour.sections[i].elements.iter().any(|e| e.source_ref.starts_with("ordinary/martyrology/"));
        let choices: &[&str] = if reading { &["on", "chapter"] } else { &["chapter"] };
        let heading =
            if section.label.is_empty() { String::new() } else { render_section_heading_with_id(&section.label, section.bare, None) };
        section.label.clear();
        section.html = after_prime_variant(&(heading + &section.html), choices, i);
        base.insert(i, section);
    }
    Ok(())
}

/// One reading of a passage, for the After Prime choices that read it: the reader's choice
/// (`data-martyrology` on the root) shows the variant whose choices name it. `passage` numbers
/// the passage, so the page can tell a passage's other readings from a neighbouring passage's
/// (the place kept across a change of setting goes to the same passage read another way).
fn after_prime_variant(html: &str, choices: &[&str], passage: usize) -> String {
    format!("<div data-martyrology-variant=\"{}\" data-martyrology-passage=\"{passage}\">{html}</div>", choices.join(" "))
}

// Template escaping and the undated brand link.
/// `presentation::CURRENT_HOUR_SCHEDULE` as a JavaScript array literal: `[[0,"compline","Compline",-1],…]`.
fn hour_schedule_literal() -> String {
    let entries: Vec<String> = presentation::CURRENT_HOUR_SCHEDULE
        .iter()
        .map(|(start, slug, name, offset)| format!("[{start},\"{slug}\",\"{name}\",{offset}]"))
        .collect();
    format!("[{}]", entries.join(","))
}

fn gloss_value(g: &presentation::gloss::Gloss) -> Value {
    minijinja::context! {
        title => g.title,
        note => g.note,
    }
}

fn reading_key_value(matins_lessons: bool) -> Value {
    use presentation::gloss::{
        MATINS_LESSONS_KEY, READING_KEY_FOOT_AFTER, READING_KEY_FOOT_BEFORE, READING_KEY_FOOT_LINK, READING_KEY_ITEMS, READING_KEY_LABEL,
        READING_KEY_TITLE,
    };
    let (rows, title, foot) = if matins_lessons {
        (MATINS_LESSONS_KEY, "A daily devotion from Matins", "More in ")
    } else {
        (READING_KEY_ITEMS, READING_KEY_TITLE, READING_KEY_FOOT_BEFORE)
    };
    let items: Vec<Value> = rows
        .iter()
        .map(|item| {
            minijinja::context! {
                mark => item.mark,
                spoken => item.spoken,
                style => item.style.name(),
                text => item.text,
            }
        })
        .collect();
    minijinja::context! {
        label => READING_KEY_LABEL,
        title => title,
        items => items,
        foot_before => foot,
        foot_link => READING_KEY_FOOT_LINK,
        foot_after => READING_KEY_FOOT_AFTER,
    }
}

/// `s` as a JSON string literal, quoted, safe inside a `<script>` element: `<`, `>` and `&` are
/// escaped too, so no `</script>` or comment opener can close it early.
fn script_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::{Pages, TEMPLATES, script_string};
    use crate::links::static_url;

    fn source(name: &str) -> &'static str {
        TEMPLATES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s).unwrap()
    }

    #[test]
    fn script_strings_cannot_close_their_script() {
        assert_eq!(script_string("https://example.org/"), "\"https://example.org/\"");
        assert_eq!(script_string("a\"</script><!--\\"), "\"a\\\"\\u003c/script\\u003e\\u003c!--\\\\\"");
    }

    #[test]
    fn templates_escape_values_and_preserve_explicit_markup() {
        let mut pages = Pages::new(|name| static_url(name, "test")).unwrap();
        pages
            .env
            .add_template("boundary.html", r#"<p title="{{ text }}">{{ text }}</p><a href="{{ link|url }}">Link</a>{{ markup|safe }}"#)
            .unwrap();
        let html = pages
            .env
            .get_template("boundary.html")
            .unwrap()
            .render(minijinja::context! {
                text => r#"" onmouseover="alert(1)"><script>alert(2)</script> + & café"#,
                link => "javascript:alert(3)",
                markup => "<strong>Trusted &amp; text</strong>",
            })
            .unwrap();
        assert!(html.contains(r#"title="&quot; onmouseover=&quot;alert(1)&quot;&gt;&lt;script&gt;"#));
        assert!(html.contains(" + &amp; café"));
        assert!(!html.contains("<script>") && !html.contains("javascript:"));
        assert!(html.contains(r##"href="#invalid-url""##));
        assert!(html.ends_with("<strong>Trusted &amp; text</strong>"));
        assert!(pages.env.render_str("{{ missing }}", ()).is_err());
    }

    #[test]
    fn about_lights_the_hour_home_lights_and_ends_with_its_invitation() {
        use crate::view::{AboutData, Chrome};
        let pages = Pages::new(|name| static_url(name, "test")).unwrap();
        let today = calendar::Date::new(2026, 11, 13);
        let chrome = || Chrome { page: "about".into(), ..Chrome::default() };
        let afternoon = pages.about(&AboutData::new(chrome(), today, 15)).unwrap();
        assert_eq!(afternoon.matches("about-hour is-current").count(), 1);
        assert!(afternoon.contains(r#"<div class="about-hour is-current" data-hour="none">"#));
        assert!(afternoon.contains(r#"<a class="pray-now" href="&#x2f;none&#x2f;2026-11-13">Pray None</a>"#));
        // The door is the page's last word, after the last paragraph.
        let door = afternoon.find("about-door").unwrap();
        assert!(afternoon.find("issues/new\">issue tracker</a>").unwrap() < door);
        // From midnight to 2am home lights no hour, and invites to yesterday's Compline.
        let late = pages.about(&AboutData::new(chrome(), today, 1)).unwrap();
        assert!(!late.contains("is-current"));
        assert!(late.contains(r#"<a class="pray-now" href="&#x2f;compline&#x2f;2026-11-12">Pray Compline</a>"#));
    }

    // Each column of the daily usage table is its own count: Matins under Matins, Lauds under Lauds.
    #[test]
    fn usage_day_table_columns_line_up() {
        use crate::usage::{Corrections, UsageDay, usage_data};
        let pages = Pages::new(|name| static_url(name, "test")).unwrap();
        let today = UsageDay {
            day: "2026-12-01".into(),
            users: 90,
            matins: 11,
            hours: [21, 22, 23, 24, 25, 26, 27],
            ordo: 31,
            reminders: 32,
            ..UsageDay::default()
        };
        let data = usage_data(vec![today], 7, Some("2026-12-01"), &presentation::usage::DIMENSIONS, &Corrections::default());
        let html = pages.usage(&data).unwrap();
        let table = &html[html.find(r#"<table class="usage-table usage-days">"#).unwrap()..];
        let table = &table[..table.find("</table>").unwrap()];
        let head = &table[..table.find("</thead>").unwrap()];
        let row = &table[table.find("usage-today").unwrap()..];
        let heads: Vec<&str> = head.split("<th scope=\"col\"").skip(1).map(|th| th.split("</th>").next().unwrap()).collect();
        let cells: Vec<&str> = row.split("<td").skip(1).map(|td| td.split("</td>").next().unwrap().rsplit('>').next().unwrap()).collect();
        assert_eq!(heads.len(), cells.len() + 1, "a heading for the date and one over each count: {heads:?} {cells:?}");
        let under = |name: &str| {
            cells[heads.iter().position(|h| h.ends_with(&format!("<span>{name}</span>")) || h.ends_with(&format!(">{name}"))).unwrap() - 1]
        };
        for (name, want) in [("Matins", "11"), ("Lauds", "21"), ("Compline", "27"), ("Ordo", "31"), ("Reminders", "32"), ("Readers", "90")]
        {
            assert_eq!(under(name), want, "{name}");
        }
    }

    #[test]
    fn colophon_names_only_the_apps_that_are_in_a_store() {
        use crate::view::{AboutData, Chrome};
        let pages = Pages::new(|name| static_url(name, "test")).unwrap();
        let chrome = Chrome { page: "about".into(), ..Chrome::default() };
        let html = pages.about(&AboutData::new(chrome, calendar::Date::new(2026, 11, 13), 15)).unwrap();
        let footer = &html[html.find("<footer>").unwrap()..];
        assert!(footer.contains(r#"data-store="android"><a href="https:&#x2f;&#x2f;play.google.com&#x2f;store&#x2f;apps&#x2f;details?id=org.orthodoxwest.office">Android</a>"#));
        // iPhone, Safari's banner and the line for an iPhone reader come with the listing.
        let ios = presentation::stores::APP_STORE_ID.is_some();
        assert_eq!(footer.contains(r#"data-store="ios""#), ios);
        assert_eq!(footer.contains("app-stores has-ios"), ios);
        assert_eq!(html.contains(r#"name="apple-itunes-app""#), ios);
    }

    #[test]
    fn layout_brand_is_today_home() {
        let body = source("layout.html");
        // The brand must not carry the page's date, which pins an overnight
        // app to yesterday.
        for want in [r#"data-nav-home="today""#, r#"nav_link("/", "")"#, "not show_today"] {
            assert!(body.contains(want), "template is missing {want:?}");
        }
        assert!(!body.contains(r#"nav_link("/", d)"#));
        assert!(!body.contains(r#"{% if p == "home" %} active{% endif %}"#), "not every home page is current");
    }

    // Home marks the device's hour before its first paint from presentation's schedule, so the
    // inline script and the server cannot disagree on a boundary.
    #[test]
    fn home_marks_the_hour_from_the_shared_schedule() {
        let pages = Pages::new(|name| static_url(name, "test")).unwrap();
        let html = pages.home(&crate::view::HomeData { date_slug: "2026-11-13".into(), ..Default::default() }).unwrap();
        let literal = super::hour_schedule_literal();
        assert!(literal.starts_with(r#"[[0,"compline","Compline",-1],[2,"lauds","Lauds",0],"#), "{literal}");
        assert_eq!(literal.matches('[').count(), presentation::CURRENT_HOUR_SCHEDULE.len() + 1);
        assert!(html.contains(&format!("{literal}.forEach(")), "home's pre-paint script reads the schedule");
    }
}
