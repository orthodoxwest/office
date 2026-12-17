use std::path::Path;

use calendar::DataSource;
use tools::fs::FsData;

use super::*;

fn repo_data() -> FsData {
    FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"))
}

#[test]
fn the_embedded_corpus_is_the_data_directory() {
    let fs = repo_data();
    let data = EmbeddedData::new().unwrap();
    for dir in ["texts", "feasts", "office"] {
        let want: Vec<_> = fs
            .walk(dir)
            .unwrap()
            .into_iter()
            .filter(|(rel, _)| pack::embedded(&format!("{dir}/{rel}")))
            .map(|(rel, bytes)| (rel.clone(), pack::packed(&rel, bytes)))
            .collect();
        let got = data.walk(dir).unwrap();
        let paths = |files: &[(String, Vec<u8>)]| files.iter().map(|(rel, _)| rel.clone()).collect::<Vec<_>>();
        assert_eq!(paths(&got), paths(&want), "{dir}");
        assert!(got == want, "{dir}: contents differ");
    }
    for file in [
        "appointment-scopes.json",
        "chant-doxologies.txt",
        "chant-tunes.txt",
        "collect-conclusions.txt",
        "latin-incipits.txt",
        "penitential.txt",
    ] {
        let want = fs.read(file).unwrap().map(|s| String::from_utf8(pack::packed(file, s.into_bytes())).unwrap());
        assert_eq!(data.read(file).unwrap(), want, "{file}");
    }
    for file in ["review/provenance.csv", "audit-ok.txt", "texts/chant/psalms/134.gabc"] {
        assert_eq!(data.read(file).unwrap(), None, "{file}");
    }
}

#[test]
fn packing_keeps_all_but_comment_lines() {
    let text = "[a]\n# SOURCE: note\nLine one\n  # indented note\nLine #2\r\n\n#last";
    assert_eq!(pack::packed("texts/x.txt", text.as_bytes().to_vec()), b"[a]\nLine one\nLine #2\r\n\n");
    assert_eq!(pack::packed("texts/x.gabc", text.as_bytes().to_vec()), text.as_bytes());
    assert_eq!(pack::packed("appointment-scopes.json", b"# not a comment".to_vec()), b"# not a comment");
}

#[test]
fn composes_what_the_web_composes() {
    let core = OfficeCore::new().expect("embedded engine");
    let fs = repo_data();
    let engine = Engine::load(&fs).unwrap();
    let days = tools::year::load_office_days(&fs, 2026).unwrap();
    let moveable = MoveableDates::compute(2026);
    for (month, day) in [(1, 6), (4, 3), (4, 5), (9, 30), (12, 25)] {
        for hour in hour_names() {
            let view = core.compose(hour.clone(), 2026, month, day, "private".into(), "off".into(), false).unwrap();
            let date = Date::new(2026, month, day);
            let want = engine.compose_hour(&hour, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            // With the Chant setting off, the apps leave out each score the web hides.
            let mut sections = render_blocks::hour_sections(&want);
            sections.iter_mut().for_each(|s| s.blocks.retain(|b| b.chant != render_blocks::ChantVariant::On));
            // Each space follows the block shown above it.
            render_blocks::space_blocks(sections.iter_mut().flat_map(|s| &mut s.blocks));
            let want_sections: Vec<SectionView> = sections.into_iter().map(SectionView::from).collect();
            assert_eq!(format!("{:?}", view.sections), format!("{want_sections:?}"), "{hour} 2026-{month}-{day}");
            assert_eq!(view.title, want.title);
        }
    }
}

#[test]
fn the_little_hours_show_posture_cues_when_a_priest_or_deacon_leads() {
    let core = OfficeCore::new().unwrap();
    let cues = |hour: &str, form: &str| {
        let view = core.compose(hour.into(), 2026, 10, 4, form.into(), "off".into(), false).unwrap();
        format!("{:?}", view.sections).matches("style: Posture").count()
    };
    for hour in ["prime", "terce", "sext", "none"] {
        assert_eq!(cues(hour, "private"), 0, "{hour}");
        assert!(cues(hour, "priest") > 0 && cues(hour, "deacon") == cues(hour, "priest"), "{hour}");
    }
    for hour in ["lauds", "vespers"] {
        assert!(cues(hour, "private") > 0 && cues(hour, "priest") == cues(hour, "private"), "{hour}");
    }
    assert_eq!(cues("compline", "priest"), 0);
}

#[test]
fn the_after_prime_setting_reads_the_martyrology_or_the_chapter_office() {
    let core = OfficeCore::new().unwrap();
    let text = |v: &HourView| format!("{:?}", v.sections);
    let prime = |setting: &str| core.compose("prime".into(), 2026, 9, 7, "private".into(), setting.into(), false).unwrap();
    let (off, on, chapter) = (prime("off"), prime("on"), prime("chapter"));
    assert_eq!(
        (off.after_prime.as_deref(), on.after_prime.as_deref(), chapter.after_prime.as_deref()),
        (Some("off"), Some("on"), Some("chapter"))
    );
    assert!(!text(&off).contains("Martyrology for tomorrow, September 8") && text(&on).contains("Martyrology for tomorrow, September 8"));
    assert!(!text(&off).contains("this may laudably be done"));
    // May 29 is held, so Prime on May 28 has no reading to toggle in either app.
    for setting in ["off", "on", "chapter"] {
        let held = core.compose("prime".into(), 2026, 5, 28, "private".into(), setting.into(), false).unwrap();
        assert_eq!(held.after_prime, None);
        assert_eq!(text(&held).contains("Right dear in the sight"), setting == "chapter");
        assert!(!text(&held).contains("this may laudably be done"));
        assert!(!text(&held).contains("Martyrology for tomorrow"));
    }
    assert!(text(&chapter).contains("Martyrology for tomorrow, September 8") && text(&chapter).contains("Right dear in the sight"));
    assert!(!text(&on).contains("Right dear in the sight"));
    // Another hour, and a Prime without the Martyrology (Good Friday), have nothing to show.
    assert_eq!(core.compose("lauds".into(), 2026, 9, 7, "private".into(), "on".into(), false).unwrap().after_prime, None);
    for setting in ["off", "on", "chapter"] {
        let good_friday = core.compose("prime".into(), 2026, 4, 10, "private".into(), setting.into(), false).unwrap();
        assert_eq!(good_friday.after_prime, None);
        assert!(!text(&good_friday).contains("Right dear in the sight"));
    }
}

#[test]
fn an_hour_of_a_first_class_day_is_framed() {
    let core = OfficeCore::new().unwrap();
    let hour = |h: &str, m, d| core.compose(h.into(), 2026, m, d, "private".into(), "off".into(), false).unwrap().first_class;
    assert!(hour("lauds", 12, 25));
    // I Vespers takes the feast's rank; the Vigil's own Lauds is first class but violet.
    assert!(hour("vespers", 12, 24));
    assert!(!hour("lauds", 12, 24));
    assert!(!hour("lauds", 12, 23));
    assert!(!hour("lauds", 10, 7));
    // First class for precedence, but violet or black: a Sunday in Lent, Ash Wednesday, Good Friday.
    assert!(!hour("lauds", 3, 15));
    assert!(!hour("lauds", 2, 25));
    assert!(!hour("lauds", 4, 10));
    // Nor rose (Laetare), nor a bare white hour (Maundy Thursday); a white feast in Lent is framed.
    assert!(!hour("lauds", 3, 22));
    assert!(!hour("lauds", 4, 9));
    assert!(hour("lauds", 3, 25));
}

#[test]
fn the_gilding_keeps_the_season_and_a_bare_hour_takes_off_its_leaf() {
    let core = OfficeCore::new().unwrap();
    let hour = |h: &str, m, d| core.compose(h.into(), 2026, m, d, "private".into(), "off".into(), false).unwrap();
    let home = |m, d| core.home(civil(2026, m, d), civil(2026, m, d), 9).unwrap().ornament;
    // Quiet through Lent and Advent and on a violet day; rose lifts it; Passiontide veils; an
    // ordinary day keeps the gold.
    assert_eq!((hour("lauds", 3, 11).ornament.as_str(), home(3, 11)), ("quiet", "quiet".into()));
    assert_eq!((hour("lauds", 12, 1).ornament.as_str(), home(9, 16)), ("quiet", "quiet".into()));
    assert_eq!((hour("lauds", 3, 22).ornament.as_str(), home(12, 13)), ("", "".into()));
    assert_eq!(hour("lauds", 4, 10).ornament, "passiontide");
    assert_eq!((hour("lauds", 10, 7).ornament.as_str(), home(10, 7)), ("", "".into()));
    // Paschaltide runs through the Saturday of the Pentecost octave, whose I Vespers is Trinity's.
    assert_eq!((hour("lauds", 6, 6).ornament.as_str(), home(6, 6)), ("eastertide", "eastertide".into()));
    assert_eq!((hour("vespers", 6, 6).ornament.as_str(), home(6, 7)), ("", "".into()));
    // Bare: the Triduum and All Souls; not the day before, nor Holy Saturday's Vespers (Easter's).
    assert!(hour("lauds", 4, 9).bare && hour("prime", 4, 10).bare && hour("none", 4, 11).bare && hour("lauds", 11, 2).bare);
    assert!(!hour("lauds", 4, 8).bare && !hour("vespers", 4, 11).bare && !hour("lauds", 10, 7).bare);
    // The eve of All Souls: Vespers of All Saints keep their leaf; Vespers of the Dead after
    // them go bare section by section, from their heading to the end of the hour.
    let eve = hour("vespers", 11, 1);
    let first = eve.sections.iter().position(|s| s.bare).unwrap();
    assert!(!eve.bare && first > 0 && eve.sections[first].label == "Vespers of the Dead");
    assert!(eve.sections[first..].iter().all(|s| s.bare));
}

#[test]
fn rejects_bad_requests() {
    let core = OfficeCore::new().unwrap();
    assert!(core.compose("matins".into(), 2026, 1, 1, "private".into(), "off".into(), false).is_err());
    assert!(core.compose("lauds".into(), 2026, 2, 30, "private".into(), "off".into(), false).is_err());
    assert!(core.compose("lauds".into(), 2026, 1, 1, "bishop".into(), "off".into(), false).is_err());
}

fn civil(year: i32, month: i32, day: i32) -> CivilDate {
    CivilDate { year, month, day }
}

#[test]
fn home_invites_to_the_current_office_only_today() {
    let core = OfficeCore::new().unwrap();
    let today = civil(2026, 3, 15);
    let home = core.home(today, today, 18).unwrap();
    assert_eq!(home.date_label, "Sunday, March 15, 2026");
    assert_eq!(home.feast, "III Sunday in Lent");
    // The celebration already names the season.
    assert_eq!(home.season, "");
    assert_eq!(home.color, "violet");
    assert_eq!((home.pray_now_label.as_str(), home.current_hour.as_str()), ("Pray Vespers", "vespers"));
    assert_eq!(home.pray_now_gloss, "Evening prayer");
    assert_eq!(crate::hour_note("prime".into()), "Prayer as work begins");
    assert_eq!(crate::hour_note("matins".into()), "The night office");
    // Compline after midnight belongs to yesterday, and marks no hour today.
    let late = core.home(today, today, 1).unwrap();
    assert_eq!((late.pray_now_hour.as_str(), late.pray_now_date, late.current_hour.as_str()), ("compline", civil(2026, 3, 14), ""));
    assert_eq!(late.compline_night_date, Some(civil(2026, 3, 14)));
    assert_eq!(home.compline_night_date, None);
    assert_eq!(core.home(today, today, 2).unwrap().compline_night_date, None);
    assert_eq!(core.home(today, today, 20).unwrap().compline_night_date, Some(today));
    // Its invitation still says what Compline is.
    assert_eq!(late.pray_now_gloss, "Prayer before sleep");
    let other = core.home(civil(2026, 3, 16), today, 18).unwrap();
    assert_eq!((other.pray_now_label.as_str(), other.is_today, other.pray_now_gloss.as_str()), ("Open Lauds", false, ""));
    assert_eq!(other.compline_night_date, None);
    assert_eq!(core.home(civil(2026, 3, 30), today, 9).unwrap().ornament, "passiontide");
}

/// On an evening that keeps the morrow, the invitation to Vespers says so (#951).
#[test]
fn home_says_first_vespers_on_the_eve_of_a_feast() {
    let core = OfficeCore::new().unwrap();
    let eve = civil(2026, 12, 24);
    // The flag the wide niche reads to keep the gloss under its invitation (#959).
    let vespers = core.home(eve, eve, 18).unwrap();
    assert_eq!((vespers.pray_now_gloss.as_str(), vespers.pray_now_eve), ("First Vespers of the Nativity of Our Lord", true));
    let compline = core.home(eve, eve, 21).unwrap();
    assert_eq!((compline.pray_now_gloss.as_str(), compline.pray_now_eve), ("Prayer before sleep", false));
    let saturday = civil(2026, 11, 28);
    assert_eq!(core.home(saturday, saturday, 18).unwrap().pray_now_gloss, "First Vespers of I Sunday of Advent");
    let plain = civil(2026, 12, 23);
    let evening = core.home(plain, plain, 18).unwrap();
    assert_eq!((evening.pray_now_gloss.as_str(), evening.pray_now_eve), ("Evening prayer", false));
}

#[test]
fn about_lights_and_invites_to_the_hour_home_does() {
    let core = OfficeCore::new().unwrap();
    let today = civil(2026, 3, 15);
    for hour in 0..24 {
        let home = core.home(today, today, hour).unwrap();
        let about = crate::about_now(today, hour).unwrap();
        assert_eq!(
            (about.current.as_str(), about.pray_now_label.as_str(), about.pray_now_hour.as_str(), about.pray_now_date),
            (home.current_hour.as_str(), home.pray_now_label.as_str(), home.pray_now_hour.as_str(), home.pray_now_date),
            "{hour}"
        );
    }
    let blocks = crate::about().blocks;
    assert_eq!(blocks.last().map(|b| b.kind.as_str()), Some("invitation"));
    // Before it, the apps name the website, for a reader who found the app first.
    let web = &blocks[blocks.len() - 2];
    assert_eq!(web.kind, "paragraph");
    assert!(web.runs.iter().any(|r| r.link == "https://orthodoxwestbreviary.com"));
}

/// Matins closes About's table and home's hours under Night, after the evening, coming soon: no link and no part in
/// the hour now, nor in reminders, until the app prays it.
#[test]
fn matins_is_shown_coming_soon_under_night() {
    let about = crate::about();
    let labels: Vec<&str> = about.periods.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["Morning", "Day", "Evening", "Night"]);
    let night = about.periods.last().unwrap();
    assert_eq!(night.label, "Night");
    let matins = &night.hours[0];
    assert_eq!((matins.hour.as_str(), matins.name.as_str(), matins.gloss.as_str()), ("matins", "Matins", "The night office"));
    assert!(matins.coming_soon && matins.sign == "star" && matins.angle == 270.0);
    assert!(about.periods[..3].iter().flat_map(|p| &p.hours).all(|h| !h.coming_soon && h.sign != "star"));
    assert_eq!(about.coming_soon, "coming soon");
    assert_eq!((about.horologium_height, about.horologium_night_depth), (160.0, 22.0));
    let home = crate::home_night();
    assert_eq!((home.label.as_str(), home.hour.as_str(), home.name.as_str()), ("Night", "matins", "Matins"));
    assert_eq!((home.gloss.as_str(), home.coming_soon.as_str()), ("The night office", "coming soon"));
    assert!(crate::reminder_periods().iter().all(|p| !p.hours.iter().any(|h| h == "matins")));
    let core = OfficeCore::new().unwrap();
    // The engine composes Matins of the Dead for the CLI; the apps do not ask for it yet.
    assert!(core.compose("matins".into(), 2026, 11, 2, "private".into(), "off".into(), false).is_err());
    let today = civil(2026, 3, 15);
    for hour in 0..24 {
        assert_ne!(core.home(today, today, hour).unwrap().current_hour, "matins", "{hour}");
    }
}

/// About's specimen sets lines an hour prints, as it prints them (the ✠ where it falls, the
/// rubric's own words), and each form's greeting is the one that form's hour gives.
#[test]
fn abouts_specimen_is_lines_the_hour_prints() {
    let core = OfficeCore::new().unwrap();
    let s = crate::about().specimen;
    let lines = |form: &str| -> Vec<String> {
        let hour = core.compose("lauds".into(), 2026, 11, 19, form.into(), "off".into(), false).unwrap();
        hour.sections.iter().flat_map(|sec| &sec.blocks).map(|b| b.runs.iter().map(|r| r.text.as_str()).collect::<String>()).collect()
    };
    let has = |lines: &[String], want: &str| lines.iter().any(|l| l.trim() == want);
    for form in ["private", "deacon", "priest"] {
        let l = lines(form);
        assert!(has(&l, &s.rubric), "{form}: {}", s.rubric);
        assert!(has(&l, &s.opening_versicle), "{form}: {}", s.opening_versicle);
        assert!(has(&l, &s.opening_response), "{form}: {}", s.opening_response);
        let secret = format!("{} {}", s.secret_voiced, s.secret_silent.trim_end_matches('…'));
        assert!(l.iter().any(|line| line.starts_with(&secret)), "{form}: {secret}");
        let (v, r) = if form == "private" { (&s.alone_versicle, &s.alone_response) } else { (&s.priest_versicle, &s.priest_response) };
        assert!(has(&l, v) && has(&l, r), "{form}: {v} / {r}");
    }
    let labels = [&s.alone_label, &s.deacon_label, &s.priest_label];
    assert_eq!(labels.map(|l| l.as_str()), liturgy::PrayerForm::ALL.map(|f| f.label()));
}

#[test]
fn home_sets_the_days_versicle_on_a_plain_day() {
    let core = OfficeCore::new().unwrap();
    let placidus = core.home(civil(2026, 10, 5), civil(2026, 10, 5), 15).unwrap();
    assert_eq!(
        (placidus.versicle.as_str(), placidus.response.as_str()),
        ("Let the Saints be joyful with glory.", "Let them rejoice in their beds.")
    );
    // A Lenten feria, Passiontide, and a day with a commemoration go without.
    for (m, d) in [(3, 11), (3, 30), (10, 12)] {
        let home = core.home(civil(2026, m, d), civil(2026, m, d), 9).unwrap();
        assert_eq!((home.versicle.as_str(), home.response.as_str()), ("", ""), "{m}-{d}");
    }
}

#[test]
fn home_parts_a_feast_from_its_familiar_name() {
    let core = OfficeCore::new().unwrap();
    let corpus = core.home(civil(2026, 6, 11), civil(2026, 6, 11), 9).unwrap();
    assert_eq!(
        (corpus.feast_name.as_str(), corpus.feast_alias.as_str()),
        ("The Feast of the Most Holy Body of Christ", "(Corpus Christi)")
    );
    assert_eq!(corpus.feast, "The Feast of the Most Holy Body of Christ (Corpus Christi)");
    let placidus = core.home(civil(2026, 10, 5), civil(2026, 10, 5), 9).unwrap();
    assert_eq!((placidus.feast_name.as_str(), placidus.feast_alias.as_str()), (placidus.feast.as_str(), ""));
}

#[test]
fn rogation_tuesday_reaches_the_month_home_and_reminders() {
    let core = OfficeCore::new().unwrap();
    for (year, month, day, principal) in [(2025, 5, 27, "St Bede"), (2026, 5, 19, "Easter feria"), (2027, 6, 8, "Easter feria")] {
        let date = civil(year, month, day);
        let home = core.home(date, date, 9).unwrap();
        let rows = core.ordo_month(year, month).unwrap();
        let row = &rows.days[day as usize - 1];
        assert_eq!(row.ordo_listing, "Rogation Tuesday (Comm)");
        assert_eq!(home.ordo_listing, row.ordo_listing);
        assert!(home.feast.starts_with(principal), "{}", home.feast);
        assert_eq!(row.feast, home.feast);
        assert_eq!(row.commemoration_ids, home.commemoration_ids);
        assert_eq!(row.commemoration_ids.len(), row.commemorations.len());
        assert!(row.monastic.is_empty());
        let choice = ReminderChoice { hour: "lauds".into(), hour_of_day: 7, minute: 0 };
        let reminders = core.reminders(date, 1, vec![choice], vec![true; 7], None).unwrap();
        assert_eq!(reminders.len(), 1);
        assert_eq!(reminders[0].feast, home.feast);
        assert!(reminders[0].description.ends_with(&row.ordo_listing));
    }
}

#[test]
fn the_ordo_month_matches_the_web_rows() {
    let core = OfficeCore::new().unwrap();
    let march = core.ordo_month(2026, 3).unwrap();
    assert_eq!((march.name.as_str(), march.days.len()), ("March", 31));
    let first = &march.days[0];
    assert_eq!((first.feast.as_str(), first.rank.as_str(), first.weekday.as_str()), ("I Sunday in Lent", "1cl", "Sun"));
    assert_eq!(first.commemorations, ["St David of Wales, Bishop & Confessor"]);
    assert_eq!(first.benedictus_antiphon, "Then was Jesus");
    assert!(first.lauds_suffrage);
    assert_eq!(first.vespers_note, "II Vespers of preceding");
    assert!(core.ordo_month(2026, 13).is_err());
}

/// A course's runs laid out a day at a time, `None` past a month's end.
fn course_days(course: &[CourseMonthView]) -> Vec<Vec<Option<String>>> {
    course
        .iter()
        .map(|m| {
            let mut days = vec![None; course_span() as usize];
            let mut next = 0;
            for r in &m.runs {
                assert_eq!(r.start, next, "runs abut, in order");
                assert!(r.days > 0);
                for d in r.start..r.start + r.days {
                    days[d as usize] = Some(r.color.clone());
                }
                next = r.start + r.days;
            }
            days
        })
        .collect()
}

#[test]
fn the_year_course_matches_the_web_strip() {
    let core = OfficeCore::new().unwrap();
    let fs = repo_data();
    for year in [2026, 2027, 2028] {
        // The web lays its band from the server's own office days (tools::year::office_days),
        // the days its rows' colour rails are set from; the apps' must spell the same, day by day.
        let web = tools::year::load_office_days(&fs, year).unwrap();
        let mut want = vec![vec![None; course_span() as usize]; 12];
        for d in &web {
            want[d.date.month() as usize - 1][d.date.day() as usize - 1] = Some(d.color.as_str().to_string());
        }
        let course = core.ordo_course(year).unwrap();
        assert_eq!(course.len(), 12);
        assert_eq!(course_days(&course), want, "{year}");
        // Runs are maximal: no two neighbours share a colour.
        for m in &course {
            assert!(m.runs.windows(2).all(|w| w[0].color != w[1].color), "{year}");
        }
        // February is short: its band ends at day 28 or 29, the hairline showing in its tail.
        let feb = course[1].runs.last().unwrap();
        assert_eq!(feb.start + feb.days, if year % 4 == 0 { 29 } else { 28 });
    }
    // A month page carries the same course, and its rows the same colours.
    let march = core.ordo_month(2026, 3).unwrap();
    assert_eq!(march.course, core.ordo_course(2026).unwrap());
    let rows: Vec<_> = march.days.iter().map(|d| Some(d.color.clone())).collect();
    assert_eq!(course_days(&march.course)[2][..31], rows[..]);
    // Today's lozenge hangs at the middle of its day's 31st, as app.js places it.
    assert!((course_place(13) - 12.5 / 31.0).abs() < 1e-12);
}

/// Home names the Nativity's octave under the Circumcision, its eighth day (#833), as the web does.
#[test]
fn home_names_the_nativity_octave_on_the_first_of_january() {
    let core = OfficeCore::new().unwrap();
    let note = |y, m, d| core.home(civil(y, m, d), civil(y, m, d), 9).unwrap().octave_note;
    assert_eq!(note(2026, 12, 31), "Octave of Christmas");
    assert_eq!(note(2027, 1, 1), "Octave of Christmas");
    assert_eq!(note(2027, 1, 2), "");
}

/// The apps bind the octaves as the web's month rows do: both read `presentation::rails` over the
/// whole year, so 1 January takes up the previous December's octave (#833, needs ruling #838).
#[test]
fn the_ordo_binds_the_octaves_as_the_web_does() {
    let core = OfficeCore::new().unwrap();
    let data = CalendarData::load(&repo_data()).unwrap();
    for (year, month) in [(2026, 12), (2027, 1), (2027, 5), (2027, 6), (2027, 7)] {
        let cal = build_calendar(year, &data).unwrap();
        let want: Vec<_> = cal
            .days
            .iter()
            .zip(presentation::rails::octave_rails(&cal, &data.feasts))
            .filter(|(d, _)| d.date.month() as i32 == month)
            .map(|(_, r)| (r.color.as_str().to_string(), r.inset.map(|c| c.as_str().to_string()).unwrap_or_default(), r.above, r.below))
            .collect();
        let got: Vec<_> = core
            .ordo_month(year, month)
            .unwrap()
            .days
            .into_iter()
            .map(|d| (d.rail_color, d.rail_inset, d.bound_above, d.bound_below))
            .collect();
        assert_eq!(got, want, "{year}-{month}");
    }
    let december = core.ordo_month(2026, 12).unwrap();
    let stephen = &december.days[25];
    assert_eq!((stephen.color.as_str(), stephen.rail_color.as_str(), stephen.rail_inset.as_str()), ("red", "white", "red"));
    assert!(stephen.bound_above && stephen.bound_below);
    let first = &core.ordo_month(2027, 1).unwrap().days[0];
    assert_eq!((first.rail_color.as_str(), first.rail_inset.as_str(), first.bound_above, first.bound_below), ("white", "", true, false));
}

/// The apps lead a vigil into its feast as the web's month rows do (needs ruling #838, question
/// 3(d)): both read `presentation::rails`, so the thread runs where the web draws it, across a
/// month's page as across a row, and nowhere else.
#[test]
fn the_ordo_leads_a_vigil_into_its_feast_as_the_web_does() {
    let core = OfficeCore::new().unwrap();
    let data = CalendarData::load(&repo_data()).unwrap();
    for year in [2026, 2027] {
        let cal = build_calendar(year, &data).unwrap();
        let rails = presentation::rails::octave_rails(&cal, &data.feasts);
        let colour = |c: Option<calendar::Color>| c.map(|c| c.as_str().to_string()).unwrap_or_default();
        for month in 1..=12 {
            let want: Vec<_> = cal
                .days
                .iter()
                .zip(&rails)
                .filter(|(d, _)| d.date.month() as i32 == month)
                .map(|(_, r)| (colour(r.lead_to), colour(r.lead_from)))
                .collect();
            let got: Vec<_> = core.ordo_month(year, month).unwrap().days.into_iter().map(|d| (d.rail_lead_to, d.rail_lead_from)).collect();
            assert_eq!(got, want, "{year}-{month}");
        }
    }
    let lead = |y, m, d: usize| {
        let day = core.ordo_month(y, m).unwrap().days.swap_remove(d - 1);
        (day.rail_lead_to, day.rail_lead_from)
    };
    assert_eq!(lead(2026, 12, 24), ("white".to_string(), String::new()));
    assert_eq!(lead(2026, 12, 25), (String::new(), "violet".to_string()));
    assert_eq!(lead(2027, 8, 9), ("red".to_string(), String::new()));
    assert_eq!(lead(2027, 8, 10), (String::new(), "violet".to_string()));
    // The Vigil of All Saints runs off October's page and into November's.
    assert_eq!(lead(2026, 10, 31), ("white".to_string(), String::new()));
    assert_eq!(lead(2026, 11, 1), (String::new(), "violet".to_string()));
    // St Andrew's vigil, anticipated over Advent Sunday, leads nowhere.
    assert_eq!(lead(2026, 11, 28), (String::new(), String::new()));
}

/// The bells are silent through the Triduum: Maundy Thursday's Vespers through Holy Saturday's
/// None come without the bell, and Holy Saturday's Vespers rings again (#950).
#[test]
fn reminders_keep_the_triduum_without_the_bell() {
    let core = OfficeCore::new().unwrap();
    let choose = |hour: &str, h: i32, m: i32| ReminderChoice { hour: hour.into(), hour_of_day: h, minute: m };
    let hours = vec![choose("lauds", 6, 45), choose("none", 15, 0), choose("vespers", 18, 0)];
    let got = core.reminders(civil(2026, 4, 9), 4, hours, vec![true; 7], None).unwrap();
    let silent: Vec<_> = got.iter().map(|r| (r.date.day, r.hour.as_str(), r.silent)).collect();
    assert_eq!(
        silent,
        [
            (9, "lauds", false),
            (9, "none", false),
            (9, "vespers", true),
            (10, "lauds", true),
            (10, "none", true),
            (10, "vespers", true),
            (11, "lauds", true),
            (11, "none", true),
            (11, "vespers", false),
            (12, "lauds", false),
            (12, "none", false),
            (12, "vespers", false),
        ]
    );
}

#[test]
fn reminders_name_each_office_on_the_chosen_days() {
    let core = OfficeCore::new().unwrap();
    let choose = |hour: &str, h: i32, m: i32| ReminderChoice { hour: hour.into(), hour_of_day: h, minute: m };
    // Sundays only, starting Saturday 14 March 2026: the one Sunday in three days is the 15th.
    let sundays = vec![true, false, false, false, false, false, false];
    let got = core.reminders(civil(2026, 3, 14), 3, vec![choose("vespers", 18, 0), choose("lauds", 6, 45)], sundays, None).unwrap();
    assert_eq!(got.len(), 2);
    // In time order, whatever the order chosen.
    assert_eq!((got[0].hour.as_str(), got[0].hour_of_day, got[0].minute), ("lauds", 6, 45));
    assert_eq!(got[1].date, civil(2026, 3, 15));
    assert_eq!((got[1].title.as_str(), got[1].feast.as_str()), ("Vespers", "III Sunday in Lent"));
    assert_eq!(got[1].summary, "Vespers — III Sunday in Lent");
    assert!(got[1].description.contains("Lent"), "{}", got[1].description);
    // Across the year's end, every day.
    let week = core.reminders(civil(2026, 12, 30), 4, vec![choose("compline", 21, 0)], vec![true; 7], None).unwrap();
    assert_eq!(
        week.iter().map(|r| r.date).collect::<Vec<_>>(),
        [civil(2026, 12, 30), civil(2026, 12, 31), civil(2027, 1, 1), civil(2027, 1, 2)]
    );
    assert!(core.reminders(civil(2026, 1, 1), 1, vec![choose("matins", 3, 0)], vec![true; 7], None).is_err());
    assert!(core.reminders(civil(2026, 1, 1), 1, vec![choose("lauds", 24, 0)], vec![true; 7], None).is_err());
    assert!(core.reminders(civil(2026, 1, 1), 1, vec![], vec![true; 6], None).is_err());
}

#[test]
fn reminders_can_follow_the_sun() {
    let core = OfficeCore::new().unwrap();
    let choose = |hour: &str, h: i32, m: i32| ReminderChoice { hour: hour.into(), hour_of_day: h, minute: m };
    let all = || ["lauds", "prime", "terce", "sext", "none", "vespers", "compline"].map(|h| choose(h, 21, 0)).to_vec();
    let at = |r: &ReminderView| (r.hour.clone(), format!("{:02}:{:02}", r.hour_of_day, r.minute));
    // Philadelphia at midsummer, EDT: twelve hours of 75 minutes from 5:32, and Compline an
    // hour after sunset rather than at nine.
    let philly = |offset| Some(SunPlace { latitude: 39.9526, longitude: -75.1652, utc_offsets: vec![offset] });
    let june = core.reminders(civil(2026, 6, 21), 1, all(), vec![true; 7], philly(-240)).unwrap();
    let got: Vec<_> = june.iter().map(at).collect();
    let want = [
        ("lauds", "05:32"),
        ("prime", "06:47"),
        ("terce", "09:17"),
        ("sext", "13:03"),
        ("none", "16:48"),
        ("vespers", "20:33"),
        ("compline", "21:33"),
    ];
    assert_eq!(got, want.map(|(h, t)| (h.to_string(), t.to_string())));
    // In December the evening is long enough: Compline keeps nine.
    let december = core.reminders(civil(2026, 12, 21), 1, all(), vec![true; 7], philly(-300)).unwrap();
    assert_eq!(at(&december[6]), ("compline".into(), "21:00".into()));
    assert_eq!(at(&december[5]), ("vespers".into(), "16:39".into()));
    // Past the limit, the chosen times stand.
    let fairbanks = Some(SunPlace { latitude: 64.84, longitude: -147.72, utc_offsets: vec![-480] });
    let north = core.reminders(civil(2026, 6, 21), 1, vec![choose("lauds", 6, 45)], vec![true; 7], fairbanks).unwrap();
    assert_eq!(at(&north[0]), ("lauds".into(), "06:45".into()));
    // Each day needs its offset.
    assert!(core.reminders(civil(2026, 6, 21), 2, all(), vec![true; 7], philly(-240)).is_err());
    assert!(sun_available(58.3) && !sun_available(61.2));
    assert!(sun_unavailable_note().contains("too long"));
}

#[test]
fn the_reminder_rule_is_written_out_from_the_apps_choices() {
    let at = |hour: &str, time: &str| RuleHourChoice { hour: hour.into(), time: time.into(), by_sun: false };
    let text = |p: Vec<RulePhraseView>| p.into_iter().map(|p| p.text).collect::<String>();
    // Sunday first, as the engine counts the week: Monday to Friday.
    let weekdays = vec![false, true, true, true, true, true, false];
    assert_eq!(
        text(reminder_rule(vec![at("lauds", "6:45 AM"), at("vespers", "6:00 PM")], weekdays, 10)),
        "Lauds at 6:45 AM and Vespers at 6:00 PM, on weekdays, ten minutes before."
    );
    let sunny =
        vec![RuleHourChoice { by_sun: true, ..at("vespers", "6:00 PM") }, RuleHourChoice { by_sun: true, ..at("compline", "9:00 PM") }];
    assert_eq!(text(reminder_rule(sunny, vec![true; 7], 0)), "Vespers at sunset and Compline at 9:00 PM, every day, at the hour.");
    assert_eq!(text(reminder_rule(vec![], vec![true; 7], 10)), "No hour is chosen yet.");
    assert_eq!(
        reminder_next("vespers".into(), civil(2026, 11, 13), civil(2026, 11, 14), "5:50 PM".into()),
        "Next: Vespers, tomorrow at 5:50 PM."
    );
    let periods: Vec<(String, usize)> = reminder_periods().into_iter().map(|p| (p.label, p.hours.len())).collect();
    assert_eq!(periods, [("Morning".to_string(), 2), ("Day".to_string(), 3), ("Evening".to_string(), 2)]);
}

#[test]
fn usage_beacons_count_current_pages_as_the_web_does() {
    let today = civil(2026, 3, 15);
    let beacon =
        |event: UsageEvent| usage_beacon(event, today, false, "deacon".into(), UsageClient::Android, None, None, None, None, None, None);
    assert_eq!(
        beacon(UsageEvent::Hour { date: civil(2026, 3, 14), hour: "vespers".into() }).as_deref(),
        Some("vespers appearance:nave screen:mobile prayer-form:deacon client:android")
    );
    assert_eq!(beacon(UsageEvent::Home { date: today }).as_deref(), Some("site appearance:nave screen:mobile client:android"));
    assert_eq!(beacon(UsageEvent::Ordo { year: 2027 }).as_deref(), Some("ordo appearance:nave screen:mobile client:android"));
    assert_eq!(beacon(UsageEvent::RemindersPage).as_deref(), Some("site appearance:nave screen:mobile client:android"));
    assert_eq!(beacon(UsageEvent::RemindersOn).as_deref(), Some("reminders appearance:nave screen:mobile client:android"));
    assert_eq!(
        usage_beacon(
            UsageEvent::Hour { date: today, hour: "prime".into() },
            today,
            false,
            "private".into(),
            UsageClient::Android,
            Some("on".into()),
            Some(false),
            Some(true),
            Some(true),
            Some(false),
            None
        )
        .as_deref(),
        Some(
            "prime appearance:nave screen:mobile prayer-form:private martyrology:shown chant:on visit:returning client:android week:first month:again"
        )
    );
    assert_eq!(
        usage_beacon(
            UsageEvent::Home { date: today },
            today,
            true,
            "private".into(),
            UsageClient::Ios,
            None,
            Some(true),
            Some(false),
            None,
            None,
            None
        )
        .as_deref(),
        Some("site appearance:apse screen:mobile visit:first client:ios")
    );
    // What the installation kept and knows: how long it has been counted, last week's days on the
    // week's first day, an hour opened at its own time and prayed, offline, and its reminders.
    let habits = |first: &str, clock: i32| UsageHabits {
        reporting_day: "2026-03-16".into(),
        first_day: Some(first.into()),
        tally: Some("2026-03-09 5".into()),
        clock_hour: Some(clock),
        prayed: true,
        offline: true,
        reminders: Some(false),
    };
    let monday = civil(2026, 3, 16);
    let lauds = |habits: UsageHabits, week: bool| {
        usage_beacon(
            UsageEvent::Hour { date: monday, hour: "lauds".into() },
            monday,
            false,
            "private".into(),
            UsageClient::Ios,
            None,
            Some(false),
            None,
            Some(week),
            Some(false),
            Some(habits),
        )
    };
    assert_eq!(
        lauds(habits("2026-03-01", 6), true).as_deref(),
        Some(
            "lauds appearance:nave screen:mobile prayer-form:private visit:returning client:ios week:first month:again version:2 tenure:month last-week:4-6 timely:lauds prayed:lauds offline:yes reminder:off"
        )
    );
    // Later in the week, at another hour, from before first days were kept: none of those.
    assert_eq!(
        lauds(UsageHabits { prayed: false, offline: false, reminders: None, ..habits("before", 9) }, false).as_deref(),
        Some("lauds appearance:nave screen:mobile prayer-form:private visit:returning client:ios week:again month:again version:2")
    );
    // The tally moves on as a beacon is counted on a new day.
    assert_eq!(usage_tally(Some("2026-03-16 2".into()), "2026-03-18".into()).as_deref(), Some("2026-03-16 3"));
    assert_eq!(usage_tally(Some("2026-03-09 7".into()), "2026-03-16".into()).as_deref(), Some("2026-03-16 1"));
    assert_eq!(usage_tally(Some("garbled".into()), "2026-03-16".into()).as_deref(), Some("2026-03-16 1"));
    assert_eq!(usage_tally(None, "not a day".into()), None);
    // The archive, and anything the server would refuse, are not counted.
    for event in [
        UsageEvent::Hour { date: civil(2026, 3, 17), hour: "lauds".into() },
        UsageEvent::Home { date: civil(2019, 3, 15) },
        UsageEvent::Ordo { year: 2030 },
        UsageEvent::Hour { date: today, hour: "mattins".into() },
        UsageEvent::Home { date: civil(2026, 2, 30) },
    ] {
        assert_eq!(beacon(event.clone()), None, "{event:?}");
    }
    // The apps do not offer Matins yet; once they do, it is counted as the web counts it.
    assert_eq!(
        beacon(UsageEvent::Hour { date: today, hour: "matins".into() }).as_deref(),
        Some("matins appearance:nave screen:mobile prayer-form:deacon client:android")
    );
    // The week and the month open on the first counted day, and every beacon of that day says so.
    let periods = |last: Option<&str>, previous: Option<&str>| {
        usage_periods("2026-11-18".into(), last.map(String::from), previous.map(String::from)).map(|p| (p.week, p.month))
    };
    assert_eq!(periods(None, None), Some((true, true)));
    assert_eq!(periods(Some("2026-11-16"), None), Some((false, false)));
    assert_eq!(periods(Some("2026-11-18"), Some("2026-11-15")), Some((true, false)));
    assert_eq!(periods(Some("garbled"), None), Some((true, true)));
    assert_eq!(usage_periods("soon".into(), None, None), None);
    assert!(usage_endpoint().starts_with("https://") && usage_endpoint().ends_with("/api/usage"));
    assert_eq!(usage_advertised_endpoint(usage_endpoint()), Some(usage_endpoint()));
    assert_eq!(usage_advertised_endpoint("http://example.org/api/usage".into()), None);
}

#[test]
fn a_quick_scroll_does_not_pray_an_hour() {
    let core = OfficeCore::new().unwrap();
    let hour = core.compose("compline".into(), 2026, 10, 7, "private".into(), "off".into(), false).unwrap();
    let words: Vec<f64> = hour.sections.iter().flat_map(|s| &s.blocks).map(|b| f64::from(block_words(b.clone()))).collect();
    let total: f64 = words.iter().sum();
    assert!(total > 300.0, "{total}");
    let quick = (0..3)
        .fold(PrayedReading::default(), |r, i| prayed_reading_advance(r, total * f64::from(i) / 3.0, total * f64::from(i + 1) / 3.0, 1.0));
    assert!(!prayed_reading_done(quick, total, true));
    let mut slow = PrayedReading::default();
    let mut at = 0.0;
    // A block at a time, each on screen until it has been read.
    for w in &words {
        while slow.cursor < at + w {
            slow = prayed_reading_advance(slow, at, at + w, 5.0);
        }
        at += w;
    }
    assert!(prayed_reading_done(slow, total, true) && !prayed_reading_done(slow, total, false));
}

#[test]
fn the_apps_keep_an_interrupted_hours_place_by_the_shared_rule() {
    let limit = f64::from(presentation::PLACE_KEPT_MINUTES) * 60.0;
    assert!(reopens_at_place(false, 600.0));
    assert!(reopens_at_place(false, limit));
    assert!(!reopens_at_place(false, limit + 1.0));
    assert!(!reopens_at_place(true, 600.0));
    assert!(!reopens_at_place(false, -1.0));
}

#[test]
fn the_final_antiphon_kneeling_rubric_follows_the_prayer_form() {
    let core = OfficeCore::new().unwrap();
    for form in ["private", "deacon", "priest"] {
        let hour = core.compose("compline".into(), 2026, 11, 23, form.into(), "off".into(), false).unwrap();
        let rubrics: Vec<_> = hour
            .sections
            .iter()
            .flat_map(|s| &s.blocks)
            .filter(|b| b.kind == BlockKind::Rubric)
            .map(|b| b.runs.iter().map(|r| r.text.as_str()).collect::<String>())
            .filter(|text| text.starts_with("The Antiphon is said kneeling"))
            .collect();
        let expected = if form == "private" {
            "The Antiphon is said kneeling."
        } else {
            "The Antiphon is said kneeling, the Officiant alone rising at the Collect."
        };
        assert_eq!(rubrics, [expected], "{form}");
    }
}

#[test]
fn chant_sets_the_hymn_and_marian_antiphon_where_scores_are_in_hand() {
    let core = OfficeCore::new().unwrap();
    assert!(core.offers_chant());
    let blocks = |chant| {
        let sections = core.compose("compline".into(), 2026, 10, 7, "private".into(), "off".into(), chant).unwrap().sections;
        sections.into_iter().flat_map(|s| s.blocks).collect::<Vec<_>>()
    };
    let scores = |b: &[BlockView]| b.iter().filter(|b| b.kind == BlockKind::Score).map(|b| b.score.clone()).collect::<Vec<_>>();
    let (off, on) = (blocks(false), blocks(true));
    assert!(scores(&off).is_empty());
    let sung = scores(&on);
    // Te lucis stanza by stanza, the Holy Rosary's doxology sung to the score's last, and the antiphon.
    assert_eq!(sung.len(), 4, "{sung:?}");
    assert!(sung[0].contains("To(h) thee,(j) be(j)fore(j)") && sung[0].ends_with("now.(g.) (::)"), "{}", sung[0]);
    assert!(sung[2].contains("All(h) hon(j)our,(j) laud,(j)"), "{}", sung[2]);
    assert!(sung[3].contains("Ma(c)ry(e) we(g) hail(h) thee(g.)"), "{}", sung[3]);
    // The antiphon's words give way to the score; the rest of the hour stands as it was.
    let said = |b: &[BlockView]| b.iter().any(|b| b.kind != BlockKind::Score && b.runs.iter().any(|r| r.text.contains("Mary our comfort")));
    assert!(said(&off) && !said(&on));
    // The usage beacon's chant: the setting, on an hour with a score to show; none on one without.
    let reported = |hour: &str, chant| core.compose(hour.into(), 2026, 10, 7, "private".into(), "off".into(), chant).unwrap().chant;
    assert_eq!((reported("compline", false), reported("compline", true)), (Some(false), Some(true)));
    let reported_on =
        |hour: &str, month, day, chant| core.compose(hour.into(), 2026, month, day, "private".into(), "off".into(), chant).unwrap().chant;
    assert_eq!((reported("terce", false), reported("terce", true)), (Some(false), Some(true)));
    // Good Friday's Terce sings no hymn.
    assert_eq!((reported_on("terce", 4, 10, false), reported_on("terce", 4, 10, true)), (None, None));
}

#[test]
fn the_apps_offer_the_webs_prayer_forms() {
    let forms = prayer_form_choices();
    let values: Vec<_> = forms.iter().map(|f| f.value.as_str()).collect();
    assert_eq!(values, presentation::usage::PRAYER_FORMS);
    assert_eq!(forms[0], PrayerFormChoice { value: "private".into(), label: "Private".into(), phrase: "Praying privately".into() });
}

#[test]
fn the_apps_give_the_webs_setting_hints() {
    let hints = preference_hints();
    assert_eq!(hints.martyrology, presentation::MARTYROLOGY_HINT);
    assert_eq!(hints.chant, presentation::CHANT_HINT);
}

#[test]
fn the_apps_name_the_ordos_marks_as_the_web() {
    let words = ordo_mark_words();
    assert_eq!(words.fasting, "Day of Fasting");
    assert_eq!(words.abstinence, "Day of Abstinence");
}

#[test]
fn the_apps_word_change_dates_day_links_as_the_web() {
    let words = day_nav_words();
    assert_eq!(words.previous, "Previous day");
    assert_eq!(words.next, "Next day");
}

#[test]
fn the_apps_open_the_webs_prayers_by_default() {
    let open: Vec<_> = hour_names().into_iter().filter(|h| prayers_open_by_default(h.clone())).collect();
    assert_eq!(open, ["lauds", "prime", "vespers"]);
}

#[test]
fn finds_a_feast_and_gives_its_page() {
    let core = OfficeCore::new().unwrap();
    let found = core.find_feasts("raphael".into(), 2026).unwrap();
    assert_eq!((found.count.as_str(), found.results.len()), ("3 feasts", 3));
    let brooklyn = &found.results[0];
    assert_eq!((brooklyn.id.as_str(), brooklyn.rank_tone.as_str()), ("st-raphael-of-brooklyn", "greater"));
    assert_eq!(brooklyn.years[0].label, "Commemorated");
    assert_eq!(brooklyn.years[0].note, "Friday after Ash Wednesday holds the day");
    assert_eq!(brooklyn.years[1].date, Some(CivilDate { year: 2027, month: 2, day: 27 }));
    assert!(core.find_feasts(String::new(), 2026).unwrap().count.is_empty());
    assert!(core.find_feasts("S".into(), 2026).unwrap().count.is_empty(), "a first letter is not yet a search");
    assert_eq!(core.find_feasts("zzqx".into(), 2026).unwrap().count, "No feast or saint by that name");

    let today = CivilDate { year: 2026, month: 10, day: 27 };
    let page = core.feast_page("st-raphael-of-brooklyn".into(), today, false).unwrap().unwrap();
    assert_eq!(page.years.len(), presentation::feast::FEAST_PAGE_YEARS as usize);
    assert_eq!(page.years[0].year, 2027, "this year's keeping is past");
    assert_eq!(page.next.as_ref().map(|n| n.date_label.as_str()), Some("Saturday, February 27, 2027"));
    assert_eq!(page.texts_source, "From the Common of a Confessor and Bishop. As said on Saturday, February 27, 2027.");
    let collect = page.texts.iter().find(|t| t.label == "Collect").unwrap();
    let words: String = collect.blocks.iter().flat_map(|b| &b.runs).map(|r| r.text.as_str()).collect();
    assert!(words.contains("blessed Raphael") && words.contains("world without end"), "{words}");
    assert!(page.whole_office.is_some());
    assert_eq!(page.texts[0].label, "Collect", "the collect leads the texts, as on the web");
    assert_eq!(collect.hymn_title, None, "only a hymn is folded under a title");
    let hymn = page.texts.iter().find(|t| t.label == "Hymn at I Vespers").unwrap();
    assert_eq!(hymn.hymn_title.as_deref(), Some("Iste Confessor"));
    assert!(hymn.common);
    assert!(hymn.blocks.iter().all(|b| b.kind == BlockKind::Stanza && !b.drop_cap), "its stanzas alone, the title in the fold");
    assert!(!found.results[0].years.iter().any(|y| y.usual), "the search says every year's status");
    for y in &page.years {
        assert_eq!(y.usual, y.kind == "kept", "{} {}: a year kept as usual leaves its status unsaid", y.year, y.kind);
    }

    let benedict = core.feast_page("solemnity-st-benedict".into(), today, false).unwrap().unwrap();
    assert!(benedict.texts.is_empty() && !benedict.monastic_note.is_empty());
    assert_eq!(benedict.kept_by_all.map(|f| f.id), Some("st-benedict".into()));
    assert!(benedict.years.iter().all(|y| y.usual), "a monastic observance is kept by monastics, as usual, every year");
    assert!(core.feast_page("no-such-feast".into(), today, false).unwrap().is_none());
}

#[test]
fn a_feast_page_names_its_way_back() {
    let today = CivilDate { year: 2026, month: 11, day: 10 };
    assert_eq!(feast_back_to_day(today, today), feast_words().back_today);
    assert_eq!(feast_back_to_day(today, today), "Today");
    assert_eq!(feast_back_to_day(CivilDate { year: 2027, month: 2, day: 27 }, today), "February 27");
    assert_eq!(feast_back_to_ordo(CivilDate { year: 2026, month: 11, day: 1 }), "Ordo, November 2026");
    let no_day = CivilDate { year: 2026, month: 2, day: 30 };
    assert_eq!(feast_back_to_day(no_day, today), "Find a feast");
    assert_eq!(feast_back_to_ordo(no_day), "Find a feast");
    assert_eq!(feast_back_to_ordo_year(2026), "2026 Ordo");
}

#[test]
fn days_name_their_feasts_pages() {
    let core = OfficeCore::new().unwrap();
    let date = CivilDate { year: 2026, month: 2, day: 27 };
    let home = core.home(date, date, 9).unwrap();
    assert_eq!(home.commemoration_ids, ["st-raphael-of-brooklyn"]);
    assert_eq!(core.home(CivilDate { year: 2026, month: 12, day: 25 }, date, 9).unwrap().feast_id, "christmas");
    // A vigil the calendar makes leads to its feast's page.
    assert_eq!(core.home(CivilDate { year: 2026, month: 10, day: 27 }, date, 9).unwrap().feast_id, "ss-simon-jude");
    let month = core.ordo_month(2026, 2).unwrap();
    let day = &month.days[26];
    assert_eq!(day.commemoration_ids.len(), day.commemorations.len());
    assert!(day.lauds_comms.iter().chain(&day.vespers_comms).any(|c| c.feast_id == "st-raphael-of-brooklyn"));
}

#[test]
fn crown_tap_turns_the_look_and_back() {
    let there = crate::after_crown_tap("apse".into(), true, None);
    assert_eq!(there, crate::CrownTap { choice: "nave".into(), restore: Some("apse".into()) });
    let back = crate::after_crown_tap(there.choice, true, there.restore);
    assert_eq!(back, crate::CrownTap { choice: "apse".into(), restore: None });
    assert_eq!(crate::after_crown_tap("bogus".into(), false, None).choice, "apse");
}

#[test]
fn crown_twilight_frames_match_the_selected_day_and_elapsed_time() {
    let rgb = |p: crate::CrownRgb| [p.r, p.g, p.b];
    for (to_dark, duration) in [(true, 18_000), (false, 16_000)] {
        for (month, day) in [(1, 6), (2, 29), (6, 21), (12, 21)] {
            for ms in [0.0, 120.0, 5600.0, 6750.5, 7600.0, 11500.0, duration as f32] {
                let frame = crate::twilight_frame(to_dark, month, day, ms);
                let expected = presentation::crown::twilight_frame(to_dark, month, day, ms);
                assert_eq!(frame.duration, duration);
                assert_eq!(frame.sky.into_iter().map(rgb).collect::<Vec<_>>(), expected.sky);
                assert_eq!(frame.opacity, expected.opacity);
                assert_eq!(frame.origin, expected.origin);
                assert_eq!(frame.halo, expected.halo);
                assert_eq!(frame.seed, expected.seed);
                assert_eq!(frame.sky_ms, expected.sky_ms);
                assert_eq!(frame.rise, expected.rise);
                assert_eq!(frame.horizon, expected.horizon);
                assert_eq!(frame.clouds, expected.clouds);
                assert_eq!(frame.reflection, expected.reflection);
                assert_eq!(frame.glow, expected.glow);
                assert_eq!(frame.daylight, expected.daylight);
                assert_eq!(frame.ink, expected.ink);
                assert_eq!(frame.arch_ink, expected.arch_ink);
                assert_eq!(frame.epiphany, expected.epiphany);
                assert_eq!(frame.gild, expected.gild);
                assert_eq!(frame.glint, expected.glint);
                assert_eq!(frame.press, expected.press);
                assert_eq!(frame.star, expected.star);
                assert_eq!(frame.stars, expected.stars);
                assert_eq!(frame.shimmer, expected.shimmer);
            }
        }
    }
}

#[test]
fn the_apps_gild_the_end_cross_by_the_shared_rule() {
    let open = end_leaf_opens(false, false);
    assert_eq!(open, EndLeaf::Paint);
    assert_eq!(end_leaf_next(open, false, true, false), EndLeaf::Paint);
    assert_eq!(end_leaf_next(open, false, true, true), EndLeaf::Gilding);
    assert_eq!(end_leaf_next(EndLeaf::Gilding, false, true, false), EndLeaf::Gilding);
    assert_eq!(end_leaf_opens(false, true), EndLeaf::Gilt);
    assert_eq!(end_leaf_opens(true, true), EndLeaf::Paint);
    assert_eq!(end_leaf_next(EndLeaf::Paint, true, true, true), EndLeaf::Paint);
}

#[test]
fn the_apps_read_whether_an_hour_ends_bare() {
    let core = OfficeCore::new().unwrap();
    let hour = |name: &str, month, day| core.compose(name.into(), 2026, month, day, "private".into(), "off".into(), false).unwrap();
    // Vespers of All Saints, then Vespers of the Dead: not a bare hour, but it ends bare.
    let eve = hour("vespers", 11, 1);
    assert!(!eve.bare && eve.end_bare);
    let souls = hour("lauds", 11, 2);
    assert!(souls.bare && souls.end_bare);
    let plain = hour("vespers", 10, 31);
    assert!(!plain.bare && !plain.end_bare);
}

#[test]
fn subtle_details_exports_match_presentation() {
    let core = OfficeCore::new().unwrap();
    assert_eq!(crate::day_name_gloss("Feria".into()).unwrap().term, "Feria");
    assert_eq!(crate::day_name_gloss("Advent feria".into()).unwrap().term, "Feria");
    assert_eq!(crate::day_name_gloss("Vigil of the Nativity".into()).unwrap().term, "Vigil");
    assert!(crate::day_name_gloss("The Nativity of Our Lord".into()).is_none());

    let about = crate::about();
    assert!(!about.specimen.deacon_note.is_empty());
    assert!(!about.specimen.priest_note.is_empty());
    assert_ne!(about.specimen.deacon_note, about.specimen.priest_note);
    assert_eq!(about.ordo_colors.len(), 6);
    assert_eq!(crate::ordo_colors().len(), 6);

    let course = core.ordo_course(2026).unwrap();
    let rose_note = crate::color_days_note(course.clone(), "rose".into(), 2026);
    assert!(rose_note.contains("Mar") && rose_note.contains("Dec"), "expected Rose dates, got: {rose_note}");
    let green_note = crate::color_days_note(course, "green".into(), 2026);
    assert!(green_note.contains("days in 2026"), "expected day count in 2026, got: {green_note}");
    assert_eq!(crate::rare_color_max_days(), presentation::course::RARE_COLOR_MAX_DAYS);
}

/// The picker's marks spell, month by month, the web's letters for the year (#953).
#[test]
fn day_marks_match_the_webs_year() {
    let core = OfficeCore::new().unwrap();
    let fs = repo_data();
    let cal = calendar::build_calendar(2026, &calendar::CalendarData::load(&fs).unwrap()).unwrap();
    let want = presentation::course::day_marks_code(&presentation::course::day_marks(&cal.days, &MoveableDates::compute(2026)));
    let got: String = (1..=12)
        .flat_map(|m| core.day_marks(2026, m).unwrap())
        .map(|d| {
            let letter = calendar::Color::parse(&d.color).unwrap().abbrev();
            if d.first_class { letter.to_ascii_uppercase() } else { letter.to_string() }
        })
        .collect();
    assert_eq!(got, want);
    let december = core.day_marks(2026, 12).unwrap();
    assert_eq!(december.len(), 31);
    assert!(december[24].first_class && december[24].color == "white");
    assert!(core.day_marks(2026, 13).is_err());
    assert_eq!(first_class_spoken(), "first-class feast");
}

#[test]
fn great_o_antiphons_expose_illuminated_initial_and_ero_cras() {
    let core = OfficeCore::new().unwrap();
    assert_eq!(illuminated_initial_size(), render_blocks::initials::ILLUMINATED_INITIAL_SIZE);
    let expected = [
        (17, "O Sapientia"),
        (18, "O Adonai"),
        (19, "O Radix Jesse"),
        (20, "O Clavis David"),
        (21, "O Oriens"),
        (22, "O Rex Gentium"),
        (23, "O Emmanuel"),
    ];
    for (day, latin) in expected {
        let hour = core.compose("vespers".into(), 2026, 12, day, "private".into(), "off".into(), false).unwrap();
        let illuminated: Vec<&RunView> = hour
            .sections
            .iter()
            .flat_map(|s| &s.blocks)
            .flat_map(|b| &b.runs)
            .filter(|r| r.style == RunStyle::IlluminatedInitial)
            .collect();
        assert!(!illuminated.is_empty(), "2026-12-{day}");
        for r in &illuminated {
            assert_eq!(r.text, "O");
            let g = r.gloss.as_ref().expect("great O gloss");
            assert!(g.quiet);
            assert_eq!(g.title, latin);
            if day == 23 {
                let a = g.acrostic.as_ref().expect("O Emmanuel acrostic");
                assert_eq!(a.titles, ["Emmanuel", "Rex Gentium", "Oriens", "Clavis David", "Radix Jesse", "Adonai", "Sapientia"]);
                assert_eq!(a.phrase, "Ero cras");
                assert!(a.spoken.contains("E, R, O. C, R, A, S"));
            } else {
                assert!(g.acrostic.is_none());
            }
        }
    }
    // 17 December 2026 commemorates Expectation of the BVM ("O holy Mary"): untouched.
    let dec17 = core.compose("vespers".into(), 2026, 12, 17, "private".into(), "off".into(), false).unwrap();
    let virgin = dec17
        .sections
        .iter()
        .flat_map(|s| &s.blocks)
        .find(|b| b.runs.iter().map(|r| r.text.as_str()).collect::<String>().contains("O holy Mary"))
        .expect("O holy Mary");
    assert_eq!(virgin.runs[0].style, RunStyle::Plain);
    assert!(virgin.runs[0].gloss.is_none());
}

#[test]
fn only_a_return_during_this_octave_receives_first_light() {
    let lent = CivilDate { year: 2026, month: 3, day: 15 };
    let easter = CivilDate { year: 2026, month: 4, day: 12 };
    let fast = first_light_visit(lent, None, String::new(), 8).unwrap();
    assert!(fast.remember && !fast.welcome);
    let home = first_light_visit(easter, Some(easter), String::new(), 1).unwrap();
    assert!(!home.remember && home.welcome);
    assert_eq!(fast.easter, home.easter);
    assert!(!first_light_visit(easter, None, String::new(), 10).unwrap().welcome);
    assert!(!first_light_visit(easter, Some(lent), "lauds".into(), 10).unwrap().welcome);
    let start = first_light_at(0.);
    let middle = first_light_at(900.);
    let end = first_light_at(2000.);
    assert!(start.glow == 0. && start.stars < 0.);
    assert!(middle.glow > 0. && middle.light > 0. && middle.reach > 0. && middle.reach < 1.);
    assert!(end.light == 0. && end.glow == 0. && end.stars > 1. + 990. / 650.);
}

#[test]
fn crown_clouds_are_repeatable_and_independent_of_direction() {
    let dawn = crate::twilight_frame(false, 1, 6, 0.);
    let dusk = crate::twilight_frame(true, 1, 6, 7000.);
    let field = crate::twilight_clouds(dawn.seed);
    assert_eq!(field.rgba.len(), (4 * field.width * field.height) as usize);
    assert_eq!(field.rgba, crate::twilight_clouds(dusk.seed).rgba);
    assert_ne!(field.rgba, crate::twilight_clouds(dawn.seed + 1).rgba);
    assert!(field.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 128));
    // Peach highlights belong on the lower rim, where the relief falls away.
    let pixels = field.rgba.as_chunks::<4>().0;
    let below = 2 * field.width as usize;
    let rims =
        pixels.iter().zip(&pixels[below..]).filter(|(p, q)| p[1] >= 225 && p[2] >= 190 && p[3] >= 150 && p[3].saturating_sub(q[3]) >= 120);
    assert!(rims.count() > 500);
    assert!(field.rgba[..field.width as usize * 4].as_chunks::<4>().0.iter().all(|p| p[3] == 0));
}

#[test]
fn ferial_dialogue_cues_reach_the_apps_as_posture_runs() {
    let core = OfficeCore::new().unwrap();
    for form in ["private", "deacon", "priest"] {
        for name in ["lauds", "prime", "terce", "sext", "none", "vespers", "compline"] {
            for (month, day, start) in [(3, 2, BlockKind::Versicle), (2, 25, BlockKind::All)] {
                let view = core.compose(name.into(), 2026, month, day, form.into(), "off".into(), false).unwrap();
                let cues: Vec<_> = view
                    .sections
                    .iter()
                    .flat_map(|s| &s.blocks)
                    .filter(|b| matches!(b.kind, BlockKind::Versicle | BlockKind::All))
                    .flat_map(|b| {
                        b.runs.iter().filter(|r| r.style == RunStyle::Posture).map(|r| (b.kind, r.text.as_str(), r.gloss.is_some()))
                    })
                    .collect();
                if form == "private" && !matches!(name, "lauds" | "vespers") {
                    assert!(cues.is_empty(), "{form} {name}");
                } else {
                    assert_eq!(cues, [(start, "Kneel.", true), (BlockKind::Versicle, "Stand.", true)], "{form} {name}");
                }
            }
        }
    }
}
