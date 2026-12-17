//! Expectations read from cited sources, independent of generated snapshots.
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use calendar::{CalendarData, Category, Color, Date, MoveableDates, Season, build_calendar};
use liturgy::{ElementType, PostureAnchor, PrayerForm};

use crate::{Day, Engine, HOUR_NAMES, resolve_office_days, testutil::TestData};

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine::load(&TestData("../../data".into())).unwrap())
}

fn year(year: i32) -> (Vec<Day>, MoveableDates) {
    let data = CalendarData::load(&TestData("../../data".into())).unwrap();
    let cal = build_calendar(year, &data).unwrap();
    let offices = resolve_office_days(&cal);
    (cal.days.into_iter().zip(offices).map(|(c, o)| Day::new(c, o)).collect(), MoveableDates::compute(year))
}

/// The 2021 (p. 70) and 2026 (p. 64) ordos list Rogation Tuesday under a
/// feria. In 2024 (June 11) and 2025 (May 27) they list it under a Double
/// and also commemorate it at Lauds. The heading is independent of that decision.
#[test]
fn rogation_tuesday_is_listed_under_the_office_kept() {
    for (date, owner) in [
        ("2021-06-08", None),
        ("2024-06-11", Some("st-barnabas")),
        ("2025-05-27", Some("st-bede-venerable")),
        ("2026-05-19", None),
        ("2027-06-08", None),
        ("2035-06-05", Some("st-boniface")),
    ] {
        let date = Date::parse(date).unwrap();
        let (days, m) = year(date.year());
        let day = &days[date.ordinal() as usize - 1];
        assert_eq!(day.date, m.ascension.add_days(-2));
        assert_eq!(day.celebration.as_ref().map(|f| f.id.as_str()), owner, "{date}");
        let listings: Vec<_> = days.iter().filter_map(|d| d.ordo_listing().map(|s| (d.date, s))).collect();
        assert_eq!(listings, [(date, "Rogation Tuesday (Comm)")]);
        if owner.is_none() {
            let expected = if date.year() == 2026 { vec!["St Pudentiana, Virgin"] } else { vec![] };
            for form in PrayerForm::ALL {
                let hour = engine().compose_hour("lauds", day, &m, form).unwrap();
                let summary = crate::summary::summarize_hour(&hour);
                assert_eq!(summary.comms.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), expected, "{date} {form:?}");
            }
        }
    }
}

#[test]
fn cited_composition_requirements() {
    let rules: serde_json::Value = serde_json::from_str(include_str!("../../../data/review/composition-requirements.json")).unwrap();
    let rules = rules.as_array().unwrap();
    assert!(!rules.is_empty());
    let mut ids = HashSet::new();
    let mut years = HashMap::new();
    let string = |v: &serde_json::Value, key: &str| v[key].as_str().unwrap_or("").to_string();
    for rule in rules {
        let id = string(rule, "id");
        let source = string(rule, "source");
        let cases = rule["cases"].as_array().unwrap();
        assert!(!id.is_empty() && !source.is_empty() && !cases.is_empty() && ids.insert(id.clone()), "{rule}");
        for case in cases {
            let date = Date::parse(case["date"].as_str().unwrap()).unwrap();
            let hour = case["hour"].as_str().unwrap();
            let owner = string(case, "commemoration_owner");
            let slot = string(case, "slot");
            let reference = string(case, "ref");
            let contains = string(case, "contains");
            let before = string(case, "before_slot");
            let absent = case["absent"].as_bool().unwrap_or(false);
            let context = format!("{id}: {source}: {date} {hour} {slot}");
            assert!(!slot.is_empty() && (absent || !reference.is_empty() || !contains.is_empty()), "{context}");
            let (days, moveable) = years.entry(date.year()).or_insert_with(|| year(date.year()));
            let composed = engine().compose_hour(hour, &days[date.ordinal() as usize - 1], moveable, PrayerForm::Private).unwrap();
            let elements: Vec<_> = composed
                .sections
                .iter()
                .flat_map(|s| &s.elements)
                .enumerate()
                .filter(|(_, e)| e.commemoration_owner_id == owner && e.is_commemoration != owner.is_empty())
                .collect();
            let found: Vec<_> = elements.iter().filter(|(_, e)| e.slot_ref == slot).collect();
            if absent {
                assert!(found.is_empty(), "{context}: unexpected slot");
                continue;
            }
            assert!(!found.is_empty(), "{context}: missing slot for {owner}");
            for (_, e) in &found {
                if !reference.is_empty() {
                    assert_eq!(e.source_ref, reference, "{context}");
                }
                if !contains.is_empty() {
                    assert!(e.text.contains(&contains), "{context}: lacks {contains:?}");
                }
            }
            if !before.is_empty() {
                let next = elements.iter().find(|(_, e)| e.slot_ref == before).expect(&context);
                assert!(found[0].0 < next.0, "{context}: must precede {before}");
            }
        }
    }
}

#[test]
fn all_souls_vespers_is_a_continuous_office() {
    // Diurnal pp. 642–643 and 72*–76*; 2026 ordo pp. 21, 112.
    // The 2025 ordo p. 112 permits the appended office on the transferred
    // Sunday eve. Once included, it follows the same order as November 1.
    for (y, month, date) in [(2026, 11, 1), (2025, 11, 2)] {
        let (days, moveable) = year(y);
        let eve = Date::new(y, month, date);
        let day = &days[eve.ordinal() as usize - 1];
        for form in [PrayerForm::Private, PrayerForm::Deacon, PrayerForm::Priest] {
            let hour = engine().compose_hour("vespers", day, &moveable, form).unwrap();
            let boundary = hour.sections.iter().position(|s| s.label == crate::psalmody::VESPERS_OF_THE_DEAD_LABEL).unwrap();
            let preceding: Vec<_> = hour.sections[..boundary].iter().flat_map(|s| &s.elements).collect();
            let dead: Vec<_> = hour.sections[boundary..].iter().flat_map(|s| &s.elements).collect();
            // The page goes bare where the Dead begin; the day's Vespers keep their gilding.
            assert!(!hour.bare && hour.sections[..boundary].iter().all(|s| !s.bare), "{eve} {form:?}");
            assert!(hour.sections[boundary..].iter().all(|s| s.bare), "{eve} {form:?}");
            assert_eq!(preceding.last().unwrap().source_ref, "shared/leader/benedicamus-domino", "{eve} {form:?}");
            assert_eq!(dead[0].source_ref, "proper/all-souls/psalm-antiphon-1-vespers", "{eve} {form:?}");
            assert_eq!(dead[1].source_ref, "psalms/116");
            assert_eq!(dead.last().unwrap().source_ref, "shared/formulas/may-they-rest-in-peace");
            assert!(hour.sections.iter().flat_map(|s| &s.elements).all(|e| !e.source_ref.contains("appended-vespers-of-the-dead-rubric")));
            let psalms: Vec<_> = dead.iter().filter(|e| e.kind == ElementType::Psalm).map(|e| e.source_ref.as_str()).collect();
            assert_eq!(psalms, ["psalms/116", "psalms/120", "psalms/121", "psalms/130", "psalms/138"]);
            assert_eq!(dead.iter().filter(|e| e.kind == ElementType::Antiphon).count(), 12);
            assert!(dead.iter().filter(|e| e.kind == ElementType::Antiphon).all(|e| !e.announce));
            assert!(dead.iter().filter(|e| e.kind == ElementType::PsalmDoxology).all(|e| e.source_ref == "shared/formulas/rest-eternal"));
            assert_eq!(dead.iter().filter(|e| e.source_ref == "ordinary/shared/our-father").count(), 1);
            assert!(dead.iter().all(|e| !e.is_commemoration && !e.source_ref.contains("hail-mary")));

            // Diurnal pp. 642–643, 651–652: the Lord's Prayer before the
            // collect is secret until its final versicle, in all three hours.
            for (name, date) in [("vespers", eve), ("compline", eve), ("lauds", eve.add_days(1))] {
                let office = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, form).unwrap();
                let prayer =
                    office.sections.iter().flat_map(|s| &s.elements).rev().find(|e| e.source_ref == "ordinary/shared/our-father").unwrap();
                assert!(prayer.voice.iter().any(|s| !s.spoken && s.text.contains("Thy kingdom come")), "{date} {name}");
                assert!(prayer.voice.iter().any(|s| s.spoken && s.text.contains("And lead us not into temptation")), "{date} {name}");
                assert_eq!(office.sections.last().unwrap().elements.last().unwrap().source_ref, "shared/formulas/may-they-rest-in-peace");
            }

            // All Souls ends after None: its civil evening is the octave's
            // Vespers, with the ordinary closing prayers restored.
            let following = &days[eve.ordinal() as usize];
            let evening = engine().compose_hour("vespers", following, &moveable, form).unwrap();
            assert!(!evening.sections.iter().any(|s| s.label == crate::psalmody::VESPERS_OF_THE_DEAD_LABEL));
            let elements: Vec<_> = evening.sections.iter().flat_map(|s| &s.elements).collect();
            assert!(elements.iter().any(|e| e.source_ref == "proper/all-saints/magnificat-antiphon"));
            assert!(elements.iter().any(|e| e.source_ref == "shared/formulas/faithful-departed"));
            // II Vespers' psalms, as the 2023 and 2026 ordos print; Diurnal
            // p. 654 says "as at I Vespers" (#662, needs ruling).
            let psalms: Vec<_> = elements.iter().filter(|e| e.kind == ElementType::Psalm).map(|e| e.source_ref.as_str()).collect();
            assert_eq!(psalms, ["psalms/110", "psalms/112", "psalms/113", "psalms/116b"], "{eve} {form:?}");
        }
    }
}

#[test]
fn all_souls_minor_hours_follow_the_weekday_psalter_and_special_prayers() {
    // Diurnal pp. 652–654; 2026 ordo pp. 21, 112. All six possible
    // weekdays, including the Sunday-to-Monday transfer in the 2025 ordo.
    for (y, date, prime_psalms) in [
        (2025, 3, vec!["001", "002", "006"]),
        (2026, 2, vec!["001", "002", "006"]),
        (2027, 2, vec!["007", "008", "009a"]),
        (2033, 2, vec!["009b", "010", "011", "012"]),
        (2028, 2, vec!["013", "014", "015"]),
        (2029, 2, vec!["016", "017", "018a"]),
        (2030, 2, vec!["018b", "019", "020"]),
    ] {
        let (days, moveable) = year(y);
        let date = Date::new(y, 11, date);
        let day = &days[date.ordinal() as usize - 1];
        assert!(day.celebration_is("all-souls"));
        let monday = day.civil_weekday() == calendar::Weekday::Monday;
        for form in [PrayerForm::Private, PrayerForm::Deacon, PrayerForm::Priest] {
            for name in ["prime", "terce", "sext", "none"] {
                let hour = engine().compose_hour(name, day, &moveable, form).unwrap();
                let elements: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).collect();
                let context = format!("{date} {name} {form:?}");
                assert!(hour.sections.iter().all(|s| !s.collapsible), "{context}");
                let refs: Vec<_> = elements.iter().map(|e| e.source_ref.as_str()).collect();
                assert_eq!(&refs[..2], ["ordinary/shared/our-father", "ordinary/shared/hail-mary"], "{context}");
                let first_psalm = if name == "prime" {
                    assert_eq!(refs[2], "ordinary/shared/apostles-creed");
                    3
                } else {
                    2
                };
                assert_eq!(elements[first_psalm].kind, ElementType::Psalm, "{context}");
                assert!(
                    elements.iter().all(|e| !matches!(e.kind, ElementType::Antiphon | ElementType::Hymn | ElementType::Chapter)),
                    "{context}"
                );
                let expected = match name {
                    "prime" => prime_psalms.clone(),
                    "terce" if monday => vec!["119-xiv", "119-xv", "119-xvi"],
                    "sext" if monday => vec!["119-xvii", "119-xviii", "119-xix"],
                    "none" if monday => vec!["119-xx", "119-xxi", "119-xxii"],
                    "terce" => vec!["120", "121", "122"],
                    "sext" => vec!["123", "124", "125"],
                    _ => vec!["126", "127", "128"],
                };
                let psalms: Vec<_> = refs.iter().filter_map(|r| r.strip_prefix("psalms/")).collect();
                assert_eq!(psalms, expected, "{context}");
                let doxologies: Vec<_> = elements.iter().filter(|e| e.kind == ElementType::PsalmDoxology).collect();
                assert_eq!(doxologies.len(), 3, "{context}");
                assert!(doxologies.iter().all(|e| e.source_ref == "shared/formulas/rest-eternal"), "{context}");
                assert_eq!(refs.iter().filter(|r| **r == "ordinary/shared/our-father").count(), 2, "{context}");
                assert_eq!(refs.iter().filter(|r| **r == "ordinary/shared/hail-mary").count(), 1, "{context}");
                assert!(elements.iter().any(|e| e.voice.iter().any(|s| !s.spoken && s.text.contains("Thy kingdom come"))), "{context}");
                let collects: Vec<_> = elements.iter().filter(|e| e.kind == ElementType::Collect).collect();
                let expected_collects = if name == "prime" {
                    vec!["proper/all-souls/collect-prime", "proper/all-souls/prime-concluding-collect"]
                } else {
                    vec!["proper/all-souls/collect"]
                };
                assert_eq!(collects.iter().map(|e| e.source_ref.as_str()).collect::<Vec<_>>(), expected_collects, "{context}");
                assert!(collects.iter().all(|e| e.text.ends_with("R. Amen.")), "{context}");
                if name == "prime" {
                    let i = refs.iter().position(|r| *r == "proper/all-souls/collect-prime").unwrap();
                    assert_eq!(refs[i + 1], "proper/all-souls/prime-concluding-versicle");
                    assert_eq!(refs[i + 2], "shared/leader/let-us-pray");
                    assert_eq!(refs[i + 3], "proper/all-souls/prime-concluding-collect");
                }
                assert_eq!(&refs[refs.len() - 2..], ["shared/formulas/rest-eternal-versicle", "shared/formulas/may-they-rest-in-peace"]);
                assert!(refs.iter().all(|r| !r.contains("martyrology")
                    && !r.contains("benedicamus")
                    && !r.contains("opening-versicle")
                    && !r.contains("kyrie")));
            }
            // A standalone Lauds has the preliminary prayers in the main flow
            // (Diurnal p. 651), while appended Vespers has no second opening.
            let lauds = engine().compose_hour("lauds", day, &moveable, form).unwrap();
            assert!(!lauds.sections[0].collapsible);
            let refs: Vec<_> = lauds.sections.iter().flat_map(|s| &s.elements).map(|e| e.source_ref.as_str()).collect();
            assert_eq!(&refs[..3], ["ordinary/shared/our-father", "ordinary/shared/hail-mary", "proper/all-souls/psalm-antiphon-1"]);
        }
    }
    for date in [Date::new(2025, 11, 2), Date::new(2026, 11, 1), Date::new(2026, 11, 3)] {
        let (days, moveable) = year(date.year());
        for name in ["prime", "terce", "sext", "none"] {
            let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            let elements: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).collect();
            assert!(elements.iter().any(|e| e.kind == ElementType::Antiphon));
            assert!(elements.iter().any(|e| e.kind == ElementType::Hymn));
            assert!(elements.iter().any(|e| e.source_ref == "ordinary/shared/gloria-patri"));
            assert!(elements.iter().all(|e| !e.source_ref.starts_with("shared/formulas/rest-eternal")));
        }
    }
    // Diurnal p. 654: when All Souls is Saturday, the following Sunday
    // owns the evening instead of the All Saints octave.
    let (days, moveable) = year(2030);
    let day = &days[Date::new(2030, 11, 2).ordinal() as usize - 1];
    assert_eq!(day.vespers.owner(), crate::VespersOwner::IOfFollowing);
    assert_eq!(day.vespers.feast().unwrap().category, Some(Category::Sunday));
    let evening = engine().compose_hour("vespers", day, &moveable, PrayerForm::Private).unwrap();
    assert!(!evening.sections.iter().any(|s| s.label == crate::psalmody::VESPERS_OF_THE_DEAD_LABEL));
}

#[test]
fn lord_prayer_before_the_collect_is_secret_at_the_little_hours_and_answered_without_amen() {
    // #671. Prime, Terce, Sext, None and Compline: "Our Father secretly until
    // ℣ And lead us not into temptation. ℟ But deliver us from evil." (Diurnal
    // pp. 10, 86, 151; General Rubrics XVII.2, XIX.1, XXXV.2: the words Our
    // Father aloud with the versicle). Lauds and Vespers: said aloud by the
    // Officiant, all answering (pp. 42, 122). No Amen at any Hour.
    for y in [2026, 2027, 2032] {
        let (days, moveable) = year(y);
        for name in HOUR_NAMES {
            let mut checked = 0;
            for day in days.iter().step_by(23) {
                for form in PrayerForm::ALL {
                    let hour = engine().compose_hour(name, day, &moveable, form).unwrap();
                    for e in hour.sections.iter().flat_map(|s| &s.elements).filter(|e| e.kind == ElementType::CorporateLordPrayer) {
                        let context = format!("{} {name} {form:?}", day.date);
                        let parts = e.lord_prayer_parts().expect(&context);
                        assert_eq!(parts.response, "But deliver us from evil.", "{context}");
                        assert!(!e.text.ends_with("Amen."), "{context}");
                        if matches!(name, "lauds" | "vespers") {
                            assert_eq!(parts.versicle, None, "{context}");
                            assert!(parts.officiant.iter().all(|s| s.spoken), "{context}");
                        } else {
                            assert_eq!(parts.versicle.as_deref(), Some("And lead us not into temptation."), "{context}");
                            let voiced: Vec<_> = parts.officiant.iter().map(|s| (s.spoken, s.text.as_str())).collect();
                            assert_eq!(voiced[0], (true, "Our Father"), "{context}");
                            assert!(!voiced[1].0 && voiced[1].1.contains("Thy kingdom come"), "{context}");
                            assert!(voiced[1].1.ends_with("trespass against us.\n"), "{context}");
                        }
                        checked += 1;
                    }
                }
            }
            assert!(checked > 0, "{y} {name}");
        }
    }
}

#[test]
fn sunday_commemoration_versicles_across_calendars() {
    for y in [2026, 2027, 2032] {
        let (days, moveable) = year(y);
        let mut checked = 0;
        for day in days.iter().filter(|d| d.season == Season::Pentecost) {
            for comm in day
                .commemorations
                .iter()
                .filter(|c| c.category == Some(Category::Sunday) && !["pentecost-sunday-1", "pentecost-sunday-2"].contains(&c.id.as_str()))
            {
                let hour = engine().compose_hour("lauds", day, &moveable, PrayerForm::Private).unwrap();
                let found: Vec<_> = hour
                    .sections
                    .iter()
                    .flat_map(|s| &s.elements)
                    .filter(|e| e.commemoration_owner_id == comm.id && e.slot_ref == "commemoration-versicle")
                    .collect();
                assert!(!found.is_empty(), "{} {}", day.date, comm.id);
                for e in found {
                    assert_eq!(e.source_ref, "ordinary/lauds/versicle-sunday", "Diurnal pp. xxix, 41: {} {}", day.date, comm.id);
                    checked += 1;
                }
            }
        }
        assert!(checked > 0, "no Sunday commemorations in {y}");
    }
}

#[test]
fn composition_structure_across_calendars() {
    for y in 2024..=2028 {
        let (days, moveable) = year(y);
        for day in &days {
            for name in HOUR_NAMES {
                let hour = engine().compose_hour(name, day, &moveable, PrayerForm::Private).unwrap();
                let context = format!("{} {name}", day.date);
                let mut labels = HashSet::new();
                for section in &hour.sections {
                    assert!(section.label.is_empty() || labels.insert(&section.label), "{context}: duplicate {}", section.label);
                    for e in &section.elements {
                        assert!(!e.text.lines().any(|l| l.trim().starts_with('#')), "{context}: leaked annotation {}", e.text);
                    }
                }
                if name == "vespers" && y == 2026 {
                    // Diurnal pp. 72*–75*: five psalms of the Dead; pp. 313, 315:
                    // five Triduum psalms plus Miserere; p. 360: Vigil Psalm 117 only.
                    let mut expected = match day.celebration_id() {
                        Some("holy-thursday" | "good-friday") => 6,
                        Some("holy-saturday") => 1,
                        _ if hour.feast == "Commemoration of All the Faithful Departed (All Souls' Day)" => 5,
                        _ => 4,
                    };
                    if hour.sections.iter().any(|s| s.label == "Vespers of the Dead") {
                        expected += 5;
                    }
                    // A psalm said straight on from the one before it, without
                    // Glory be, belongs to that psalm's unit (Monday pp. 118, 120).
                    let kinds: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).map(|e| e.kind).collect();
                    let psalms = kinds
                        .iter()
                        .enumerate()
                        .filter(|&(i, &k)| k == ElementType::Psalm && (i == 0 || kinds[i - 1] != ElementType::Psalm))
                        .count();
                    assert_eq!(psalms, expected, "{context}");
                }
            }
        }
    }
}

#[test]
fn parallel_composition_preserves_shared_engine_and_day() {
    let (days, moveable) = year(2026);
    let day = &days[76];
    let expected = engine().compose_hour("vespers", day, &moveable, PrayerForm::Private).unwrap();
    std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    for form in PrayerForm::ALL {
                        engine().compose_hour("vespers", day, &moveable, form).unwrap();
                    }
                    engine().compose_hour("vespers", day, &moveable, PrayerForm::Private).unwrap()
                })
            })
            .collect();
        for job in jobs {
            assert_eq!(job.join().unwrap().sections, expected.sections);
        }
    });
}

fn principal<'a>(hour: &'a liturgy::OfficeHour, slot: &str) -> &'a liturgy::OfficeElement {
    let elements: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).filter(|e| !e.is_commemoration && e.slot_ref == slot).collect();
    assert_eq!(elements.len(), 1, "{} {}: {slot}", hour.date, hour.hour);
    elements[0]
}

#[test]
fn seasonal_little_hours_and_weekday_vespers_across_calendars() {
    // Diurnal pp. 163–164, 250–251, 272–275, 372–374; weekday Vespers
    // pp. 121, 125, 131, 135, 139. Future years test interactions, not ordo agreement.
    for y in [2026, 2027, 2032] {
        let (days, m) = year(y);
        let mut checked = [0; 3];
        for d in &days {
            let feria = d
                .celebration
                .as_ref()
                .is_none_or(|f| f.category == Some(Category::Feria) && (f.id.contains("feria") || f.id.contains("ember")));
            for (name, antiphon) in [("terce", "psalm-antiphon-2"), ("sext", "psalm-antiphon-3"), ("none", "psalm-antiphon-5")] {
                let seasonal = (d.season == Season::Lent && d.date > m.lent1)
                    || (d.season == Season::Easter && d.date > m.low_sunday && d.date < m.ascension)
                    || d.season == Season::Advent;
                let passion = d.date >= m.passion_sunday && d.date < m.holy_thursday;
                let holy_week = matches!(d.celebration_id(), Some("holy-monday" | "holy-tuesday" | "holy-wednesday"));
                let sunday = matches!(d.celebration_id(), Some("passion-sunday" | "palm-sunday"));
                if feria && seasonal || passion && (feria || holy_week || sunday) {
                    let h = engine().compose_hour(name, d, &m, PrayerForm::Private).unwrap();
                    if feria && seasonal {
                        for slot in ["chapter", "versicle"] {
                            assert_eq!(
                                principal(&h, slot).source_ref,
                                format!("seasonal/{}/{slot}-{name}", d.season.as_str()),
                                "{}",
                                d.date
                            );
                            checked[0] += 1;
                        }
                    }
                    if passion && (feria || holy_week || sunday) {
                        assert_eq!(principal(&h, "versicle").source_ref, format!("seasonal/passiontide/versicle-{name}"));
                        checked[1] += 1;
                        if !sunday {
                            assert_eq!(principal(&h, "chapter").source_ref, format!("seasonal/passiontide/chapter-{name}"));
                            if d.date < m.palm_sunday {
                                let ants: Vec<_> = h
                                    .sections
                                    .iter()
                                    .flat_map(|s| &s.elements)
                                    .filter(|e| !e.is_commemoration && e.slot_ref == antiphon)
                                    .collect();
                                assert!(!ants.is_empty());
                                assert!(ants.iter().all(|e| e.source_ref == format!("seasonal/passiontide/psalm-antiphon-{name}")));
                            }
                        }
                    }
                }
            }
            if d.vespers.feast().is_none()
                && d.celebration.as_ref().is_none_or(|f| f.category == Some(Category::Feria))
                && (1..=5).contains(&d.date.weekday().number())
                && matches!(d.season, Season::Pentecost | Season::Epiphany | Season::Septuagesima)
            {
                let h = engine().compose_hour("vespers", d, &m, PrayerForm::Private).unwrap();
                let e = principal(&h, "short-responsory");
                assert_eq!(e.source_ref, format!("ordinary/vespers/short-responsory-{}", d.date.weekday().name().to_lowercase()));
                assert!(e.text.contains("I will bless the Lord"));
                checked[2] += 1;
            }
        }
        assert!(checked.iter().all(|n| *n > 0), "{y}: {checked:?}");
    }
}

#[test]
fn major_collects_have_invitations_and_only_first_and_last_conclusions() {
    // Diurnal General Rubrics XII, p. xxxi; ordinary pp. 42–43, 144–147;
    // Breviary XXXIII.3,5 p. 50. Fixtures do not adjudicate occurrence.
    let (days, m) = year(2026);
    for (date, name, comms, final_ref) in [
        ("2026-01-01", "lauds", 0, ""),
        ("2026-01-01", "vespers", 0, ""),
        ("2026-01-04", "vespers", 2, ""),
        ("2026-01-04", "lauds", 2, ""),
        ("2026-01-05", "lauds", 1, ""),
        ("2026-01-17", "vespers", 4, ""),
        ("2026-01-19", "lauds", 2, "ordinary/shared/suffrage-collect"),
        ("2026-02-03", "vespers", 2, "ordinary/shared/suffrage-collect"),
        ("2026-01-30", "vespers", 0, "ordinary/shared/suffrage-collect-bvm"),
        ("2026-01-31", "lauds", 0, "ordinary/shared/suffrage-collect-bvm"),
        ("2026-06-20", "lauds", 1, "ordinary/shared/suffrage-collect-bvm"),
        ("2026-04-21", "vespers", 1, "ordinary/shared/cross-collect"),
        ("2026-04-22", "lauds", 1, "ordinary/shared/cross-collect"),
    ] {
        let d = &days[Date::parse(date).unwrap().ordinal() as usize - 1];
        for form in PrayerForm::ALL {
            let h = engine().compose_hour(name, d, &m, form).unwrap();
            let elements: Vec<_> = h.sections.iter().flat_map(|s| &s.elements).collect();
            let start = elements.iter().position(|e| e.kind == ElementType::Collect).unwrap() - 1;
            let end = start + elements[start..].iter().position(|e| e.leader_slot == "greeting").unwrap();
            let run = &elements[start..end];
            let positions: Vec<_> = run.iter().enumerate().filter(|(_, e)| e.kind == ElementType::Collect).map(|(i, _)| i).collect();
            assert_eq!(positions.len(), 1 + comms + usize::from(!final_ref.is_empty()), "{date} {name}");
            assert_eq!(run.iter().filter(|e| e.kind == ElementType::Collect && e.is_commemoration).count(), comms);
            assert_eq!(run.iter().filter(|e| e.source_ref == "shared/leader/let-us-pray").count(), positions.len());
            if !final_ref.is_empty() {
                assert_eq!(run[*positions.last().unwrap()].source_ref, final_ref);
            }
            for (j, &i) in positions.iter().enumerate() {
                assert!(i > 0);
                let invitation = run[i - 1];
                assert_eq!(invitation.kind, ElementType::Prayer);
                assert_eq!(invitation.source_ref, "shared/leader/let-us-pray");
                assert_eq!(invitation.text, "Let us pray.");
                if run[i].is_commemoration {
                    assert!(i >= 3);
                    assert_eq!(run[i - 2].kind, ElementType::Versicle);
                    assert_eq!(run[i - 3].kind, ElementType::Antiphon);
                    assert!(invitation.is_commemoration);
                    assert_eq!(invitation.commemoration_owner_id, run[i].commemoration_owner_id);
                }
                let end = positions.get(j + 1).copied().unwrap_or(run.len());
                let text = run[i..end].iter().map(|e| e.text.as_str()).collect::<Vec<_>>().join(" ");
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                assert_eq!(
                    text.matches("world without end.").count(),
                    usize::from(j == 0 || j + 1 == positions.len()),
                    "{date} {name}: collect {j}"
                );
            }
        }
    }
}

#[test]
fn psalmody_posture_cues_follow_the_parish_booklets() {
    // Parish Lauds booklets (Common of Apostles out of Paschaltide, pp. 1, 4–5):
    // Sit. after the first mediant of each unit, Stand. at the mediant of the
    // verse before its doxology, Bow. at Glory be, Stand upright. at As it was.
    let (days, moveable) = year(2026);
    let cues = |hour: &str, date: Date| -> Vec<(String, ElementType, Vec<String>)> {
        let composed = engine().compose_hour(hour, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        composed
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .filter(|e| e.kind.is_psalmody() || e.kind == ElementType::PsalmDoxology)
            .map(|e| {
                let at = |c: &liturgy::PostureCue| match c.at {
                    PostureAnchor::AfterMediant(n) => format!("{} *{n}", c.posture.as_str()),
                    PostureAnchor::BeforeVerse(n) => format!("{} ^{n}", c.posture.as_str()),
                };
                (e.source_ref.clone(), e.kind, e.postures.iter().map(at).collect())
            })
            .collect()
    };
    let of = |cues: &[(String, ElementType, Vec<String>)], source: &str| -> Vec<String> {
        cues.iter().find(|(s, _, _)| s == source).unwrap_or_else(|| panic!("{source} missing")).2.clone()
    };
    let bow = ["bow ^0", "stand-upright ^1"].map(String::from).to_vec();

    // Sunday Lauds: the Benedicite and Psalms 148–150 under one Gloria.
    let lauds = cues("lauds", Date::new(2026, 10, 4));
    assert_eq!(of(&lauds, "canticles/benedicite"), ["sit *0", "stand *17", "bow ^18", "stand-upright ^19"]);
    assert_eq!(of(&lauds, "psalms/148"), ["sit *0"]);
    assert!(of(&lauds, "psalms/149").is_empty());
    assert_eq!(of(&lauds, "psalms/150"), ["stand *5"]);
    assert_eq!(of(&lauds, "canticles/benedictus"), Vec::<String>::new());
    for (i, (_, kind, got)) in lauds.iter().enumerate() {
        if *kind == ElementType::PsalmDoxology {
            assert_eq!(*got, bow, "doxology after {}", lauds[i - 1].0);
        }
    }

    // Monday Vespers joins 114–115 and 116b–117 under one Gloria each.
    let vespers = cues("vespers", Date::new(2026, 1, 19));
    assert_eq!(of(&vespers, "psalms/114"), ["sit *0"]);
    assert_eq!(of(&vespers, "psalms/115").len(), 1);
    assert_eq!(of(&vespers, "psalms/117"), ["stand *1"]);
    assert!(of(&vespers, "canticles/magnificat").is_empty());

    // Nothing is cued without the Gloria: the Office of the Dead and the Triduum.
    for (hour, date) in [("lauds", Date::new(2026, 11, 2)), ("lauds", moveable.good_friday), ("vespers", moveable.good_friday)] {
        assert!(cues(hour, date).iter().all(|(_, _, got)| got.is_empty()), "{hour} {date}");
    }
    // Said privately, only Lauds and Vespers are cued.
    for hour in ["prime", "terce", "sext", "none", "compline"] {
        assert!(cues(hour, Date::new(2026, 10, 4)).iter().all(|(_, _, got)| got.is_empty()), "{hour}");
    }
}

#[test]
fn little_hours_take_posture_cues_when_a_priest_or_deacon_leads() {
    // The prayer form stands in for praying in choir: with a priest or deacon
    // the Little Hours take the Lauds pattern, said privately they stay bare,
    // and Lauds, Vespers and Compline are the same under every form.
    let (days, moveable) = year(2026);
    let cues = |hour: &str, date: Date, form: PrayerForm| -> Vec<(String, Vec<String>)> {
        let composed = engine().compose_hour(hour, &days[date.ordinal() as usize - 1], &moveable, form).unwrap();
        composed
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .filter(|e| e.kind.is_psalmody() || e.kind == ElementType::PsalmDoxology)
            .map(|e| {
                let at = |c: &liturgy::PostureCue| match c.at {
                    PostureAnchor::AfterMediant(n) => format!("{} *{n}", c.posture.as_str()),
                    PostureAnchor::BeforeVerse(n) => format!("{} ^{n}", c.posture.as_str()),
                };
                (e.source_ref.clone(), e.postures.iter().map(at).collect())
            })
            .collect()
    };
    assert!(cues("prime", Date::new(2026, 6, 7), PrayerForm::Private).iter().all(|(_, c)| c.is_empty()));
    let sunday = Date::new(2026, 10, 4);
    for form in [PrayerForm::Deacon, PrayerForm::Priest] {
        // Sunday Prime: Psalm 119 in four parts, each under its own Gloria.
        let prime = cues("prime", sunday, form);
        assert_eq!(
            prime,
            ["i", "ii", "iii", "iv"]
                .iter()
                .flat_map(|part| [
                    (format!("psalms/119-{part}"), vec!["sit *0".to_string(), "stand *7".to_string()]),
                    ("ordinary/shared/gloria-patri".to_string(), vec!["bow ^0".to_string(), "stand-upright ^1".to_string()]),
                ])
                .collect::<Vec<_>>(),
            "{form:?}"
        );
        for hour in ["terce", "sext", "none"] {
            let got = cues(hour, sunday, form);
            assert!(!got.is_empty() && got.iter().all(|(_, c)| !c.is_empty()), "{hour} {form:?}: {got:?}");
        }
        // The choir remains standing for the Athanasian Creed, with an
        // inclination at “we worship one God in Trinity” and at its Gloria.
        let trinity = cues("prime", Date::new(2026, 6, 7), form);
        let creed = trinity.iter().position(|(s, _)| s == "proper/trinity-sunday/athanasian-creed").expect("creed");
        assert_eq!(trinity[creed].1, ["bow *2", "stand-upright ^3"], "{form:?}");
        assert_eq!(trinity[creed + 1].1, ["bow ^0", "stand-upright ^1"], "{form:?}");
        assert_eq!(trinity[creed - 1].1, ["bow ^0", "stand-upright ^1"], "{form:?}");
        // Nothing is cued without the Gloria in the Triduum.
        for hour in ["prime", "terce", "sext", "none"] {
            assert!(cues(hour, moveable.good_friday, form).iter().all(|(_, c)| c.is_empty()), "{hour} {form:?} Good Friday");
        }
        for hour in ["lauds", "vespers", "compline"] {
            for date in [sunday, Date::new(2026, 1, 19), Date::new(2026, 11, 2)] {
                assert_eq!(cues(hour, date, form), cues(hour, date, PrayerForm::Private), "{hour} {date} {form:?}");
            }
        }
    }
}

/// #601: the 2024 ordo (26–28 February) shifts both saints. The November
/// note in the 2017–2026 ordos gives Raphael's leap-year date explicitly.
#[test]
fn alexander_and_raphael_follow_the_roman_leap_shift() {
    const ALEXANDER: &str = "comm-extra-02-26-st-alexander-of-alexandria-bishop-and-confessor";
    const RAPHAEL: &str = "st-raphael-of-brooklyn";
    for y in [2024, 2026, 2027, 2028] {
        let (days, _) = year(y);
        let feb = |d| &days[Date::new(y, 2, d).ordinal() as usize - 1];
        let commemorates = |d, id: &str| feb(d).commemorations.iter().any(|c| c.id == id);
        if matches!(y, 2026 | 2027) {
            assert!(commemorates(26, ALEXANDER), "{y}");
            // Friday after Ash Wednesday in 2026, Raphael's own office in 2027.
            assert_eq!(commemorates(27, RAPHAEL), y == 2026, "{y}");
            assert_eq!(feb(27).celebration_is(RAPHAEL), y == 2027, "{y}");
            continue;
        }

        assert!(!commemorates(26, ALEXANDER), "{y}");
        assert!(feb(26).vespers.commemorations.iter().any(|c| c.id == ALEXANDER), "{y}");
        assert!(commemorates(27, ALEXANDER), "{y}");
        assert!(feb(28).celebration_is(RAPHAEL), "{y}");
        if y == 2024 {
            assert!(feb(27).celebration.is_none());
            assert_eq!(feb(27).vespers.owner(), crate::VespersOwner::IOfFollowing);
            assert_eq!(feb(27).vespers.feast().unwrap().id, RAPHAEL);
        } else {
            assert!(feb(27).celebration_is("quinquagesima"));
            assert!(!commemorates(27, RAPHAEL));
            assert_eq!(feb(27).vespers.owner(), crate::VespersOwner::IIOfPreceding);
            assert!(feb(27).vespers.commemorations.iter().any(|c| c.id == RAPHAEL));
        }
    }
}

/// Roman Martyrology (1916), July–December, p. 55. The Christmas proclamation
/// opens the December 25 reading at Prime on December 24 (#477, 3a A).
#[test]
fn christmas_eve_prime_reads_the_proclamation_only_with_martyrology_enabled() {
    for y in [2026, 2028] {
        let (days, moveable) = year(y);
        let eve = &days[Date::new(y, 12, 24).ordinal() as usize - 1];
        let options = crate::ComposeOptions { after_prime: crate::prime::AfterPrime::Martyrology, ..Default::default() };
        let prime = engine().compose_hour_with_options("prime", eve, &moveable, &options).unwrap();
        let reading = prime
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .find(|e| e.kind == ElementType::Reading && e.source_ref == "ordinary/martyrology/12-25")
            .expect("December 25 Martyrology reading");
        assert!(reading.text.starts_with("In the year, from the creation of the world"));
        assert!(reading.text.contains("five thousand, one hundred and ninety-nine"));
        assert!(reading.text.contains("The Nativity of our Lord Jesus Christ, according to the flesh."));
        assert!(reading.text.contains("St. Anastasia"));
        assert!(reading.text.contains("St. Eugenia"));
        assert!(reading.text.contains("At Nicomedia, many thousand martyrs"));
        assert!(!reading.text.contains("Peter Nolasco"));

        let plain = engine().compose_hour("prime", eve, &moveable, PrayerForm::Private).unwrap();
        assert!(!crate::prime::reads_martyrology(&plain));
        assert!(!plain.sections.iter().flat_map(|s| &s.elements).any(|e| e.source_ref == "ordinary/prime/martyrology-rubric"));
    }
}

/// #475/#477: the Martyrology announces Holy Name and each vigil on the day
/// the calendar keeps it, including Sunday anticipation and St Matthias's
/// leap-year move, whether or not the vigil has an office that day.
#[test]
fn martyrology_announcements_follow_the_calendar() {
    let vigils = [
        "vigil-epiphany",
        "vigil-of-st-matthias",
        "vigil-of-nativity-john-baptist",
        "vigil-of-ss-peter-paul",
        "vigil-of-st-james-greater",
        "vigil-of-st-lawrence",
        "vigil-of-assumption-bvm",
        "vigil-of-st-bartholomew",
        "vigil-of-st-matthew",
        "vigil-of-ss-simon-jude",
        "vigil-of-all-saints",
        "vigil-of-st-andrew",
    ];
    const ALL_SOULS: &str = "proper/all-souls/martyrology-announcement-on-day";
    let options = crate::ComposeOptions { after_prime: crate::prime::AfterPrime::Martyrology, ..Default::default() };
    let mut announced = HashSet::new();
    let mut all_souls_moved = false;
    for y in 2026..=2053 {
        let (days, moveable) = year(y);
        for pair in days.windows(2) {
            let (today, tomorrow) = (&pair[0], &pair[1]);
            let prime = engine().compose_hour_with_options("prime", today, &moveable, &options).unwrap();
            if !crate::prime::reads_martyrology(&prime) {
                continue;
            }
            let elements: Vec<_> = prime.sections.iter().flat_map(|s| &s.elements).collect();
            let refs: HashSet<&str> = elements.iter().map(|e| e.source_ref.as_str()).collect();
            let details = tomorrow.occurrence_decisions.iter().filter_map(|d| d.detail.as_deref());
            let named: HashSet<&str> = tomorrow
                .celebration
                .iter()
                .chain(&tomorrow.commemorations)
                .map(|f| f.id.as_str())
                .chain(details.flat_map(|d| d.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))))
                .collect();
            for id in vigils {
                let read = refs.contains(format!("proper/{id}/martyrology-announcement").as_str());
                assert_eq!(read, named.contains(id), "{}: {id}", tomorrow.date);
                if read {
                    announced.insert(id);
                }
            }
            let holy_name = refs.contains("proper/holy-name-jesus/martyrology-announcement");
            assert_eq!(holy_name, tomorrow.celebration_is("holy-name-jesus"), "{}: Holy Name", tomorrow.date);
            let all_souls = elements.iter().position(|e| e.source_ref == ALL_SOULS);
            assert_eq!(all_souls.is_some(), today.celebration_is("all-souls"), "{}: All Souls", today.date);
            if let Some(i) = all_souls {
                assert_eq!(elements[i + 1].kind, ElementType::Heading, "{}: before the date", today.date);
                all_souls_moved |= today.date.day() == 3;
            }
        }
    }
    assert_eq!(announced.len(), vigils.len(), "every vigil is announced in some year");
    assert!(all_souls_moved, "All Souls moved from a Sunday is announced on the Monday");
}

/// Diurnal p. 653: on All Souls the Martyrology follows Prime's Collect and
/// precedes "The righteous shall be had". The conclusion remains when the reading is omitted.
#[test]
fn all_souls_prime_keeps_its_martyrology_announcement() {
    let date = Date::new(2026, 11, 2);
    let (days, moveable) = year(2026);
    let day = &days[date.ordinal() as usize - 1];
    use crate::prime::AfterPrime;
    let refs = |after_prime| -> Vec<String> {
        let options = crate::ComposeOptions { after_prime, ..Default::default() };
        let prime = engine().compose_hour_with_options("prime", day, &moveable, &options).unwrap();
        prime.sections.iter().flat_map(|s| &s.elements).map(|e| e.source_ref.clone()).collect()
    };
    let at = |refs: &[String], key: &str| refs.iter().position(|r| r == key).unwrap_or_else(|| panic!("{key} in {refs:?}"));
    let off = refs(AfterPrime::Nothing);
    assert!(!off.iter().any(|r| r.contains("martyrology")));
    assert_eq!(off[at(&off, "proper/all-souls/collect-prime") + 1], "proper/all-souls/prime-concluding-versicle");
    let on = refs(AfterPrime::Martyrology);
    assert_eq!(on, refs(AfterPrime::ChapterOffice));
    let announcement = at(&on, "proper/all-souls/martyrology-announcement-on-day");
    assert_eq!(announcement, at(&on, "proper/all-souls/collect-prime") + 1);
    assert_eq!(on[announcement + 1], "ordinary/martyrology/11-03");
    assert!(at(&on, "ordinary/martyrology/response") < at(&on, "proper/all-souls/prime-concluding-versicle"));
}

/// #477, 3b A. Prime announces the Conception and its octave by the AWRV
/// title and continues with the notices on pp. 50 and 52 of the Martyrology.
#[test]
fn martyrology_announces_the_conception_by_its_awrv_name() {
    let options = crate::ComposeOptions { after_prime: crate::prime::AfterPrime::Martyrology, ..Default::default() };
    let (days, moveable) = year(2026);
    for (eve, key, announcement, last_notice) in [
        (7, "12-08", "The Conception of the Blessed Virgin Mary.", "St. Zeno"),
        (14, "12-15", "The Octave of the Conception of the Blessed Virgin Mary.", "St. Christiana"),
    ] {
        let day = days.iter().find(|d| d.date.month() == 12 && d.date.day() == eve).unwrap();
        let prime = engine().compose_hour_with_options("prime", day, &moveable, &options).unwrap();
        assert!(crate::prime::reads_martyrology(&prime), "{key} is read");
        let reading: Vec<&str> = prime
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .filter(|e| e.source_ref == format!("ordinary/martyrology/{key}") && e.kind == ElementType::Reading)
            .map(|e| e.text.as_str())
            .collect();
        assert_eq!(reading.len(), 1, "{key}");
        assert!(reading[0].starts_with(announcement), "{key}: {}", reading[0]);
        assert!(reading[0].contains(last_notice), "{key}");
        assert!(!reading[0].contains("Immaculate") && !reading[0].contains("Pius IX"), "{key}");
    }
}

/// The All Saints fast falls on the vigil only, anticipated with it to
/// Saturday when 31 October is a Sunday (2017–2025 ordos; 2021, 30 October).
/// The 2026 ordo's extra fast on Friday 30 October is triaged as a reference
/// error in data/review/ordo-triage.csv.
#[test]
fn all_saints_fast_follows_the_vigil() {
    let data = CalendarData::load(&TestData("../../data".into())).unwrap();
    for (y, fast_day) in [(2021, 30), (2025, 31), (2026, 31), (2027, 30)] {
        let cal = build_calendar(y, &data).unwrap();
        for day in cal.days.iter().filter(|d| d.date.month() == 10 && d.date.day() >= 29) {
            let vigil = day.celebration.as_deref().is_some_and(|c| c.id == "vigil-of-all-saints");
            assert_eq!(vigil, day.date.day() == fast_day, "{}: vigil", day.date);
            assert_eq!(day.penitential.fast, vigil, "{}: fast", day.date);
        }
    }
}

#[test]
fn vigil_preces_at_prime_and_at_compline_of_the_vespers_office() {
    // General Rubrics XXXVII.3: on Vigils the Preces are said at Prime only,
    // "since Vespers are of the Feast" (2026 ordo 31 Oct, "at Prime only").
    // Best guess for #661: after a Saturday Vigil, Vespers and Compline are of
    // the Sunday and keep the Preces (2022, 2025, 2026 ordos: "Preces").
    let preces = |name: &str, date: Date| {
        let (days, moveable) = year(date.year());
        let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        hour.sections.iter().flat_map(|s| &s.elements).any(|e| e.kind == ElementType::Preces)
    };
    for (date, at_compline) in [
        (Date::new(2022, 7, 23), true),
        (Date::new(2025, 11, 29), true),
        (Date::new(2026, 8, 8), true),
        (Date::new(2026, 11, 28), true),
        (Date::new(2030, 2, 23), true),
        (Date::new(2025, 8, 9), false),
        (Date::new(2026, 7, 24), false),
        (Date::new(2026, 10, 31), false),
    ] {
        assert!(preces("prime", date), "{date} prime");
        assert_eq!(preces("compline", date), at_compline, "{date} compline");
    }
}

#[test]
fn maurus_and_benedict_vespers_take_lauds_antiphons_omitting_the_fourth() {
    // #633. Diurnal pp. 455–458 (St Maurus) and 493–497 (St Benedict): proper
    // Lauds antiphons 1–5; I Vespers takes the "Ants. of Lauds, omitting the
    // fourth", and II Vespers is "All as at I Vespers" save the versicle and
    // Magnificat antiphon. 2026 ordo 14–15 Jan "Ant.(456f)", 21 Mar "Ant.(495)".
    // Years in which neither feast nor its eve falls on a Sunday.
    for y in [2026, 2030, 2031] {
        let (days, moveable) = year(y);
        let antiphons = |name: &str, date: Date| -> Vec<String> {
            let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            let elements: Vec<_> = hour.sections.into_iter().flat_map(|s| s.elements).filter(|e| !e.is_commemoration).collect();
            (1..=5).filter_map(|n| elements.iter().find(|e| e.slot_ref == format!("psalm-antiphon-{n}")).map(|e| e.text.clone())).collect()
        };
        for (feast, eve, day, lauds) in [
            (
                "Maurus",
                Date::new(y, 1, 14),
                Date::new(y, 1, 15),
                ["The blessed Maurus, * born", "Upheld by wings", "The blessed Maurus, * a disciple", "From the house", "He was chosen"],
            ),
            (
                "Benedict",
                Date::new(y, 3, 20),
                Date::new(y, 3, 21),
                [
                    "There was a man of venerable life",
                    "The blessed man Benedict",
                    "The glorious",
                    "Benedict * the man of the Lord",
                    "Benedict, the man of God",
                ],
            ),
        ] {
            let got = antiphons("lauds", day);
            assert_eq!(got.len(), 5, "{feast} {day} lauds");
            for (text, want) in got.iter().zip(lauds) {
                assert!(text.starts_with(want), "{feast} {day} lauds: {text}");
            }
            for date in [eve, day] {
                let got = antiphons("vespers", date);
                assert_eq!(got.len(), 4, "{feast} {date} vespers");
                for (text, want) in got.iter().zip([lauds[0], lauds[1], lauds[2], lauds[4]]) {
                    assert!(text.starts_with(want), "{feast} {date} vespers: {text}");
                }
            }
        }
        // Diurnal pp. 455–458: St Maurus's proper chapters (I and II Vespers
        // and Terce "as at Lauds") and his Vespers hymn; Lauds keeps the
        // Common's hymn ("Short R., Hymn, and V. as in the Common").
        let elements = |name: &str, date: Date| {
            let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            hour.sections.into_iter().flat_map(|s| s.elements).filter(|e| !e.is_commemoration).collect::<Vec<_>>()
        };
        let (eve, day) = (Date::new(y, 1, 14), Date::new(y, 1, 15));
        for (name, date, chapter) in [
            ("vespers", eve, "Isa. 43:1-3"),
            ("lauds", day, "Isa. 43:1-3"),
            ("terce", day, "Isa. 43:1-3"),
            ("sext", day, "Prov. 4:3, 4"),
            ("none", day, "Heb. 11:9, 10"),
            ("vespers", day, "Isa. 43:1-3"),
        ] {
            let hour = elements(name, date);
            assert_eq!(hour.iter().find(|e| e.kind == ElementType::Chapter).unwrap().label, chapter, "{date} {name}");
            if name == "vespers" || name == "lauds" {
                let hymn = hour.iter().find(|e| e.kind == ElementType::Hymn).unwrap();
                assert_eq!(hymn.source_ref == "proper/st-maurus/hymn-vespers", name == "vespers", "{date} {name}");
            }
        }
    }
    // Diurnal pp. 493–497 (2026 ordo 21 Mar "Chp.(495) /Short ℟ &c.(493f)"):
    // St Benedict's Vespers and Terce take the Lauds chapter, Sext and None
    // have their own, and both Vespers the proper short responsory. In 2027
    // the feast yields its Sunday and is kept on Monday 22 March.
    for (y, day) in [(2026, 21), (2027, 22), (2030, 21)] {
        let (days, moveable) = year(y);
        let elements = |name: &str, date: Date| {
            let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            hour.sections.into_iter().flat_map(|s| s.elements).filter(|e| !e.is_commemoration).collect::<Vec<_>>()
        };
        let (eve, day) = (Date::new(y, 3, day - 1), Date::new(y, 3, day));
        for (name, date, chapter) in [
            ("vespers", eve, "Ecclus. 50:6, 7"),
            ("lauds", day, "Ecclus. 50:6, 7"),
            ("terce", day, "Ecclus. 50:6, 7"),
            ("sext", day, "Ecclus. 50:3"),
            ("none", day, "Ecclus. 50:9, 10, 12, 13"),
            ("vespers", day, "Ecclus. 50:6, 7"),
        ] {
            let hour = elements(name, date);
            assert_eq!(hour.iter().find(|e| e.kind == ElementType::Chapter).unwrap().label, chapter, "{date} {name}");
            if name == "vespers" {
                let responsory = hour.iter().find(|e| e.kind == ElementType::ShortResponsory).unwrap();
                assert!(responsory.text.starts_with("R. Holy Father Benedict"), "{date} {name}");
            }
        }
    }
}

#[test]
fn lauds_opens_with_psalm_67_and_its_own_gloria_even_on_easter() {
    // Diurnal pp. 30, 33–35, 44, 363. Parish Lauds for Sundays & Major Feasts,
    // Easter Day, directs us to Psalm 66 (67) on pp. 3–4 before Antiphon 1.
    let (days, moveable) = year(2026);
    for (month, day, first_under_antiphon) in [
        (1, 19, "psalms/051"),  // Monday feria
        (10, 4, "psalms/051"),  // Sunday
        (12, 25, "psalms/093"), // Christmas
        (4, 12, "psalms/093"),  // Easter Day
        (4, 13, "psalms/093"),  // Easter Monday
    ] {
        let date = Date::new(2026, month, day);
        for form in PrayerForm::ALL {
            let hour = engine().compose_hour("lauds", &days[date.ordinal() as usize - 1], &moveable, form).unwrap();
            let psalms = &hour.sections.iter().find(|s| s.label == "The Psalms").unwrap().elements;
            let refs: Vec<_> = psalms.iter().map(|e| e.source_ref.as_str()).collect();
            assert_eq!(refs.iter().filter(|&&r| r == "psalms/067").count(), 1, "{date} {form:?}");
            assert_eq!(&refs[..2], ["psalms/067", "ordinary/shared/gloria-patri"], "{date} {form:?}");
            assert_eq!(psalms[2].kind, ElementType::Antiphon, "{date} {form:?}");
            assert_eq!(refs[3], first_under_antiphon, "{date} {form:?}");
            if date == moveable.easter {
                assert_eq!(psalms[2].slot_ref, "easter-antiphon-1");
                assert!(refs.windows(2).any(|pair| pair == ["psalms/063", "ordinary/shared/gloria-patri"]));
            }
        }
    }
}

#[test]
fn triduum_and_dead_lauds_begin_with_the_first_antiphon_without_psalm_67() {
    // Diurnal pp. 305, 336, 356 and 99*–102*.
    let (days, moveable) = year(2026);
    for date in [moveable.easter.add_days(-3), moveable.good_friday, moveable.easter.add_days(-1), Date::new(2026, 11, 2)] {
        for form in PrayerForm::ALL {
            let hour = engine().compose_hour("lauds", &days[date.ordinal() as usize - 1], &moveable, form).unwrap();
            let psalms = &hour.sections.iter().find(|s| s.label == "The Psalms").unwrap().elements;
            assert_eq!(psalms[0].kind, ElementType::Antiphon, "{date} {form:?}");
            assert_eq!(psalms[1].source_ref, "psalms/051", "{date} {form:?}");
            assert!(hour.sections.iter().flat_map(|s| &s.elements).all(|e| e.source_ref != "psalms/067"), "{date} {form:?}");
        }
    }
}

#[test]
fn easter_and_pentecost_octaves_say_vespers_as_on_sunday() {
    // #608. Diurnal pp. 363–367: Easter Day Vespers takes the "Ants. of
    // Lauds, omitting the fourth. Psalms of Sunday", the Lauds chapter and
    // "The Lord is risen indeed"; "The Chapters and VV. are said as above at
    // the Hours during the Octave". Diurnal p. 398 and the 2026 ordo pp.
    // 54, 68–69 keep the Psalms of Sunday through both Octaves.
    for y in 2026..=2030 {
        let (days, moveable) = year(y);
        let compose = |name: &str, date: Date| {
            let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            hour.sections.into_iter().flat_map(|s| s.elements).filter(|e| !e.is_commemoration).collect::<Vec<_>>()
        };
        for offset in 0..6 {
            let date = moveable.easter.add_days(offset);
            let vespers = compose("vespers", date);
            let psalms: Vec<_> = vespers.iter().filter(|e| e.kind == ElementType::Psalm).map(|e| e.source_ref.as_str()).collect();
            assert_eq!(psalms, ["psalms/110", "psalms/111", "psalms/112", "psalms/113"], "{date}");
            let antiphon = |n| vespers.iter().find(|e| e.slot_ref == format!("psalm-antiphon-{n}")).unwrap().text.clone();
            assert!(antiphon(4).starts_with("And the Angel answered"), "{date}");
            let chapter = vespers.iter().find(|e| e.kind == ElementType::Chapter).unwrap();
            assert_eq!(chapter.label, "1 Cor. 5:7", "{date}");
            let responsory = vespers.iter().find(|e| e.kind == ElementType::ShortResponsory).unwrap();
            assert!(responsory.text.contains("hath appeared to Simon"), "{date}");
            let lauds = compose("lauds", date);
            assert_eq!(lauds.iter().find(|e| e.kind == ElementType::Chapter).unwrap().label, "1 Cor. 5:7", "{date} lauds");
            // Diurnal pp. 364, 367: "This is the day" after the hymn at both.
            for (name, hour) in [("lauds", &lauds), ("vespers", &vespers)] {
                let versicle = hour.iter().find(|e| e.kind == ElementType::Versicle && e.slot_ref == "versicle").unwrap();
                assert!(versicle.text.starts_with("V. This is the day"), "{date} {name}");
            }
            // Diurnal p. 365: the double-Alleluia dismissal at Lauds and Vespers.
            for (name, hour) in [("lauds", &lauds), ("vespers", &vespers)] {
                assert!(hour.iter().any(|e| e.source_ref == "shared/formulas/benedicamus-domino-alleluia"), "{date} {name}");
            }
        }
        // "Only through Lauds of Saturday before Low Sunday": its Vespers and
        // the Little Hours keep the plain dismissal.
        let saturday = moveable.easter.add_days(6);
        assert!(compose("lauds", saturday).iter().any(|e| e.source_ref == "shared/formulas/benedicamus-domino-alleluia"), "{y}");
        for name in ["vespers", "prime"] {
            let hour = compose(name, if name == "prime" { moveable.easter } else { saturday });
            assert!(hour.iter().all(|e| e.source_ref != "shared/formulas/benedicamus-domino-alleluia"), "{y} {name}");
        }
        for offset in 0..6 {
            let date = moveable.pentecost.add_days(offset);
            let vespers = compose("vespers", date);
            let psalms: Vec<_> = vespers.iter().filter(|e| e.kind == ElementType::Psalm).map(|e| e.source_ref.as_str()).collect();
            assert_eq!(psalms, ["psalms/110", "psalms/111", "psalms/112", "psalms/113"], "{date}");
            // Diurnal p. 398: II Vespers "All as at I Vespers, except" this versicle.
            let versicle = vespers.iter().find(|e| e.kind == ElementType::Versicle && e.slot_ref == "versicle").unwrap();
            assert!(versicle.text.starts_with("V. The Apostles did speak"), "{date}");
        }
        let eve = compose("vespers", moveable.pentecost.add_days(-1));
        let versicle = eve.iter().find(|e| e.kind == ElementType::Versicle && e.slot_ref == "versicle").unwrap();
        assert!(versicle.text.starts_with("V. They were all filled"), "{y} I Vespers");
    }
}

#[test]
fn wednesday_lauds_hymn_is_the_printed_nox_et_tenebrae() {
    // #650. Diurnal pp. 59–60 print Nox et tenebrae once, at Wednesday at
    // Lauds; Ash Wednesday says "all is said as in the Psalter" (p. 243).
    const DOXOLOGY: &str =
        "All laud to God the Father be;\nAll praise, eternal Son, to thee;\nAll glory, as is ever meet,\nTo God the Holy Paraclete.";
    for y in 2026..=2030 {
        let (days, moveable) = year(y);
        let hymn = |date: Date| {
            let hour = engine().compose_hour("lauds", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap()
        };
        // The nearest earlier Wednesday that keeps the ferial hymn.
        let ferial = (1..=5)
            .map(|weeks| hymn(moveable.ash_wednesday.add_days(-7 * weeks)))
            .find(|h| h.source_ref == "ordinary/lauds/hymn-wednesday")
            .unwrap();
        assert!(ferial.text.starts_with("Hence, night and clouds that night-time brings,"), "{y}: {}", ferial.text);
        assert!(
            ferial.text.contains("That thou wouldst guide us through the day.") && ferial.text.contains(DOXOLOGY),
            "{y}: {}",
            ferial.text
        );
        assert_eq!(hymn(moveable.ash_wednesday).text, ferial.text, "{y}");
    }
}

#[test]
fn ash_wednesday_vespers_hymn_is_the_psalter_caeli_deus() {
    // Ash Wednesday's Vespers prints only the Magnificat antiphon and
    // collect; "all is said as in the Psalter" (Diurnal p. 243), so the
    // hymn is Wednesday's Caeli Deus sanctissime (p. 131), as at Lauds (#650).
    // (2029 is left out: I Vespers of St Peter's Chair falls that evening.)
    for y in [2026, 2027, 2028, 2030] {
        let (days, moveable) = year(y);
        let hymn = |date: Date| {
            let hour = engine().compose_hour("vespers", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap()
        };
        let ferial = (1..=5)
            .map(|weeks| hymn(moveable.ash_wednesday.add_days(-7 * weeks)))
            .find(|h| h.source_ref == "ordinary/vespers/hymn-wednesday")
            .unwrap();
        assert!(ferial.text.contains("whose hand hath spread the sky"), "{y}: {}", ferial.text);
        let ash = hymn(moveable.ash_wednesday);
        assert_eq!(ash.source_ref, "proper/ash-wednesday/hymn-vespers", "{y}");
        assert_eq!(ash.text, ferial.text, "{y}");
    }
}

#[test]
fn paschal_and_pentecost_hymn_doxologies_at_the_hours() {
    // #609. Diurnal p. 3 and p. 364: "To thee who, dead, again dost live"
    // ends the hymns of the metre through None of the Vigil of the Ascension;
    // the Pentecost ending runs through the Octave, and Veni Creator replaces
    // Nunc Sancte at Terce (p. 398). 2026 ordo pp. 54–69: "Easter dox.",
    // "Ascension dox.", "Pentecost dox. / Veni Creator at Terce".
    const EASTER: &str = "All glory, as is ever meet,\nTo Father and to Paraclete.";
    const PENTECOST: &str = "Whom with the Father we adore\nAnd Holy Ghost for evermore.";
    for y in 2026..=2030 {
        let (days, moveable) = year(y);
        let hymn = |name: &str, date: Date| {
            let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap()
        };
        let paschal = |date: Date, name: &str| {
            let h = hymn(name, date);
            assert!(h.text.contains("To thee who, dead, again dost live") && h.text.contains(EASTER), "{date} {name}: {}", h.text);
        };
        for date in [moveable.easter, moveable.easter.add_days(1), moveable.easter.add_days(8), moveable.ascension.add_days(-1)] {
            for name in ["prime", "terce", "sext", "none", "compline"] {
                // Compline of the Vigil follows I Vespers of the Ascension.
                if date == moveable.ascension.add_days(-1) && name == "compline" {
                    assert!(hymn(name, date).text.contains("Ascending o'er the stars"), "{date} {name}");
                } else {
                    paschal(date, name);
                }
            }
        }
        assert!(hymn("prime", moveable.ascension).text.contains("Ascending o'er the stars"), "{y}");
        for offset in 0..6 {
            let date = moveable.pentecost.add_days(offset);
            for name in ["prime", "terce", "sext", "none", "compline"] {
                assert!(hymn(name, date).text.contains(PENTECOST), "{date} {name}");
            }
            let terce = hymn("terce", date);
            assert_eq!(terce.source_ref, "proper/pentecost/hymn-terce", "{date}");
            assert_eq!(terce.label, "Veni, Creator Spiritus", "{date}");
        }
        // Compline of the Pentecost Vigil follows I Vespers of Pentecost;
        // that of Ember Saturday follows I Vespers of Trinity Sunday.
        assert!(hymn("compline", moveable.pentecost.add_days(-1)).text.contains(PENTECOST), "{y}");
        let trinity_eve = moveable.pentecost.add_days(6);
        assert!(hymn("compline", trinity_eve).text.contains("Shall live and reign eternally"), "{y}");
        assert!(hymn("prime", trinity_eve.add_days(2)).text.contains("To God the Holy Paraclete"), "{y}");
        // The Ascension hymn's "Ending is never changed" (p. 389).
        for date in [moveable.ascension, moveable.ascension.add_days(3)] {
            for name in ["lauds", "vespers"] {
                let h = hymn(name, date);
                assert!(h.text.contains("Be thou our joy") && !h.text.contains("Ascending o'er"), "{date} {name}");
            }
        }
    }
    // Hymns of the metre at Lauds and Vespers take the seasonal ending too:
    // Jesu, corona celsior (St Bede) and the Saturday Office of Our Lady in
    // Eastertide (2026 ordo p. 64, "Of BVM ... Easter dox."). The sapphic
    // Iste Confessor (I Vespers of St Antony) keeps its own, before and after
    // the Ascension, as does St Maurus's Qui te, posthabitis (#633).
    let check = |y: i32, m: i32, d: i32, name: &str, has: &str, lacks: &str| {
        let (days, moveable) = year(y);
        let date = Date::new(y, m, d);
        let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        let h = hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap();
        assert!(h.text.contains(has) && !h.text.contains(lacks), "{date} {name}: {}", h.text);
    };
    check(2027, 5, 27, "lauds", "To thee who, dead, again dost live", "Glory to thee, O Father, Lord");
    check(2026, 5, 16, "lauds", "To thee who, dead, again dost live", "Virgin-born");
    check(2026, 5, 26, "vespers", "Onely and Trinal", "Ascending o'er");
    check(2026, 1, 16, "vespers", "Onely and Trinal", "For thine Epiphany");
    check(2026, 1, 14, "vespers", "The prize of Maurus to attain", "For thine Epiphany");
}

/// General Rubrics XXIII.4 (b), (c): the hymns end "O Jesu, Virgin-born" on
/// Corpus Christi and throughout its Octave and whenever the Office is of
/// Our Lady (2026 ordo, "Nat. dox."; Diurnal pp. 414, 448, 69*), but not in
/// the Corpus Christi Lauds hymn, not at Advent's Office of the Season, not
/// on a saint's feast within the Octave as the ordos print it, and not where
/// a feast has its own ending (Seven Sorrows, p. 602) (#628).
#[test]
fn nativity_hymn_ending_on_corpus_christi_and_offices_of_our_lady() {
    const VIRGIN_BORN: &str = "O Jesu, Virgin-born, to thee;";
    let hymn = |date: &str, name: &str| {
        let date = Date::parse(date).unwrap();
        let (days, moveable) = year(date.year());
        let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap().text
    };
    // Corpus Christi, its Sunday (2027: within the Octave of SS Peter and
    // Paul too) and days within the Octave; Our Lady's feasts and Octaves,
    // the Conception's in Advent; the Saturday Office.
    for (date, hours) in [
        ("2026-06-11", &["prime", "terce", "compline"][..]),
        ("2026-06-14", &["prime", "terce", "compline"]),
        ("2026-06-15", &["prime", "terce", "compline"]),
        ("2027-07-04", &["prime", "sext"]),
        ("2026-08-15", &["prime", "terce"]),
        ("2026-08-17", &["prime", "terce", "compline"]),
        ("2026-09-08", &["prime", "terce", "compline"]),
        ("2026-09-12", &["prime", "terce", "none"]),
        ("2026-12-08", &["prime", "terce", "compline"]),
        ("2026-12-10", &["prime", "terce", "compline"]),
        ("2026-07-11", &["prime", "terce", "none"]),
        ("2026-02-02", &["terce"]),
        ("2026-03-25", &["terce"]),
        // XXIII.10: the Holy Name of Mary commemorated at the Sunday's I
        // Vespers (2026 ordo, "Comm. BVM") lends Our Lady's ending to those
        // Vespers and the Compline after them.
        ("2026-09-12", &["vespers", "compline"]),
    ] {
        for &name in hours {
            assert!(hymn(date, name).contains(VIRGIN_BORN), "{date} {name}");
        }
    }
    // Saturday Compline belongs to Sunday; St Joachim and St John Baptist
    // within the Octaves, as the ordos print them (rubric differs: #635);
    // Advent's Sunday within the Conception's Octave.
    for (date, name) in [
        ("2026-06-11", "lauds"),
        ("2026-06-14", "lauds"),
        ("2026-06-11", "vespers"),
        ("2026-08-15", "vespers"),
        ("2026-08-16", "terce"),
        ("2025-06-24", "terce"),
        ("2026-12-13", "terce"),
        ("2026-07-11", "compline"),
        ("2026-09-15", "terce"),
    ] {
        assert!(!hymn(date, name).contains(VIRGIN_BORN), "{date} {name}");
    }
    assert!(hymn("2026-06-11", "lauds").contains("In our true native land with thee."));
    assert!(hymn("2026-09-15", "terce").contains("Who died to make thy servants live;"));
}

/// General Rubrics XXIII.5, Diurnal p. 3: the Epiphany ending is said "on
/// Epiphany and throughout the Octave" only (2026 ordo, "Epiph. dox." through
/// 13 January), even when Septuagesima comes on 1 February (2037); the
/// Transfiguration's hymns end "Transfigured on the mount to-day" at all the
/// Hours, from I Vespers (p. 582) (#636).
#[test]
fn epiphany_hymn_ending_ends_with_the_octave_and_transfiguration_has_its_own() {
    const EPIPHANY: &str = "For thine Epiphany today;";
    const TRANSFIGURED: &str = "Transfigured on the mount to-day;";
    let hymn = |date: &str, name: &str| {
        let date = Date::parse(date).unwrap();
        let (days, moveable) = year(date.year());
        let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap().text
    };
    for y in [2026, 2027, 2037] {
        for name in ["lauds", "prime", "terce", "compline"] {
            assert!(hymn(&format!("{y}-01-13"), name).contains(EPIPHANY), "{y}-01-13 {name}");
            for d in ["01-14", "01-20", "01-29"] {
                assert!(!hymn(&format!("{y}-{d}"), name).contains(EPIPHANY), "{y}-{d} {name}");
            }
        }
        for (d, name) in [
            ("08-05", "vespers"),
            ("08-05", "compline"),
            ("08-06", "prime"),
            ("08-06", "terce"),
            ("08-06", "sext"),
            ("08-06", "none"),
            ("08-06", "vespers"),
        ] {
            let text = hymn(&format!("{y}-{d}"), name);
            assert!(text.contains(TRANSFIGURED) && !text.contains(EPIPHANY), "{y}-{d} {name}");
        }
        assert!(!hymn(&format!("{y}-08-07"), "terce").contains(TRANSFIGURED), "{y}");
    }
}

/// Diurnal p. 235: Vespers of the Saturday before Septuagesima end "Let us
/// bless the Lord, alleluia, alleluia", even when they are of the Saturday's
/// own feast (St Matthias, 2035); the next Saturday's do not (#615).
#[test]
fn septuagesima_eve_dismissal_keeps_the_alleluias() {
    const ALLELUIA: &str = "shared/formulas/benedicamus-domino-alleluia";
    const PLAIN: &str = "shared/leader/benedicamus-domino";
    for (date, want) in [("2026-02-07", ALLELUIA), ("2027-02-27", ALLELUIA), ("2035-02-24", ALLELUIA), ("2026-02-14", PLAIN)] {
        let date = Date::parse(date).unwrap();
        let (days, moveable) = year(date.year());
        let hour = engine().compose_hour("vespers", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        let refs: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).map(|e| e.source_ref.as_str()).collect();
        let dismissals: Vec<_> = refs.iter().filter(|r| [ALLELUIA, PLAIN].contains(r)).collect();
        assert_eq!(dismissals, [&want], "{date}");
    }
}

#[test]
fn the_closing_cross_has_two_points_only_at_the_double_alleluia() {
    let mut years = HashMap::new();
    for (date, name, expected) in [
        ("2026-01-17", "vespers", false), // Ordinary Saturday.
        ("2026-02-07", "lauds", false),
        ("2026-02-07", "vespers", true),
        ("2035-02-24", "vespers", true), // St Matthias holds the evening.
        ("2026-02-08", "lauds", false),
        ("2026-02-08", "vespers", false),
        ("2026-04-12", "lauds", true),
        ("2026-04-12", "prime", false),
        ("2026-04-12", "terce", false),
        ("2026-04-12", "sext", false),
        ("2026-04-12", "none", false),
        ("2026-04-12", "vespers", true),
        ("2026-04-12", "compline", false),
        ("2026-04-18", "lauds", true),
        ("2026-04-18", "vespers", false), // I Vespers of Low Sunday.
        ("2026-04-19", "lauds", false),
        ("2026-04-19", "vespers", false),
    ] {
        let date = Date::parse(date).unwrap();
        let (days, moveable) = years.entry(date.year()).or_insert_with(|| year(date.year()));
        for form in PrayerForm::ALL {
            let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], moveable, form).unwrap();
            assert_eq!(presentation::ends_with_alleluia(&hour), expected, "{date} {name} {form:?}");
        }
    }
}

/// Diurnal p. 223: I Vespers of the Epiphany take the "Ants. of Lauds,
/// omitting the fourth"; II Vespers are "All as at I Vespers" (p. 226), and
/// every Vespers of the Octave is as on the Feast (pp. 227, 229, 231; 2026
/// ordo, 5–13 January: "Ant. (224)") (#625), with the Feast's psalms of
/// Sunday at I Vespers of the Sunday within the Octave too (p. 229; 2026
/// ordo, 10 January: "Ps. (111)"), also when it is anticipated on the
/// Saturday (2030) (#626).
#[test]
fn epiphany_vespers_are_as_on_the_feast() {
    for y in 2026..=2033 {
        let (days, moveable) = year(y);
        for d in 5..=13 {
            let date = Date::new(y, 1, d);
            let hour = engine().compose_hour("vespers", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            let elements: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).filter(|e| !e.is_commemoration).collect();
            let antiphon = |n: u32| elements.iter().find(|e| e.slot_ref == format!("psalm-antiphon-{n}")).unwrap().text.clone();
            assert!(antiphon(1).starts_with("Before the morning star"), "{date}");
            assert!(antiphon(4).starts_with("Like a flame of fire"), "{date}: {}", antiphon(4));
            let psalms: Vec<_> = elements.iter().filter(|e| e.kind == ElementType::Psalm).map(|e| e.source_ref.as_str()).collect();
            assert_eq!(psalms, ["psalms/110", "psalms/111", "psalms/112", "psalms/113"], "{date}");
        }
    }
}

/// Diurnal p. 229: I Vespers of the Sunday within the Octave of the Epiphany
/// are "as below at Vespers of Saturday", Magnificat antiphon "The Child
/// Jesus", also on the Friday when the Sunday is anticipated because the
/// Octave Day is a Sunday (p. 228) (#646). An
/// anticipated Sunday after Pentecost keeps Friday's antiphon (2022 ordo,
/// 18 November: "He hath put down the mighty").
#[test]
fn epiphany_sunday_first_vespers_take_its_own_magnificat_antiphon() {
    for (date, want) in [
        ("2026-01-10", "The Child Jesus"),
        ("2025-01-11", "The Child Jesus"),
        ("2019-01-11", "The Child Jesus"),
        ("2030-01-11", "The Child Jesus"),
        ("2036-01-11", "The Child Jesus"),
        ("2047-01-11", "The Child Jesus"),
        ("2022-11-18", "He hath put down the mighty"),
    ] {
        let elements = vespers_elements(date);
        let antiphon = elements.iter().rev().find(|e| e.slot_ref == "magnificat-antiphon").unwrap();
        assert!(antiphon.text.starts_with(want), "{date}: {}", antiphon.text);
    }
}

/// The Sunday within the Octave of the Epiphany yields its Vespers to I
/// Vespers of the Octave Day, which commemorate II Vespers of the Sunday:
/// "Ant. Son, why hast thou, V. We have seen ... Collect O Lord, we beseech
/// thee", also "if the Octave of the Epiphany should fall on Monday"
/// (Diurnal p. 231). So on Saturday 12 January when the Octave Day is a
/// Sunday and the Sunday is said on the Saturday (p. 228; 2019 ordo: "Mag.
/// Ant. 'The wise men beholding' / Comm. ... I Epiphany Sun. ('Son')"), and
/// on Sunday 12 January (2025 ordo: "I of fol. ... Comm. Sun. ('Son' 231;
/// Col. 230)") (#651).
#[test]
fn sunday_within_the_octave_yields_to_the_epiphany_octave_day() {
    for y in [2019, 2030, 2036, 2041, 2047, 2020, 2025, 2031, 2048] {
        let date = Date::new(y, 1, 12);
        let (days, moveable) = year(y);
        let day = &days[date.ordinal() as usize - 1];
        assert_eq!(day.celebration.as_ref().unwrap().id, "epiphany-sunday-1", "{date}");
        assert_eq!(day.vespers.feast().unwrap().id, "epiphany-octave-day", "{date}");
        let hour = engine().compose_hour("vespers", day, &moveable, PrayerForm::Private).unwrap();
        let elements: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).collect();
        let text = |comm: bool, slot: &str| {
            elements.iter().find(|e| e.is_commemoration == comm && e.slot_ref == slot).map(|e| e.text.clone()).unwrap_or_default()
        };
        assert!(text(false, "magnificat-antiphon").starts_with("The wise men, * beholding"), "{date}");
        let owners: Vec<_> = elements.iter().filter(|e| e.is_commemoration).map(|e| e.commemoration_owner_id.as_str()).collect();
        assert!(owners.iter().all(|o| *o == "epiphany-sunday-1"), "{date}: {owners:?}");
        assert!(text(true, "commemoration-antiphon").starts_with("Son, * why hast thou"), "{date}");
        assert!(text(true, "commemoration-versicle").contains("We have seen his star"), "{date}");
        assert!(text(true, "commemoration-collect").starts_with("O Lord, we beseech thee mercifully"), "{date}");
    }
}

/// A Sunday anticipated on a Saturday Double of the I or II Class, "or some
/// other Feast of XII Lessons", is commemorated "at I Vespers, with the
/// Antiphon of Friday as given in the Psalter, and at Lauds" (General Rubrics IV.4-5): "He hath put down", not
/// its II Vespers' "Save us, Lord". "Nothing is said of the Sunday at II
/// Vespers" (Notes on the Tables 12; XIV.9) (#656).
#[test]
fn sunday_anticipated_on_a_saturday_feast_has_no_second_vespers() {
    for y in [2075, 2086] {
        let (days, moveable) = year(y);
        let comms = |d: i32| {
            let date = Date::new(y, 2, d);
            let day = &days[date.ordinal() as usize - 1];
            assert_eq!(day.vespers.feast().unwrap().id, "purification-bvm", "{date}");
            let hour = engine().compose_hour("vespers", day, &moveable, PrayerForm::Private).unwrap();
            hour.sections.into_iter().flat_map(|s| s.elements).filter(|e| e.is_commemoration).collect::<Vec<_>>()
        };
        let sunday = "epiphany-sunday-4-anticipated";
        let friday = comms(1);
        let text = |slot: &str| friday.iter().find(|e| e.commemoration_owner_id == sunday && e.slot_ref == slot).unwrap().text.clone();
        assert!(text("commemoration-antiphon").starts_with("He hath put down the mighty"), "{y}");
        assert!(text("commemoration-versicle").contains("Lord, let my prayer"), "{y}");
        let saturday = comms(2);
        assert!(saturday.iter().all(|e| e.commemoration_owner_id != sunday), "{y}");
        assert!(saturday.iter().any(|e| e.commemoration_owner_id == "septuagesima"), "{y}");
    }
}

/// IV.4: Friday's Psalter antiphon also when Friday keeps its II Vespers
/// and the anticipated Sunday is commemorated as the incoming office (no
/// such date before 2100; the 2075 Friday is given II Vespers here).
#[test]
fn anticipated_sunday_at_friday_second_vespers_takes_fridays_antiphon() {
    let (days, moveable) = year(2075);
    let friday_index = Date::new(2075, 2, 1).ordinal() as usize - 1;
    let sunday = days[friday_index + 1].commemorations.iter().find(|c| c.id == "epiphany-sunday-4-anticipated").unwrap().clone();
    let mut friday = days[friday_index].clone();
    friday.vespers.office = crate::concurrence::VespersOffice::Second {
        feast: friday.celebration.clone().unwrap(),
        color: friday.color,
        season: friday.season,
        following_commemorated: None,
        following_octave_of: None,
    };
    friday.vespers.commemorations = vec![sunday.clone()];
    friday.vespers.incoming_commemoration_ids = vec![sunday.id.clone()];
    let hour = engine().compose_hour("vespers", &friday, &moveable, PrayerForm::Private).unwrap();
    let elements: Vec<_> = hour.sections.into_iter().flat_map(|s| s.elements).filter(|e| e.is_commemoration).collect();
    let antiphon = elements.iter().find(|e| e.commemoration_owner_id == sunday.id && e.slot_ref == "commemoration-antiphon").unwrap();
    assert!(antiphon.text.starts_with("He hath put down the mighty"), "{}", antiphon.text);
}

const MONDAY_VESPERS: [&str; 4] = ["psalms/114", "psalms/115", "psalms/116a", "psalms/116b"];
const TUESDAY_VESPERS: [&str; 4] = ["psalms/130", "psalms/131", "psalms/132", "psalms/133"];
const THURSDAY_VESPERS: [&str; 4] = ["psalms/139a", "psalms/139b", "psalms/140", "psalms/141"];
const FRIDAY_VESPERS: [&str; 4] = ["psalms/142", "psalms/144a", "psalms/144b", "psalms/145a"];

/// The office's own Vespers elements on the civil evening of `date`.
fn vespers_elements(date: &str) -> Vec<liturgy::OfficeElement> {
    let date = Date::parse(date).unwrap();
    let (days, moveable) = year(date.year());
    let hour = engine().compose_hour("vespers", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
    hour.sections.into_iter().flat_map(|s| s.elements).filter(|e| !e.is_commemoration).collect()
}

fn first_four_psalms<'a>(elements: impl IntoIterator<Item = &'a liturgy::OfficeElement>) -> Vec<&'a str> {
    elements.into_iter().filter(|e| e.kind == ElementType::Psalm).take(4).map(|e| e.source_ref.as_str()).collect()
}

/// General Rubrics XXV.4: a Double of III Lessons without proper antiphons
/// says the weekday's psalms at Vespers, also within another feast's octave
/// (2026 ordo: Ss John & Paul "Thu. Ps." and "Fri. Ps.", St Irenaeus "Fri.
/// Ps.", St Augustine of Canterbury "Mon. Ps.", St Bede "Tue. Ps.") (#632).
/// St Sylvester's I Vespers keep the Nativity's, as printed (Diurnal p. 208).
#[test]
fn lesser_doubles_within_octaves_say_the_weekday_psalms_at_vespers() {
    const SYLVESTER: [&str; 4] = ["psalms/110", "psalms/111", "psalms/112", "psalms/132"];
    for (date, want) in [
        ("2026-06-25", THURSDAY_VESPERS),
        ("2026-06-26", FRIDAY_VESPERS),
        ("2026-07-03", FRIDAY_VESPERS),
        ("2026-05-25", MONDAY_VESPERS),
        ("2026-05-26", TUESDAY_VESPERS),
        ("2026-12-30", SYLVESTER),
        ("2027-12-30", SYLVESTER),
    ] {
        let elements = vespers_elements(date);
        assert_eq!(first_four_psalms(&elements), want, "{date}");
        if want == SYLVESTER {
            let antiphon = elements.iter().find(|e| e.slot_ref.starts_with("psalm-antiphon-4")).unwrap();
            assert!(antiphon.text.starts_with("Of the fruit"), "{date}");
        }
    }
}

/// Doctors of III Lessons whose Diurnal entry gives no psalms say the
/// weekday's at Vespers (XXV.4): St Bede (p. 528; 2024 ordo "Mon. Ps.", 2025
/// "Tue. Ps.") and St Ephrem (p. 536; 2018 and 2021 ordos "Fer. Pss.") (#632).
#[test]
fn lesser_doubles_without_proper_psalms_say_the_weekday_psalms_at_vespers() {
    for (date, want) in
        [("2024-05-27", MONDAY_VESPERS), ("2025-05-27", TUESDAY_VESPERS), ("2018-06-18", MONDAY_VESPERS), ("2021-06-18", FRIDAY_VESPERS)]
    {
        assert_eq!(first_four_psalms(&vespers_elements(date)), want, "{date}");
    }
}

/// The Hours' psalm antiphon on lesser Doubles and the Christmas octave days. A lesser Double
/// says Lauds with the occurrent Feria's antiphons unless it has proper ones, but "At the Little
/// Hours the Antiphons are of the Proper or Common" (Diurnal p. 6*, Common of Saints 2; XXIV.4
/// sends only Vespers, Matins and Lauds to the Psalter): St Edmund and St Catherine take the
/// Common's (pp. 23*, 49*; 2026 ordo "Hours Of Com. (49*f)"), and St Clement his proper Lauds
/// antiphons, "At Lauds and the Hours" (p. 667). The Christmas octave days keep the Feria's
/// Lauds but say "At the Little Hours all as on the Feast" (pp. 220-221; 2026 ordo, 2 January,
/// "Hours Of Feast (195f)").
#[test]
fn the_hours_take_the_proper_or_common_antiphons_on_lesser_doubles() {
    let antiphon = |date: &str, hour: &str| -> String {
        let date = Date::parse(date).unwrap();
        let (days, moveable) = year(date.year());
        let composed = engine().compose_hour(hour, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        let e = composed
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .find(|e| e.kind == ElementType::Antiphon && e.slot_ref.starts_with("psalm-antiphon"))
            .unwrap_or_else(|| panic!("{date} {hour}: no psalm antiphon"));
        e.text.clone()
    };
    let edmund = ["Whosoever shall confess me", "He that followeth me", "If any man serve me", "Father"];
    let clement = ["While holy Clement", "Not for my own merits", "Upon the mountain", "All the nations"];
    let stephen = ["They stoned Stephen", "The stones of the torrent", "My soul", "Behold, I see"];
    let john = ["Right worthy of honour", "This is that disciple", "This is my disciple", "Behold, my servant"];
    let innocents = ["Herod was exceeding wroth", "From two years old", "Their Angels", "Beneath the altar"];
    for (date, want) in
        [("2026-11-20", edmund), ("2026-11-23", clement), ("2026-01-02", stephen), ("2026-01-03", john), ("2027-01-04", innocents)]
    {
        for (hour, want) in ["prime", "terce", "sext", "none"].into_iter().zip(want) {
            let got = antiphon(date, hour);
            assert!(got.starts_with(want), "{date} {hour}: {got}");
        }
    }
    assert!(antiphon("2026-11-25", "prime").starts_with("This is a wise Virgin"));
}

/// Commemorations whose feast definition chooses their texts: the Common is
/// the right one for who they are (#617), "N." is a name (#607), and the
/// Saturninus antiphon keeps the one-Martyr Common until clergy rule (#610).
#[test]
fn commemoration_definitions_choose_fitting_texts() {
    let commemorated = |date: Date, hour: &str, owner: &str| -> Vec<(String, String)> {
        let (days, moveable) = year(date.year());
        let composed = engine().compose_hour(hour, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        let found: Vec<_> = composed
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .filter(|e| e.is_commemoration && e.commemoration_owner_id == owner)
            .map(|e| (e.source_ref.clone(), e.text.clone()))
            .collect();
        assert!(!found.is_empty(), "{date} {hour}: {owner} not commemorated");
        found
    };
    let has = |found: &[(String, String)], text: &str| found.iter().any(|(_, t)| t.contains(text));

    // #617: Diurnal p. 465, St Peter at Lauds of 25 January "as above at I Vespers".
    let peter = commemorated(Date::new(2027, 1, 25), "lauds", "comm-01-25-commemoration-of-st-peter");
    assert!(has(&peter, "Thou art the shepherd of the sheep") && has(&peter, "Thou art Peter."), "{peter:?}");
    // #617: the impeded Octave Day of Ss Peter & Paul takes its own texts
    // (the generated octave day, not its dated duplicate: #622).
    let octave = commemorated(Date::new(2024, 7, 6), "lauds", "ss-peter-paul-octave-day");
    assert!(has(&octave, "Glorious princes") && has(&octave, "whose right hand upheld blessed Peter"), "{octave:?}");
    for found in [&peter, &octave] {
        assert!(!has(found, "good and faithful servant") && !has(found, "Confessor"), "{found:?}");
    }

    // #607: Diurnal p. 484 gives the Forty their own collect; the New Martyrs
    // complete the Common's "thy holy Martyrs N.".
    let forty = commemorated(Date::new(2026, 3, 10), "lauds", "comm-03-10-the-forty-holy-martyrs");
    assert!(has(&forty, "the fortitude of thy glorious Martyrs in their confession"), "{forty:?}");
    let russia = commemorated(Date::new(2026, 2, 4), "lauds", "comm-02-04-the-new-martyrs-of-russia");
    assert!(has(&russia, "thy holy Martyrs of Russia:"), "{russia:?}");

    // #610 (needs ruling): the 2026 ordo prints "The very hairs" for Saturninus;
    // the one-Martyr Common stays until clergy rule (data/review/ordo-triage.csv).
    let saturninus = "comm-11-29-st-saturninus-bishop-and-martyr";
    let vespers = commemorated(Date::new(2026, 11, 28), "vespers", saturninus);
    let lauds = commemorated(Date::new(2026, 11, 29), "lauds", saturninus);
    assert!(has(&vespers, "This is a Martyr") && has(&lauds, "He that hateth his life"), "{vespers:?} {lauds:?}");
    assert!(!has(&vespers, "The very hairs") && !has(&lauds, "The very hairs"));
}

/// Commemoration collects the ordos cite by Diurnal page ("Col. 468", 'Col. "O God" 22*'),
/// checked for every ordo-cited collect by `scripts/ordo-compare.py collects`.
#[test]
fn commemoration_collects_follow_the_ordo_citations() {
    let collect = |date: Date, hour: &str, owner: &str| -> String {
        let (days, moveable) = year(date.year());
        let composed = engine().compose_hour(hour, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        composed
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .find(|e| e.is_commemoration && e.commemoration_owner_id == owner && e.slot_ref == "commemoration-collect")
            .unwrap_or_else(|| panic!("{date} {hour}: {owner} has no commemoration collect"))
            .text
            .clone()
    };
    // A proper collect printed with the day (Diurnal p. 468).
    let bridget = collect(Date::new(2026, 2, 1), "lauds", "comm-02-01-st-bridget-of-ireland-virgin");
    assert!(bridget.contains("perfect holiness by the love of piety and devotion"), "{bridget}");
    // The Common's "Another Collect" (pp. 22*, 23*, 27*, 36*–37*, 49*).
    let telesphorus = collect(Date::new(2026, 1, 5), "lauds", "comm-01-05-st-telesphorus-of-rome-bishop-and-martyr");
    assert!(telesphorus.starts_with("O God, who makest us glad by the yearly solemnity of blessed Telesphorus"), "{telesphorus}");
    let pantaleon = collect(Date::new(2026, 7, 27), "lauds", "comm-07-27-st-pantaleon-martyr");
    assert!(pantaleon.contains("our bodies may be delivered from all adversities"), "{pantaleon}");
    let gervase = collect(Date::new(2026, 6, 19), "lauds", "comm-extra-06-19-ss-gervase-and-protase-martyrs");
    assert!(gervase.starts_with("O God, who makest us glad by the yearly solemnity of thy holy Martyrs"), "{gervase}");
    let mark = collect(Date::new(2026, 1, 19), "lauds", "comm-01-19-st-mark-of-ephesus-bishop-and-confessor");
    assert!(mark.starts_with("O Lord, we beseech thee, hear the prayers"), "{mark}");
    let ursula = collect(Date::new(2026, 10, 21), "lauds", "comm-10-21-ss-ursula-and-companions-martyrs");
    assert!(ursula.starts_with("Grant us, we beseech thee, O Lord our God"), "{ursula}");
    // #982 (needs ruling): the ordos' 'Col. "We beseech" 45*' (the Abbot's collect) against
    // the Diurnal's "O God, who makest us glad" (p. 458). The newest ordo stands until clergy rule.
    let paul = collect(Date::new(2026, 1, 10), "lauds", "comm-01-10-st-paul-the-first-hermit");
    assert!(paul.starts_with("We beseech thee, O Lord, let the intercession of blessed Paul"), "{paul}");
}

/// #867: the 2024 and 2025 ordos give Laetare violet I Vespers and a rose Sunday.
/// Gaudete begins in rose in all nine available ordos.
#[test]
fn laetare_begins_in_violet_and_gaudete_in_rose() {
    for y in [2024, 2025, 2027] {
        let (days, m) = year(y);
        for (date, id, first_color) in [(m.lent4, "laetare-sunday", Color::Violet), (m.advent3, "advent-sunday-3", Color::Rose)] {
            let eve = &days[date.ordinal() as usize - 2];
            let sunday = &days[date.ordinal() as usize - 1];
            assert_eq!(eve.vespers.owner(), crate::VespersOwner::IOfFollowing, "{date}");
            assert_eq!(eve.vespers.feast().unwrap().id, id, "{date}");
            assert_eq!(eve.vespers.color(), Some(first_color), "{date}");
            assert_eq!(sunday.color, Color::Rose, "{date}");
            assert_eq!(sunday.vespers.owner(), crate::VespersOwner::IIOfPreceding, "{date}");
            // Compline follows the office that won Vespers.
            for (day, hour, color) in [
                (eve, "vespers", first_color),
                (eve, "compline", first_color),
                (sunday, "lauds", Color::Rose),
                (sunday, "vespers", Color::Rose),
                (sunday, "compline", Color::Rose),
            ] {
                let composed = engine().compose_hour(hour, day, &m, PrayerForm::Private).unwrap();
                assert_eq!(composed.color, Some(color), "{} {hour}", day.date);
            }
        }
    }
}

#[test]
fn commemorating_laetare_keeps_st_benedicts_white_second_vespers() {
    let (days, m) = year(2026);
    let day = &days[Date::new(2026, 3, 21).ordinal() as usize - 1];
    assert_eq!(day.vespers.owner(), crate::VespersOwner::IIOfPreceding);
    assert_eq!(day.vespers.feast().unwrap().id, "st-benedict");
    assert!(day.vespers.commemorations.iter().any(|f| f.id == "laetare-sunday"));
    let vespers = engine().compose_hour("vespers", day, &m, PrayerForm::Private).unwrap();
    assert_eq!(vespers.color, Some(Color::White));
}

/// #602: the Expectation is a feast of Our Lady in white (2017, 2018, 2023 and
/// 2025 ordos); when an Ember day takes the office the day is violet.
#[test]
fn expectation_of_the_bvm_is_white() {
    for (y, color) in [(2025, Color::White), (2023, Color::White), (2026, Color::Violet)] {
        let (days, moveable) = year(y);
        let date = Date::new(y, 12, 18);
        let lauds = engine().compose_hour("lauds", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        assert_eq!(lauds.color, Some(color), "{date}: {}", lauds.feast);
    }
}

/// Fr Jason, 1b A (#657), 2025 ordo p. 125: Common of Our Lady, MD 61*, 65*–67*.
#[test]
fn expectation_of_the_bvm_uses_our_ladys_common() {
    for y in [2025, 2028] {
        let (days, moveable) = year(y);
        let day = &days[Date::new(y, 12, 18).ordinal() as usize - 1];
        assert!(day.celebration_is("expectation-bvm"));
        for (name, opening) in [
            ("lauds", "Blessed art thou, * O Mary"),
            ("prime", "While the King"),
            ("terce", "His left hand"),
            ("sext", "I am black, but comely"),
            ("none", "Thou art beautiful"),
            ("vespers", "All generations"),
        ] {
            let hour = engine().compose_hour(name, day, &moveable, PrayerForm::Private).unwrap();
            let elements: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).filter(|e| !e.is_commemoration).collect();
            assert!(elements.iter().any(|e| e.kind == ElementType::Antiphon && e.text.starts_with(opening)), "{y} {name}");
            if name != "prime" {
                let collect = elements.iter().find(|e| e.slot_ref == "collect").unwrap();
                assert_eq!(collect.source_ref, "commons/blessed-virgin/collect", "{y} {name}");
                assert!(collect.text.starts_with("Grant, we beseech thee, O Lord God"));
            }
            if name == "vespers" {
                let last = elements.iter().rev().find(|e| e.kind == ElementType::Psalm).unwrap();
                assert_eq!(last.source_ref, "psalms/127", "{y}");
            }
        }
    }
}

/// Rulings 1a A (#574) and 1b A (#657). The Ember office commemorates the
/// Greater Double from the Common and omits the Preces (GR XXXVII.2).
#[test]
fn advent_ember_friday_commemorates_expectation_without_preces() {
    let (days, moveable) = year(2026);
    let day = &days[Date::new(2026, 12, 18).ordinal() as usize - 1];
    assert!(day.celebration_is("advent-ember-friday"));
    for name in HOUR_NAMES {
        let hour = engine().compose_hour(name, day, &moveable, PrayerForm::Private).unwrap();
        assert!(!hour.sections.iter().flat_map(|s| &s.elements).any(|e| e.kind == ElementType::Preces), "{name}");
    }
    for (d, name, opening) in [(17, "vespers", "O holy Mary"), (18, "lauds", "Blessed art thou"), (18, "vespers", "All generations")] {
        let day = &days[Date::new(2026, 12, d).ordinal() as usize - 1];
        let hour = engine().compose_hour(name, day, &moveable, PrayerForm::Private).unwrap();
        let mut comm = hour.sections.iter().flat_map(|s| &s.elements).filter(|e| e.commemoration_owner_id == "expectation-bvm");
        let ant = comm.find(|e| e.slot_ref == "commemoration-antiphon").unwrap();
        assert!(ant.text.starts_with(opening), "{d} {name}");
        let collect = comm.find(|e| e.slot_ref == "commemoration-collect").unwrap();
        assert_eq!(collect.source_ref, "commons/blessed-virgin/commemoration-collect");
        assert!(collect.text.starts_with("Grant, we beseech thee, O Lord God"));
    }
}

/// General Rubrics VI.2 (#616): a Vigil on a Solemnity has not even a
/// Commemoration. The 2021, 2022 and 2024 ordos print none; 2033 and 2035 are
/// the issue's later Corpus Christi cases.
#[test]
fn no_vigil_commemoration_on_a_solemnity() {
    let data = CalendarData::load(&TestData("../../data".into())).unwrap();
    for (y, m, d, celebration, vigil) in [
        (2021, 6, 28, "nativity-john-baptist", "vigil-of-ss-peter-paul"),
        (2022, 6, 23, "corpus-christi", "vigil-of-nativity-john-baptist"),
        (2024, 6, 22, "vigil-pentecost", "vigil-of-nativity-john-baptist"),
        (2033, 6, 23, "corpus-christi", "vigil-of-nativity-john-baptist"),
        (2035, 6, 28, "corpus-christi", "vigil-of-ss-peter-paul"),
    ] {
        let cal = build_calendar(y, &data).unwrap();
        let day = cal.days.iter().find(|day| day.date == Date::new(y, m, d)).unwrap();
        assert_eq!(day.celebration.as_deref().map(|c| c.id.as_str()), Some(celebration), "{}", day.date);
        assert!(day.commemorations.iter().all(|c| c.id != vigil), "{}: {vigil} commemorated", day.date);
        assert!(day.occurrence_decisions.iter().any(|x| x.rule == "commemoration:vigil-on-first-class-double"), "{}", day.date);
    }
}

/// #648: 22 January is St Vincent alone (Diurnal kalendar p. 12 and proper
/// p. 461, "St. Vincent, M."); the 2023-2026 ordos' "Ss Vincent, Martyr" is
/// left over from the 2017-2022 "Ss Vincent (Deacon) & Anastasius".
#[test]
fn st_vincent_is_named_as_one_martyr() {
    let data = CalendarData::load(&TestData("../../data".into())).unwrap();
    let cal = build_calendar(2026, &data).unwrap();
    let day = cal.days.iter().find(|day| day.date == Date::new(2026, 1, 22)).unwrap();
    let vincent = day.commemorations.iter().find(|c| c.id == "comm-01-22-ss-vincent-martyr");
    assert_eq!(vincent.map(|c| c.name.as_str()), Some("St Vincent, Martyr"));
}

/// #631: Paschaltide runs until None of the Saturday after Pentecost (General
/// Rubrics XXIV.3, XXXI.5; 2019, 2021 and 2026 ordos: "Paschaltide ends with
/// None of Saturday"), so a saint commemorated within the Octave of Pentecost
/// keeps the Paschaltide Common and its alleluias.
#[test]
fn pentecost_week_commemorations_keep_paschaltide_forms() {
    let commemorated = |date: Date, hour: &str, owner: &str| -> Vec<(ElementType, String)> {
        let (days, moveable) = year(date.year());
        let composed = engine().compose_hour(hour, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        let found: Vec<_> = composed
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .filter(|e| e.is_commemoration && e.commemoration_owner_id == owner)
            .map(|e| (e.kind, e.text.clone()))
            .collect();
        assert!(!found.is_empty(), "{date} {hour}: {owner} not commemorated");
        found
    };
    let text = |found: &[(ElementType, String)], kind: ElementType| found.iter().find(|(k, _)| *k == kind).unwrap().1.clone();
    for (date, hour, owner, antiphon) in [
        (Date::new(2037, 5, 27), "lauds", "st-bede-venerable", "Well done"),
        (Date::new(2037, 5, 27), "lauds", "comm-extra-05-27-st-john-i-pope-and-martyr", "Daughters of Jerusalem"),
        (Date::new(2026, 6, 4), "vespers", "st-boniface", "Light perpetual"),
        (Date::new(2026, 6, 5), "lauds", "st-boniface", "Daughters of Jerusalem"),
        (Date::new(2021, 6, 23), "lauds", "comm-extra-06-23-st-etheldreda-queen-and-virgin", "The kingdom of heaven"),
        (Date::new(2019, 6, 22), "lauds", "st-alban", "Daughters of Jerusalem"),
        // #640: a Doctor's "O Teacher" (Diurnal p. 43*) takes its Alleluia too (p. 6*, §3).
        (Date::new(2037, 5, 26), "vespers", "st-bede-venerable", "O Teacher"),
        (Date::new(2037, 5, 27), "vespers", "st-bede-venerable", "O Teacher"),
        (Date::new(2046, 6, 17), "vespers", "st-ephrem-syrian", "O Teacher"),
        (Date::new(2046, 6, 18), "vespers", "st-ephrem-syrian", "O Teacher"),
        // Martyrs' own antiphons, written for the rest of the year, yield to
        // the Paschal Common of Martyrs (Diurnal p. 6*, §3; 2021 and 2024
        // ordos: Ss John and Paul, "Light perpetual", "Daughters of
        // Jerusalem", not "The righteous" and "These are the holy ones").
        (Date::new(2024, 6, 25), "vespers", "ss-john-paul-martyrs", "Light perpetual"),
        (Date::new(2024, 6, 26), "lauds", "ss-john-paul-martyrs", "Daughters of Jerusalem"),
        (Date::new(2027, 6, 25), "vespers", "ss-john-paul-martyrs", "Light perpetual"),
        (Date::new(2027, 6, 26), "lauds", "ss-john-paul-martyrs", "Daughters of Jerusalem"),
        // An office of its own keeps its antiphons and takes the Alleluia
        // (XXIV.7): St John Baptist's octave within the Octave of Pentecost.
        (Date::new(2051, 6, 30), "vespers", "nativity-john-baptist-octave-day", "When Zacharias"),
        (Date::new(2051, 7, 1), "lauds", "nativity-john-baptist-octave-day", "The mouth of Zacharias"),
    ] {
        let found = commemorated(date, hour, owner);
        let (ant, vers) = (text(&found, ElementType::Antiphon), text(&found, ElementType::Versicle));
        assert!(ant.starts_with(antiphon) && ant.to_lowercase().ends_with("alleluia."), "{date} {hour}: {ant}");
        assert!(vers.lines().all(|l| l.ends_with("alleluia.")), "{date} {hour}: {vers}");
    }
    // I Vespers of Trinity Sunday are out of Paschaltide.
    let (days, _) = year(2019);
    let saturday = &days[Date::new(2019, 6, 22).ordinal() as usize - 1];
    assert!(saturday.is_paschaltide("none") && !saturday.is_paschaltide("vespers"));
    let sunday = commemorated(Date::new(2019, 6, 22), "vespers", "pentecost-sunday-1");
    assert!(sunday.iter().all(|(_, t)| !t.contains("alleluia")), "{sunday:?}");
}

/// #622: on the eve of an impeded octave day, Vespers commemorate the octave
/// once, by the Octave Day's I Vespers, not also Day VII (XIII.16). 5 July
/// under Corpus Christi's octave (2024, 2027), and under a Sunday's I Vespers:
/// 2025 ordo 5 July, "Comm. Oct. ('Peter the Apostle' 558; Col. 560)"; 2026
/// ordo 7 Nov., "Comm. Oct. ('O ye Angels' 638; Col. 640)"; 2021 ordo 21 Aug.,
/// "Comm. Oct. ('O most prudent Virgin')".
#[test]
fn eve_of_an_impeded_octave_day_commemorates_the_octave_once() {
    for (y, m, d, octave_day) in [
        (2024, 7, 5, "ss-peter-paul-octave-day"),
        (2027, 7, 5, "ss-peter-paul-octave-day"),
        (2025, 7, 5, "ss-peter-paul-octave-day"),
        (2026, 11, 7, "all-saints-octave-day"),
        (2021, 8, 21, "assumption-bvm-octave-day"),
    ] {
        let (days, _) = year(y);
        let day = &days[Date::new(y, m, d).ordinal() as usize - 1];
        let ids: Vec<_> = day.vespers.commemorations.iter().map(|c| c.id.as_str()).collect();
        assert!(ids.contains(&octave_day), "{}: {ids:?}", day.date);
        assert!(!ids.contains(&format!("{octave_day}-7").as_str()), "{}: {ids:?}", day.date);
    }
    // The impeded Octave Day itself is commemorated at Lauds of 6 July.
    let (days, _) = year(2027);
    let sixth = &days[Date::new(2027, 7, 6).ordinal() as usize - 1];
    assert!(sixth.commemorations.iter().any(|c| c.id == "ss-peter-paul-octave-day"));
    // ...and at its II Vespers: 2026 ordo 8 Nov., "Comm. Oct ('O how glorious'
    // 641; Col. 640)"; 2025 ordo 6 July and 2024 ordo 6 July, "Comm. Oct. ...
    // & Peter &c. ('Peter the Apostle' 558; Col. 560)". The 2021 ordo's 6 July
    // (Cyril only) is the older reading.
    for (y, m, d, octave_day) in
        [(2027, 7, 6, "ss-peter-paul-octave-day"), (2025, 7, 6, "ss-peter-paul-octave-day"), (2026, 11, 8, "all-saints-octave-day")]
    {
        let (days, _) = year(y);
        let day = &days[Date::new(y, m, d).ordinal() as usize - 1];
        assert!(day.vespers.commemorations.iter().any(|c| c.id == octave_day), "{}", day.date);
    }
}

/// The final rubric for December 8 in the Breviary Supplemental transfers
/// the feast off Advent II, gives it I Vespers with Sunday commemorated,
/// and leaves its octave day fixed. Its formal class is still #643.
#[test]
fn conception_on_advent_ii_sunday_is_transferred_to_monday() {
    for y in [2019, 2024, 2030] {
        let (days, _) = year(y);
        let sunday = &days[Date::new(y, 12, 8).ordinal() as usize - 1];
        let monday = &days[Date::new(y, 12, 9).ordinal() as usize - 1];
        assert!(!sunday.celebration_is("conception-bvm"), "{y}");
        assert!(monday.celebration_is("conception-bvm"), "{y}");
        assert_eq!(sunday.vespers.feast().map(|f| f.id.as_str()), Some("conception-bvm"), "{y}");
        assert!(sunday.vespers.commemorations.iter().any(|c| c.id == "advent-sunday-2"), "{y}");
        for date in [14, 15] {
            let day = &days[Date::new(y, 12, date).ordinal() as usize - 1];
            assert!(day.vespers.commemorations.iter().any(|c| c.id == "conception-bvm-octave-day"), "{y} Dec {date}");
        }
    }
}

const JOSEPH_OCTAVE: &str = "solemnity-st-joseph-octave-day";

fn commemoration_owners(hour: &liturgy::OfficeHour) -> Vec<&str> {
    hour.sections
        .iter()
        .flat_map(|s| &s.elements)
        .filter(|e| e.slot_ref == "commemoration-antiphon")
        .map(|e| e.commemoration_owner_id.as_str())
        .collect()
}

/// #864: GR III.1(b), VII.1,6–7. The 2023 ordo pp. 62–63 and 2025 p. 62
/// agree on the Simple office. Follow 2025's "No Comm. HC" at II Vespers.
#[test]
fn st_joseph_simple_octave_day_on_a_free_wednesday() {
    for (y, d) in [(2023, 10), (2025, 14), (2028, 10)] {
        let (days, m) = year(y);
        let date = Date::new(y, 5, d);
        assert_eq!(date, m.easter.add_days(24));
        let day = &days[date.ordinal() as usize - 1];
        let eve = &days[date.ordinal() as usize - 2];
        let memorial = if d == 14 { "comm-05-14-st-boniface-of-tarsus-martyr" } else { "comm-05-10-ss-gordian-and-epimachus-martyrs" };
        assert!(day.celebration_is(JOSEPH_OCTAVE), "{date}");
        assert_eq!(day.celebration.as_ref().unwrap().rank, calendar::Rank::Simple);
        let compose = |civil: &Day, name: &str| {
            let hour = engine().compose_hour(name, civil, &m, PrayerForm::Private).unwrap();
            for e in hour.sections.iter().flat_map(|s| &s.elements) {
                assert_ne!(e.kind, ElementType::Preces, "{} {name}", civil.date);
                assert!(
                    !e.source_ref.starts_with("ordinary/shared/suffrage-") && !e.source_ref.starts_with("ordinary/shared/cross-"),
                    "{} {name}",
                    civil.date
                );
            }
            hour
        };
        let matins = compose(day, "matins");
        for kind in [ElementType::Lesson, ElementType::Responsory] {
            let texts: Vec<_> = matins.sections.iter().flat_map(|s| &s.elements).filter(|e| e.kind == kind).collect();
            assert_eq!(texts.len(), 3, "{date} {kind:?}");
            assert!(texts.iter().all(|e| e.source_ref.starts_with("proper/solemnity-st-joseph-octave-day/") && !e.text.is_empty()));
        }
        assert!(principal(&matins, "responsory-iii").text.contains("Glory be to the Father"));
        assert_eq!(principal(&matins, "hymn").source_ref, "proper/solemnity-st-joseph/hymn-matins");
        let second = matins.sections.iter().find(|s| s.label == "Second Nocturn").unwrap();
        let chapter = second.elements.iter().find(|e| e.kind == ElementType::Chapter).unwrap();
        assert_eq!(chapter.source_ref, "proper/solemnity-st-joseph/chapter-sext");
        let versicle = second.elements.iter().find(|e| e.kind == ElementType::Versicle).unwrap();
        assert_eq!(versicle.source_ref, "proper/solemnity-st-joseph/versicle-sext");
        assert_eq!(versicle.text.matches(", alleluia.").count(), 2);

        let lauds = compose(day, "lauds");
        let mut elements = lauds.sections.iter().flat_map(|s| &s.elements);
        assert_eq!(first_four_psalms(elements.clone()), ["psalms/067", "psalms/051", "psalms/064", "psalms/065"]);
        assert!(elements.clone().any(|e| e.source_ref == "canticles/judith-16"));
        assert!(elements.any(|e| e.source_ref == "proper/solemnity-st-joseph/benedictus-antiphon"));
        assert_eq!(principal(&lauds, "chapter").source_ref, "proper/solemnity-st-joseph/chapter-lauds");
        assert_eq!(principal(&lauds, "collect").source_ref, "proper/solemnity-st-joseph/collect");
        assert_eq!(commemoration_owners(&lauds), [memorial]);
        for (name, n) in [("prime", 1), ("terce", 2), ("sext", 3), ("none", 5)] {
            let hour = compose(day, name);
            let antiphon = format!("proper/solemnity-st-joseph/psalm-antiphon-{n}");
            assert!(hour.sections.iter().flat_map(|s| &s.elements).any(|e| e.source_ref == antiphon), "{date} {name}");
        }
        let tuesday = compose(eve, "vespers");
        let mut elements = tuesday.sections.iter().flat_map(|s| &s.elements);
        assert_eq!(first_four_psalms(elements.clone()), TUESDAY_VESPERS);
        assert!(elements.any(|e| e.source_ref == "proper/solemnity-st-joseph/magnificat-antiphon-first"));
        if d == 14 {
            assert!(eve.vespers.psalmody_from_preceding());
            assert_eq!(eve.vespers.feast().unwrap().id, JOSEPH_OCTAVE);
            assert_eq!(principal(&tuesday, "chapter").source_ref, "proper/solemnity-st-joseph/chapter-vespers");
            assert_eq!(commemoration_owners(&tuesday), [memorial]);
        } else {
            assert_eq!(eve.vespers.owner(), crate::VespersOwner::IIOfPreceding);
            assert_eq!(eve.vespers.feast().unwrap().id, "st-gregory-nazianzen");
            assert_eq!(commemoration_owners(&tuesday), [JOSEPH_OCTAVE, memorial]);
        }
        let wednesday = compose(day, "vespers");
        assert_eq!(day.vespers.owner(), crate::VespersOwner::IIOfPreceding);
        assert_eq!(day.vespers.feast().unwrap().id, JOSEPH_OCTAVE);
        assert!(commemoration_owners(&wednesday).is_empty());
        let mut elements = wednesday.sections.iter().flat_map(|s| &s.elements);
        assert_eq!(first_four_psalms(elements.clone()), ["psalms/135", "psalms/136", "psalms/137", "psalms/138"]);
        assert!(elements.any(|e| e.source_ref == "proper/solemnity-st-joseph/magnificat-antiphon"));
        assert_eq!(principal(&wednesday, "chapter").source_ref, "proper/solemnity-st-joseph/chapter-vespers");
        assert_eq!(principal(&wednesday, "collect").source_ref, "proper/solemnity-st-joseph/collect");
        compose(day, "compline");
    }
}

/// #864, #1117: XIV.14(l), (n) and the 2021 ordo May 25–26 name Joseph
/// before Eleutherius. St John likewise commemorates Joseph (2026 p. 60).
#[test]
fn simple_octave_day_precedes_the_memorial_when_both_are_commemorated() {
    for (y, d, winner) in [(2021, 26, "st-augustine-canterbury"), (2026, 6, "st-john-latin-gate"), (2027, 26, "st-augustine-canterbury")] {
        let (days, moveable) = year(y);
        let mut owners = vec![JOSEPH_OCTAVE];
        if d == 26 {
            owners.push("comm-extra-05-26-st-eleutherius-pope-and-martyr");
        }
        assert!(days[Date::new(y, 5, d).ordinal() as usize - 1].celebration_is(winner));
        let eve = &days[Date::new(y, 5, d).ordinal() as usize - 2];
        assert_eq!(eve.vespers.owner(), crate::VespersOwner::IOfFollowing);
        assert_eq!(eve.vespers.feast().unwrap().id, winner);
        for (day, hour, slot) in [(d - 1, "vespers", "magnificat-antiphon-first"), (d, "lauds", "benedictus-antiphon")] {
            let date = Date::new(y, 5, day);
            let office = engine().compose_hour(hour, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
            assert_eq!(commemoration_owners(&office), owners, "{date} {hour}");
            let joseph = office.sections.iter().flat_map(|s| &s.elements).filter(|e| e.commemoration_owner_id == JOSEPH_OCTAVE);
            for key in [slot, "collect"] {
                let source = format!("proper/solemnity-st-joseph/{key}");
                assert!(joseph.clone().any(|e| e.source_ref == source), "{date} {hour} {key}");
            }
        }
    }
}

/// #638 (needs ruling): an Advent Ember Day takes the office from a Common
/// Octave Day, which is commemorated (rubrics p. 59, "Common Octaves": the
/// Octave Day yields to "an Ember Day", naming the Conception's octave; Table
/// of Occurrence, p. 60, 4). On its eve Day VII keeps II Vespers, with
/// no second commemoration of the same office (XIII.16, p. 22).
/// The 2021 ordo instead keeps the Octave of the
/// Conception on Ember Wednesday 15 December. Day VII on Ember Wednesday yields
/// to the feria (2022 ordo 14 December, as the Table's "Day in Common Octave").
#[test]
fn advent_ember_wednesday_takes_the_office_from_the_conception_octave() {
    for y in [2021, 2027, 2032] {
        let (days, _) = year(y);
        let eve = &days[Date::new(y, 12, 14).ordinal() as usize - 1];
        let ember = &days[Date::new(y, 12, 15).ordinal() as usize - 1];
        assert_eq!(ember.celebration.as_deref().map(|c| c.id.as_str()), Some("advent-ember-wednesday"), "{y}");
        assert!(ember.commemorations.iter().any(|c| c.id == "conception-bvm-octave-day"), "{y}");
        assert_eq!(eve.vespers.feast().map(|f| f.id.as_str()), Some("conception-bvm-octave-day-7"), "{y}");
        assert!(!eve.vespers.commemorations.iter().any(|c| c.id == "conception-bvm-octave-day"), "{y}");
        let vespers = engine().compose_hour("vespers", eve, &MoveableDates::compute(y), PrayerForm::Private).unwrap();
        let collects =
            vespers.sections.iter().flat_map(|s| &s.elements).filter(|e| e.text.contains("devout solemnity of her Conception")).count();
        assert_eq!(collects, 1, "{y}");
    }
    for y in [2022, 2033] {
        let (days, _) = year(y);
        let ember = &days[Date::new(y, 12, 14).ordinal() as usize - 1];
        assert_eq!(ember.celebration.as_deref().map(|c| c.id.as_str()), Some("advent-ember-wednesday"), "{y}");
        let octave = &days[Date::new(y, 12, 15).ordinal() as usize - 1];
        assert_eq!(octave.celebration.as_deref().map(|c| c.id.as_str()), Some("conception-bvm-octave-day"), "{y}");
    }
}

/// General Rubrics I.4, XXIV.8 and Fr Jason's ruling #749. The 2026 ordo
/// gives Laetare Sd1 (p. 48), Easter and Whit Wed–Sat Sd or Sd1, their
/// Mondays and Tuesdays D1, and Low Sunday Gd (pp. 54–56, 68–69).
#[test]
fn antiphons_follow_the_rite_of_the_office_that_owns_the_hour() {
    let (days, moveable) = year(2026);
    let check = |date: Date, name: &str, announced: bool| {
        let day = &days[date.ordinal() as usize - 1];
        let hour = engine().compose_hour(name, day, &moveable, PrayerForm::Private).unwrap();
        let antiphons: Vec<_> = hour
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .filter(|e| {
                e.slot_ref.starts_with("psalm-antiphon-") || matches!(e.slot_ref.as_str(), "benedictus-antiphon" | "magnificat-antiphon")
            })
            .collect();
        let (pairs, rest) = antiphons.as_chunks::<2>();
        assert!(!pairs.is_empty() && rest.is_empty(), "{date} {name}");
        for [before, after] in pairs {
            assert_eq!(before.announce, announced, "{date} {name} {}", before.slot_ref);
            assert!(!after.announce, "{date} {name} {}", after.slot_ref);
            assert_eq!(after.display_text(), before.text, "{date} {name} {}", after.slot_ref);
        }
    };

    // Ordinary Sunday, Septuagesima through Palm Sunday, and Advent I–IV.
    for week in -1..=8 {
        check(moveable.septuagesima.add_days(7 * week), "lauds", true);
    }
    for date in [moveable.advent1, moveable.advent2, moveable.advent3, Date::new(2026, 12, 20)] {
        check(date, "lauds", true);
    }
    check(Date::new(2026, 3, 22), "vespers", true);
    check(Date::new(2026, 12, 20), "vespers", false); // I Vespers of St Thomas.

    for sunday in [moveable.easter, moveable.pentecost] {
        for offset in 0..=7 {
            let date = sunday.add_days(offset);
            let day = &days[date.ordinal() as usize - 1];
            assert_eq!(day.celebration.as_ref().unwrap().rank, calendar::Rank::Double1stClass, "{date}");
            for name in ["matins", "lauds"] {
                check(date, name, (3..=6).contains(&offset));
            }
            // Saturday evening already belongs to Low Sunday or Trinity.
            if offset < 7 {
                check(date, "vespers", (3..=5).contains(&offset));
            }
        }
    }
}

/// Monastic Diurnal p. 172: the Great Antiphons are said entire before and
/// after Magnificat, even when the psalms have only their antiphons' openings.
#[test]
fn great_antiphons_are_doubled_independently_of_the_psalms() {
    let (days, moveable) = year(2026);
    for d in [17, 18, 19, 22, 23] {
        let date = Date::new(2026, 12, d);
        let day = &days[date.ordinal() as usize - 1];
        let key = format!("seasonal/advent/magnificat-antiphon-december-{d}");
        if d == 17 || d == 18 {
            assert!(engine().texts.get(&key).starts_with(if d == 17 { "O Wisdom," } else { "O Adonai," }));
        }
        if d == 19 {
            assert_eq!(day.vespers.first_vespers_of(), Some("IV Sunday of Advent"));
            assert!(engine().texts.get(&key).starts_with("O Root of Jesse,"));
        }
        for form in [PrayerForm::Private, PrayerForm::Deacon, PrayerForm::Priest] {
            let hour = engine().compose_hour("vespers", day, &moveable, form).unwrap();
            let elements: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).collect();
            let mag = elements.iter().position(|e| e.source_ref == "canticles/magnificat").unwrap();
            let antiphons: Vec<_> = elements.iter().enumerate().filter(|(_, e)| e.slot_ref == "magnificat-antiphon").collect();
            assert_eq!(antiphons.len(), 2, "{date} {form:?}");
            assert!(antiphons[0].0 < mag && mag < antiphons[1].0, "{date} {form:?}");
            for (_, ant) in antiphons {
                assert_eq!(ant.source_ref, key, "{date} {form:?}");
                assert!(!ant.announce, "{date} {form:?}");
                assert_eq!(ant.display_text(), engine().texts.get(&key), "{date} {form:?}");
            }

            let openings: Vec<_> =
                elements.windows(2).filter(|w| w[0].kind == ElementType::Antiphon && w[1].kind == ElementType::Psalm).collect();
            assert!(!openings.is_empty(), "{date} {form:?}");
            for pair in openings {
                assert!(pair[0].announce, "{date} {form:?}");
                assert_ne!(pair[0].display_text(), pair[0].text, "{date} {form:?}");
            }
            let trace = hour.decisions.iter().find(|d| d.rule == "antiphon:doubling").unwrap();
            assert_eq!(trace.outcome, "mixed", "{date} {form:?}");
            let detail = trace.detail.as_deref().unwrap();
            assert!(detail.contains("Psalm antiphons announced") && detail.contains("Great O antiphon doubled"));
        }
    }
}

/// Monastic Diurnal p. 172: on a feast the Great Antiphon is said once,
/// in the commemoration of Advent after the feast's collect.
#[test]
fn st_thomas_vespers_keep_the_great_antiphon_in_the_commemoration() {
    let (days, moveable) = year(2026);
    for d in [20, 21] {
        let date = Date::new(2026, 12, d);
        let day = &days[date.ordinal() as usize - 1];
        let key = format!("seasonal/advent/magnificat-antiphon-december-{d}");
        for form in [PrayerForm::Private, PrayerForm::Deacon, PrayerForm::Priest] {
            let hour = engine().compose_hour("vespers", day, &moveable, form).unwrap();
            let elements: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).collect();
            let collect = elements.iter().position(|e| e.source_ref == "proper/st-thomas-apostle/collect").unwrap();
            let great: Vec<_> = elements.iter().enumerate().filter(|(_, e)| e.source_ref == key).collect();
            assert_eq!(great.len(), 1, "{date} {form:?}");
            let (index, ant) = great[0];
            assert!(index > collect && ant.is_commemoration && !ant.announce, "{date} {form:?}");
            assert_eq!(ant.slot_ref, "commemoration-antiphon", "{date} {form:?}");
            assert_eq!(ant.display_text(), engine().texts.get(&key), "{date} {form:?}");
        }
    }
}

#[test]
fn final_antiphons_turn_at_the_diurnals_hours() {
    // Diurnal pp. 153-155; 2026 ordo pp. 18, 22, 53, 69 (#649). Each Final
    // Antiphon begins and ends at a named hour, so the civil day of every
    // boundary says two antiphons.
    use crate::seasonal::marian_antiphon;
    for y in 2026..=2053 {
        let m = MoveableDates::compute(y);
        let at = |date: Date| ["lauds", "vespers", "compline"].map(|h| marian_antiphon(date, h, &m));
        let advent_eve = m.advent1.add_days(-1);
        assert_eq!(at(advent_eve), ["salve-regina", "alma-redemptoris-advent", "alma-redemptoris-advent"], "{y}");
        assert_eq!(
            at(Date::new(y, 12, 24)),
            ["alma-redemptoris-advent", "alma-redemptoris-christmas", "alma-redemptoris-christmas"],
            "{y}"
        );
        assert_eq!(at(Date::new(y, 2, 2)), ["alma-redemptoris-christmas", "alma-redemptoris-christmas", "ave-regina-caelorum"], "{y}");
        assert_eq!(at(m.holy_wednesday)[2], "ave-regina-caelorum", "{y}");
        assert_eq!(at(m.holy_saturday)[2], "regina-caeli", "{y}");
        assert_eq!(at(m.pentecost.add_days(6)), ["regina-caeli", "salve-regina", "salve-regina"], "{y}");
    }
}

#[test]
fn final_antiphons_are_said_kneeling_except_on_sundays_and_in_paschaltide() {
    // General Rubrics XXXIX.3 (diurnal-rubrics.pdf p. 53); Diurnal p. xxxii;
    // 2026 ordo, Office Notes: kneeling, except on Sundays from Saturday
    // Vespers and throughout Paschaltide.
    use crate::seasonal::marian_antiphon_said_kneeling;
    use calendar::Weekday;
    for y in 2026..=2053 {
        let m = MoveableDates::compute(y);
        let at = |date: Date| ["matins", "lauds", "vespers", "compline"].map(|h| marian_antiphon_said_kneeling(date, h, &m));
        let advent_eve = m.advent1.add_days(-1);
        assert_eq!(advent_eve.weekday(), Weekday::Saturday);
        assert_eq!(at(advent_eve), [true, true, false, false], "{y}");
        assert_eq!(at(m.advent1), [false; 4], "{y}");
        assert_eq!(at(m.advent1.add_days(1)), [true; 4], "{y}");
        assert_eq!(at(m.holy_wednesday), [true; 4], "{y}");
        assert!(!at(m.holy_saturday)[3], "{y}");
        assert_eq!(at(m.easter.add_days(3)), [false; 4], "{y}");
        assert_eq!(at(m.pentecost.add_days(5)), [false; 4], "{y}");
        assert_eq!(at(m.pentecost.add_days(6)), [false; 4], "{y}");
        assert_eq!(at(m.pentecost.add_days(8)), [true; 4], "{y}");
    }
}

#[test]
fn the_kneeling_rubric_heads_the_final_antiphon_where_it_is_knelt() {
    // The rule above, as composed: before the antiphon at Matins, Lauds, Vespers and
    // Compline on the days it is knelt, and in each prayer form's words.
    let (days, m) = year(2026);
    const CHOIR: &str = "shared/formulas/marian-kneeling-rubric";
    const ALONE: &str = "shared/leader/marian-kneeling-private";
    for (date, knelt) in
        [("2026-11-23", [true; 4]), ("2026-11-28", [true, true, false, false]), ("2026-11-29", [false; 4]), ("2026-04-21", [false; 4])]
    {
        let d = &days[Date::parse(date).unwrap().ordinal() as usize - 1];
        for (hour, knelt) in ["matins", "lauds", "vespers", "compline"].into_iter().zip(knelt) {
            for form in PrayerForm::ALL {
                let h = engine().compose_hour(hour, d, &m, form).unwrap();
                let section = h.sections.iter().find(|s| s.elements.iter().any(|e| e.slot_ref == "marian-antiphon")).unwrap();
                let refs: Vec<_> = section.elements.iter().map(|e| e.source_ref.as_str()).collect();
                let rubric = if form == PrayerForm::Private { ALONE } else { CHOIR };
                assert_eq!(refs.first() == Some(&rubric), knelt, "{date} {hour} {form:?}");
                assert!(!refs.contains(&if form == PrayerForm::Private { CHOIR } else { ALONE }), "{date} {hour} {form:?}");
            }
        }
    }
}

/// Maintainer's direction, 2026-10-11: the app shows each Hour fully
/// assembled, so the Diurnal's Triduum rubrics that only say what is omitted
/// or where the next part is (pp. 311, 314-316, 360-362) are left to the
/// printed diurnal. Those that ask something the page cannot do for the
/// reader stay: kneeling and the secret Our Father (p. 313), the Collect
/// without Let us pray (p. 313), and the noise at Lauds (p. 313).
///
/// Maintainer's direction, 2026-10-11: the p. 313 kneeling rubric is split
/// into three short excerpts, each where it applies (All kneel → antiphon →
/// secret Our Father → Psalm 51), with "Our Father" in black as words said.
/// The Hours end with the Collect ("Thus are ended all the Hours during this
/// Triduum"), so the Prayers After the Office are not said.
#[test]
fn triduum_hours_keep_action_rubrics_without_omission_notes() {
    const KNEEL: &str = "shared/formulas/triduum-kneel-rubric";
    const SECRET: &str = "shared/formulas/triduum-secret-our-father-rubric";
    const PSALM_51: &str = "shared/formulas/triduum-psalm-51-rubric";
    const COLLECT: &str = "shared/formulas/triduum-collect-rubric";
    const NOISE: &str = "shared/formulas/triduum-lauds-noise-rubric";
    const OMISSION: [&str; 7] =
        ["not said", "not read", "said at once", "begun at once", "Henceforth", "without musical note", "Thus are ended"];
    for y in [2026, 2027, 2035, 2053] {
        let (days, moveable) = year(y);
        let m = &moveable;
        for date in [m.holy_thursday, m.good_friday, m.holy_saturday, m.easter] {
            for hour in ["lauds", "prime", "terce", "sext", "none", "vespers", "compline"] {
                for form in [PrayerForm::Private, PrayerForm::Deacon, PrayerForm::Priest] {
                    let composed = engine().compose_hour(hour, &days[date.ordinal() as usize - 1], m, form).unwrap();
                    let elements: Vec<_> = composed.sections.iter().flat_map(|s| &s.elements).collect();
                    let context = format!("{date} {hour} {form:?}");
                    let rubrics: Vec<_> = elements.iter().filter(|e| e.kind == ElementType::Rubric).collect();
                    for rubric in &rubrics {
                        assert!(!OMISSION.iter().any(|p| rubric.text.contains(p)), "{context}: {}", rubric.source_ref);
                    }
                    let actions: Vec<_> = rubrics
                        .iter()
                        .map(|e| e.source_ref.as_str())
                        .filter(|r| [KNEEL, SECRET, PSALM_51, COLLECT, NOISE].contains(r))
                        .collect();
                    let triduum = [m.holy_thursday, m.good_friday].contains(&date)
                        || (date == m.holy_saturday && !["vespers", "compline"].contains(&hour));
                    let want: &[&str] = match hour {
                        "lauds" if triduum => &[KNEEL, SECRET, PSALM_51, COLLECT, NOISE],
                        _ if triduum => &[KNEEL, SECRET, PSALM_51, COLLECT],
                        _ => &[],
                    };
                    assert_eq!(actions, want, "{context}");
                    let after_office = composed.sections.iter().any(|s| s.label == "Prayers After the Office")
                        || elements.iter().any(|e| e.source_ref == "ordinary/session/sacrosanctae");
                    if triduum {
                        let i = elements.iter().position(|e| e.source_ref == KNEEL).unwrap();
                        let antiphon = &elements[i + 1];
                        assert!(antiphon.kind == ElementType::Antiphon && antiphon.text.starts_with("Christ"), "{context}");
                        let refs: Vec<_> = elements[i + 2..i + 6].iter().map(|e| e.source_ref.as_str()).collect();
                        assert_eq!(refs, [SECRET, "ordinary/shared/our-father", PSALM_51, "psalms/051"], "{context}");
                        let said: Vec<_> = elements[i + 2].rubric_spans.iter().filter(|s| s.prayed).map(|s| s.text.as_str()).collect();
                        assert_eq!(said, ["Our Father"], "{context}");
                        assert!(elements[i + 4].rubric_spans.iter().all(|s| !s.prayed), "{context}: Psalm 51 is a label");
                        assert!(!after_office, "{context}: the Hour ends with the Collect");
                    } else if hour == "lauds" && date == m.easter {
                        assert!(after_office, "{context}");
                    }
                    if hour == "compline" && date == m.holy_saturday {
                        // The Hymn, Chapter and Versicle are not said (p. 361).
                        assert!(!elements.iter().any(|e| e.kind == ElementType::Hymn || e.slot_ref == "chapter"), "{context}");
                    }
                }
            }
        }
    }
}

/// #642 (needs ruling): the ordos commemorate an Ember day of Advent or Lent at
/// I Vespers of the following feast and II Vespers of a feast kept on it, as
/// they do the season's other ferias (XIV.8), though XIV.9 commemorates Ember
/// days "only at Lauds". At Vespers an Advent Ember day is a feria of its
/// week: the weekday's antiphon (or the day's O antiphon) and the III Sunday's
/// collect (Diurnal p. 177). Ember Saturday, whose evening is the Sunday's, is
/// pinned in the concurrence unit tests.
#[test]
fn vespers_of_a_feast_commemorate_the_advent_or_lenten_ember_day() {
    for (date, ember, antiphon) in [
        // 2022 ordo: "Comm. Fer. ('Behold the handmaid of the Lord')".
        ("2022-12-14", "advent-ember-wednesday", "Behold the handmaid"),
        ("2033-12-14", "advent-ember-wednesday", "Behold the handmaid"),
        // 2017 and 2019 ordos, I Vespers of St Thomas: "Comm. ... ('O Key of David')".
        ("2017-12-20", "advent-ember-wednesday", "O Key of David"),
        ("2019-12-20", "advent-ember-friday", "O Key of David"),
        // 2025 ordo, I Vespers of the Expectation: "Comm. Fer. 'O Wisdom' 172; Col. 170".
        ("2025-12-17", "advent-ember-wednesday", "O Wisdom"),
        // 2022 ordo, I Vespers of St Joseph: "Comm. Fer. ('He that made thee whole')".
        ("2022-03-18", "lent-ember-friday", "He that made me whole"),
        // 2018 ordo, II Vespers of St Thomas: "Comm. Fer. ('O Day-spring')".
        ("2018-12-21", "advent-ember-friday", "O Day-spring"),
        // 2025 ordo, II Vespers of St Gregory: "Comm Fer. ('For as Jonas' & Col. 253)".
        ("2025-03-12", "lent-ember-wednesday", "For as Jonas"),
    ] {
        let date = Date::parse(date).unwrap();
        let (days, moveable) = year(date.year());
        let day = &days[date.ordinal() as usize - 1];
        assert!(day.vespers.commemorations.iter().any(|c| c.id == ember), "{date}");
        let hour = engine().compose_hour("vespers", day, &moveable, PrayerForm::Private).unwrap();
        let owned: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).filter(|e| e.commemoration_owner_id == ember).collect();
        assert!(owned.iter().any(|e| e.kind == ElementType::Antiphon && e.text.starts_with(antiphon)), "{date}: {owned:?}");
        let collect = owned.iter().find(|e| e.kind == ElementType::Collect).unwrap();
        let want = match ember {
            "lent-ember-wednesday" => "proper/lent-ember-wednesday/collect-vespers",
            "lent-ember-friday" => "proper/lent-ember-friday/collect-vespers",
            _ => "proper/advent-sunday-3/collect",
        };
        assert_eq!(collect.source_ref, want, "{date}");
    }
}

/// Office of Saint Mary on Saturday (Diurnal pp. 68*–71*): its I Vespers has
/// its own versicle, with alleluia in Paschaltide (pp. 68*, 71*), not the
/// Common's "Vouchsafe" (p. 64*), and in Paschaltide the Short R. takes its
/// Paschal form (p. 66*); from the Saturday after the Octave of Epiphany to
/// the Saturday before the Purification its collect is "O God, who by the
/// fruitful virginity" at every Hour (p. 70*), and the Hours take the
/// Circumcision's antiphons (pp. 70*–71*), otherwise the Common's (#652).
#[test]
fn saturday_office_of_our_lady_vespers_versicle_and_christmastide_collect() {
    let hour = |date: &str, name: &str| {
        let date = Date::parse(date).unwrap();
        let (days, moveable) = year(date.year());
        engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap()
    };
    for (date, versicle) in [
        ("2026-10-09", "V. Full of grace are thy lips.\nR. Because God hath blessed thee for ever."),
        ("2027-01-22", "V. Full of grace are thy lips.\nR. Because God hath blessed thee for ever."),
        ("2027-05-14", "V. Full of grace are thy lips, alleluia.\nR. Because God hath blessed thee for ever, alleluia."),
        ("2028-05-12", "V. Full of grace are thy lips, alleluia.\nR. Because God hath blessed thee for ever, alleluia."),
    ] {
        let vespers = hour(date, "vespers");
        assert_eq!(principal(&vespers, "versicle").text, versicle, "{date}");
        // The Short R. as on Feasts B.V.M. (pp. 64*, 68*), Paschal in
        // Paschaltide (pp. 66*, 71*).
        let paschal = versicle.contains("alleluia");
        let responsory = &principal(&vespers, "short-responsory").text;
        assert_eq!(responsory.contains("Alleluia, alleluia."), paschal, "{date}");
    }
    const FRUITFUL: &str = "O God, who by the fruitful virginity of blessed Mary";
    for (date, name) in [
        ("2027-01-22", "vespers"),
        ("2027-01-16", "lauds"),
        ("2027-01-23", "lauds"),
        ("2027-01-23", "terce"),
        ("2027-01-30", "none"),
        ("2028-01-29", "sext"),
    ] {
        assert!(principal(&hour(date, name), "collect").text.starts_with(FRUITFUL), "{date} {name}");
    }
    // The Saturday after the Purification is the Office throughout the Year.
    assert!(principal(&hour("2027-02-06", "lauds"), "collect").text.starts_with("Grant, we beseech thee, O Lord God"));
    // At the Hours, II After Christmas, the Circumcision's Lauds antiphons
    // (pp. 70*–71*); afterwards the Common's (p. 67*).
    let antiphon = |date: &str, name: &str| {
        let hour = hour(date, name);
        hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Antiphon && !e.is_commemoration).unwrap().text
    };
    for date in ["2026-01-31", "2027-01-16", "2028-01-29", "2030-01-19"] {
        for (name, incipit) in
            [("prime", "O wondrous interchange!"), ("terce", "When thou wast born"), ("sext", "In the bush"), ("none", "Lo, Mary")]
        {
            assert!(antiphon(date, name).starts_with(incipit), "{date} {name}");
        }
    }
    // Throughout the Year the Hours take the Common's, Prime too, though
    // Lauds has the Saturday psalter's (pp. 69*, 65*, 67*); in Paschaltide
    // with one Alleluia (p. 6*, §3; ", alleluia." as #645).
    for (date, paschal) in [("2027-02-06", false), ("2026-10-10", false), ("2027-05-15", true), ("2030-06-01", true)] {
        for (name, incipit) in
            [("prime", "While the King"), ("terce", "His left hand"), ("sext", "I am black"), ("none", "Thou art beautiful")]
        {
            let text = antiphon(date, name);
            assert!(text.starts_with(incipit), "{date} {name}");
            assert_eq!(text.ends_with(", alleluia."), paschal, "{date} {name}: {text}");
        }
    }
}

#[test]
fn compline_opening_and_confession_follow_who_leads() {
    // Diurnal pp. 7–8, 146–148 (#691, #693): a deacon may bless, so he is asked
    // "Sir, ask a blessing"; only a priest absolves, so only he takes the choir
    // Confiteor. Said alone, the opening is "Lord, grant a blessing".
    let (days, moveable) = year(2027);
    let day = &days[Date::new(2027, 10, 19).ordinal() as usize - 1];
    for (form, opening, choir_confession) in [
        (PrayerForm::Private, "ordinary/compline/opening-versicle", false),
        (PrayerForm::Deacon, "shared/leader/compline-opening-choir", false),
        (PrayerForm::Priest, "shared/leader/compline-opening-choir", true),
    ] {
        let compline = engine().compose_hour("compline", day, &moveable, form).unwrap();
        let refs: Vec<_> = compline.sections.iter().flat_map(|s| &s.elements).map(|e| e.source_ref.as_str()).collect();
        assert_eq!(refs[0], opening, "{form:?}");
        let recorded = compline.decisions.iter().find(|d| d.rule == "prayer-form:opening").expect("opening decision");
        assert_eq!(recorded.outcome, if form == PrayerForm::Private { "private" } else { "choir" }, "{form:?}");
        let prime = engine().compose_hour("prime", day, &moveable, form).unwrap();
        for (name, hour) in [("compline", &compline), ("prime", &prime)] {
            let choir = hour.sections.iter().flat_map(|s| &s.elements).any(|e| e.source_ref == "shared/leader/confiteor-absolution-priest");
            assert_eq!(choir, choir_confession, "{name} {form:?}");
        }
    }
    // The Triduum and All Souls have no opening blessing in any form
    // (Diurnal pp. 316, 643).
    for date in [Date::new(2027, 4, 29), Date::new(2026, 11, 1)] {
        let (days, moveable) = year(date.year());
        let day = &days[date.ordinal() as usize - 1];
        for form in PrayerForm::ALL {
            let hour = engine().compose_hour("compline", day, &moveable, form).unwrap();
            assert!(hour.sections.iter().flat_map(|s| &s.elements).all(|e| e.leader_slot != "opening"), "{date} {form:?}");
        }
    }
}

/// General Rubrics VII.3: where two octaves overlap, "the Office of the worthier Octave is
/// said, with Commemoration of the other Octave", so the day is within the octave whose office
/// it says, or else the worthier. 2021 ordo: 24 June is Thursday within the Octave of Pentecost
/// with the Baptist transferred; 30 June the Commemoration of St Paul with "Oct. Baptist"
/// commemorated; 4 July the Sunday within the Octave of Corpus Christi on "Day VI within the
/// Octave of Ss Peter & Paul"; Trinity Sunday, 27 June, is past Pentecost's octave (Rubrics
/// VII.2) and within the Baptist's ("Comm. ... Baptist" at II Vespers). 2018 and 2026 ordos: 1
/// July is the Octave of St John Baptist with Ss Peter & Paul's octave commemorated. A Sunday
/// within both common octaves (30 June 2041) is the Baptist's, the first begun.
#[test]
fn overlapping_octaves_follow_the_office_said() {
    let data = CalendarData::load(&TestData("../../data".into())).unwrap();
    for (y, m, d, octave) in [
        (2021, 6, 24, "pentecost"),
        (2021, 6, 27, "nativity-john-baptist"),
        (2026, 6, 7, ""),
        (2021, 6, 30, "ss-peter-paul"),
        (2021, 7, 1, "corpus-christi"),
        (2021, 7, 4, "corpus-christi"),
        (2022, 6, 26, "corpus-christi"),
        (2026, 7, 1, "nativity-john-baptist"),
        (2027, 6, 24, "pentecost"),
        (2027, 7, 4, "corpus-christi"),
        (2041, 6, 30, "nativity-john-baptist"),
    ] {
        let cal = build_calendar(y, &data).unwrap();
        let day = cal.days.iter().find(|day| day.date == Date::new(y, m, d)).unwrap();
        assert_eq!(day.within_octave_of.as_deref(), Some(octave).filter(|o| !o.is_empty()), "{}", day.date);
    }
}

/// An octave runs across the new year (#833): 1 January is the Nativity's eighth day, "THE
/// CIRCUMCISION … (Octave Day of the Nativity)" in the 2026 ordo, though each civil year's
/// calendar is built on its own. The octave stops there: 2 January is outside it. The calendar's
/// following 1 January, which 31 December's Vespers read, says the same, in every weekday
/// position of the 28-year cycle.
#[test]
fn the_nativity_octave_reaches_the_first_of_january() {
    let data = CalendarData::load(&TestData("../../data".into())).unwrap();
    for y in 2026..2054 {
        let cal = build_calendar(y, &data).unwrap();
        let on = |m, d| cal.days.iter().find(|day| day.date == Date::new(y, m, d)).unwrap();
        assert_eq!(on(1, 1).within_octave_of.as_deref(), Some("christmas"), "{y}-01-01");
        assert_eq!(on(1, 2).within_octave_of, None, "{y}-01-02");
        assert_eq!(on(12, 31).within_octave_of.as_deref(), Some("christmas"), "{y}-12-31");
        assert_eq!(cal.following_jan1.within_octave_of.as_deref(), Some("christmas"), "{}-01-01", y + 1);
    }
}

/// The Sunday within the Octave of Corpus Christi commemorates the octave at II Vespers with
/// "O how sweet" (Diurnal p. 421; 2023-2026 ordos) even when the Octave of Ss Peter & Paul or of
/// St John Baptist overlaps it (2027 and 2022). The 2017-2022 ordos print "O sacred banquet" on
/// this Sunday in every year, overlapping or not; the newest ordos govern.
#[test]
fn corpus_christi_sunday_keeps_its_octave_commemoration_under_another_octave() {
    for date in [Date::new(2022, 6, 26), Date::new(2027, 7, 4)] {
        let (days, moveable) = year(date.year());
        let vespers = engine().compose_hour("vespers", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        let antiphon = vespers
            .sections
            .iter()
            .flat_map(|s| &s.elements)
            .find(|e| e.commemoration_owner_id.starts_with("corpus-christi") && e.slot_ref == "commemoration-antiphon")
            .unwrap_or_else(|| panic!("{date}: no octave commemoration"));
        assert_eq!(antiphon.source_ref, "proper/corpus-christi/commemoration-antiphon-sunday-second-vespers", "{date}");
        assert!(antiphon.text.starts_with("O how sweet"), "{date}: {}", antiphon.text);
    }
}

#[test]
fn pre_lenten_and_lenten_vespers_keep_the_psalter_antiphons() {
    // #776. From Septuagesima to Palm Sunday Vespers takes "Ants. and Psalms
    // of Sunday" (Diurnal pp. 237, 280), and Monday to Wednesday in Holy Week
    // the weekday's (pp. 282-284; 2026 ordo, "Mon. Ps. (114-21)"): the proper
    // antiphons are said "At Lauds and the Hours". The Sunday within the
    // Octave of the Ascension is said as on the Feast (2026 ordo, 24 May).
    for y in 2026..=2030 {
        let (days, moveable) = year(y);
        let antiphons = |name: &str, date: Date| {
            let day = &days[date.ordinal() as usize - 1];
            let hour = engine().compose_hour(name, day, &moveable, PrayerForm::Private).unwrap();
            let refs: Vec<String> = hour
                .sections
                .into_iter()
                .flat_map(|s| s.elements)
                .filter(|e| !e.is_commemoration && e.slot_ref.starts_with("psalm-antiphon-"))
                .map(|e| e.source_ref)
                .collect();
            (day.celebration.as_ref().map(|c| c.id.clone()).unwrap_or_default(), refs)
        };
        let mut checked = 0;
        let sundays = (0..9).map(|w| moveable.easter.add_days(-63 + 7 * w));
        for date in sundays.chain((1..=3).map(|d| moveable.easter.add_days(-7 + d))) {
            let (id, vespers) = antiphons("vespers", date);
            let (_, lauds) = antiphons("lauds", date);
            let own = format!("proper/{id}/");
            if !lauds.iter().any(|r| r.starts_with(&own)) || vespers.iter().any(|r| !r.starts_with(&own) && !r.starts_with("ordinary/")) {
                continue; // a feast holds the day or its Vespers
            }
            assert!(!vespers.is_empty(), "{date}");
            assert!(vespers.iter().all(|r| r.starts_with("ordinary/vespers/psalm-antiphon-")), "{date} {id}: {vespers:?}");
            checked += 1;
        }
        assert!(checked >= 9, "{y}: {checked}");
        let (id, vespers) = antiphons("vespers", moveable.easter.add_days(42));
        assert_eq!(id, "ascension-sunday-within-octave", "{y}");
        assert!(vespers.iter().all(|r| r.starts_with("proper/ascension")), "{y}: {vespers:?}");
    }
}

/// Diurnal p. 34* (and p. 42*): "If it be not the day of the Saint's death
/// (indicated in the Proper by the letters m.t.v.)" Iste Confessor's first
/// stanza ends "On this his feast-day, year by year receiveth / Merited
/// honours." Marked: Chrysostom (p. 466; 2026 ordo 26 January, "Hymn
/// m.t.v."), Peter Chrysologus (p. 446; 2026 ordo 1 December, "Hymn
/// (m.t.v.)") and Bede, a Confessor not a Bishop (p. 528; 2026 ordo 26 May).
/// Unmarked feasts keep "Merited this day": St Antony, and St Cyril on 28
/// January (p. 466; the bracketed 9 February entry alone is marked).
#[test]
fn confessors_marked_mtv_change_the_hymns_last_two_lines() {
    let (days, moveable) = year(2026);
    let hymn = |m: i32, d: i32| {
        let date = Date::new(2026, m, d);
        let hour = engine().compose_hour("vespers", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap()
    };
    for (m, d, key) in [
        (1, 26, "commons/confessor-bishop/hymn-vespers-mtv"),
        (12, 1, "commons/confessor-bishop/hymn-vespers-mtv"),
        (5, 26, "commons/confessor/hymn-vespers-mtv"),
    ] {
        let h = hymn(m, d);
        assert_eq!(h.label, "Iste Confessor", "{m}-{d}");
        assert!(h.text.contains("On this his feast-day, year by year receiveth\nMerited honours."), "{m}-{d}: {}", h.text);
        assert!(!h.text.contains("Merited this day"), "{m}-{d}");
        assert_eq!(h.source_ref, key, "{m}-{d}");
        // The chant sets the changed lines to the same notes.
        assert!(h.score.is_some(), "{m}-{d}: unscored");
    }
    for (m, d) in [(1, 16), (1, 27)] {
        let h = hymn(m, d);
        assert!(h.text.contains("Merited this day joyfully to enter\nHeavenly mansions."), "{m}-{d}: {}", h.text);
    }
    // "(m.t.v.) unless in any place there should be I Vespers" (Hilary,
    // p. 455): the eve is his death-day, so I Vespers keep the hymn.
    assert!(!calendar::model::HymnMtv::UnlessFirstVespers.applies(true));
    assert!(calendar::model::HymnMtv::UnlessFirstVespers.applies(false));
    assert!(calendar::model::HymnMtv::Yes.applies(true));
}

/// General Rubrics XXIV.7 and XXVII.3: in Paschaltide Alleluia ends every
/// antiphon that lacks it, and the versicles after the Hymn and of the
/// commemorations, but not the Preces, Right dear or a responsory's verses.
/// The Apparition of St Michael (8 May) takes its office from 29 September
/// (2026 ordo, "Ppr. Off. (609f)"), whose texts are written without it.
#[test]
fn paschaltide_adds_alleluia_to_antiphons_and_versicles() {
    let elements = |date: Date, name: &str| {
        let (days, moveable) = year(date.year());
        let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        hour.sections.into_iter().flat_map(|s| s.elements).collect::<Vec<_>>()
    };
    let alleluias = |s: &str| s.to_lowercase().matches("alleluia").count();
    let lauds = elements(Date::new(2026, 5, 8), "lauds");
    for e in lauds.iter().filter(|e| e.kind == ElementType::Antiphon && e.slot_ref != "marian-antiphon") {
        assert!(e.text.to_lowercase().trim_end().ends_with("alleluia."), "{}: {}", e.slot_ref, e.text);
    }
    let ant = |slot: &str| lauds.iter().find(|e| e.slot_ref == slot).unwrap().text.clone();
    assert!(ant("psalm-antiphon-1").ends_with("golden censer, alleluia."));
    // Never doubled: "Salvation to our God, alleluia."
    assert_eq!(alleluias(&ant("psalm-antiphon-2")), 1);
    let versicle = lauds.iter().find(|e| e.kind == ElementType::Versicle && e.slot_ref == "versicle").unwrap();
    assert_eq!(
        versicle.text.trim(),
        "V. An Angel stood at the altar of the temple, alleluia.\nR. Having in his hand a golden censer, alleluia."
    );
    // Commemorated at I Vespers of the next day (2027-05-07) and at Lauds.
    for (date, name) in [(Date::new(2027, 5, 7), "vespers"), (Date::new(2027, 5, 8), "lauds")] {
        let found = elements(date, name);
        let comm: Vec<_> = found.iter().filter(|e| e.is_commemoration && e.commemoration_owner_id == "apparition-st-michael").collect();
        assert!(!comm.is_empty(), "{date} {name}");
        for e in comm.iter().filter(|e| matches!(e.kind, ElementType::Antiphon | ElementType::Versicle)) {
            assert!(
                e.text.lines().filter(|l| !l.trim().is_empty()).all(|l| l.to_lowercase().contains("alleluia")),
                "{date} {name}: {}",
                e.text
            );
        }
    }
    // Not the responsory's verses, nor Our Lady's antiphon, nor out of Paschaltide.
    for e in lauds.iter().filter(|e| e.kind == ElementType::ShortResponsory) {
        assert!(!e.text.contains("censer, alleluia"), "{}", e.text);
    }
    let september = elements(Date::new(2026, 9, 29), "lauds");
    let first = september.iter().find(|e| e.slot_ref == "psalm-antiphon-1").unwrap();
    assert!(first.text.ends_with("golden censer."), "{}", first.text);
    let prime = elements(Date::new(2026, 5, 8), "prime");
    for e in prime.iter().filter(|e| e.kind == ElementType::Versicle && e.text.contains("Right dear")) {
        assert!(!e.text.to_lowercase().contains("alleluia"), "{}", e.text);
    }
}

/// General Rubrics XXIII.10: an office without a proper hymn ending takes it
/// from the first commemorated office that has one, at Lauds and the Hours
/// from Lauds' commemorations, and at Vespers and the Compline after them
/// from Vespers'. Our Lady of Walsingham commemorated on the XIX Sunday after
/// Pentecost (2023) and at I Vespers on St Callistus the evening before gives
/// Our Lady's ending (XXIII.4(c)); in Advent it is never used (the
/// Expectation, 18 December), and a saint within Our Lady's Octave keeps the
/// ordinary ending as the ordos print it (St Joachim; #635). On the Friday
/// after Passion Sunday Our Lady of Sorrows' ending is said "at Compline and
/// at the Hours through None" (Diurnal p. 505), never on Vexilla Regis, whose
/// last stanza is never changed.
#[test]
fn a_commemorated_office_lends_its_hymn_ending() {
    const VIRGIN_BORN: &str = "O Jesu, Virgin-born, to thee";
    let hymn = |y: i32, m: i32, d: i32, name: &str| {
        let (days, moveable) = year(y);
        let date = Date::new(y, m, d);
        let hour = engine().compose_hour(name, &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap()
    };
    for name in ["lauds", "prime", "terce", "sext", "none", "vespers", "compline"] {
        let h = hymn(2023, 10, 15, name);
        assert!(h.text.contains(VIRGIN_BORN), "2023-10-15 {name}: {}", h.text);
        assert!(h.source_refs.iter().any(|r| r == "seasonal/christmas/hymn-doxology"), "2023-10-15 {name}");
    }
    for name in ["vespers", "compline"] {
        assert!(hymn(2023, 10, 14, name).text.contains(VIRGIN_BORN), "2023-10-14 {name}");
    }
    for (m, d, name) in [(12, 18, "lauds"), (12, 18, "prime"), (8, 16, "lauds"), (8, 16, "terce")] {
        assert!(!hymn(2026, m, d, name).text.contains(VIRGIN_BORN), "2026-{m}-{d} {name}");
    }
    let line = "Who died to make thy servants live";
    for (m, d, name) in [(4, 2, "compline"), (4, 3, "prime"), (4, 3, "terce"), (4, 3, "none")] {
        assert!(hymn(2026, m, d, name).text.contains(line), "2026-{m}-{d} {name}");
    }
    for (m, d) in [(4, 2), (4, 3)] {
        let h = hymn(2026, m, d, "vespers");
        assert!(h.text.contains("Preserve and govern evermore") && !h.text.contains(line), "2026-{m}-{d} vespers");
    }
}

/// Friday Vespers in Paschaltide commemorate the Saturday Office of Our Lady
/// with its Paschaltide antiphon and versicle, "O Queen of heaven" and "Full
/// of grace are thy lips, alleluia" (Diurnal p. 71*), as Saturday Lauds says them.
#[test]
fn the_saturday_office_of_our_lady_is_commemorated_in_its_paschal_form() {
    for date in ["2031-05-09", "2033-05-06", "2035-05-18"] {
        let date = Date::parse(date).unwrap();
        let (days, moveable) = year(date.year());
        let hour = engine().compose_hour("vespers", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        let refs: Vec<String> = hour.sections.iter().flat_map(|s| s.elements.iter()).flat_map(|e| e.source_refs.iter().cloned()).collect();
        assert!(refs.iter().any(|r| r == "proper/saturday-office-bvm-paschal/magnificat-antiphon"), "{date}: {refs:?}");
        assert!(refs.iter().any(|r| r == "proper/saturday-office-bvm-paschal/versicle-vespers"), "{date}: {refs:?}");
        assert!(!refs.iter().any(|r| r.starts_with("proper/saturday-office-bvm/")), "{date}: {refs:?}");
    }
}

/// The Friday after the Octave of the Ascension and the Vigil of Pentecost
/// say the Hours of the Sunday within the octave ("Hours Of Sun. (392f)",
/// 2026 ordo, 29 May; Diurnal p. 394), Prime included: its antiphon is the
/// Sunday's first, as Terce, Sext and None take the Sunday's (#873).
#[test]
fn prime_after_the_ascension_octave_takes_the_sundays_antiphon() {
    for (y, m, d) in [(2026, 5, 29), (2026, 5, 30), (2027, 6, 19)] {
        let date = Date::new(y, m, d);
        let (days, moveable) = year(y);
        let prime = engine().compose_hour("prime", &days[date.ordinal() as usize - 1], &moveable, PrayerForm::Private).unwrap();
        let ant = prime.sections.iter().flat_map(|s| &s.elements).find(|e| e.slot_ref == "psalm-antiphon-1").unwrap();
        assert!(ant.source_ref.starts_with("proper/ascension"), "{date}: {}", ant.source_ref);
        assert!(ant.text.starts_with("Ye men of Galilee"), "{date}: {}", ant.text);
    }
}

/// General Rubrics VI.5, XIII.18, XXXVII.3–4, XXXIX.3. The Diurnal
/// includes the Kyrie on pp. 163 and 250–251, but names the Our Father
/// on p. 243. The choir rises at the Benedicamus after all the Collects.
#[test]
fn ferial_kneeling_follows_the_office_and_prayer_form() {
    use liturgy::Posture;
    let kyrie = Some(PostureAnchor::BeforeVerse(0));
    let pater = Some(PostureAnchor::AfterMediant(2));
    let mut years = HashMap::new();
    // Pending #1179, follow the Diurnal on common vigils even where
    // the ordo omits a kneeling mark.
    for (date, daytime, evening) in [
        ("2026-12-03", kyrie, kyrie), // Advent
        ("2026-12-16", kyrie, kyrie), // Advent Ember Wednesday
        ("2026-12-18", kyrie, kyrie), // a commemorated Double suppresses the Preces
        ("2026-12-19", kyrie, None),  // Saturday, then Sunday I Vespers
        ("2026-12-01", kyrie, None),  // then I Vespers of St Peter Chrysologus
        ("2026-02-25", pater, pater), // Ash Wednesday
        ("2026-03-02", kyrie, kyrie), // Monday after Lent I
        ("2026-03-04", kyrie, kyrie), // Lenten Ember Wednesday
        ("2026-03-11", kyrie, None),  // then St Gregory
        ("2026-03-30", pater, pater), // Passiontide
        ("2026-04-08", pater, pater), // Holy Wednesday
        ("2026-09-18", pater, None),  // September Ember Friday ends at None
        ("2027-02-23", pater, None),  // St Matthias
        ("2032-02-24", pater, None),  // leap year
        ("2026-10-31", pater, None),  // All Saints
        ("2026-11-28", pater, None),  // St Andrew anticipated
        ("2026-01-05", None, None),   // Epiphany vigil (Semidouble)
        ("2026-02-23", None, None),   // St Matthias vigil impeded
        ("2026-03-01", None, None),   // Lenten Sunday
        ("2026-03-19", None, None),   // Double
        ("2026-04-09", None, None),
        ("2026-04-10", None, None),
        ("2026-04-11", None, None),
        ("2026-04-21", None, None), // Paschaltide
        ("2026-05-20", None, None), // Ascension vigil
        ("2026-05-30", None, None), // Pentecost vigil
        ("2026-06-03", None, None), // Pentecost Ember days
        ("2026-06-05", None, None),
        ("2026-06-06", None, None),
        ("2026-09-17", None, None), // ordinary feria
        ("2026-11-02", None, None), // Dead
        ("2026-12-20", None, None), // Advent Sunday
        ("2026-12-24", None, None), // Nativity vigil
    ] {
        let date = Date::parse(date).unwrap();
        let (days, m) = years.entry(date.year()).or_insert_with(|| year(date.year()));
        let day = &days[date.ordinal() as usize - 1];
        for name in ["lauds", "prime", "terce", "sext", "none", "vespers", "compline"] {
            for form in PrayerForm::ALL {
                let hour = engine().compose_hour(name, day, m, form).unwrap();
                let elements: Vec<_> = hour.sections.iter().flat_map(|s| &s.elements).collect();
                let cues: Vec<_> = elements
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| !e.kind.is_psalmody() && e.kind != ElementType::PsalmDoxology)
                    .flat_map(|(i, e)| e.postures.iter().map(move |c| (i, c.posture, c.at)))
                    .collect();
                let start = if form == PrayerForm::Private && !matches!(name, "lauds" | "vespers") {
                    None
                } else if matches!(name, "vespers" | "compline") {
                    evening
                } else {
                    daytime
                };
                let case = format!("{date} {name} {form:?}");
                let Some(start) = start else {
                    assert!(cues.is_empty(), "{case}: {cues:?}");
                    continue;
                };
                let index = |key: &str| elements.iter().position(|e| e.source_ref == key).unwrap_or_else(|| panic!("{case}: {key}"));
                let kneel = index("ordinary/shared/kyrie");
                let stand = index("shared/leader/benedicamus-domino");
                assert_eq!(cues, [(kneel, Posture::Kneel, start), (stand, Posture::Stand, PostureAnchor::BeforeVerse(0))], "{case}");
                assert_eq!(elements[kneel + 1].source_ref, "ordinary/shared/our-father", "{case}");
                let prayers = &elements[kneel + 1..stand];
                assert!(prayers.iter().any(|e| e.kind == ElementType::Collect), "{case}");
                if matches!(name, "prime" | "compline") && matches!(date.to_string().as_str(), "2026-03-02" | "2026-12-03") {
                    assert!(prayers.iter().any(|e| e.kind == ElementType::Preces), "{case}");
                }
                if matches!(name, "lauds" | "vespers" | "compline") {
                    let marian: Vec<_> = elements.iter().enumerate().filter(|(_, e)| e.leader_slot == "marian-kneeling").collect();
                    assert_eq!(marian.len(), 1, "{case}");
                    assert!(marian[0].0 > stand + 1, "{case}");
                }
            }
        }
    }
}

/// The Chapter Office has another Kyrie after Prime's Benedicamus.
#[test]
fn prime_kneeling_ends_before_the_chapter_office() {
    use liturgy::Posture;
    let (days, m) = year(2026);
    let day = &days[Date::new(2026, 3, 2).ordinal() as usize - 1];
    for form in PrayerForm::ALL {
        let options = crate::ComposeOptions { form, after_prime: crate::prime::AfterPrime::ChapterOffice };
        let prime = engine().compose_hour_with_options("prime", day, &m, &options).unwrap();
        let elements = || prime.sections.iter().flat_map(|s| &s.elements);
        let mut kyries = elements().filter(|e| e.source_ref == "ordinary/shared/kyrie");
        let first = kyries.next().unwrap();
        assert_eq!(first.postures.iter().any(|c| c.posture == Posture::Kneel), form != PrayerForm::Private);
        assert!(kyries.next().unwrap().postures.is_empty());
        let blessing = if form == PrayerForm::Priest { "Sir, ask a blessing." } else { "Lord, grant a blessing." };
        assert!(elements().any(|e| e.text.contains(blessing)));
    }
}

/// Diurnal pp. 10–14: the Capitular Office follows the Martyrology, *May the souls of the
/// faithful* then ends its Blessing rather than Prime, and the Short Lesson said out of Choir
/// is the season's in the Sunday and Ferial Office and None's chapter, with *But thou*, in the
/// Office of a feast or octave and on the days the rubric names.
#[test]
fn chapter_office_follows_prime_with_the_days_short_lesson() {
    use crate::prime::{AfterPrime, says_chapter_office};
    let options = |after_prime| crate::ComposeOptions { after_prime, ..Default::default() };
    let (days, moveable) = year(2026);
    let refs = |h: &liturgy::OfficeHour| -> Vec<String> {
        h.sections.iter().flat_map(|s| &s.elements).flat_map(|e| e.source_refs.iter().cloned().chain([e.source_ref.clone()])).collect()
    };
    let faithful = "shared/formulas/faithful-departed";
    for day in &days {
        let plain = engine().compose_hour_with_options("prime", day, &moveable, &options(AfterPrime::Nothing)).unwrap();
        let said = engine().compose_hour_with_options("prime", day, &moveable, &options(AfterPrime::ChapterOffice)).unwrap();
        assert!(!says_chapter_office(&plain), "{}: only when chosen", day.date);
        let ordinary = !crate::hourdef::is_triduum(day) && !crate::psalmody::is_office_of_the_dead(day);
        assert_eq!(says_chapter_office(&said), ordinary, "{}", day.date);
        if !ordinary {
            continue;
        }
        assert!(refs(&plain).iter().any(|r| r == faithful), "{}: Prime ends with the faithful", day.date);
        assert!(!refs(&said).iter().any(|r| r == faithful), "{}: the Blessing says it instead", day.date);
        assert_eq!(
            crate::prime::reads_martyrology(&said),
            crate::prime::reads_martyrology(
                &engine().compose_hour_with_options("prime", day, &moveable, &options(AfterPrime::Martyrology)).unwrap()
            )
        );
    }
    let lesson = |m: i32, d: i32| {
        let day = &days[Date::new(2026, m, d).ordinal() as usize - 1];
        let said = engine().compose_hour_with_options("prime", day, &moveable, &options(AfterPrime::ChapterOffice)).unwrap();
        let section = said.sections.iter().find(|s| s.label == "Short Lesson").unwrap();
        let e = &section.elements[0];
        assert!(e.text.ends_with("But thou, O Lord, have mercy upon us.\nR. Thanks be to God."), "{m}-{d}: {}", e.text);
        e.label.clone()
    };
    let none = |m: i32, d: i32| {
        let day = &days[Date::new(2026, m, d).ordinal() as usize - 1];
        let h = engine().compose_hour("none", day, &moveable, PrayerForm::Private).unwrap();
        h.sections.iter().flat_map(|s| &s.elements).find(|e| e.kind == ElementType::Chapter).unwrap().label.clone()
    };
    for (m, d, want) in [
        (1, 14, ""),             // St Hilary: a feast
        (2, 21, "2 Thess. 3:5"), // a Saturday in Septuagesima
        (3, 22, "Isa. 55:6"),    // IV Sunday in Lent
        (3, 31, "Isa. 50:6, 7"), // Tuesday after Passion Sunday
        (4, 1, "Isa. 50:6, 7"),  // Wednesday in Holy Week
        (5, 13, "Col. 3:1, 2"),  // an Easter feria
        (5, 23, ""),             // within the Octave of the Ascension
        (5, 24, ""),             // the Sunday within it
        (5, 29, ""),             // the Friday after its Octave
        (5, 30, ""),             // the Vigil of Pentecost
        (6, 8, "2 Thess. 3:5"),  // Monday after Trinity Sunday
        (6, 12, ""),             // within the Octave of Corpus Christi
        (6, 19, "2 Thess. 3:5"), // the Friday after its Octave
        (10, 17, ""),            // the Saturday Office of Our Lady
        (10, 20, "2 Thess. 3:5"),
        (11, 29, "Isa. 33:2"), // I Sunday of Advent
        (12, 23, "Isa. 33:2"),
        (12, 24, ""), // the Vigil of the Nativity
    ] {
        let want = if want.is_empty() { none(m, d) } else { want.to_string() };
        assert_eq!(lesson(m, d), want, "2026-{m}-{d}");
    }
}
