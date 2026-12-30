//! Matins of the Dead against the Monastic Diurnal, pp. 81*–99*.
use std::sync::OnceLock;

use calendar::{CalendarData, Date, MoveableDates, build_calendar};
use liturgy::{ElementType, INVITATORY_ANTIPHON, OfficeHour, PrayerForm};

use crate::{Day, Engine, HOUR_NAMES, resolve_office_days, testutil::TestData};

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine::load(&TestData("../../data".into())).unwrap())
}

fn compose(date: Date, form: PrayerForm) -> Result<OfficeHour, String> {
    let days = year_days(date.year());
    engine().compose_hour("matins", &days[date.ordinal() as usize - 1], &MoveableDates::compute(date.year()), form)
}

/// The days of `year`, built once per test that asks.
fn year_days(year: i32) -> Vec<Day> {
    let data = CalendarData::load(&TestData("../../data".into())).unwrap();
    let cal = build_calendar(year, &data).unwrap();
    let offices = resolve_office_days(&cal);
    cal.days.into_iter().zip(offices).map(|(c, o)| Day::new(c, o)).collect()
}

fn all_souls() -> OfficeHour {
    compose(Date::new(2026, 11, 2), PrayerForm::Private).unwrap()
}

fn kinds(hour: &OfficeHour, kind: ElementType) -> Vec<&liturgy::OfficeElement> {
    hour.sections.iter().flat_map(|s| &s.elements).filter(|e| e.kind == kind).collect()
}

#[test]
fn matins_is_composed_but_not_published() {
    // The fronts publish HOUR_NAMES; Matins joins them when the fronts pray it.
    assert!(!HOUR_NAMES.contains(&"matins"));
    assert!(crate::COMPOSABLE_HOURS.starts_with(&["matins"]) && crate::COMPOSABLE_HOURS[1..] == HOUR_NAMES);
}

#[test]
fn all_souls_takes_office_of_the_dead_and_other_days_take_ordinary_matins() {
    let nov3 = compose(Date::new(2026, 11, 3), PrayerForm::Private).unwrap();
    assert_eq!(nov3.hour, "Matins");
    assert!(nov3.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "three-lesson"));
    let xmas = compose(Date::new(2026, 12, 25), PrayerForm::Private).unwrap();
    assert!(xmas.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "twelve-lesson"));
    // All Souls falling on a Sunday is kept on the Monday (2025 ordo p. 112).
    let nov2_2025 = compose(Date::new(2025, 11, 2), PrayerForm::Private).unwrap();
    assert!(nov2_2025.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "twelve-lesson"));
    let nov3_2025 = compose(Date::new(2025, 11, 3), PrayerForm::Private).unwrap();
    assert!(nov3_2025.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "office-of-the-dead"));
}

/// Check that Matins of the Dead is the same each year whatever the weekday,
/// in addition to composing every form in the Reach sweep.
#[test]
fn matins_of_the_dead_composes_on_every_all_souls() {
    let mut first: Option<OfficeHour> = None;
    for year in 2026..2054 {
        let days = year_days(year);
        let moveable = MoveableDates::compute(year);
        let mut found = 0;
        for day in days.iter().filter(|d| crate::psalmody::is_office_of_the_dead(d)) {
            for form in PrayerForm::ALL {
                let hour = engine().compose_hour("matins", day, &moveable, form).unwrap_or_else(|e| panic!("{year} {form:?}: {e}"));
                if form == PrayerForm::Private {
                    match &first {
                        None => first = Some(hour),
                        Some(f) => assert_eq!(f.sections, hour.sections, "{}", day.date),
                    }
                }
            }
            found += 1;
        }
        assert_eq!(found, 1, "{year}: one day of the Office of the Dead");
    }
}

#[test]
fn three_nocturns_follow_the_invitatory_on_all_souls() {
    // Diurnal p. 82*: "except in the Commemoration of All the Faithful
    // Departed" one Nocturn may be said; on All Souls all three are.
    let hour = all_souls();
    let labels: Vec<&str> = hour.sections.iter().map(|s| s.label.as_str()).filter(|l| !l.is_empty()).collect();
    assert_eq!(labels, ["Invitatory", "First Nocturn", "Second Nocturn", "Third Nocturn", "Collect"]);
    assert!(kinds(&hour, ElementType::Hymn).is_empty(), "the Office of the Dead has no hymn at Matins");
    assert!(hour.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "office-of-the-dead"));
    let psalms: Vec<&str> = kinds(&hour, ElementType::Psalm).iter().map(|e| e.source_ref.as_str()).collect();
    let want = ["005", "006", "007", "023", "025", "027", "040", "041", "042"].map(|n| format!("psalms/{n}"));
    assert_eq!(psalms, want);
    for nocturn in &hour.sections[2..5] {
        // Each psalm under its antiphon said whole before and after (doubled,
        // as on a Double), and ended with Rest eternal, never the Glory be.
        let elems = &nocturn.elements;
        for (i, e) in elems.iter().enumerate().filter(|(_, e)| e.kind == ElementType::Psalm) {
            assert_eq!(elems[i - 1].kind, ElementType::Antiphon);
            assert!(!elems[i - 1].announce, "{}", elems[i - 1].text);
            assert_eq!(elems[i + 1].kind, ElementType::PsalmDoxology);
            assert!(elems[i + 1].text.starts_with("Rest eternal"), "{}", e.source_ref);
            assert_eq!(elems[i + 2].text, elems[i - 1].text);
        }
        // Versicle, the Our Father in secret, then three lessons each followed
        // by its responsory, without blessing or Tu autem (pp. 86*–87*).
        let tail: Vec<ElementType> = elems.iter().skip_while(|e| e.kind != ElementType::Versicle).map(|e| e.kind).collect();
        use ElementType::{Lesson, Prayer, Responsory, Rubric, Versicle};
        assert_eq!(tail, [Versicle, Rubric, Prayer, Lesson, Responsory, Lesson, Responsory, Lesson, Responsory]);
        assert!(elems.iter().all(|e| e.kind != ElementType::Blessing));
    }
}

#[test]
fn the_invitatory_weaves_its_antiphon_through_psalm_95() {
    // Diurnal pp. 82*–83*: the antiphon twice, whole and half by turns after
    // the five strophes, then Rest eternal, the half and the whole.
    let hour = all_souls();
    let invitatory = kinds(&hour, ElementType::Invitatory);
    assert_eq!(invitatory.len(), 1);
    let whole = "The King unto whom all live, * O come, let us worship.";
    let half = "O come, let us worship.";
    let pattern: Vec<&str> = invitatory[0]
        .text
        .lines()
        .map(|l| match l.strip_prefix(INVITATORY_ANTIPHON) {
            Some(a) if a == whole => "W",
            Some(a) if a == half => "H",
            Some(a) => panic!("unexpected antiphon {a:?}"),
            None if l.starts_with("Rest eternal") => "R",
            None => "S",
        })
        .collect();
    assert_eq!(pattern.concat(), "WWSWSHSWSHSWRHW");
    assert_eq!(invitatory[0].label, "Psalm 94\u{a0}(95)");
    assert!(invitatory[0].text.contains("O come, let us worship and fall down"));
}

#[test]
fn all_souls_reads_its_own_nine_lessons_with_their_responsories() {
    let hour = all_souls();
    let lessons = kinds(&hour, ElementType::Lesson);
    let headings: Vec<String> = lessons.iter().map(|e| format!("{} {}", e.label, e.incipit)).collect();
    assert_eq!(
        headings,
        [
            "Lesson I Job 7:16-21",
            "Lesson II Job 14:1-6",
            "Lesson III Job 19:20-27",
            "Lesson IV ",
            "Lesson V ",
            "Lesson VI ",
            "Lesson VII 1 Cor. 15:12-22",
            "Lesson VIII 1 Cor. 15:35-44a",
            "Lesson IX 1 Cor. 15:51-58",
        ]
    );
    assert!(lessons[3].text.contains("On the Care to be had for the Dead"));
    assert!(lessons.iter().all(|e| !e.text.starts_with('!') && !e.text.contains("But thou")));
    let responsories = kinds(&hour, ElementType::Responsory);
    assert_eq!(responsories.len(), 9);
    for r in &responsories {
        // Every responsory is said through: its repetend after the ℣.
        let lines: Vec<&str> = r.text.lines().collect();
        let repetend = lines[0].rsplit(" * ").next().unwrap();
        assert!(lines[0].starts_with("R. ") && lines[1].starts_with("V. "), "{}", r.text);
        assert!(lines[2].ends_with(repetend) || r.source_ref.ends_with("responsory-ix"), "{}", r.text);
    }
    // The third of each Nocturn but the first adds Rest eternal (pp. 88*, 93*, 99*).
    let rest: Vec<bool> = responsories.iter().map(|r| r.text.contains("V. Rest eternal")).collect();
    assert_eq!(rest, [false, false, true, false, false, true, false, false, true]);
    // With three Nocturns the ninth is Deliver me, O Lord, from death eternal (p. 99*).
    assert!(responsories[8].text.starts_with("R. Deliver me, O Lord, from death eternal"));
}

#[test]
fn separated_from_lauds_matins_ends_with_the_collect_of_vespers() {
    // Diurnal p. 99*: The Lord be with you, the Collect as at Vespers (p. 77*),
    // Rest eternal and May they rest in peace.
    let hour = all_souls();
    let collect = kinds(&hour, ElementType::Collect);
    assert_eq!(collect.len(), 1);
    assert!(collect[0].text.starts_with("O God, the Creator and Redeemer of all the faithful"));
    let last = hour.sections.last().unwrap();
    assert_eq!(last.elements.last().unwrap().text, "V. May they rest in peace.\nR. Amen.");
    let priest = compose(Date::new(2026, 11, 2), PrayerForm::Priest).unwrap();
    assert!(priest.sections.iter().flat_map(|s| &s.elements).any(|e| e.text.starts_with("V. The Lord be with you.")));
}

#[test]
fn expectation_keeps_its_matins_collect_when_lauds_uses_the_common() {
    // Ruling 1b A (#657) leaves Matins separate, including the supplement's
    // collect and its "Through the same" conclusion (p. 1).
    for y in [2025, 2028] {
        let hour = compose(Date::new(y, 12, 18), PrayerForm::Private).unwrap();
        assert!(hour.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "twelve-lesson"));
        assert!(kinds(&hour, ElementType::Lesson).iter().any(|e| e.source_ref == "commons/blessed-virgin/lesson-v"));
        let collect = kinds(&hour, ElementType::Collect);
        assert_eq!(collect.len(), 1);
        assert_eq!(collect[0].source_ref, "proper/expectation-bvm/collect-matins");
        assert!(collect[0].text.starts_with("O God, who didst ordain"));
        assert!(collect[0].text.contains("Through the same thy Son"));
    }
}

#[test]
fn sunday_per_annum_has_three_nocturns_canticles_and_te_deum() {
    // Sunday after Pentecost (2026-07-05): 12 lessons, 3 Nocturns, Te Deum + Te decet laus.
    let hour = compose(Date::new(2026, 7, 5), PrayerForm::Private).unwrap();
    assert!(hour.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "twelve-lesson"));
    let labels: Vec<&str> = hour.sections.iter().map(|s| s.label.as_str()).filter(|l| !l.is_empty()).collect();
    assert!(labels.contains(&"First Nocturn") && labels.contains(&"Second Nocturn") && labels.contains(&"Third Nocturn"));
    assert!(labels.contains(&"Te Deum"));
    let canticles: Vec<&str> = kinds(&hour, ElementType::Canticle).iter().map(|e| e.source_ref.as_str()).collect();
    assert_eq!(canticles, ["canticles/isaiah-33a", "canticles/isaiah-33b", "canticles/sirach-36b", "canticles/te-deum"]);
    // Ordinary Venite ends with Glory be, not Rest eternal.
    let inv = &kinds(&hour, ElementType::Invitatory)[0];
    assert!(inv.text.contains("Glory be to the Father") && !inv.text.contains("Rest eternal"));
    // Collect after Te decet laus omits the greeting (St. Benedict Breviary p. 23).
    let collect_section = hour.sections.iter().find(|s| s.label == "Collect").unwrap();
    assert!(collect_section.elements.iter().all(|e| e.leader_slot != "greeting"));
}

#[test]
fn the_invitatorys_half_begins_with_a_capital() {
    // St. Benedict Breviary p. 2: "Let us heartily rejoice * In the strength of our salvation."
    let hour = compose(Date::new(2026, 11, 17), PrayerForm::Private).unwrap();
    let inv = &kinds(&hour, ElementType::Invitatory)[0];
    let antiphons: Vec<&str> = inv.text.lines().filter_map(|l| l.strip_prefix(INVITATORY_ANTIPHON)).collect();
    assert_eq!(antiphons[0], "Let us heartily rejoice * in the strength of our salvation.");
    assert!(antiphons.contains(&"In the strength of our salvation."));
    assert!(!antiphons.iter().any(|a| a.starts_with(char::is_lowercase)));
}

#[test]
fn te_deum_is_said_on_advent_sundays_and_omitted_from_septuagesima_to_palm_sunday() {
    // I Sunday in Advent (2026-11-29): Advent canticles and the Te Deum (Breviary pp. 22, 102).
    let advent = compose(Date::new(2026, 11, 29), PrayerForm::Private).unwrap();
    let adv_cants: Vec<&str> = kinds(&advent, ElementType::Canticle).iter().map(|e| e.source_ref.as_str()).collect();
    assert_eq!(adv_cants, ["canticles/isaiah-40", "canticles/isaiah-42", "canticles/isaiah-49", "canticles/te-deum"]);
    let adv_collect = advent.sections.iter().find(|s| s.label == "Collect").unwrap();
    assert!(adv_collect.elements.iter().all(|e| e.leader_slot != "greeting"));

    // I Sunday in Lent (2026-03-01): Lent canticles and no Te Deum, but the Gospel and Te decet
    // laus still follow the twelfth lesson, and the Collect after them has no greeting
    // (Septuagesima, Breviary p. 291; pp. 22–23).
    let lent = compose(Date::new(2026, 3, 1), PrayerForm::Private).unwrap();
    let lent_cants: Vec<&str> = kinds(&lent, ElementType::Canticle).iter().map(|e| e.source_ref.as_str()).collect();
    assert_eq!(lent_cants, ["canticles/jeremiah-14", "canticles/lamentations-5", "canticles/ezekiel-36"]);
    let gospel = lent.sections.iter().find(|s| s.label == "The Holy Gospel").expect("the Gospel section");
    let refs: Vec<&str> = gospel.elements.iter().map(|e| e.source_ref.as_str()).collect();
    assert_eq!(refs, ["", "scripture/gospels/lent-1", "ordinary/matins/te-decet-laus"]);
    let lent_collect = lent.sections.iter().find(|s| s.label == "Collect").unwrap();
    assert!(lent_collect.elements.iter().all(|e| e.leader_slot != "greeting"));

    // II Sunday after Easter (2026-04-26): Paschal canticles + Te Deum.
    let paschal = compose(Date::new(2026, 4, 26), PrayerForm::Private).unwrap();
    let p_cants: Vec<&str> = kinds(&paschal, ElementType::Canticle).iter().map(|e| e.source_ref.as_str()).collect();
    assert_eq!(p_cants, ["canticles/isaiah-63", "canticles/hosea-6", "canticles/zephaniah-3", "canticles/te-deum"]);
}

fn form_of(date: Date) -> String {
    let hour = compose(date, PrayerForm::Private).unwrap();
    hour.decisions.iter().find(|d| d.rule == "context:office-form").map(|d| d.outcome.clone()).unwrap_or_default()
}

#[test]
fn lesson_counts_follow_the_ordo() {
    // Each date's form as the 2026 ordo's Matins line gives it.
    let cases = [
        ((2, 25), "three-lesson"),  // Ash Wednesday: a I Class privileged feria
        ((4, 6), "three-lesson"),   // Monday in Holy Week
        ((4, 13), "twelve-lesson"), // Easter Monday
        ((4, 14), "twelve-lesson"), // Easter Tuesday
        ((4, 15), "three-lesson"),  // Wednesday in Easter Week
        ((4, 18), "three-lesson"),  // Saturday in Easter Week
        ((5, 16), "one-lesson"),    // Saturday Office of Our Lady in summer
        ((5, 26), "one-lesson"),    // St Augustine of Canterbury, a lesser Double within the Ascension octave
        ((5, 29), "three-lesson"),  // Friday after the Octave of the Ascension
        ((5, 30), "three-lesson"),  // Vigil of Pentecost
        ((6, 1), "twelve-lesson"),  // Monday within the Octave of Pentecost
        ((6, 3), "three-lesson"),   // Ember Wednesday in Pentecost
        ((6, 9), "one-lesson"),     // St Columba, a lesser Double in summer
        ((7, 6), "twelve-lesson"),  // Octave of Ss Peter & Paul
        ((11, 14), "three-lesson"), // Saturday Office of Our Lady in winter
        ((12, 24), "three-lesson"), // Vigil of the Nativity
    ];
    for ((month, day), want) in cases {
        assert_eq!(form_of(Date::new(2026, month, day)), want, "2026-{month:02}-{day:02}");
    }
    // No Te Deum where the twelve lessons are not read.
    let ash = compose(Date::new(2026, 2, 25), PrayerForm::Private).unwrap();
    assert!(kinds(&ash, ElementType::Canticle).iter().all(|e| e.source_ref != "canticles/te-deum"));
}

#[test]
fn monday_and_thursday_have_four_first_nocturn_antiphons() {
    // Breviary pp. 26–31 and 62–68: Pss. 33–34, 35, 37 i–ii, 38; Pss. 74–75, 77, 78 i–ii, 79.
    for (date, want) in
        [(Date::new(2026, 11, 16), [2usize, 1, 2, 1]), (Date::new(2026, 11, 19), [2, 1, 2, 1]), (Date::new(2026, 11, 17), [2, 2, 2, 0])]
    {
        let hour = compose(date, PrayerForm::Private).unwrap();
        let n1 = hour.sections.iter().find(|s| s.label == "First Nocturn").unwrap();
        let mut groups = Vec::new();
        let mut open = false;
        for e in &n1.elements {
            if e.kind == ElementType::Antiphon {
                if !open {
                    groups.push(0);
                }
                open = !open;
            } else if e.kind == ElementType::Psalm {
                *groups.last_mut().unwrap() += 1;
            }
        }
        groups.resize(4, 0);
        assert_eq!(groups, want, "{}", date);
    }
}

#[test]
fn matins_hymns_are_headed_by_their_latin_first_line() {
    let hour = compose(Date::new(2026, 11, 16), PrayerForm::Private).unwrap();
    let hymn = &kinds(&hour, ElementType::Hymn)[0];
    assert_eq!(hymn.label, "Somno refectis artubus");
    assert!(hymn.text.starts_with("With limbs refreshed by rest again"));
}

#[test]
fn summer_weekday_feria_has_short_lesson_leader_blessing_and_monday_venite_rule() {
    // Monday in Summer per annum outside any octave (2026-07-13): One-Lesson form.
    let priv_hour = compose(Date::new(2026, 7, 13), PrayerForm::Private).unwrap();
    let priest_hour = compose(Date::new(2026, 7, 13), PrayerForm::Priest).unwrap();
    assert!(priv_hour.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "one-lesson"));
    assert!(priv_hour.sections.iter().all(|s| s.label != "Third Nocturn" && s.label != "Te Deum"));
    let lessons = kinds(&priv_hour, ElementType::Lesson);
    assert_eq!(lessons.len(), 1);
    assert_eq!(lessons[0].label, "Short Lesson");
    assert_eq!(lessons[0].incipit, "Lam. 2:19");
    assert_eq!(kinds(&priv_hour, ElementType::ShortResponsory).len(), 1);
    // Monday Venite omits the repeated opening clause (Breviary p. 2).
    let inv = &kinds(&priv_hour, ElementType::Invitatory)[0];
    assert!(inv.text.contains("\nLet us heartily rejoice in the strength of our salvation."));
    // Leader forms switch "Lord, grant a blessing." vs "Sir, ask a blessing.".
    assert!(priv_hour.sections.iter().flat_map(|s| &s.elements).any(|e| e.text == "V. Lord, grant a blessing."));
    assert!(priest_hour.sections.iter().flat_map(|s| &s.elements).any(|e| e.text == "V. Sir, ask a blessing."));
}

#[test]
fn friday_substitutes_psalms_76_and_92_when_lauds_is_festal() {
    // Ordinary ferial Friday (2026-07-10): Psalms 93 and 100 at Matins.
    let ferial = compose(Date::new(2026, 7, 10), PrayerForm::Private).unwrap();
    let ferial_psalms: Vec<&str> = kinds(&ferial, ElementType::Psalm).iter().map(|e| e.source_ref.as_str()).collect();
    assert!(ferial_psalms.contains(&"psalms/093") && ferial_psalms.contains(&"psalms/100"));

    // Festal Friday on the weekday Psalter (Easter Friday): Psalms 76 and 92 replace 93 and 100.
    let festal = compose(MoveableDates::compute(2026).easter.add_days(5), PrayerForm::Private).unwrap();
    let festal_psalms: Vec<&str> = kinds(&festal, ElementType::Psalm).iter().map(|e| e.source_ref.as_str()).collect();
    assert!(festal_psalms.contains(&"psalms/076") && festal_psalms.contains(&"psalms/092"));
    assert!(!festal_psalms.contains(&"psalms/093") && !festal_psalms.contains(&"psalms/100"));
}

#[test]
fn triduum_matins_composes_tenebrae_without_gloria_patri_or_blessings() {
    let m = MoveableDates::compute(2026);
    let cases: &[(Date, [&str; 9], &str, &str)] = &[
        (
            m.good_friday.add_days(-1),
            ["psalms/069", "psalms/070", "psalms/071", "psalms/072", "psalms/073", "psalms/074", "psalms/075", "psalms/076", "psalms/077"],
            "scripture/propers/tenebrae-thursday-i",
            "scripture/propers/tenebrae-thursday-ix",
        ),
        (
            m.good_friday,
            ["psalms/002", "psalms/022", "psalms/027", "psalms/038", "psalms/040", "psalms/054", "psalms/059", "psalms/088", "psalms/094"],
            "scripture/propers/tenebrae-friday-i",
            "scripture/propers/tenebrae-friday-ix",
        ),
        (
            m.good_friday.add_days(1),
            ["psalms/004", "psalms/015", "psalms/016", "psalms/024", "psalms/027", "psalms/030", "psalms/054", "psalms/076", "psalms/088"],
            "scripture/propers/tenebrae-saturday-i",
            "scripture/propers/tenebrae-saturday-ix",
        ),
    ];
    for &(date, expected_psalms, first_lesson, last_lesson) in cases {
        let hour = compose(date, PrayerForm::Private).unwrap();
        assert!(hour.bare, "{date}");
        let labels: Vec<&str> = hour.sections.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["Tenebrae", "First Nocturn", "Second Nocturn", "Third Nocturn", "Collect"], "{date}");
        let psalms: Vec<&str> = kinds(&hour, ElementType::Psalm).iter().map(|e| e.source_ref.as_str()).collect();
        assert_eq!(psalms, expected_psalms, "{date}");
        assert!(kinds(&hour, ElementType::Doxology).is_empty(), "{date} must omit Gloria Patri");
        assert!(kinds(&hour, ElementType::Blessing).is_empty(), "{date} must omit blessings");
        assert!(kinds(&hour, ElementType::Invitatory).is_empty(), "{date} must omit invitatory");
        assert!(kinds(&hour, ElementType::Hymn).is_empty(), "{date} must omit hymn");
        let lessons = kinds(&hour, ElementType::Lesson);
        assert_eq!(lessons.len(), 9, "{date} should have 3 Lamentations + 3 Augustine + 3 Epistles");
        assert_eq!(lessons[0].source_ref, first_lesson, "{date}");
        assert_eq!(lessons[8].source_ref, last_lesson, "{date}");
        let n2 = hour.sections.iter().find(|s| s.label == "Second Nocturn").unwrap();
        assert!(n2.elements.iter().any(|e| e.kind == ElementType::Lesson && e.source_ref.ends_with("/lesson-iv")), "{date}");
        assert!(n2.elements.iter().any(|e| e.kind == ElementType::Responsory), "{date}");
        assert!(!n2.elements.iter().any(|e| e.text.contains("Preview TODO")), "{date}");
    }
}

#[test]
fn matins_posture_cues_follow_breviary_rubrics() {
    // Ordinary 12-, 3-, and 1-lesson Matins cue psalms (Sit/Stand/Bow) in every prayer form.
    for (date, has_te_deum) in [(Date::new(2026, 7, 5), true), (Date::new(2026, 11, 10), false), (Date::new(2026, 7, 13), false)] {
        for form in PrayerForm::ALL {
            let hour = compose(date, form).unwrap();
            assert!(kinds(&hour, ElementType::Psalm).iter().all(|p| !p.postures.is_empty()), "{date} {form:?}");
            assert!(
                hour.sections.iter().flat_map(|s| &s.elements).any(|e| e.source_ref == "ordinary/matins/invitatory-posture-rubric"),
                "{date} {form:?}: missing invitatory posture rubric"
            );
            if has_te_deum {
                let te_deum = kinds(&hour, ElementType::Canticle).into_iter().find(|c| c.source_ref == "canticles/te-deum").unwrap();
                assert_eq!(te_deum.postures.len(), 2);
                assert_eq!(te_deum.postures[0].posture, liturgy::Posture::Kneel);
                assert_eq!(te_deum.postures[1].posture, liturgy::Posture::Stand);
            }
        }
    }
    // Small sign of the cross rubric sits before "O Lord, open thou my lips" without adding ✠ (#1049).
    let mon = compose(Date::new(2026, 11, 10), PrayerForm::Private).unwrap();
    let opening = mon.sections.iter().find(|s| s.label == "Opening Versicles").unwrap();
    let lips_rubric_idx = opening.elements.iter().position(|e| e.source_ref == "ordinary/matins/opening-lips-rubric").unwrap();
    let lips_idx = opening.elements.iter().position(|e| e.source_ref == "ordinary/matins/opening-lips").unwrap();
    assert_eq!(lips_rubric_idx + 1, lips_idx);
    assert!(!opening.elements[lips_idx].text.contains('✠'));

    // The Office of the Dead and Triduum Tenebrae stay uncued (#992).
    let dead = all_souls();
    assert!(kinds(&dead, ElementType::Psalm).iter().all(|p| p.postures.is_empty()));
    let maundy = compose(Date::new(2026, 4, 9), PrayerForm::Private).unwrap();
    assert!(kinds(&maundy, ElementType::Psalm).iter().all(|p| p.postures.is_empty()));
}

#[test]
fn matins_composes_every_day_of_2026_in_every_prayer_form() {
    let days = year_days(2026);
    let moveable = MoveableDates::compute(2026);
    for day in &days {
        for form in PrayerForm::ALL {
            let hour = engine().compose_hour("matins", day, &moveable, form).unwrap_or_else(|e| panic!("{} {form:?}: {e}", day.date));
            for sec in &hour.sections {
                for el in &sec.elements {
                    assert!(!el.text.contains("[Text not found"), "{} {form:?}: {}", day.date, el.text);
                    assert!(!el.text.contains("[Preview TODO"), "{} {form:?}: {}", day.date, el.text);
                }
            }
            for inv in kinds(&hour, ElementType::Invitatory) {
                assert!(!inv.text.contains("(N.)") && !inv.text.contains(" N."), "{} {form:?}: {}", day.date, inv.text);
            }
        }
    }
}

#[test]
fn summer_feast_within_common_octave_uses_one_lesson() {
    // St. Irenaeus (Jul 3, Double) falls within the Octave of SS. Peter & Paul in summer -> OneLesson (#1018).
    let irenaeus = compose(Date::new(2026, 7, 3), PrayerForm::Private).unwrap();
    assert!(irenaeus.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "one-lesson"));
    assert_eq!(kinds(&irenaeus, ElementType::Lesson).len(), 1);
}

#[test]
fn lesser_double_first_two_responsories_belong_to_the_feria_unless_proper() {
    // SBB pp. 1*, 680, 129*; 2026 ordo pp. 120–121 (Peter Chrysologus).
    let peter = compose(Date::new(2026, 12, 2), PrayerForm::Private).unwrap();
    assert_eq!(
        source_refs(&peter, ElementType::Responsory),
        [
            "proper/advent-sunday-1/responsory-i-wednesday",
            "proper/advent-sunday-1/responsory-ii-wednesday",
            "ordinary/matins/lesser-doctor",
        ]
    );
    let r = kinds(&peter, ElementType::Responsory)[2];
    assert!(r.text.starts_with("R. In the midst of the Church"));
    assert!(r.text.contains("V. Glory be to the Father"));
    // Preserve Clement's proper responsories (SBB pp. 1074–1075) pending a
    // ruling on the different Matins direction in the 2026 ordo, November 23.
    let clement = compose(Date::new(2027, 11, 23), PrayerForm::Private).unwrap();
    assert_eq!(
        source_refs(&clement, ElementType::Responsory),
        ["proper/st-clement-i/responsory-i", "proper/st-clement-i/responsory-ii", "proper/st-clement-i/responsory-iii",]
    );
    // SBB pp. 127*–132*, 701, 742. Different kinds of saints keep distinct final responsories.
    for (month, day, response) in [
        (1, 14, "doctor"),
        (1, 20, "martyrs"),
        (1, 27, "doctor"),
        (1, 28, "doctor"),
        (2, 1, "martyr"),
        (3, 6, "virgin"),
        (11, 25, "virgin-martyr"),
        (12, 6, "confessor"),
    ] {
        let date = Date::new(2027, month, day);
        let h = compose(date, PrayerForm::Private).unwrap();
        let rs = kinds(&h, ElementType::Responsory);
        assert_eq!(rs.last().unwrap().source_ref, format!("ordinary/matins/lesser-{response}"), "{date}");
        if month == 12 {
            assert_eq!(kinds(&h, ElementType::Lesson)[2].source_ref, "proper/st-nicholas/lesson-iii");
        }
    }
}

#[test]
fn summer_saints_read_the_vita_under_the_single_blessing() {
    // SBB pp. 33, 1*, 818–819, 834–836, 135*. A day within an octave
    // does not displace a Double's single lesson (2026 ordo, May 26–27).
    for (date, id, blessing, response) in [
        (Date::new(2026, 6, 9), "st-columba-iona", "8", "Well done"),
        // The app's existing count stands pending #1016. Both supplements
        // print a single reading (St. Elias.pdf pp. 1–2, gorazd.pdf p. 2).
        (Date::new(2026, 7, 20), "st-elias-prophet", "4", "It came to pass"),
        (Date::new(2026, 9, 4), "st-gorazde-prague", "8", "This is a Martyr"),
        (Date::new(2026, 5, 26), "st-augustine-canterbury", "8", "Well done"),
        (Date::new(2026, 5, 27), "st-bede-venerable", "12", "In the midst"),
        (Date::new(2027, 6, 5), "st-boniface", "12", "Blessed is the man"),
        (Date::new(2027, 10, 14), "st-callistus", "4", "This is a Martyr"),
    ] {
        let h = compose(date, PrayerForm::Deacon).unwrap();
        assert_eq!(source_refs(&h, ElementType::Lesson), [format!("proper/{id}/lesson-iii")], "{date}");
        assert_eq!(source_refs(&h, ElementType::Blessing), [format!("ordinary/matins/blessing-{blessing}")]);
        let rs = kinds(&h, ElementType::Responsory);
        assert_eq!(rs.len(), 1);
        assert!(rs[0].text.starts_with(&format!("R. {response}")), "{date}");
        assert_eq!(rs[0].text.to_lowercase().contains("alleluia"), date.month() == 5 || date.year() == 2027 && date.month() == 6);
        assert!(kinds(&h, ElementType::ShortResponsory).is_empty());
    }
}

#[test]
fn no_ferial_substitution_for_a_missing_short_vita() {
    // A four-part Vita (Supplement 1 pp. 123–124) does not settle which short
    // extract to appoint. The 2026 ordo similarly assigns Catherine a Vita (p. 118).
    for (date, response) in [
        (Date::new(2027, 7, 29), "virgin"),
        (Date::new(2026, 8, 3), "martyr"), // 2026 ordo: R. p. 127*, not the twelve-lesson proper's R. iii.
        (Date::new(2026, 11, 25), "virgin-martyr"),
    ] {
        let h = compose(date, PrayerForm::Private).unwrap();
        assert!(source_refs(&h, ElementType::Rubric).contains(&"ordinary/matins/lesson-placeholder".into()), "{date}");
        assert!(kinds(&h, ElementType::ShortResponsory).is_empty());
        let r = kinds(&h, ElementType::Responsory);
        assert_eq!(r.last().unwrap().source_ref, format!("ordinary/matins/lesser-{response}"), "{date}");
    }
}

#[test]
fn lesser_double_with_common_vigil_or_post_ascension_friday_has_three_lessons() {
    // SBB pp. 1*, 33, 449–450, 476–477. Test actual calendar commemorations.
    for (date, comm, feast, blessing) in [
        (Date::new(2027, 6, 9), "vigil-ascension", "st-columba-iona", "9"),
        (Date::new(2027, 6, 18), "friday-after-ascension-octave", "st-ephrem-syrian", "10"),
    ] {
        let h = compose(date, PrayerForm::Private).unwrap();
        assert_eq!(
            source_refs(&h, ElementType::Lesson),
            [format!("proper/{comm}/lesson-i"), format!("proper/{comm}/lesson-ii"), format!("proper/{feast}/lesson-iii")]
        );
        assert_eq!(kinds(&h, ElementType::Responsory)[1].source_ref, format!("proper/{comm}/responsory-ii"));
        assert_eq!(kinds(&h, ElementType::Blessing)[0].source_ref, format!("ordinary/matins/blessing-{blessing}"));
    }
    let eustace = compose(Date::new(2027, 9, 20), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&eustace, ElementType::Lesson)[0].source_ref, "commons/vigil-apostles/lesson-i");
    assert_eq!(kinds(&eustace, ElementType::Lesson)[1].source_ref, "commons/vigil-apostles/lesson-ii");
    assert_eq!(kinds(&eustace, ElementType::Responsory)[2].source_ref, "ordinary/matins/lesser-martyrs");
}

#[test]
fn lenten_feasts_take_the_ferias_homily_and_the_response_appointed_for_xii() {
    // SBB pp. 22, 748, 755, 761, 773; Supplement 1 p. 87 (Tikhon).
    for (date, week, weekday) in [
        (Date::new(2026, 3, 12), "lent-sunday-2", "thursday"),
        (Date::new(2026, 3, 19), "lent-sunday-3", "thursday"),
        (Date::new(2026, 3, 21), "lent-sunday-3", "saturday"),
        (Date::new(2026, 3, 25), "laetare-sunday", "wednesday"),
        (Date::new(2027, 4, 7), "lent-sunday-3", "wednesday"),
    ] {
        let h = compose(date, PrayerForm::Priest).unwrap();
        assert_eq!(kinds(&h, ElementType::Lesson)[11].source_ref, format!("proper/{week}/lesson-i-{weekday}"), "{date}");
        let last = kinds(&h, ElementType::Responsory)[11];
        assert_eq!(last.source_ref, format!("proper/{week}/responsory-i"), "{date}");
        assert!(last.text.contains("V. Glory be"), "{date}");
        assert_eq!(last.text.lines().nth(2), last.text.lines().last(), "{date}");
        assert_eq!(kinds(&h, ElementType::Blessing)[11].source_ref, "ordinary/matins/blessing-12-other-gospel");
        if date.month() == 4 {
            assert_eq!(homily_and_gospel(&h).1.incipit, "Luke 12:32-37");
        }
    }
    // An earlier Septuagesima feria does not supply a Gospel homily.
    let gregory = compose(Date::new(2027, 3, 12), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&gregory, ElementType::Blessing)[11].source_ref, "ordinary/matins/blessing-12");
}

#[test]
fn feast_responses_follow_the_weekdays_explicit_xii_rubric() {
    for (date, source) in [
        (Date::new(2027, 3, 19), "quinquagesima/responsory-i"),
        (Date::new(2027, 3, 22), "lent-sunday-1/responsory-i-monday"),
        (Date::new(2027, 3, 25), "lent-sunday-1/responsory-i-thursday"),
        (Date::new(2028, 3, 20), "lent-sunday-3/responsory-i-monday"),
        (Date::new(2028, 3, 21), "lent-sunday-3/responsory-i-tuesday"),
        (Date::new(2029, 3, 19), "laetare-sunday/responsory-i-monday"),
        (Date::new(2035, 3, 21), "lent-sunday-1/responsory-i"),
        (Date::new(2039, 3, 19), "lent-sunday-2/responsory-i-saturday"),
    ] {
        let h = compose(date, PrayerForm::Private).unwrap();
        let last = kinds(&h, ElementType::Responsory)[11];
        assert_eq!(last.source_ref, format!("proper/{source}"), "{date}");
        assert_eq!(last.text.matches("V. Glory be").count(), 1, "{date}");
    }
    for (date, source) in [(Date::new(2029, 3, 26), "i-monday"), (Date::new(2051, 4, 25), "i-tuesday"), (Date::new(2027, 4, 23), "ii")] {
        let h = compose(date, PrayerForm::Private).unwrap();
        let last = kinds(&h, ElementType::Responsory)[11];
        assert_eq!(last.source_ref, format!("proper/passion-sunday/responsory-{source}"), "{date}");
        assert!(!last.text.contains("Glory be"));
        assert_eq!(last.text.lines().count(), 4);
        assert_eq!(last.text.lines().next(), last.text.lines().last());
    }
}

#[test]
fn passiontide_sundays_and_ferias_repeat_each_nocturns_last_response() {
    for (day, count) in [(Date::new(2026, 3, 29), 12), (Date::new(2026, 4, 2), 3), (Date::new(2026, 4, 5), 12), (Date::new(2026, 4, 6), 3)]
    {
        let h = compose(day, PrayerForm::Private).unwrap();
        let responses = kinds(&h, ElementType::Responsory);
        assert_eq!(responses.len(), count);
        for (index, rr) in responses.iter().enumerate() {
            let closes = count == index + 1 || (index + 1) % 4 == 0;
            assert_eq!(rr.text.lines().next() == rr.text.lines().last(), closes, "{day}: {}", rr.source_ref);
        }
    }
}

#[test]
fn jerome_takes_the_doctors_responsories_with_his_own_lessons() {
    let h = compose(Date::new(2026, 9, 30), PrayerForm::Private).unwrap();
    let rr = kinds(&h, ElementType::Responsory);
    assert_eq!(rr.len(), 12);
    assert!(rr.iter().all(|e| e.source_ref.starts_with("commons/confessor-doctor/")));
    assert!(rr[1].text.contains("Behold a great priest"));
    assert!(rr[9].text.contains("In the midst of the Church"));
    assert_eq!(kinds(&h, ElementType::Lesson)[4].source_ref, "proper/st-jerome/lesson-v");
}

#[test]
fn saturdays_of_our_lady_use_their_absolution_blessings_and_monthly_reading() {
    // SBB pp. 121*–125*; 2026 ordo Jan 31, May 16, July 11 and Nov 14.
    for (date, n, author) in [
        (Date::new(2027, 1, 16), 3, "S. Ambrose"),
        (Date::new(2027, 2, 6), 3, "S. Jerome"),
        (Date::new(2026, 5, 16), 1, "S. Augustine"),
        (Date::new(2027, 7, 10), 1, "S. Ambrose"),
        (Date::new(2027, 11, 13), 3, "S. Basil"),
    ] {
        let h = compose(date, PrayerForm::Private).unwrap();
        let ls = kinds(&h, ElementType::Lesson);
        assert_eq!(ls.len(), n, "{date}");
        assert_eq!(ls[n - 1].source_ref, format!("proper/saturday-office-bvm/lesson-iii-{:02}", date.month()));
        assert!(ls[n - 1].text.contains(author));
        assert!(source_refs(&h, ElementType::Prayer).contains(&"proper/saturday-office-bvm/absolution-matins".into()));
        let blessings = source_refs(&h, ElementType::Blessing);
        assert_eq!(blessings, super::BVM_BLESSINGS[3 - n..]);
        let rs = kinds(&h, ElementType::Responsory);
        let r = rs.last().unwrap();
        assert!(r.text.starts_with("R. Happy indeed art thou"));
        assert_eq!(r.text.ends_with("Alleluia."), date.month() == 5);
        if date.month() == 11 {
            assert!(rs[0].source_ref.starts_with("proper/historia-november-"));
            assert!(rs[1].source_ref.ends_with("responsory-ii-saturday"));
        }
    }
}

#[test]
fn cecilia_reads_the_feria_and_the_appointed_excerpt_from_her_vita() {
    // 2024 and 2025 ordos, November 22. The short reading on p. 1071
    // joins v and vi of the twelve-lesson office.
    let h = compose(Date::new(2027, 11, 22), PrayerForm::Private).unwrap();
    let lessons = kinds(&h, ElementType::Lesson);
    assert!(lessons[0].source_ref.starts_with("scripture/ferias/november-"));
    assert!(lessons[1].source_ref.starts_with("scripture/ferias/november-"));
    assert_eq!(lessons[2].source_ref, "proper/st-cecilia/lesson-single");
    assert!(lessons[2].text.starts_with("The Virgin Cecilia"));
    assert!(lessons[2].text.ends_with("radiant in heavenly splendour."));
    let rs = kinds(&h, ElementType::Responsory);
    assert!(rs[0].source_ref.ends_with("responsory-i-monday"));
    assert!(rs[1].source_ref.ends_with("responsory-ii-monday"));
    assert_eq!(rs[2].source_ref, "ordinary/matins/lesser-virgin-martyr");
}

fn source_refs(hour: &OfficeHour, kind: ElementType) -> Vec<String> {
    kinds(hour, kind).iter().map(|e| e.source_ref.clone()).collect()
}

#[test]
fn three_lesson_blessings_follow_the_kind_of_office() {
    let blessings = |m, d| source_refs(&compose(Date::new(2026, m, d), PrayerForm::Private).unwrap(), ElementType::Blessing);
    let b = |n: &[&str]| n.iter().map(|k| format!("ordinary/matins/blessing-{k}")).collect::<Vec<_>>();
    // A winter feria reading Scripture takes its weekday's set (Tuesday, Breviary p. 46).
    assert_eq!(blessings(11, 10), b(&["5", "6", "7"]));
    // A Gospel homily takes ix, xi, xii (Breviary p. 32).
    assert_eq!(blessings(2, 26), b(&["9", "11", "12"]));
    assert_eq!(blessings(3, 4), b(&["9", "11", "12"]));
    // Holy Monday reads John and Augustine. Tuesday and Wednesday read Jeremiah
    // with the weekday blessings (Breviary pp. 392–396).
    for (day, citations, set) in [
        (6, ["John 12:1-9", "", ""], ["9", "11", "12"]),
        (7, ["Jer. 11:15-20", "Jer. 12:1-4", "Jer. 12:7-11"], ["5", "6", "7"]),
        (8, ["Jer. 17:13-18", "Jer. 18:13-18", "Jer. 18:19-23"], ["10", "11", "12"]),
    ] {
        let hour = compose(Date::new(2026, 4, day), PrayerForm::Private).unwrap();
        let lessons = kinds(&hour, ElementType::Lesson);
        assert_eq!(lessons.iter().map(|e| e.incipit.as_str()).collect::<Vec<_>>(), citations);
        assert_eq!(source_refs(&hour, ElementType::Blessing), b(&set), "April {day}");
    }
    // A Double in winter: x, the feast's xi, xii (Breviary pp. 32–33).
    assert_eq!(blessings(1, 20), b(&["10", "11-saints", "12"]));
    // A woman saint's feast: "May she whose Feast…" (Breviary p. 33). St. Agnes, 2026-01-21.
    assert_eq!(blessings(1, 21)[10], "ordinary/matins/blessing-11-saint-woman");
}

#[test]
fn weekday_versicles_take_the_season_in_turn() {
    let versicle = |m, d| {
        let hour = compose(Date::new(2026, m, d), PrayerForm::Private).unwrap();
        let n1 = hour.sections.iter().find(|s| s.label == "First Nocturn").unwrap();
        n1.elements.iter().find(|e| e.kind == ElementType::Versicle && e.source_ref.contains("versicle")).unwrap().source_ref.clone()
    };
    let v = |k: &str| format!("ordinary/matins/{k}");
    // Advent's ferial office (Breviary p. 46): Tuesday takes the second Nocturn's versicle.
    assert_eq!(versicle(12, 1), v("nocturn-2-versicle-advent"));
    // A saint's three-lesson office in Advent keeps the weekday's versicle of the year (p. 55).
    assert_eq!(versicle(12, 2), v("nocturn-1-versicle-wednesday"));
    // Lent and Paschaltide (pp. 46, 31).
    assert_eq!(versicle(3, 10), v("nocturn-2-versicle-lent"));
    assert_eq!(versicle(4, 21), v("nocturn-2-versicle-paschal"));
    // Within the Octave of the Ascension (pp. 32, 46).
    assert_eq!(versicle(5, 25), v("nocturn-1-versicle-ascension"));
    assert_eq!(versicle(5, 26), v("nocturn-2-versicle-ascension"));
    // Through the year, the weekday's own (p. 55).
    assert_eq!(versicle(1, 14), v("nocturn-1-versicle-wednesday"));
}

#[test]
fn every_key_the_composer_names_is_validated() {
    // `office validate` checks `required_keys()`; every full key spelled in the composer belongs there.
    let source = include_str!("matins.rs");
    let body = &source[..source.find("pub fn required_keys").unwrap()];
    let required: std::collections::BTreeSet<String> = crate::matins::required_keys().into_iter().collect();
    let mut seen = 0;
    for prefix in ["\"ordinary/matins/", "\"canticles/", "\"psalms/"] {
        for (at, _) in body.match_indices(prefix) {
            let key = body[at + 1..].split('"').next().unwrap();
            if key.contains('{') || key.ends_with('/') || key.ends_with('-') {
                continue; // a weekday/macro prefix, expanded in `required_keys()`
            }
            seen += 1;
            assert!(required.contains(key), "{key} is not in matins::required_keys()");
        }
    }
    assert!(seen > 100);
}

#[test]
fn nocturn_1_keeps_the_breviarys_lesson_divisions_from_advent_to_epiphany() {
    for (date, expected) in [
        (Date::new(2026, 12, 6), ["Isa. 11:1-4a", "Isa. 11:4b-7", "Isa. 11:8-10", "Isa. 11:11-13"]),
        (Date::new(2026, 12, 13), ["Isa. 26:1-3", "Isa. 26:4-6", "Isa. 26:7-10", "Isa. 26:11-14"]),
        (Date::new(2026, 12, 20), ["Isa. 35:1-4", "Isa. 35:5-7", "Isa. 35:8-10", "Isa. 41:1-4"]),
        (Date::new(2026, 12, 25), ["Isa. 9:1-6", "Isa. 40:1-3", "Isa. 40:4-8", "Isa. 52:1-6"]),
        (Date::new(2027, 1, 1), ["Rom. 4:1-5", "Rom. 4:6-8", "Rom. 4:9-12", "Rom. 4:13-17"]),
        (Date::new(2027, 1, 6), ["Isa. 55:1-4", "Isa. 60:1-3", "Isa. 60:4-6", "Isa. 61:10-62:1"]),
    ] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        let lessons = kinds(&hour, ElementType::Lesson);
        assert_eq!(lessons.iter().take(4).map(|l| l.incipit.as_str()).collect::<Vec<_>>(), expected, "{date}");
    }
    let sunday = compose(Date::new(2030, 12, 29), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&sunday, ElementType::Lesson)[0].incipit, "Rom. 1:1-19");
    let advent = compose(Date::new(2026, 11, 29), PrayerForm::Private).unwrap();
    let first = kinds(&advent, ElementType::Lesson)[0];
    assert!(first.text.contains("the Lord"));
    assert!(!first.text.contains("LORD"));
}

#[test]
fn passion_sunday_divides_jeremiah_one_at_the_printed_responsories() {
    // St. Benedict Breviary, pp. 374–375, Nocturn I.
    let hour = compose(MoveableDates::compute(2026).passion_sunday, PrayerForm::Private).unwrap();
    let lessons = kinds(&hour, ElementType::Lesson);
    let expected = [
        ("Jer. 1:1-6", "The words of Jeremiah", "Ah, Lord God! behold, I cannot speak: for I am a child."),
        ("Jer. 1:7-13", "But the Lord said unto me", "the face thereof is toward the north."),
        ("Jer. 1:14-16", "Then the Lord said unto me", "worshipped the works of their own hands."),
        ("Jer. 1:17-19", "Thou therefore gird up thy loins", "saith the Lord, to deliver thee."),
    ];
    for (lesson, (citation, opening, ending)) in lessons[..4].iter().zip(expected) {
        assert_eq!(lesson.incipit, citation);
        assert!(lesson.text.starts_with(opening), "{citation}");
        assert!(lesson.text.ends_with(ending), "{citation}");
        assert!(!lesson.text.contains("LORD"), "{citation}");
    }
}

#[test]
fn palm_sunday_divides_jeremiah_at_the_responsories_and_resumes_at_verse_29() {
    // Passion Sunday begins Jeremiah (Breviary p. 374). Palm Sunday reads
    // chapter 2, with one heading for lessons i–iii and a jump to 29–32 (pp. 387–388).
    let dates = MoveableDates::compute(2026);
    let passion = compose(dates.passion_sunday, PrayerForm::Private).unwrap();
    assert_eq!(kinds(&passion, ElementType::Lesson)[0].source_ref, "scripture/initia/passion-sunday-i");

    let palm = compose(dates.palm_sunday, PrayerForm::Private).unwrap();
    let lessons = kinds(&palm, ElementType::Lesson);
    let expected = [
        ("Jer. 2:12-15", "Be astonished, O ye heavens", "burned without inhabitant."),
        ("Jer. 2:16-19", "Also the children of Noph", "saith the Lord God of hosts."),
        ("Jer. 2:20-22", "For of old time I have broken thy yoke", "saith the Lord God."),
        ("Jer. 2:29-32", "Wherefore will ye plead with me?", "forgotten me days without number."),
    ];
    for (lesson, (citation, opening, ending)) in lessons[..4].iter().zip(expected) {
        assert_eq!(lesson.incipit, citation);
        assert!(lesson.text.starts_with(opening), "{citation}");
        assert!(lesson.text.ends_with(ending), "{citation}");
    }
    assert!(lessons[2].text.contains("Yet I planted thee a noble vine"));
}

#[test]
fn nocturn_1_distinguishes_common_lessons_and_proper_exceptions() {
    for (date, first, last) in [
        (Date::new(2026, 4, 23), "Wisdom 5:1-4", "Wisdom 5:17-20"),
        (Date::new(2026, 8, 10), "Ecclus. 51:1, 2", "Ecclus. 51:9-12"),
        (Date::new(2026, 8, 16), "Ecclus. 31:8-11", "Ecclus. 34:13-17"),
        (Date::new(2026, 8, 29), "Jer. 1:1-3", "Jer. 1:17-19"),
        (Date::new(2026, 9, 30), "Ecclus. 39:1b-4a", "Ecclus. 39:8-10"),
        (Date::new(2026, 10, 5), "Rom. 8:12-19", "Rom. 8:35-39"),
        (Date::new(2026, 11, 9), "2 Chron. 7:1-3", "2 Chron. 7:11-16"),
        (Date::new(2026, 11, 11), "1 Tim. 3:1-4", "Titus 2:1-8"),
        (Date::new(2027, 1, 21), "Ecclus. 51:1, 2", "Ecclus. 51:9-12"),
    ] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        let lessons = kinds(&hour, ElementType::Lesson);
        assert_eq!(lessons[0].incipit, first, "{date}");
        assert_eq!(lessons[3].incipit, last, "{date}");
    }
    let maurus = compose(Date::new(2027, 1, 15), PrayerForm::Private).unwrap();
    let lessons = kinds(&maurus, ElementType::Lesson);
    let responses = kinds(&maurus, ElementType::Responsory);
    for (idx, roman) in ["i", "ii", "iii", "iv"].iter().enumerate() {
        assert_eq!(lessons[idx].source_ref, format!("proper/st-benedict/lesson-{roman}"));
        assert_eq!(responses[idx].source_ref, format!("commons/confessor/responsory-{roman}"));
    }
}

#[test]
fn ambrose_reads_the_four_divisions_of_the_occurring_feria_and_its_responsories() {
    // St. Benedict Breviary pp. 104–105, 109–112, 117–120, 682.
    for (year, expected, fourth) in [
        (2026, ["13:1-4a", "13:4b-6", "13:7, 8", "13:9-11"], "Behold I the Lord your God"),
        (2027, ["13:22b-14:1", "14:2", "14:3-6", "14:12-15"], "Behold, the days come"),
        (2033, ["16:1, 2", "16:3, 4a", "16:4b-6", "16:7, 8"], "O thou city of Jerusalem"),
        (2028, ["4:1", "4:2, 3", "5:1-4", "5:5-7"], "O my Lord, send"),
        (2029, ["6:1-3", "6:4, 5", "6:6, 7", "6:8-10"], "Sing, O heavens"),
        (2030, ["7:1-3", "7:4-7", "7:10-12", "7:13-15"], "There shall no stranger"),
    ] {
        let hour = compose(Date::new(year, 12, 7), PrayerForm::Private).unwrap();
        let lessons = kinds(&hour, ElementType::Lesson);
        let responses = kinds(&hour, ElementType::Responsory);
        for (idx, passage) in expected.iter().enumerate() {
            assert_eq!(lessons[idx].incipit, format!("Isa. {passage}"), "{year}");
            assert!(responses[idx].source_ref.starts_with("proper/advent-sunday-"), "{year}");
            assert_eq!(responses[idx].text.contains("Glory be to the Father"), idx == 3, "{year}");
        }
        assert!(responses[3].text.contains(fourth), "{year}");
        assert_eq!(lessons[4].source_ref, "proper/st-ambrose/lesson-v");
    }
    let sunday = compose(Date::new(2031, 12, 7), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&sunday, ElementType::Lesson)[0].source_ref, "scripture/sundays/advent-2-i");
}

#[test]
fn clement_reads_the_beginning_of_nahum_on_monday_of_november_v() {
    // The 2026 ordo appoints the feria's lessons on November 23 (SBB p. 632).
    let hour = compose(Date::new(2026, 11, 23), PrayerForm::Private).unwrap();
    let lessons = kinds(&hour, ElementType::Lesson);
    assert_eq!(lessons[0].incipit, "Nah. 1:1-4a");
    assert!(lessons[1].text.starts_with("Bashan languisheth"));
    assert_eq!(lessons[2].source_ref, "proper/st-clement-i/lesson-iii");
}

#[test]
fn weekday_nativity_sunday_reads_the_three_part_homily_and_its_responsories() {
    // 2026 ordo December 29, St. Benedict Breviary pp. 182, 186–187.
    let hour = compose(Date::new(2026, 12, 29), PrayerForm::Private).unwrap();
    let lessons = kinds(&hour, ElementType::Lesson);
    assert_eq!(lessons.len(), 3);
    assert_eq!(lessons[0].incipit, "Matt. 1:18");
    assert!(lessons[0].text.contains("Homily by S. Chrysostom"));
    assert!(lessons[1].text.starts_with("And the Angel proceeds"));
    assert!(lessons[1].text.ends_with("the oracle was wafted from above."));
    assert_eq!(
        lessons[1].source_refs,
        ["proper/nativity-sunday-within-octave/book-lesson-x", "proper/nativity-sunday-within-octave/book-lesson-xi"]
    );
    assert!(lessons[2].text.starts_with("What then saith this oracle?"));
    assert_eq!(
        source_refs(&hour, ElementType::Blessing),
        ["ordinary/matins/blessing-9", "ordinary/matins/blessing-11", "ordinary/matins/blessing-12"]
    );
    let responses = kinds(&hour, ElementType::Responsory);
    assert_eq!(responses.len(), 3);
    for (idx, first) in ["In the beginning was the Word", "And the Word was made flesh", "Unto us a Child is born"].iter().enumerate() {
        assert!(responses[idx].text.contains(first));
        assert_eq!(responses[idx].text.contains("Glory be to the Father"), idx == 2);
    }

    // The same date on an actual Sunday keeps Romans I and the full Sunday office.
    let sunday = compose(Date::new(2030, 12, 29), PrayerForm::Private).unwrap();
    let lessons = kinds(&sunday, ElementType::Lesson);
    assert_eq!(lessons[0].incipit, "Rom. 1:1-19");
    assert_eq!(lessons[8].incipit, "Luke 2:33");
    assert_eq!(source_refs(&sunday, ElementType::Blessing).len(), 12);
}

#[test]
fn sylvester_resumes_romans_only_after_a_weekday_nativity_sunday() {
    // St. Benedict Breviary pp. 182–183, 192–193. December 31 is Thursday
    // in 2026 and Tuesday in 2030, after the two offices tested above.
    let transferred = compose(Date::new(2026, 12, 31), PrayerForm::Private).unwrap();
    let lessons = kinds(&transferred, ElementType::Lesson);
    let responses = kinds(&transferred, ElementType::Responsory);
    for (idx, roman) in ["i", "ii"].iter().enumerate() {
        assert_eq!(lessons[idx].source_ref, format!("proper/nativity-sunday-within-octave/lesson-{roman}"));
        assert_eq!(responses[idx].source_ref, format!("proper/nativity-sunday-within-octave/responsory-{roman}"));
    }
    assert_eq!(lessons[0].incipit, "Rom. 1:1-19");
    assert_eq!(lessons[2].source_ref, "proper/st-sylvester/lesson-iii");
    assert!(transferred.decisions.iter().any(|d| d.rule == "matins:initium-transfer"));

    let ordinary = compose(Date::new(2030, 12, 31), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&ordinary, ElementType::Lesson)[0].incipit, "Rom. 2:1-13");
    assert!(!ordinary.decisions.iter().any(|d| d.rule == "matins:initium-transfer"));
}

#[test]
fn nocturn_1_renders_kjv_initia_on_major_sundays_and_feasts() {
    let m = MoveableDates::compute(2026);
    for (date, expected_prefix, expected_book) in [
        (m.advent1, "scripture/initia/advent-1", "Isa. 1:1-3"),
        (m.easter, "scripture/initia/easter-sunday", "Rom. 6:2-4"),
        (Date::new(2026, 8, 2), "scripture/initia/august-1", "Prov. 1:1-6"),
        (Date::new(2026, 8, 30), "scripture/initia/september-1", "Job 1:1-3"),
        (Date::new(2026, 10, 4), "scripture/initia/october-1", "1 Macc. 1:1-3"),
    ] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        let lessons: Vec<_> = kinds(&hour, ElementType::Lesson).into_iter().filter(|e| e.slot_ref.starts_with("lesson-")).collect();
        assert!(lessons.len() >= 4, "{date}");
        assert_eq!(lessons[0].label, "Lesson I");
        assert_eq!(lessons[0].incipit, expected_book);
        assert_eq!(lessons[0].source_ref, format!("{expected_prefix}-i"));
        assert_eq!(lessons[3].label, "Lesson IV");
        assert_eq!(lessons[3].source_ref, format!("{expected_prefix}-iv"));
        assert!(hour.decisions.iter().any(|d| d.rule == "matins:scripture-cycle"));
    }
}

#[test]
fn matins_announces_each_homily_and_only_clergy_greet_before_the_gospel() {
    // St. Benedict Breviary pp. 23, 100, 162–164, 392.
    for form in PrayerForm::ALL {
        let hour = compose(Date::new(2026, 11, 29), form).unwrap();
        let gospel = &hour.sections.iter().find(|s| s.label == "The Holy Gospel").unwrap().elements;
        let announcement = usize::from(form != PrayerForm::Private);
        assert_eq!(gospel[announcement].slot_ref, "gospel-announcement");
        if form != PrayerForm::Private {
            assert_eq!(gospel[0].source_ref, "shared/leader/greeting-clergy");
            assert_eq!(gospel[0].text, "V. The Lord be with you.\nR. And with thy spirit.");
        }
        let third = &hour.sections.iter().find(|s| s.label == "Third Nocturn").unwrap().elements;
        let ix = third.iter().position(|e| e.slot_ref == "lesson-ix").unwrap();
        assert_eq!(third[ix - 2].kind, ElementType::Blessing);
        assert_eq!(third[ix - 1].text, "The Lesson from the Holy Gospel according to S. Luke.");
        assert_eq!(third.iter().filter(|e| e.slot_ref == "homily-announcement").count(), 1);
    }
    // Septuagesima omits the Te Deum, but still greets before the Gospel.
    let septuagesima = compose(Date::new(2026, 2, 8), PrayerForm::Priest).unwrap();
    assert!(!septuagesima.sections.iter().any(|s| s.label == "Te Deum"));
    let gospel = septuagesima.sections.iter().find(|s| s.label == "The Holy Gospel").unwrap();
    assert_eq!(gospel.elements[0].source_ref, "shared/leader/greeting-clergy");
    assert_eq!(gospel.elements[1].slot_ref, "gospel-announcement");
    for (date, slots) in [
        (Date::new(2026, 12, 25), &["lesson-ix", "lesson-x", "lesson-xi", "lesson-xii"][..]),
        (Date::new(2026, 4, 6), &["lesson-i"][..]),
        (Date::new(2026, 11, 2), &[][..]),
    ] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        let announced: Vec<_> = hour
            .sections
            .iter()
            .flat_map(|s| s.elements.windows(2))
            .filter(|pair| pair[0].slot_ref == "homily-announcement")
            .map(|pair| pair[1].slot_ref.as_str())
            .collect();
        assert_eq!(announced, slots, "{date}");
    }
}

#[test]
fn matins_gospel_renders_after_te_deum_on_sundays_and_feasts() {
    let m = MoveableDates::compute(2026);
    for (date, expected_key, expected_evangelist) in [
        (Date::new(2026, 12, 25), "scripture/gospels/christmas", "S. Matthew"),
        (m.easter, "scripture/gospels/easter-sunday", "S. Mark"),
        (m.low_sunday, "scripture/gospels/low-sunday", "S. John"),
        (m.pentecost, "scripture/gospels/pentecost-sunday", "S. John"),
        (m.trinity_sunday, "scripture/gospels/trinity-sunday", "S. John"),
        (m.advent1.add_days(-7), "scripture/gospels/pentecost-last", "S. Matthew"),
    ] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        let gospels: Vec<_> = kinds(&hour, ElementType::Lesson).into_iter().filter(|e| e.slot_ref == "matins-gospel").collect();
        assert_eq!(gospels.len(), 1, "{date}");
        assert!(gospels[0].label.is_empty(), "{date}: Gospel section supplies the heading");
        assert_eq!(gospels[0].source_ref, expected_key);
        let td_idx = hour.sections.iter().position(|s| s.label == "Te Deum").unwrap();
        let gospel_idx = hour.sections.iter().position(|s| s.label == "The Holy Gospel").unwrap();
        assert_eq!(gospel_idx, td_idx + 1, "{date}: The Holy Gospel follows Te Deum");
        let section = &hour.sections[gospel_idx];
        assert!(
            section.elements.iter().any(|e| e.text.contains(expected_evangelist) && e.text.contains("Glory be to thee, O Lord.")),
            "{date}: missing Gospel announcement for {expected_evangelist}"
        );
        assert!(gospels[0].text.ends_with("\nR. Amen."), "{date}: missing R. Amen.");
        assert!(hour.decisions.iter().any(|d| d.rule == "matins:gospel" && d.outcome == expected_key));
    }
}

/// The Lesson ix and the Gospel read after the Te Deum.
fn homily_and_gospel(hour: &OfficeHour) -> (&liturgy::OfficeElement, &liturgy::OfficeElement) {
    let lessons = kinds(hour, ElementType::Lesson);
    let ix = *lessons.iter().find(|e| e.slot_ref == "lesson-ix").expect("Lesson ix");
    let gospel = *lessons.iter().find(|e| e.slot_ref == "matins-gospel").expect("Matins Gospel");
    (ix, gospel)
}

#[test]
fn matins_gospel_is_the_gospel_of_the_homily() {
    // Breviary Supplemental, December 8. IX opens the genealogy before
    // Augustine's homily. The full genealogy follows the Te Deum.
    let dec8 = compose(Date::new(2026, 12, 8), PrayerForm::Private).unwrap();
    let (ix, gospel) = homily_and_gospel(&dec8);
    assert_eq!(ix.incipit, "Matt. 1:1, 2");
    assert!(ix.text.contains("And the rest.") && ix.text.contains("Augustine"));
    assert_eq!(gospel.incipit, "Matt. 1:1-16");
    assert_eq!(gospel.source_ref, "scripture/gospels/conception-bvm");
    assert!(gospel.text.contains("Joseph the husband of Mary"));
    let dec8_section = dec8.sections.iter().find(|s| s.label == "The Holy Gospel").unwrap();
    assert!(dec8_section.elements[0].text.starts_with("V. The Beginning of the holy Gospel according to S. Matthew."));
    // St. Stephen: Matt. 23:34-39 (p. 170), not the Common of a Martyr's.
    let dec26 = compose(Date::new(2026, 12, 26), PrayerForm::Private).unwrap();
    assert_eq!(homily_and_gospel(&dec26).1.incipit, "Matt. 23:34-39");
    // Christmas: "The Beginning of the holy Gospel according to S. Matthew", 1:1-16 (p. 164).
    let xmas = compose(Date::new(2026, 12, 25), PrayerForm::Private).unwrap();
    assert_eq!(homily_and_gospel(&xmas).1.incipit, "Matt. 1:1-16");
    let xmas_section = xmas.sections.iter().find(|s| s.label == "The Holy Gospel").unwrap();
    assert!(xmas_section.elements[0].text.starts_with("V. The Beginning of the holy Gospel according to S. Matthew."));
}

#[test]
fn advent_sundays_read_the_western_rite_homilies() {
    // Western Rite Supplement p. (4): each Advent Sunday reads the Gospel and Homily the book
    // prints for the next; Advent IV reads the Supplement's own. The 2026 ordo: Advent I
    // "Lessons ix-xii (115f)", II "(127f)", III "(139f)", IV "p. (4-5)". Responsories stay.
    let m = MoveableDates::compute(2026);
    for (week, citation, gospel) in [
        (0, "Luke 21:25", "scripture/gospels/advent-1"),
        (1, "Matt. 11:2, 3", "scripture/gospels/advent-2"),
        (2, "John 1:19", "scripture/gospels/advent-3"),
        (3, "Luke 3:1", "scripture/gospels/advent-4"),
    ] {
        let date = m.advent1.add_days(7 * week);
        let hour = compose(date, PrayerForm::Private).unwrap();
        let (ix, g) = homily_and_gospel(&hour);
        assert_eq!(ix.incipit, citation, "{date}");
        assert_eq!(g.source_ref, gospel, "{date}");
        let n = week + 1;
        let resp_ix = kinds(&hour, ElementType::Responsory).into_iter().find(|e| e.slot_ref == "responsory-ix").unwrap();
        assert!(resp_ix.source_ref.starts_with(&format!("proper/advent-sunday-{n}/")), "{date}: {}", resp_ix.source_ref);
    }
}

#[test]
fn every_twelve_lesson_gospel_reads_the_homily_verse() {
    use crate::lectionary::GospelCitation;
    let mut wrong = Vec::new();
    for year in [2026, 2027, 2030] {
        let moveable = MoveableDates::compute(year);
        for day in year_days(year) {
            let id = day.celebration.as_deref().map_or("", |c| c.id.as_str()).to_string();
            let hour = engine().compose_hour("matins", &day, &moveable, PrayerForm::Private).unwrap();
            let lessons = kinds(&hour, ElementType::Lesson);
            let (Some(ix), Some(g)) =
                (lessons.iter().find(|e| e.slot_ref == "lesson-ix"), lessons.iter().find(|e| e.slot_ref == "matins-gospel"))
            else {
                continue;
            };
            let (Some(homily), Some(gospel)) = (GospelCitation::parse(&ix.incipit), GospelCitation::parse(&g.incipit)) else {
                continue;
            };
            if !gospel.covers_start_of(&homily) {
                wrong.push(format!("{} {id}: Lesson ix {} but Gospel {}", day.date, ix.incipit, g.incipit));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn paschal_sundays_use_the_four_printed_first_nocturn_divisions() {
    // Breviary pp. 424–425, 429–431, 434–436, 439–440, 444–445.
    for (date, expected) in [
        (Date::new(2026, 4, 19), ["Col. 3:1-4", "Col. 3:5-8", "Col. 3:9-13", "Col. 3:14-17"]),
        (Date::new(2026, 4, 26), ["Acts 1:1-8", "Acts 1:9-14", "Acts 1:15-20", "Acts 1:21-26"]),
        (Date::new(2027, 5, 23), ["Rev. 1:1-6", "Rev. 1:7-11", "Rev. 1:12-15", "Rev. 1:16-19"]),
        (Date::new(2026, 5, 10), ["James 1:1-4", "James 1:5-7", "James 1:8-11", "James 1:12-16"]),
        (Date::new(2026, 5, 17), ["1 Pet. 1:1-5", "1 Pet. 1:6-12", "2 Pet. 1:1-4", "2 Pet. 1:5-9"]),
        // Ascension used to alias the Low Sunday text.
        (Date::new(2026, 5, 21), ["Acts 1:1-3", "Acts 1:4-8", "Acts 1:9-11", "Acts 1:12-14"]),
    ] {
        let h = compose(date, PrayerForm::Private).unwrap();
        let lessons = kinds(&h, ElementType::Lesson);
        assert_eq!(lessons[..4].iter().map(|e| e.incipit.as_str()).collect::<Vec<_>>(), expected, "{date}");
    }
}

#[test]
fn resumed_paschal_readings_take_sunday_responses_and_close_with_gloria() {
    // The transfer itself awaits #1038. Under the current choice, XXIX.2
    // and XXX.2,6 give the Sunday responses and the Gloria after iii.
    for (year, week, last) in [(2026, 3, "Rev. 1:11-15"), (2037, 4, "James 1:9-12")] {
        let hour = compose(Date::new(year, 5, 4), PrayerForm::Private).unwrap();
        assert_eq!(kinds(&hour, ElementType::Lesson)[2].incipit, last);
        let responses = kinds(&hour, ElementType::Responsory);
        assert_eq!(responses.len(), 3);
        for (response, slot) in responses.iter().zip(["i", "ii", "iii-resumed"]) {
            assert_eq!(response.source_ref, format!("proper/easter-sunday-{week}/responsory-{slot}"));
            assert_eq!(response.text.contains("V. Glory be"), slot == "iii-resumed");
        }
        assert_eq!(responses[2].text.lines().nth(2), responses[2].text.lines().last());
    }

    let feria = compose(Date::new(2026, 5, 5), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&feria, ElementType::Lesson).len(), 1);
    let sunday = compose(Date::new(2026, 5, 10), PrayerForm::Private).unwrap();
    let responses = kinds(&sunday, ElementType::Responsory);
    assert_eq!(responses[2].source_ref, "proper/easter-sunday-4/responsory-iii");
    assert!(!responses[2].text.contains("V. Glory be"));
    assert!(responses[3].text.contains("V. Glory be"));
}

#[test]
fn impeded_sunday_initium_renders_three_lessons_on_resuming_weekday() {
    // 2026-11-03 (Tuesday after All Saints Sunday + All Souls Monday) resumes Ezekiel's initium.
    let nov3 = compose(Date::new(2026, 11, 3), PrayerForm::Private).unwrap();
    let lessons = kinds(&nov3, ElementType::Lesson);
    assert_eq!(lessons.len(), 3);
    assert_eq!(lessons[0].source_ref, "scripture/initia/november-1-i");
    assert_eq!(lessons[2].source_ref, "scripture/initia/november-1-iii");
    assert!(nov3.decisions.iter().any(|d| d.rule == "matins:initium-transfer"));

    // 2031-08-25 (summer Monday after St. Bartholomew Sunday impedes Wisdom initium) upgrades to 3 lessons.
    let aug25 = compose(Date::new(2031, 8, 25), PrayerForm::Private).unwrap();
    assert!(aug25.decisions.iter().any(|d| d.rule == "context:office-form" && d.outcome == "three-lesson"));
    assert!(aug25.decisions.iter().any(|d| d.rule == "matins:initium-transfer"));
}

#[test]
fn seasonal_invitatories_and_hymns_follow_breviary_routing() {
    let m = MoveableDates::compute(2026);
    let inv = |d| kinds(&compose(d, PrayerForm::Private).unwrap(), ElementType::Invitatory)[0].source_ref.clone();
    let hymn = |d| kinds(&compose(d, PrayerForm::Private).unwrap(), ElementType::Hymn)[0].source_ref.clone();

    // Advent Sunday & feria.
    assert_eq!(inv(m.advent1), "ordinary/matins/invitatory-advent");
    assert_eq!(hymn(m.advent1), "ordinary/matins/hymn-advent");
    assert_eq!(inv(Date::new(2026, 12, 1)), "ordinary/matins/invitatory-advent");
    assert_eq!(hymn(Date::new(2026, 12, 1)), "ordinary/matins/hymn-advent");

    // Christmas, Circumcision, Vigil of Epiphany, and Epiphany.
    assert_eq!(inv(Date::new(2026, 12, 25)), "ordinary/matins/invitatory-christmas");
    assert_eq!(hymn(Date::new(2026, 12, 25)), "ordinary/matins/hymn-christmas");
    assert_eq!(inv(Date::new(2026, 1, 1)), "ordinary/matins/invitatory-christmas");
    assert_eq!(hymn(Date::new(2026, 1, 1)), "ordinary/matins/hymn-christmas");
    assert_eq!(inv(Date::new(2026, 1, 5)), "ordinary/matins/invitatory-christmas");
    assert_eq!(hymn(Date::new(2026, 1, 5)), "ordinary/matins/hymn-christmas");
    assert_eq!(inv(Date::new(2026, 1, 6)), "ordinary/matins/invitatory-epiphany");
    assert_eq!(hymn(Date::new(2026, 1, 6)), "ordinary/matins/hymn-epiphany");

    // Sanctoral feasts within octaves are NOT clobbered by Christmas/Ascension/Corpus Christi.
    assert_ne!(inv(Date::new(2026, 12, 26)), "ordinary/matins/invitatory-christmas");
    assert_ne!(hymn(Date::new(2026, 12, 26)), "ordinary/matins/hymn-christmas");
    assert_ne!(inv(Date::new(2026, 5, 26)), "ordinary/matins/invitatory-ascension");
    assert_ne!(hymn(Date::new(2026, 5, 26)), "ordinary/matins/hymn-ascension");

    // Ash Wednesday keeps weekday Psalter; Lent I Sunday & Lenten feria use Lent proper.
    assert_eq!(inv(m.ash_wednesday), "ordinary/matins/invitatory-wednesday");
    assert_eq!(hymn(m.ash_wednesday), "ordinary/matins/hymn-wednesday");
    assert_eq!(inv(m.lent1), "ordinary/matins/invitatory-lent-sunday");
    assert_eq!(hymn(m.lent1), "ordinary/matins/hymn-lent");
    assert_eq!(inv(m.lent1.add_days(1)), "ordinary/matins/invitatory-monday");
    assert_eq!(hymn(m.lent1.add_days(1)), "ordinary/matins/hymn-lent");

    // Passiontide, Easter, Low Sunday, Paschal feria, Ascension, Pentecost, Trinity, Corpus Christi.
    assert_eq!(inv(m.passion_sunday), "ordinary/matins/invitatory-passiontide");
    assert_eq!(hymn(m.passion_sunday), "ordinary/matins/hymn-passiontide");
    assert_eq!(inv(m.easter), "ordinary/matins/invitatory-easter");
    assert_eq!(hymn(m.easter), "ordinary/matins/hymn-easter");
    assert_eq!(inv(m.low_sunday), "ordinary/matins/invitatory-easter");
    assert_eq!(hymn(m.low_sunday), "ordinary/matins/hymn-easter");
    assert_eq!(inv(Date::new(2026, 4, 21)), "ordinary/matins/invitatory-paschal-feria");
    assert_eq!(hymn(Date::new(2026, 4, 21)), "ordinary/matins/hymn-easter");
    assert_eq!(inv(m.ascension), "ordinary/matins/invitatory-ascension");
    assert_eq!(hymn(m.ascension), "ordinary/matins/hymn-ascension");
    assert_eq!(inv(m.ascension.add_days(8)), "ordinary/matins/invitatory-ascension");
    assert_eq!(hymn(m.ascension.add_days(8)), "ordinary/matins/hymn-ascension");
    assert_eq!(inv(m.pentecost), "ordinary/matins/invitatory-pentecost");
    assert_eq!(hymn(m.pentecost), "ordinary/matins/hymn-pentecost");
    assert_eq!(inv(m.trinity_sunday), "ordinary/matins/invitatory-trinity");
    assert_eq!(inv(m.corpus_christi), "ordinary/matins/invitatory-corpus-christi");
    assert_eq!(hymn(m.corpus_christi), "ordinary/matins/hymn-corpus-christi");
}

/// The Common hymns' endings at Matins are the St. Benedict Breviary's: St Stephen's takes the
/// Christmas ending (p. 166), the Apostles' and the Many Martyrs' Aeterna Christi munera keep
/// theirs, which "is never changed" (pp. 33*, 53*), and Paschaltide's Apostles' and One Martyr's
/// hymns end "Ascending o'er the stars today" from Ascension until Pentecost (pp. 41*, 62*).
#[test]
fn common_hymn_endings_follow_the_breviary() {
    let hymn = |y, m, d| kinds(&compose(Date::new(y, m, d), PrayerForm::Private).unwrap(), ElementType::Hymn)[0].clone();
    const VIRGIN_BORN: &str = "O Jesu, Virgin-born, to thee;";
    const ASCENDING: &str = "Ascending o'er the stars to-day;";

    let stephen = hymn(2026, 12, 26);
    assert_eq!(stephen.source_ref, "ordinary/matins/hymn-common-martyr");
    assert!(stephen.text.contains(VIRGIN_BORN), "{}", stephen.text);

    for (y, m, d) in [(2026, 12, 27), (2028, 1, 3)] {
        let h = hymn(y, m, d);
        assert_eq!(h.source_ref, "ordinary/matins/hymn-common-apostles");
        assert!(h.text.contains("To thee, Redeemer, now we cry,") && !h.text.contains(VIRGIN_BORN), "{y}-{m}-{d}: {}", h.text);
    }

    // St Mark before the Ascension keeps the printed Paschal ending; St Barnabas (2027) and
    // St Boniface (2038) after it take the Ascensiontide ending.
    let mark = hymn(2026, 4, 25);
    assert!(mark.text.contains("All praise be thine, O risen Lord,") && !mark.text.contains(ASCENDING), "{}", mark.text);
    let barnabas = hymn(2027, 6, 11);
    assert_eq!(barnabas.source_ref, "ordinary/matins/hymn-common-apostles-pt");
    assert!(barnabas.text.contains("O Lord of all with us abide"), "{}", barnabas.text);
    assert!(barnabas.text.contains(ASCENDING) && !barnabas.text.contains("O risen Lord"), "{}", barnabas.text);
    let boniface = hymn(2038, 6, 5);
    assert_eq!(boniface.source_ref, "ordinary/matins/hymn-common-martyr-pt");
    assert!(boniface.text.contains(ASCENDING) && !boniface.text.contains("dead, again dost live"), "{}", boniface.text);
}

#[test]
fn common_of_saints_invitatories_hymns_and_epiphany_octave_gospel() {
    let inv = |m, d| kinds(&compose(Date::new(2026, m, d), PrayerForm::Private).unwrap(), ElementType::Invitatory)[0].source_ref.clone();
    let hymn = |m, d| kinds(&compose(Date::new(2026, m, d), PrayerForm::Private).unwrap(), ElementType::Hymn)[0].source_ref.clone();

    // Apostles & Evangelists: out of Paschaltide vs. in Paschaltide.
    assert_eq!(inv(6, 29), "ordinary/matins/invitatory-common-apostles");
    assert_eq!(hymn(6, 29), "ordinary/matins/hymn-common-apostles");
    let mark = compose(Date::new(2026, 4, 25), PrayerForm::Private).unwrap();
    let mark_inv = kinds(&mark, ElementType::Invitatory)[0];
    assert_eq!(mark_inv.source_ref, "ordinary/matins/invitatory-common-apostles");
    assert!(mark_inv.text.contains("O come, let us worship, alleluia."));
    assert_eq!(kinds(&mark, ElementType::Hymn)[0].source_ref, "ordinary/matins/hymn-common-apostles-pt");

    // Martyrs: out of Paschaltide vs. in Paschaltide (Paschal doxology); St. Laurence has proper invitatory (#1073).
    assert_eq!(inv(6, 22), "ordinary/matins/invitatory-common-martyrs");
    assert_eq!(hymn(6, 22), "ordinary/matins/hymn-common-martyr");
    assert_eq!(inv(8, 10), "proper/st-lawrence/invitatory");
    assert_eq!(hymn(8, 10), "ordinary/matins/hymn-common-martyr");
    assert_eq!(inv(4, 23), "ordinary/matins/invitatory-common-martyrs-pt");
    assert_eq!(hymn(4, 23), "ordinary/matins/hymn-common-martyr-pt");

    // Octave Day of Holy Innocents (2027-01-04, Monday) is plural Martyrs, not singular Martyr,
    // and takes the "Invitatory & Hymn of Feast" (SBB p. 213): the Common's Invitatory, Audit tyrannus.
    let jan4_2027 = compose(Date::new(2027, 1, 4), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&jan4_2027, ElementType::Invitatory)[0].source_ref, "ordinary/matins/invitatory-common-martyrs");
    assert_eq!(kinds(&jan4_2027, ElementType::Hymn)[0].source_ref, "proper/octave-day-holy-innocents/hymn-matins");

    // Saturday Office of BVM (Jul 11) uses Saturday BVM invitatory + Common BVM hymn.
    assert_eq!(inv(7, 11), "ordinary/matins/invitatory-saturday-bvm");
    assert_eq!(hymn(7, 11), "ordinary/matins/hymn-common-bvm");

    // SS. Joachim & Anne (Jul 26) uses its proper Invitatory & Hymn (SBB p. 917).
    let anne = compose(Date::new(2027, 7, 26), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&anne, ElementType::Invitatory)[0].source_ref, "proper/st-anne/invitatory");
    assert_eq!(kinds(&anne, ElementType::Hymn)[0].source_ref, "proper/st-anne/hymn-matins");

    // Holy Women invitatory substitutes the saint's proper name for "N." (#1042).
    let magdalene = compose(Date::new(2026, 7, 22), PrayerForm::Private).unwrap();
    let mag_inv = kinds(&magdalene, ElementType::Invitatory)[0];
    assert_eq!(mag_inv.source_ref, "ordinary/matins/invitatory-common-holy-women");
    assert!(!mag_inv.text.contains("N."));
    assert!(mag_inv.text.contains("Mary Magdalene"));

    let perpetua = compose(Date::new(2027, 3, 6), PrayerForm::Private).unwrap();
    let perp_inv = kinds(&perpetua, ElementType::Invitatory)[0];
    assert_eq!(perp_inv.source_ref, "ordinary/matins/invitatory-common-holy-women");
    assert!(!perp_inv.text.contains("N."));
    assert!(perp_inv.text.contains("Perpetua and Felicitas"));

    // Confessors (St. Martin, Nov 11, uses proper Invitatory + Common Hymn), Dedication, BVM, and All Saints + Octave.
    assert_eq!(inv(11, 11), "proper/st-martin-tours/invitatory");
    assert_eq!(hymn(11, 11), "ordinary/matins/hymn-common-confessor");
    assert_eq!(inv(11, 9), "ordinary/matins/invitatory-common-dedication");
    assert_eq!(hymn(11, 9), "ordinary/matins/hymn-common-dedication");
    assert_eq!(inv(9, 8), "proper/nativity-bvm/invitatory");
    assert_eq!(hymn(9, 8), "ordinary/matins/hymn-common-bvm");
    assert_eq!(inv(11, 21), "ordinary/matins/invitatory-common-bvm");
    assert_eq!(inv(11, 1), "proper/all-saints/invitatory");
    assert_eq!(hymn(11, 1), "proper/all-saints/hymn-matins");
    assert_eq!(inv(11, 3), "proper/all-saints/invitatory");
    assert_eq!(hymn(11, 3), "proper/all-saints/hymn-matins");

    // Feasts of Our Lord, the Cross and the Angels say their own Invitatory and Hymn, not the
    // weekday's or Sunday's (#1073): Transfiguration (SBB p. 928), the Exaltation (p. 973, the
    // Hymn "as for May 3") and Trinity Sunday's Hymn (p. 506).
    assert_eq!(inv(8, 6), "proper/transfiguration/invitatory");
    assert_eq!(hymn(8, 6), "proper/transfiguration/hymn-matins");
    assert_eq!(inv(9, 14), "proper/exaltation-holy-cross/invitatory");
    assert_eq!(hymn(9, 14), "proper/exaltation-holy-cross/hymn-matins");
    assert_eq!(inv(6, 7), "ordinary/matins/invitatory-trinity");
    assert_eq!(hymn(6, 7), "proper/trinity-sunday/hymn-matins");

    // Sundays after Easter take Easter's Invitatory; Vigil of Nativity takes its proper Invitatory (#1041).
    assert_eq!(inv(4, 26), "ordinary/matins/invitatory-easter");
    assert_eq!(inv(5, 10), "ordinary/matins/invitatory-easter");
    assert_eq!(inv(5, 17), "ordinary/matins/invitatory-easter");
    assert_eq!(inv(12, 24), "proper/vigil-nativity/invitatory");
    let vigil_sun = compose(Date::new(2028, 12, 24), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&vigil_sun, ElementType::Invitatory)[0].source_ref, "proper/vigil-nativity/invitatory");

    // Common of Saints 12-lesson feasts use their Common Nocturn I & II psalms, antiphons, and versicles.
    let peter_paul = compose(Date::new(2026, 6, 29), PrayerForm::Private).unwrap();
    let pp_psalms: Vec<&str> = kinds(&peter_paul, ElementType::Psalm).iter().map(|e| e.source_ref.as_str()).collect();
    assert_eq!(
        &pp_psalms[1..],
        &[
            "psalms/019",
            "psalms/034",
            "psalms/045",
            "psalms/047",
            "psalms/061",
            "psalms/064",
            "psalms/075",
            "psalms/096",
            "psalms/097",
            "psalms/098",
            "psalms/099",
            "psalms/101",
        ]
    );
    let pp_ants: Vec<&str> = kinds(&peter_paul, ElementType::Antiphon).iter().map(|e| e.source_ref.as_str()).collect();
    assert!(pp_ants.contains(&"ordinary/matins/common-apostles-ant-1"));
    assert!(pp_ants.contains(&"ordinary/matins/common-apostles-ant-12"));

    let nat_bvm = compose(Date::new(2026, 9, 8), PrayerForm::Private).unwrap();
    let bvm_psalms: Vec<&str> = kinds(&nat_bvm, ElementType::Psalm).iter().map(|e| e.source_ref.as_str()).collect();
    assert_eq!(bvm_psalms[1], "psalms/008");
    assert_eq!(bvm_psalms[7], "psalms/085");

    // Common of Saints 12-lesson feasts use their Common Nocturn III canticles, antiphon, and versicle.
    let n3_canticles = |hour: &OfficeHour| -> Vec<String> {
        let n3 = hour.sections.iter().find(|s| s.label == "Third Nocturn").unwrap();
        n3.elements.iter().filter(|e| e.kind == ElementType::Canticle).map(|e| e.source_ref.clone()).collect()
    };
    let n3_ant = |hour: &OfficeHour| -> String {
        let n3 = hour.sections.iter().find(|s| s.label == "Third Nocturn").unwrap();
        n3.elements.iter().find(|e| e.kind == ElementType::Antiphon).unwrap().source_ref.clone()
    };
    let n3_vers = |hour: &OfficeHour| -> String {
        let n3 = hour.sections.iter().find(|s| s.label == "Third Nocturn").unwrap();
        n3.elements.iter().find(|e| e.kind == ElementType::Versicle && e.source_ref.contains("versicle")).unwrap().source_ref.clone()
    };

    assert_eq!(n3_canticles(&peter_paul), vec!["canticles/isaiah-61a", "canticles/wisdom-3", "canticles/wisdom-10"]);
    assert_eq!(n3_ant(&peter_paul), "ordinary/matins/common-apostles-ant-13");
    assert_eq!(n3_vers(&peter_paul), "ordinary/matins/common-apostles-versicle-3");

    let laurence = compose(Date::new(2026, 8, 10), PrayerForm::Private).unwrap();
    assert_eq!(n3_canticles(&laurence), vec!["canticles/sirach-14", "canticles/jeremiah-17", "canticles/sirach-31"]);
    assert_eq!(n3_ant(&laurence), "proper/st-lawrence/nocturn-3-antiphon");
    assert_eq!(n3_vers(&laurence), "ordinary/matins/common-martyr-versicle-3");

    let innocents = compose(Date::new(2026, 12, 28), PrayerForm::Private).unwrap();
    assert_eq!(n3_canticles(&innocents), vec!["canticles/wisdom-3a", "canticles/wisdom-3", "canticles/wisdom-10"]);
    // Its own antiphon over the Common's (St. Benedict Breviary p. 180).
    assert_eq!(n3_ant(&innocents), "proper/holy-innocents/nocturn-3-antiphon");
    assert_eq!(n3_vers(&innocents), "ordinary/matins/common-martyrs-versicle-3");

    let martin = compose(Date::new(2026, 11, 11), PrayerForm::Private).unwrap();
    assert_eq!(n3_canticles(&martin), vec!["canticles/sirach-14", "canticles/jeremiah-17", "canticles/sirach-31"]);
    assert_eq!(n3_ant(&martin), "proper/st-martin-tours/nocturn-3-antiphon");
    assert_eq!(n3_vers(&martin), "proper/st-martin-tours/nocturn-3-versicle");

    let jerome = compose(Date::new(2026, 9, 30), PrayerForm::Private).unwrap();
    assert_eq!(n3_ant(&jerome), "ordinary/matins/common-confessor-ant-13");
    assert_eq!(n3_vers(&jerome), "ordinary/matins/common-confessor-versicle-3");

    assert_eq!(n3_canticles(&nat_bvm), vec!["canticles/sirach-39", "canticles/isaiah-61b", "canticles/isaiah-62"]);
    assert_eq!(n3_ant(&nat_bvm), "ordinary/matins/common-bvm-ant-13");
    assert_eq!(n3_vers(&nat_bvm), "ordinary/matins/common-bvm-versicle-3");

    // Common of Virgins (St. Scholastica, Feb 10) & Common of Holy Women (St. Anne, 2027-07-26).
    let scholastica = compose(Date::new(2026, 2, 10), PrayerForm::Private).unwrap();
    let sch_ants: Vec<&str> = kinds(&scholastica, ElementType::Antiphon).iter().map(|e| e.source_ref.as_str()).collect();
    assert!(sch_ants.contains(&"proper/st-scholastica/matins-antiphon-2"));
    assert!(sch_ants.contains(&"proper/st-scholastica/matins-antiphon-12"));
    assert_eq!(n3_canticles(&scholastica), vec!["canticles/sirach-39", "canticles/isaiah-61b", "canticles/isaiah-62"]);
    assert_eq!(n3_ant(&scholastica), "proper/st-scholastica/nocturn-3-antiphon");
    assert_eq!(n3_vers(&scholastica), "ordinary/matins/common-bvm-versicle-3");

    let anne_ants: Vec<&str> = kinds(&anne, ElementType::Antiphon).iter().map(|e| e.source_ref.as_str()).collect();
    assert!(anne_ants.contains(&"ordinary/matins/common-holy-women-ant-2"));
    assert!(!anne_ants.contains(&"ordinary/matins/common-virgin-ant-2"));
    assert_eq!(n3_canticles(&anne), vec!["canticles/sirach-39", "canticles/isaiah-61b", "canticles/isaiah-62"]);
    assert_eq!(n3_ant(&anne), "ordinary/matins/common-holy-women-ant-13");

    // A Confessor not a Bishop uses the Psalm 37:32 versicle, not the Bishop's priestly versicle, and St. Benedict's
    // own is the same (p. 760).
    let benedict = compose(Date::new(2026, 3, 21), PrayerForm::Private).unwrap();
    assert_eq!(n3_vers(&benedict), "proper/st-benedict/nocturn-3-versicle");
    assert_eq!(
        engine().texts.get("proper/st-benedict/nocturn-3-versicle"),
        engine().texts.get("ordinary/matins/common-confessor-not-bishop-versicle-3")
    );

    // Paschaltide 12-lesson Apostles & Martyrs (St. Mark Apr 25, St. George Apr 23) use Paschal Nocturn III antiphon & versicle.
    assert_eq!(n3_ant(&mark), "ordinary/matins/common-paschal-saints-ant-13");
    assert_eq!(n3_vers(&mark), "ordinary/matins/common-paschal-saints-versicle-3");
    let george = compose(Date::new(2026, 4, 23), PrayerForm::Private).unwrap();
    assert_eq!(n3_ant(&george), "ordinary/matins/common-paschal-saints-ant-13");
    assert_eq!(n3_vers(&george), "ordinary/matins/common-paschal-saints-versicle-3");

    // Three-lesson sanctoral feasts (Dec 2) and Saturday Office of BVM (Jul 11) stay on the ferial Psalter.
    let dec2 = compose(Date::new(2026, 12, 2), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&dec2, ElementType::Psalm)[1].source_ref, "psalms/060");
    let sat_bvm = compose(Date::new(2026, 7, 11), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&sat_bvm, ElementType::Psalm)[1].source_ref, "psalms/102");

    // Common of the Dedication of a Church (Nov 9, Dedication of St. John Lateran).
    let ded = compose(Date::new(2026, 11, 9), PrayerForm::Private).unwrap();
    let ded_psalms: Vec<&str> = kinds(&ded, ElementType::Psalm).iter().map(|e| e.source_ref.as_str()).collect();
    assert_eq!(ded_psalms[1], "psalms/005");
    assert_eq!(ded_psalms[7], "psalms/084");
    assert_eq!(n3_canticles(&ded), vec!["canticles/tobit-13b", "canticles/isaiah-2", "canticles/jeremiah-7"]);
    assert_eq!(n3_ant(&ded), "ordinary/matins/common-dedication-ant-13");
    assert_eq!(n3_vers(&ded), "ordinary/matins/common-dedication-versicle-3");

    // Major Feasts of Our Lord: Christmas, Epiphany, and Easter Day.
    let xmas = compose(Date::new(2026, 12, 25), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&xmas, ElementType::Psalm)[1].source_ref, "psalms/002");
    assert_eq!(kinds(&xmas, ElementType::Psalm)[8].source_ref, "psalms/089");
    assert_eq!(n3_canticles(&xmas), vec!["canticles/isaiah-9", "canticles/isaiah-26", "canticles/isaiah-66"]);
    assert_eq!(n3_ant(&xmas), "ordinary/matins/christmas-ant-13");
    assert_eq!(n3_vers(&xmas), "ordinary/matins/christmas-versicle-3");

    let epiph = compose(Date::new(2026, 1, 6), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&epiph, ElementType::Psalm)[1].source_ref, "psalms/029");
    assert_eq!(kinds(&epiph, ElementType::Psalm)[7].source_ref, "psalms/086");
    assert_eq!(n3_canticles(&epiph), vec!["canticles/isaiah-9", "canticles/isaiah-26", "canticles/isaiah-66"]);
    assert_eq!(n3_ant(&epiph), "ordinary/matins/epiphany-ant-13");
    assert_eq!(n3_vers(&epiph), "ordinary/matins/epiphany-versicle-3");

    let easter = compose(MoveableDates::compute(2026).easter, PrayerForm::Private).unwrap();
    assert_eq!(kinds(&easter, ElementType::Psalm)[1].source_ref, "psalms/001");
    assert_eq!(kinds(&easter, ElementType::Psalm)[7].source_ref, "psalms/030");
    let easter_ants: Vec<&str> = kinds(&easter, ElementType::Antiphon).iter().map(|e| e.source_ref.as_str()).collect();
    assert!(easter_ants.contains(&"ordinary/matins/easter-ant-1"));
    assert!(easter_ants.contains(&"ordinary/matins/easter-ant-2"));
    assert_eq!(n3_ant(&easter), "ordinary/matins/easter-ant-3");

    // Ascension, Pentecost, Trinity Sunday, and Corpus Christi.
    let m2026 = MoveableDates::compute(2026);
    let asc = compose(m2026.ascension, PrayerForm::Private).unwrap();
    assert_eq!(kinds(&asc, ElementType::Psalm)[1].source_ref, "psalms/008");
    assert_eq!(n3_ant(&asc), "ordinary/matins/ascension-ant-13");
    assert_eq!(n3_vers(&asc), "ordinary/matins/nocturn-3-versicle-ascension");

    let pent = compose(m2026.pentecost, PrayerForm::Private).unwrap();
    assert_eq!(kinds(&pent, ElementType::Psalm)[1].source_ref, "psalms/001");
    assert_eq!(n3_ant(&pent), "ordinary/matins/pentecost-ant-3");
    assert_eq!(n3_vers(&pent), "ordinary/matins/pentecost-versicle-3");

    let trin = compose(m2026.trinity_sunday, PrayerForm::Private).unwrap();
    assert_eq!(kinds(&trin, ElementType::Psalm)[1].source_ref, "psalms/008");
    assert_eq!(n3_ant(&trin), "ordinary/matins/trinity-ant-13");
    assert_eq!(n3_vers(&trin), "ordinary/matins/trinity-versicle-3");

    let cc = compose(m2026.corpus_christi, PrayerForm::Private).unwrap();
    assert_eq!(kinds(&cc, ElementType::Psalm)[1].source_ref, "psalms/001");
    assert_eq!(kinds(&cc, ElementType::Psalm)[7].source_ref, "psalms/043");
    assert_eq!(n3_canticles(&cc), vec!["canticles/proverbs-9", "canticles/jeremiah-31", "canticles/wisdom-16"]);
    assert_eq!(n3_ant(&cc), "ordinary/matins/corpus-christi-ant-13");
    assert_eq!(n3_vers(&cc), "ordinary/matins/corpus-christi-versicle-3");

    // Octave Day of the Epiphany (Jan 13): Matins Gospel (John 1:29-34).
    let jan13 = compose(Date::new(2026, 1, 13), PrayerForm::Private).unwrap();
    let gospels: Vec<_> = kinds(&jan13, ElementType::Lesson).into_iter().filter(|e| e.slot_ref == "matins-gospel").collect();
    assert_eq!(gospels.len(), 1);
    assert_eq!(gospels[0].source_ref, "scripture/gospels/epiphany-octave-day");
}

fn nocturn_elements(hour: &OfficeHour, kind: ElementType) -> Vec<&liturgy::OfficeElement> {
    hour.sections.iter().filter(|s| s.label.ends_with("Nocturn")).flat_map(|s| &s.elements).filter(|e| e.kind == kind).collect()
}

fn nocturn_psalms(hour: &OfficeHour) -> Vec<&str> {
    nocturn_elements(hour, ElementType::Psalm).into_iter().map(|e| e.source_ref.as_str()).collect()
}

fn nocturn_versicles(hour: &OfficeHour) -> Vec<&str> {
    nocturn_elements(hour, ElementType::Versicle)
        .into_iter()
        .filter(|e| e.source_ref.contains("versicle"))
        .map(|e| e.source_ref.as_str())
        .collect()
}

/// St. Benedict Breviary pp. 195–198, 702–705. Both feasts keep some parts of another office.
#[test]
fn circumcision_and_agnes_mix_inherited_and_proper_psalmody() {
    let jan1 = compose(Date::new(2027, 1, 1), PrayerForm::Private).unwrap();
    let psalms = [2, 19, 24, 45, 48, 72, 85, 87, 96, 97, 98, 99];
    assert_eq!(nocturn_psalms(&jan1), psalms.map(|n| format!("psalms/{n:03}")));
    let ants = nocturn_elements(&jan1, ElementType::Antiphon);
    assert_eq!(ants.len(), 26);
    for i in 1..=12 {
        let expected = if matches!(i, 2 | 4 | 8 | 9 | 11 | 12) {
            format!("proper/circumcision/matins-antiphon-{i}")
        } else {
            format!("ordinary/matins/christmas-ant-{i}")
        };
        assert_eq!(ants[2 * i - 2].source_ref, expected);
        assert_eq!(ants[2 * i - 1].source_ref, expected);
    }
    assert_eq!(
        nocturn_versicles(&jan1),
        ["ordinary/matins/christmas-versicle-1", "ordinary/matins/christmas-versicle-2", "proper/circumcision/nocturn-3-versicle"]
    );

    let agnes = compose(Date::new(2027, 1, 21), PrayerForm::Private).unwrap();
    let psalms = [1, 2, 4, 5, 8, 11, 15, 45, 46, 48, 85, 87];
    assert_eq!(nocturn_psalms(&agnes), psalms.map(|n| format!("psalms/{n:03}")));
    let ants = nocturn_elements(&agnes, ElementType::Antiphon);
    assert_eq!(ants.len(), 26);
    for i in 1..=12 {
        assert_eq!(ants[2 * i - 2].source_ref, format!("proper/st-agnes-rome/matins-antiphon-{i}"));
    }
    assert_eq!(nocturn_versicles(&agnes), [1, 2, 3].map(|i| format!("ordinary/matins/common-bvm-versicle-{i}")));
}

/// St. Benedict Breviary pp. 201–205, 806–812, 928–932, 973–976, 987–991, 996–999, 1020–1025.
/// The Finding takes one antiphon over each Nocturn even when transferred out of Easter week.
#[test]
fn lord_cross_and_angel_feasts_have_their_own_nocturns() {
    let psalter = ["isaiah-33a", "isaiah-33b", "sirach-36b"];
    let cross = ["habakkuk-3a", "habakkuk-3b", "habakkuk-3c"];
    for (date, id, psalms, canticles) in [
        (Date::new(2027, 1, 3), "holy-name", [8, 19, 24, 45, 46, 87, 85, 48, 96, 97, 98, 99], ["isaiah-9", "isaiah-26", "isaiah-66"]),
        (Date::new(2027, 5, 12), "finding-holy-cross", [1, 2, 4, 5, 8, 15, 23, 27, 76, 96, 97, 98], cross),
        (Date::new(2026, 8, 6), "transfiguration", [8, 29, 45, 46, 47, 48, 76, 84, 87, 89, 97, 104], psalter),
        (Date::new(2026, 9, 14), "exaltation-holy-cross", [1, 2, 4, 5, 8, 11, 21, 23, 96, 97, 98, 99], cross),
        (Date::new(2026, 9, 29), "st-michael", [8, 11, 15, 19, 24, 34, 90, 96, 97, 98, 99, 103], psalter),
        (Date::new(2026, 10, 2), "guardian-angels", [8, 11, 15, 19, 24, 34, 90, 96, 97, 98, 99, 103], psalter),
        (
            Date::new(2026, 10, 25),
            "christ-the-king",
            [2, 8, 24, 29, 45, 47, 48, 72, 96, 97, 98, 99],
            ["1-chronicles-29", "hannah-a", "hannah-b"],
        ),
    ] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        assert_eq!(nocturn_psalms(&hour), psalms.map(|n| format!("psalms/{n:03}")), "{date}");
        if id == "holy-name" {
            // p. 201: the first antiphon supplies the opening of Psalm 8 through “all the world”.
            let first = nocturn_elements(&hour, ElementType::Psalm)[0];
            assert_eq!(first.unrepeated.as_ref().map(|u| u.words), Some(13));
        }
        let ants = nocturn_elements(&hour, ElementType::Antiphon);
        let count = if id == "finding-holy-cross" { 3 } else { 13 };
        assert_eq!(ants.len(), count * 2, "{date}");
        for (i, pair) in ants.as_chunks::<2>().0.iter().enumerate() {
            let expected = format!("ordinary/matins/{id}-ant-{}", i + 1);
            assert!(pair.iter().all(|a| a.source_ref == expected && !a.text.is_empty()), "{date}: {expected}");
        }
        assert_eq!(nocturn_versicles(&hour), [1, 2, 3].map(|i| format!("ordinary/matins/{id}-versicle-{i}")), "{date}");
        let refs: Vec<_> = nocturn_elements(&hour, ElementType::Canticle).into_iter().map(|e| e.source_ref.as_str()).collect();
        assert_eq!(refs, canticles.map(|name| format!("canticles/{name}")), "{date}");
    }
}

/// St. Benedict Breviary pp. 410, 415, 418–424, 492, 495, 498–505.
#[test]
fn easter_and_whit_weeks_switch_to_ferial_psalms_on_wednesday() {
    let m = MoveableDates::compute(2026);
    for (date, feast, first) in [(m.easter, "easter", "easter-week-ant-1"), (m.pentecost, "pentecost", "pentecost-ant-1")] {
        let sunday = compose(date, PrayerForm::Private).unwrap();
        for offset in 1..=2 {
            let hour = compose(date.add_days(offset), PrayerForm::Private).unwrap();
            for kind in [ElementType::Invitatory, ElementType::Hymn, ElementType::Psalm, ElementType::Antiphon, ElementType::Canticle] {
                let refs = |h: &OfficeHour| kinds(h, kind).into_iter().map(|e| e.source_ref.clone()).collect::<Vec<_>>();
                assert_eq!(refs(&hour), refs(&sunday), "{date}, day +{offset}");
            }
            assert_eq!(nocturn_versicles(&hour), nocturn_versicles(&sunday));
        }
        for (offset, turn, start) in [(3, 3, "060"), (4, 1, "074"), (5, 2, "086"), (6, 3, "102")] {
            let d = date.add_days(offset);
            let hour = compose(d, PrayerForm::Private).unwrap();
            let ants = nocturn_elements(&hour, ElementType::Antiphon);
            assert_eq!(ants.len(), 4, "{d}");
            assert_eq!(nocturn_psalms(&hour)[0], format!("psalms/{start}"), "{d}");
            assert!(ants[..2].iter().all(|a| a.source_ref == format!("ordinary/matins/{first}")), "{d}");
            assert!(ants[2..].iter().all(|a| a.source_ref == format!("ordinary/matins/{feast}-week-ant-2")), "{d}");
            let v = if feast == "easter" {
                format!("ordinary/matins/nocturn-{turn}-versicle-paschal")
            } else {
                format!("ordinary/matins/pentecost-versicle-{turn}")
            };
            assert_eq!(nocturn_versicles(&hour), [v, format!("ordinary/matins/nocturn-2-chapter-versicle-{feast}-week")], "{d}");
            assert_eq!(
                nocturn_elements(&hour, ElementType::Chapter)[0].source_ref,
                format!("ordinary/matins/nocturn-2-chapter-{feast}-week"),
                "{d}"
            );
        }
    }
}

#[test]
fn advent_and_septuagesima_weekdays_render_ferial_kjv_lessons_and_advent3_invitatory() {
    let m = MoveableDates::compute(2026);
    // Advent I Tuesday (2026-12-01): 3 Isaiah lessons + Advent I-II invitatory.
    let adv1_tue = compose(Date::new(2026, 12, 1), PrayerForm::Private).unwrap();
    let lessons = kinds(&adv1_tue, ElementType::Lesson);
    assert_eq!(lessons.len(), 3);
    assert_eq!(lessons[0].source_ref, "scripture/ferias/advent-1-tue-i");
    assert_eq!(lessons[2].source_ref, "scripture/ferias/advent-1-tue-iii");
    assert_eq!(kinds(&adv1_tue, ElementType::Invitatory)[0].source_ref, "ordinary/matins/invitatory-advent");

    // Advent III Sunday (2026-12-13) and Thursday (2026-12-17): Advent III invitatory + Isaiah lessons.
    let adv3_sun = compose(Date::new(2026, 12, 13), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&adv3_sun, ElementType::Invitatory)[0].source_ref, "ordinary/matins/invitatory-advent-3");
    let adv3_thu = compose(Date::new(2026, 12, 17), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&adv3_thu, ElementType::Invitatory)[0].source_ref, "ordinary/matins/invitatory-advent-3");
    let adv3_lessons = kinds(&adv3_thu, ElementType::Lesson);
    assert_eq!(adv3_lessons.len(), 3);
    assert_eq!(adv3_lessons[0].source_ref, "scripture/ferias/advent-3-thu-i");

    // Advent Ember Wednesday (2026-12-16): skips ferial Isaiah (takes 3-lesson Gospel homily).
    let ember_wed = compose(Date::new(2026, 12, 16), PrayerForm::Private).unwrap();
    let ember_lessons = kinds(&ember_wed, ElementType::Lesson);
    assert_eq!(ember_lessons.len(), 3);
    assert_eq!(ember_lessons[0].source_ref, "proper/advent-ember-wednesday/lesson-i");

    // Septuagesima Monday: 3 Genesis lessons.
    let sept_mon = compose(m.septuagesima.add_days(1), PrayerForm::Private).unwrap();
    let sept_lessons = kinds(&sept_mon, ElementType::Lesson);
    assert_eq!(sept_lessons.len(), 3);
    assert_eq!(sept_lessons[0].source_ref, "scripture/ferias/septuagesima-mon-i");
    assert_eq!(sept_lessons[2].source_ref, "scripture/ferias/septuagesima-mon-iii");

    // Weekday All Saints' Day (2027-11-01, Monday) renders proper Rev. 7 (Nocturn I) + all 12 lessons, NOT ferial Ezekiel.
    let all_saints_mon = compose(Date::new(2027, 11, 1), PrayerForm::Private).unwrap();
    let as_lessons: Vec<_> =
        kinds(&all_saints_mon, ElementType::Lesson).into_iter().filter(|e| e.slot_ref.starts_with("lesson-")).collect();
    assert_eq!(as_lessons.len(), 12);
    assert_eq!(as_lessons[0].source_ref, "scripture/propers/all-saints-i");

    // Major Lord/Sanctoral feasts render proper Nocturn I Scripture (Corpus Christi, St. John Baptist, St. Michael).
    for (date, expected_first) in [
        (Date::new(2026, 1, 1), "scripture/propers/circumcision-i"),
        (m.corpus_christi, "scripture/propers/corpus-christi-i"),
        (Date::new(2026, 6, 24), "scripture/propers/nativity-john-baptist-i"),
        (Date::new(2026, 8, 6), "scripture/propers/transfiguration-i"),
        (Date::new(2026, 9, 29), "scripture/propers/common-angel-i"),
    ] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        let l: Vec<_> = kinds(&hour, ElementType::Lesson).into_iter().filter(|e| e.slot_ref.starts_with("lesson-")).collect();
        assert!(l.len() >= 4, "{date}");
        assert_eq!(l[0].source_ref, expected_first, "{date}");
    }

    // Epiphany I Wednesday (2026-01-14, St. Hilary): I–II from 1 Corinthians, III St. Hilary's proper.
    let jan14 = compose(Date::new(2026, 1, 14), PrayerForm::Private).unwrap();
    let epiph_lessons = kinds(&jan14, ElementType::Lesson);
    assert_eq!(epiph_lessons.len(), 3);
    assert_eq!(epiph_lessons[0].source_ref, "scripture/ferias/epiphany-1-wed-i");
    assert_eq!(epiph_lessons[2].source_ref, "proper/st-hilary/lesson-iii");

    // Pure Epiphany I Friday (2026-01-16): all 3 lessons from 1 Corinthians.
    let jan16 = compose(Date::new(2026, 1, 16), PrayerForm::Private).unwrap();
    let fri_lessons = kinds(&jan16, ElementType::Lesson);
    assert_eq!(fri_lessons.len(), 3);
    assert_eq!(fri_lessons[0].source_ref, "scripture/ferias/epiphany-1-fri-i");
    assert_eq!(fri_lessons[2].source_ref, "scripture/ferias/epiphany-1-fri-iii");
}

#[test]
fn each_blessing_stands_before_its_own_lesson() {
    // Each blessing is followed by its lesson, "But thou, O Lord", and its responsory
    // (Breviary pp. 9, 14–15, 22). I Sunday of Advent and Trinity V render populated Nocturn II lessons/RR.
    let adv1 = compose(Date::new(2026, 11, 29), PrayerForm::Private).unwrap();
    let adv_n2 = adv1.sections.iter().find(|s| s.label == "Second Nocturn").unwrap();
    let adv_refs: Vec<&str> = adv_n2.elements.iter().map(|e| e.source_ref.as_str()).skip_while(|r| !r.contains("absolution")).collect();
    assert_eq!(adv_refs[1..3], ["ordinary/matins/ask-blessing-private", "ordinary/matins/blessing-5"]);
    assert_eq!(adv_refs[3..6], ["proper/advent-sunday-1/lesson-v", "ordinary/matins/tu-autem", "proper/advent-sunday-1/responsory-v"]);

    let tr5 = compose(Date::new(2026, 7, 5), PrayerForm::Private).unwrap();
    let tr5_n2 = tr5.sections.iter().find(|s| s.label == "Second Nocturn").unwrap();
    let tr5_refs: Vec<&str> = tr5_n2.elements.iter().map(|e| e.source_ref.as_str()).skip_while(|r| !r.contains("absolution")).collect();
    assert_eq!(tr5_refs[1..3], ["ordinary/matins/ask-blessing-private", "ordinary/matins/blessing-5"]);
    assert_eq!(tr5_refs[3..6], ["proper/pentecost-sunday-5/lesson-v", "ordinary/matins/tu-autem", "seasonal/pentecost/responsory-v"]);

    // Where the lessons are not in the corpus, placeholders keep the exact same positions.
    let tr5_day = &year_days(2026)[Date::new(2026, 7, 5).ordinal() as usize - 1];
    let mut body = crate::hourdef::HourSection::new("body");
    body.elements.push(crate::hourdef::HourElement::new("matins-body", ""));
    let synth = crate::testutil::texts(&[
        ("ordinary/matins/lesson-placeholder", "Here is read Lesson N as appointed for the day, ending:"),
        ("ordinary/matins/responsory-placeholder", "Then Responsory N as appointed for the day."),
    ]);
    let hour = crate::matins::compose_matins(tr5_day, &[body], &synth, None);
    let n2 = hour.sections.iter().find(|s| s.label == "Second Nocturn").unwrap();
    let refs: Vec<&str> = n2.elements.iter().map(|e| e.source_ref.as_str()).skip_while(|r| !r.contains("absolution")).collect();
    let lesson = ["ordinary/matins/lesson-placeholder", "ordinary/matins/tu-autem", "ordinary/matins/responsory-placeholder"];
    assert_eq!(refs[1..3], ["ordinary/matins/ask-blessing-private", "ordinary/matins/blessing-5"]);
    assert_eq!(refs[3..6], lesson);
    assert_eq!(refs[6..8], ["ordinary/matins/ask-blessing-private", "ordinary/matins/blessing-6"]);
    assert_eq!(refs.iter().filter(|r| **r == "ordinary/matins/lesson-placeholder").count(), 4);
    let places: Vec<&str> =
        n2.elements.iter().filter(|e| e.source_ref == "ordinary/matins/lesson-placeholder").map(|e| e.text.as_str()).collect();
    assert!(places[0].contains("Lesson V ") && places[0].starts_with("[Preview TODO"), "{}", places[0]);
    assert!(places[1].starts_with("Here is read Lesson VI "), "{}", places[1]);
}

#[test]
fn a_sunday_precents_its_antiphons_to_the_asterisk() {
    // "On Sundays & in Offices of Semi-double & Simple rite" the antiphon is said before the
    // psalms only to the asterisk, entire after them (Breviary p. 4). I Sunday of Advent.
    let hour = compose(Date::new(2026, 11, 29), PrayerForm::Private).unwrap();
    assert!(hour.decisions.iter().any(|d| d.outcome == "announced"));
    let n1 = hour.sections.iter().find(|s| s.label == "First Nocturn").unwrap();
    assert!(n1.elements.iter().any(|e| e.kind == ElementType::Antiphon && e.announce));
}

#[test]
fn the_hymn_is_headed_once() {
    // The hymn element carries its own "Hymn" heading, so its section is unlabelled, as Lauds'
    // is; a labelled section drew the heading twice. Christmas Eve, Advent's Verbum supernum.
    let hour = compose(Date::new(2026, 12, 24), PrayerForm::Private).unwrap();
    let section = hour.sections.iter().find(|s| s.elements.iter().any(|e| e.slot_ref == "hymn")).expect("the hymn");
    assert_eq!(section.label, "");
    assert!(hour.sections.iter().all(|s| s.label != "Hymn"));
}

mod lesson_tiers {
    use calendar::{Category, Season};

    use crate::matins::resolve_matins_slot;
    use crate::testutil::{celebrating, date, day, feast, texts};

    fn martyr(proper_name: Option<&str>) -> crate::Day {
        let mut f = feast("st-test", Some(Category::Martyr));
        f.proper_name = proper_name.map(str::to_string);
        celebrating(date(2026, 8, 10), Season::Pentecost, f)
    }

    #[test]
    fn proper_outranks_common_and_seasonal() {
        let t = texts(&[
            ("proper/st-test/lesson-v", "Proper five."),
            ("commons/martyr/lesson-v", "Common five."),
            ("seasonal/pentecost/lesson-v", "Seasonal five."),
        ]);
        let (text, key) = resolve_matins_slot(&martyr(None), "lesson-v", &t);
        assert_eq!((text.as_str(), key.as_str()), ("Proper five.", "proper/st-test/lesson-v"));
    }

    #[test]
    fn common_fills_what_the_proper_lacks_and_names_the_saint() {
        let t = texts(&[
            ("commons/martyr/lesson-vi", "!Sermon\nN. was crowned."),
            ("commons/martyr/responsory-v", "R. N. the martyr * prayeth.\nV. For us.\nR. prayeth."),
        ]);
        let day = martyr(Some("Lawrence"));
        let (lesson, key) = resolve_matins_slot(&day, "lesson-vi", &t);
        assert_eq!(key, "commons/martyr/lesson-vi");
        assert_eq!(lesson, "!Sermon\nLawrence was crowned.");
        let (resp, _) = resolve_matins_slot(&day, "responsory-v", &t);
        assert!(resp.starts_with("R. Lawrence the martyr"), "{resp}");
        // With no ProperName the name is derived from the title, as the invitatory's is.
        let mut f = feast("st-test", Some(Category::Martyr));
        f.name = "St. Vitus, Martyr".to_string();
        let day = celebrating(date(2026, 6, 15), Season::Pentecost, f);
        assert!(resolve_matins_slot(&day, "lesson-vi", &t).0.contains("Vitus was crowned."));
    }

    #[test]
    fn paschal_common_replaces_the_common_in_eastertide() {
        let t = texts(&[("commons/martyr/lesson-v", "Out of Paschaltide."), ("commons/martyr-paschal/lesson-v", "In Paschaltide.")]);
        let day = celebrating(date(2026, 4, 23), Season::Easter, feast("st-test", Some(Category::Martyr)));
        assert_eq!(resolve_matins_slot(&day, "lesson-v", &t).0, "In Paschaltide.");
    }

    #[test]
    fn seasonal_weekday_appointment_serves_a_feria_and_a_missing_slot_stays_empty() {
        let t = texts(&[("seasonal/lent/lesson-ix", "Lenten Gospel homily.")]);
        let feria = day(date(2026, 3, 3), Season::Lent);
        assert_eq!(resolve_matins_slot(&feria, "lesson-ix", &t).0, "Lenten Gospel homily.");
        assert_eq!(resolve_matins_slot(&feria, "lesson-x", &t), (String::new(), String::new()));
        // A saint's feast does not take the season's homily.
        let saint = celebrating(date(2026, 3, 3), Season::Lent, feast("st-test", Some(Category::Martyr)));
        assert!(resolve_matins_slot(&saint, "lesson-ix", &t).0.is_empty());
    }

    #[test]
    fn omit_ends_the_search() {
        let t = texts(&[("proper/st-test/lesson-v", "@omit"), ("commons/martyr/lesson-v", "Common five.")]);
        let (text, _) = resolve_matins_slot(&martyr(None), "lesson-v", &t);
        assert!(corpus::is_omitted(&text), "{text}");
        let t = texts(&[("commons/martyr/lesson-v", "@omit"), ("seasonal/pentecost/lesson-v", "Seasonal.")]);
        assert!(corpus::is_omitted(&resolve_matins_slot(&martyr(None), "lesson-v", &t).0));
    }
}

mod milestone_2_wiring {
    use calendar::{Category, Date, MoveableDates, Season};
    use liturgy::{ElementType, PrayerForm};

    use super::{compose, kinds, year_days};
    use crate::matins::resolve_matins_slot;
    use crate::testutil::{celebrating, date, day, feast, texts};

    #[test]
    fn tenebrae_resolves_proper_nocturn_ii_lessons_and_responsories() {
        let maundy_date = MoveableDates::compute(2026).good_friday.add_days(-1);
        let maundy = compose(maundy_date, PrayerForm::Private).unwrap();
        let n2 = maundy.sections.iter().find(|s| s.label == "Second Nocturn").unwrap();
        assert!(
            n2.elements.iter().any(|e| e.source_ref == "proper/holy-thursday/lesson-iv"),
            "expected proper/holy-thursday/lesson-iv in Nocturn II"
        );
        let resps = kinds(&maundy, ElementType::Responsory);
        assert_eq!(resps.len(), 9);
        assert_eq!(resps[0].source_ref, "proper/holy-thursday/responsory-i");
        assert_eq!(resps[8].source_ref, "proper/holy-thursday/responsory-ix");
    }

    #[test]
    fn temporal_week_id_weekday_outranks_seasonal_default() {
        let t = texts(&[
            ("proper/advent-sunday-1/responsory-i-monday", "R. Advent I Mon * resp.\nV. V.\nR. resp."),
            ("seasonal/advent/responsory-i-monday", "R. Seasonal Mon.\nV. V.\nR. Mon."),
            ("seasonal/advent/responsory-i", "R. Seasonal.\nV. V.\nR. Seasonal."),
        ]);
        let mut d = day(date(2026, 11, 30), Season::Advent);
        d.temporal_week_id = Some("advent-sunday-1".to_string());
        let (text, key) = resolve_matins_slot(&d, "responsory-i", &t);
        assert_eq!(key, "proper/advent-sunday-1/responsory-i-monday");
        assert!(text.contains("Advent I Mon"), "{text}");

        // On Sunday, temporal_week_id weekday lookup does not apply; falls through to seasonal.
        let mut sun = day(date(2026, 11, 29), Season::Advent);
        sun.temporal_week_id = Some("advent-sunday-1".to_string());
        let (_, key) = resolve_matins_slot(&sun, "responsory-i", &t);
        assert_eq!(key, "seasonal/advent/responsory-i");
    }

    #[test]
    fn weekday_homily_serves_ferias_but_not_a_saint_in_the_same_week() {
        let t = texts(&[("proper/lent-sunday-2/lesson-i-thursday", "!Matt. 15:21-28\nLenten Thursday homily.")]);
        let mut feria = day(date(2026, 3, 12), Season::Lent);
        feria.temporal_week_id = Some("lent-sunday-2".to_string());
        assert!(resolve_matins_slot(&feria, "lesson-i", &t).0.contains("Lenten Thursday homily."));

        let mut saint = celebrating(date(2026, 3, 12), Season::Lent, feast("st-gregory-great", Some(Category::Confessor)));
        saint.temporal_week_id = Some("lent-sunday-2".to_string());
        assert!(resolve_matins_slot(&saint, "lesson-i", &t).0.is_empty());
    }

    #[test]
    fn nativity_and_epiphany_octave_days_resolve_via_proper_id() {
        let days = year_days(2026);
        let dec29 = &days[Date::new(2026, 12, 29).ordinal() as usize - 1];
        assert_eq!(dec29.within_octave_of.as_deref(), Some("christmas"));
        let dec30 = &days[Date::new(2026, 12, 30).ordinal() as usize - 1];
        assert_eq!(dec30.within_octave_of.as_deref(), Some("christmas"));

        let jan7 = &days[Date::new(2026, 1, 7).ordinal() as usize - 1];
        assert_eq!(jan7.within_octave_of.as_deref(), Some("epiphany"));
        let cel = jan7.celebration.as_deref().unwrap();
        assert_eq!(cel.proper_id.as_deref(), Some("epiphany-octave-set-1"));

        let t = texts(&[("proper/epiphany-octave-set-1/lesson-i", "!Epistle\nOctave set 1 lesson.")]);
        let (text, key) = resolve_matins_slot(jan7, "lesson-i", &t);
        assert_eq!(key, "proper/epiphany-octave-set-1/lesson-i");
        assert_eq!(text, "!Epistle\nOctave set 1 lesson.");

        // Also check Tenebrae proper resolution with synthetic Holy Thursday celebration.
        let t_ht =
            texts(&[("proper/holy-thursday/lesson-iv", "Augustine IV."), ("proper/holy-thursday/responsory-i", "R. In monte * Oliveti.")]);
        let ht = celebrating(date(2026, 4, 2), Season::Passiontide, feast("holy-thursday", Some(Category::Lord)));
        assert_eq!(crate::proper::lookup_feast_proper_text(&ht, "matins", "lesson-iv", &t_ht).0, "Augustine IV.");
        assert_eq!(crate::proper::lookup_feast_proper_text(&ht, "matins", "responsory-i", &t_ht).0, "R. In monte * Oliveti.");
        let _ = kinds(&compose(Date::new(2026, 4, 2), PrayerForm::Private).unwrap(), ElementType::Lesson);
    }

    #[test]
    fn octave_days_use_parent_festal_nocturn_psalmody() {
        // Corpus Christi Octave Day (2026-06-18) has id "corpus-christi-octave-day".
        let cc_oct = compose(Date::new(2026, 6, 18), PrayerForm::Private).unwrap();
        let ants: Vec<&str> = kinds(&cc_oct, ElementType::Antiphon).iter().map(|e| e.source_ref.as_str()).collect();
        assert!(ants.contains(&"ordinary/matins/corpus-christi-ant-1"), "{ants:?}");
    }
}

mod milestone_4_histories {
    use calendar::{Category, Season};

    use crate::matins::resolve_matins_slot;
    use crate::testutil::{celebrating, date, day, feast, texts};

    #[test]
    fn august_through_november_sunday_takes_historia_for_nocturn_ii_and_responsories_and_proper_for_nocturn_iii() {
        let t = texts(&[
            ("proper/historia-august-3/lesson-v", "~Sermon by S. Ambrose\nAugust III five."),
            ("proper/historia-august-3/responsory-i", "R. August I * resp.\nV. V.\nR. resp."),
            ("proper/pentecost-sunday-12/lesson-v", "Trinity Sunday five."),
            ("proper/pentecost-sunday-12/lesson-ix", "!Mark 7:31-37\nGospel.\n\n~Homily by S. Gregory\nHomily nine."),
            ("seasonal/pentecost/responsory-i", "R. Kings * resp.\nV. V.\nR. resp."),
        ]);
        // 2026-08-16 is Sunday in August Week 3 (XII Sunday after Pentecost).
        let sun = celebrating(date(2026, 8, 16), Season::Pentecost, feast("pentecost-sunday-12", Some(Category::Sunday)));
        assert_eq!(resolve_matins_slot(&sun, "lesson-v", &t).1, "proper/historia-august-3/lesson-v");
        assert_eq!(resolve_matins_slot(&sun, "responsory-i", &t).1, "proper/historia-august-3/responsory-i");
        assert_eq!(resolve_matins_slot(&sun, "lesson-ix", &t).1, "proper/pentecost-sunday-12/lesson-ix");
    }

    #[test]
    fn june_july_sunday_uses_pentecost_proper_and_kings_seasonal_responsories() {
        let t = texts(&[
            ("proper/pentecost-sunday-3/lesson-v", "Trinity II five."),
            ("seasonal/pentecost/responsory-i", "R. Kings * resp.\nV. V.\nR. resp."),
        ]);
        // 2026-06-21 is Sunday in June (Kings, no historia_week_id).
        let sun = celebrating(date(2026, 6, 21), Season::Pentecost, feast("pentecost-sunday-3", Some(Category::Sunday)));
        assert_eq!(resolve_matins_slot(&sun, "lesson-v", &t).1, "proper/pentecost-sunday-3/lesson-v");
        assert_eq!(resolve_matins_slot(&sun, "responsory-i", &t).1, "seasonal/pentecost/responsory-i");
    }

    #[test]
    fn november_feria_takes_weekday_responsory_while_saint_octave_is_not_hijacked() {
        let t = texts(&[
            ("proper/historia-november-3/responsory-i-tuesday", "R. Nov Tue * resp.\nV. V.\nR. resp."),
            ("proper/historia-november-3/responsory-i", "R. Nov Sun * resp.\nV. V.\nR. resp."),
            ("proper/historia-august-3/responsory-i", "R. August * resp.\nV. V.\nR. resp."),
            ("commons/blessed-virgin/responsory-i", "R. BVM * resp.\nV. V.\nR. resp."),
        ]);
        let tue = day(date(2026, 11, 10), Season::Pentecost);
        assert_eq!(resolve_matins_slot(&tue, "responsory-i", &t).1, "proper/historia-november-3/responsory-i-tuesday");

        let mut oct = celebrating(date(2026, 8, 17), Season::Pentecost, feast("assumption-octave-day-3", Some(Category::BlessedVirgin)));
        oct.cal.within_octave_of = Some("assumption".to_string());
        assert_eq!(resolve_matins_slot(&oct, "responsory-i", &t).1, "commons/blessed-virgin/responsory-i");
    }

    #[test]
    fn resumed_epiphany_sunday_in_november_takes_historia_nocturn_ii_and_epiphany_nocturn_iii() {
        let t = texts(&[
            ("proper/historia-november-4/lesson-v", "Nov IV five."),
            ("proper/epiphany-sunday-4/lesson-ix", "!Matt. 8:23-27\nGospel.\n\n~Homily\nBody."),
        ]);
        let mut f = feast("epiphany-sunday-4-resumed", Some(Category::Sunday));
        f.proper_id = Some("epiphany-sunday-4".to_string());
        let sun = celebrating(date(2026, 11, 15), Season::Pentecost, f);
        assert_eq!(resolve_matins_slot(&sun, "lesson-v", &t).1, "proper/historia-november-4/lesson-v");
        assert_eq!(resolve_matins_slot(&sun, "lesson-ix", &t).1, "proper/epiphany-sunday-4/lesson-ix");
    }
}

mod milestone_5a_burndown {
    use calendar::{Category, Date, Season};
    use liturgy::{ElementType, PrayerForm};

    use super::{compose, kinds};
    use crate::lectionary::{resolve_gospel, resolve_scripture};
    use crate::matins::resolve_matins_slot;
    use crate::testutil::{celebrating, date, feast, texts};

    #[test]
    fn anticipated_and_borrowed_epiphany_sundays_resolve_without_romans() {
        let mut f5 = feast("epiphany-sunday-5-anticipated", Some(Category::Sunday));
        f5.proper_id = Some("epiphany-sunday-5".to_string());
        let sat = celebrating(date(2026, 2, 7), Season::Epiphany, f5);
        assert_eq!(resolve_scripture(&sat, None).corpus_prefix, Some("scripture/initia/epiphany-5"));

        let mut f7 = feast("epiphany-sunday-7", Some(Category::Sunday));
        f7.proper_id = Some("pentecost-sunday-23".to_string());
        let sun7 = celebrating(date(2027, 2, 21), Season::Epiphany, f7);
        assert_eq!(resolve_scripture(&sun7, None).corpus_prefix, Some("scripture/initia/epiphany-6"));
    }

    #[test]
    fn nativity_octave_sunday_and_vigil_nativity_have_gospels() {
        let oct_sun = celebrating(date(2026, 12, 27), Season::Christmas, feast("nativity-sunday-within-octave", Some(Category::Lord)));
        assert_eq!(resolve_gospel(&oct_sun, None).unwrap().key, "scripture/gospels/nativity-sunday-within-octave");

        let vigil = celebrating(date(2028, 12, 24), Season::Advent, feast("vigil-nativity", Some(Category::Feria)));
        assert_eq!(resolve_gospel(&vigil, None).unwrap().key, "scripture/gospels/vigil-nativity");

        // On Sunday (2028-12-24), vigil-nativity renders its Matins Gospel without [Preview TODO],
        // and Lesson I is Advent IV Isaiah (never vigil-nativity/lesson-i).
        let hour = compose(Date::new(2028, 12, 24), PrayerForm::Private).unwrap();
        let lessons = kinds(&hour, ElementType::Lesson);
        assert_eq!(lessons[0].source_ref, "scripture/sundays/advent-4-i");
        let gospel = lessons.into_iter().find(|e| e.slot_ref == "matins-gospel").unwrap();
        assert_eq!(gospel.source_ref, "scripture/gospels/vigil-nativity");

        let mut vigil_day = celebrating(date(2028, 12, 24), Season::Advent, feast("vigil-nativity", Some(Category::Feria)));
        vigil_day.cal.temporal_week_id = Some("advent-sunday-4".to_string());
        let t_dup = texts(&[("proper/vigil-nativity/lesson-i", "Vigil homily")]);
        assert!(resolve_matins_slot(&vigil_day, "lesson-i", &t_dup).0.is_empty());
        assert_eq!(resolve_matins_slot(&vigil_day, "lesson-ix", &t_dup).1, "proper/vigil-nativity/lesson-i");
    }

    #[test]
    fn apostle_vigils_fall_back_to_common_of_vigils_of_apostles() {
        let t = texts(&[
            ("commons/vigil-apostles/lesson-i", "!John 15:12-16\nGospel.\n\n~Homily by S. Gregory\nBody."),
            ("commons/vigil-apostles/lesson-iii", "Common lesson iii"),
            ("proper/vigil-of-st-matthias/lesson-iii", "Matthias proper lesson iii"),
        ]);
        let mut f = feast("vigil-of-st-andrew", Some(Category::Feria));
        f.is_vigil = true;
        f.vigil_of = Some("st-andrew".to_string());
        let d = celebrating(date(2026, 11, 29), Season::Pentecost, f);
        assert_eq!(resolve_matins_slot(&d, "lesson-i", &t).1, "commons/vigil-apostles/lesson-i");

        let mut matthias = feast("vigil-of-st-matthias", Some(Category::Feria));
        matthias.is_vigil = true;
        matthias.vigil_of = Some("st-matthias".to_string());
        let dm = celebrating(date(2026, 2, 23), Season::Septuagesima, matthias);
        assert_eq!(resolve_matins_slot(&dm, "lesson-i", &t).1, "commons/vigil-apostles/lesson-i");
        assert_eq!(resolve_matins_slot(&dm, "lesson-iii", &t).1, "proper/vigil-of-st-matthias/lesson-iii");
    }

    #[test]
    fn lenten_twelve_lesson_feast_uses_commemorated_feria_for_lesson_xii() {
        let t = texts(&[
            ("proper/lent-1/lesson-i-wednesday", "Lenten Wednesday homily"),
            ("proper/lent-ember-wednesday/lesson-i", "Ember Wednesday homily"),
            ("commons/confessor-bishop/lesson-xii", "Common lesson xii"),
            ("commons/confessor-bishop/responsory-xii", "Common responsory xii"),
        ]);
        let f = feast("st-gregory-great", Some(Category::ConfessorBishop));
        let mut d = celebrating(date(2026, 3, 12), Season::Lent, f);
        d.cal.temporal_week_id = Some("lent-1".to_string());
        // 2026-03-11 is Wednesday; use 2026-03-11 for Wednesday test.
        let mut dw = celebrating(date(2026, 3, 11), Season::Lent, feast("st-gregory-great", Some(Category::ConfessorBishop)));
        dw.cal.temporal_week_id = Some("lent-1".to_string());
        dw.cal.feria_commemoration = Some(std::sync::Arc::new(feast("privileged-lenten-feria", Some(Category::Feria))));
        assert_eq!(resolve_matins_slot(&dw, "lesson-xii", &t).1, "proper/lent-1/lesson-i-wednesday");
        assert_eq!(resolve_matins_slot(&dw, "responsory-xii", &t).1, "commons/confessor-bishop/responsory-xii");

        d.cal.feria_commemoration = Some(std::sync::Arc::new(feast("lent-ember-wednesday", Some(Category::Feria))));
        assert_eq!(resolve_matins_slot(&d, "lesson-xii", &t).1, "proper/lent-ember-wednesday/lesson-i");
    }

    #[test]
    fn borrowed_epiphany_sunday_falls_back_to_epiphany_6_nocturn_ii() {
        let t = texts(&[("proper/epiphany-sunday-6/lesson-v", "Epiphany 6 sermon v")]);
        let mut f7 = feast("epiphany-sunday-7", Some(Category::Sunday));
        f7.proper_id = Some("pentecost-sunday-23".to_string());
        let sun7 = celebrating(date(2027, 2, 21), Season::Epiphany, f7);
        assert_eq!(resolve_matins_slot(&sun7, "lesson-v", &t).1, "proper/epiphany-sunday-6/lesson-v");
    }

    #[test]
    fn st_george_octave_and_angels_and_vigils_resolve_without_todos() {
        // St. George Octave Day 2 (2026-04-24) -> proper/st-george-octave-set-1/lesson-i..iii
        let george_oct = compose(Date::new(2026, 4, 24), PrayerForm::Private).unwrap();
        let g_lessons = kinds(&george_oct, ElementType::Lesson);
        assert_eq!(g_lessons.len(), 3);
        assert_eq!(g_lessons[0].source_ref, "proper/st-george-octave-set-1/lesson-i");

        // Apparition of St. Michael (2026-05-08) -> Nocturn I Scripture + commons/angel V-XII
        let michael = compose(Date::new(2026, 5, 8), PrayerForm::Private).unwrap();
        let m_lessons = kinds(&michael, ElementType::Lesson);
        assert_eq!(m_lessons[0].source_ref, "scripture/propers/common-angel-i");
        assert_eq!(m_lessons[4].source_ref, "commons/angel/lesson-v");
        assert!(m_lessons.iter().all(|e| !e.text.contains("[Preview TODO")));

        // St. Raphael (2026-10-24) -> proper/st-raphael-archangel/lesson-i..xii
        let raphael = compose(Date::new(2026, 10, 24), PrayerForm::Private).unwrap();
        let r_lessons = kinds(&raphael, ElementType::Lesson);
        assert_eq!(r_lessons[0].source_ref, "proper/st-raphael-archangel/lesson-i");
        assert_eq!(r_lessons[4].source_ref, "proper/st-raphael-archangel/lesson-v");
        assert!(r_lessons.iter().all(|e| !e.text.contains("[Preview TODO")));

        // Vigil of All Saints (2026-10-31) -> proper/vigil-of-all-saints/lesson-i..iii (@use commons/martyrs/lesson-ix..xi)
        let all_saints_vigil = compose(Date::new(2026, 10, 31), PrayerForm::Private).unwrap();
        let as_lessons = kinds(&all_saints_vigil, ElementType::Lesson);
        assert_eq!(as_lessons[0].source_ref, "proper/vigil-of-all-saints/lesson-i");
        assert!(as_lessons.iter().all(|e| !e.text.contains("[Preview TODO")));

        // Vigil of St. Lawrence & Vigil of St. Matthew
        let t = texts(&[
            ("proper/vigil-of-st-lawrence/lesson-i", "One martyr homily"),
            ("commons/vigil-apostles/lesson-i", "Apostle vigil homily"),
        ]);
        let mut lawrence_v = feast("vigil-of-st-lawrence", Some(Category::Feria));
        lawrence_v.is_vigil = true;
        let dl = celebrating(date(2026, 8, 9), Season::Pentecost, lawrence_v);
        assert_eq!(resolve_matins_slot(&dl, "lesson-i", &t).1, "proper/vigil-of-st-lawrence/lesson-i");

        let mut matthew_v = feast("vigil-of-st-matthew", Some(Category::Feria));
        matthew_v.is_vigil = true;
        matthew_v.vigil_of = Some("st-matthew".to_string());
        let dm = celebrating(date(2026, 9, 20), Season::Pentecost, matthew_v);
        assert_eq!(resolve_matins_slot(&dm, "lesson-i", &t).1, "commons/vigil-apostles/lesson-i");
    }
}

#[test]
fn advent_and_paschal_sunday_nocturn_antiphons_follow_breviary_psalter() {
    let ant_refs = |hour: &liturgy::OfficeHour, label: &str| -> Vec<String> {
        hour.sections
            .iter()
            .find(|s| s.label == label)
            .unwrap()
            .elements
            .iter()
            .filter(|e| e.kind == ElementType::Antiphon)
            .map(|e| e.source_ref.clone())
            .collect()
    };

    // I Sunday in Advent (2026-11-29): proper Advent Sunday antiphons in all three nocturns.
    let adv1 = compose(Date::new(2026, 11, 29), PrayerForm::Private).unwrap();
    assert_eq!(
        ant_refs(&adv1, "First Nocturn"),
        [
            "ordinary/matins/nocturn-1-antiphon-1-advent",
            "ordinary/matins/nocturn-1-antiphon-1-advent",
            "ordinary/matins/nocturn-1-antiphon-2-advent",
            "ordinary/matins/nocturn-1-antiphon-2-advent",
            "ordinary/matins/nocturn-1-antiphon-3-advent",
            "ordinary/matins/nocturn-1-antiphon-3-advent",
        ]
    );
    assert_eq!(
        ant_refs(&adv1, "Second Nocturn"),
        [
            "ordinary/matins/nocturn-2-antiphon-1-advent",
            "ordinary/matins/nocturn-2-antiphon-1-advent",
            "ordinary/matins/nocturn-2-antiphon-2-advent",
            "ordinary/matins/nocturn-2-antiphon-2-advent",
            "ordinary/matins/nocturn-2-antiphon-3-advent",
            "ordinary/matins/nocturn-2-antiphon-3-advent",
        ]
    );
    assert_eq!(
        ant_refs(&adv1, "Third Nocturn"),
        ["ordinary/matins/nocturn-3-antiphon-advent", "ordinary/matins/nocturn-3-antiphon-advent"]
    );

    // II Sunday after Easter (2026-04-26): Paschaltide Sunday N1/N2 proper single antiphons, N3 Alleluia.
    let easter2 = compose(Date::new(2026, 4, 26), PrayerForm::Private).unwrap();
    assert_eq!(
        ant_refs(&easter2, "First Nocturn"),
        ["ordinary/matins/nocturn-1-antiphon-paschal", "ordinary/matins/nocturn-1-antiphon-paschal"]
    );
    assert_eq!(
        ant_refs(&easter2, "Second Nocturn"),
        ["ordinary/matins/nocturn-2-antiphon-paschal", "ordinary/matins/nocturn-2-antiphon-paschal"]
    );
    assert_eq!(ant_refs(&easter2, "Third Nocturn"), ["shared/formulas/paschal-psalm-antiphon", "shared/formulas/paschal-psalm-antiphon"]);
}

#[test]
fn pre_lent_and_lent_sundays_use_proper_nocturn_3_antiphons() {
    let m = MoveableDates::compute(2026);
    let cases = [
        (m.septuagesima, "proper/septuagesima/nocturn-3-antiphon", "ordinary/matins/nocturn-3-versicle-sunday"),
        (m.sexagesima, "proper/sexagesima/nocturn-3-antiphon", "ordinary/matins/nocturn-3-versicle-sunday"),
        (m.quinquagesima, "proper/quinquagesima/nocturn-3-antiphon", "ordinary/matins/nocturn-3-versicle-sunday"),
        (m.lent1, "proper/lent-sunday-1/nocturn-3-antiphon", "ordinary/matins/nocturn-3-versicle-lent"),
        (m.lent2, "proper/lent-sunday-2/nocturn-3-antiphon", "ordinary/matins/nocturn-3-versicle-lent"),
        (m.lent3, "proper/lent-sunday-3/nocturn-3-antiphon", "ordinary/matins/nocturn-3-versicle-lent"),
        (m.lent4, "proper/laetare-sunday/nocturn-3-antiphon", "ordinary/matins/nocturn-3-versicle-lent"),
        (m.passion_sunday, "proper/passion-sunday/nocturn-3-antiphon", "ordinary/matins/nocturn-3-versicle-passiontide"),
        (m.palm_sunday, "proper/palm-sunday/nocturn-3-antiphon", "ordinary/matins/nocturn-3-versicle-passiontide"),
    ];
    for (d, expected_ant, expected_vers) in cases {
        let hour = compose(d, PrayerForm::Private).unwrap();
        let n3 = hour.sections.iter().find(|s| s.label == "Third Nocturn").unwrap();
        let ant = n3.elements.iter().find(|e| e.kind == ElementType::Antiphon).unwrap();
        let vers = n3.elements.iter().find(|e| e.kind == ElementType::Versicle && e.source_ref.contains("versicle")).unwrap();
        assert_eq!(ant.source_ref, expected_ant, "date {d}");
        assert_eq!(vers.source_ref, expected_vers, "date {d}");
    }
}

#[test]
fn common_matins_hymns_cover_martyrs_virgins_and_holy_women() {
    let hymn = |date| kinds(&compose(date, PrayerForm::Private).unwrap(), ElementType::Hymn)[0].source_ref.clone();
    // Many Martyrs (Breviary p. 53*): Ss Fabian & Sebastian, Ss John & Paul.
    assert_eq!(hymn(Date::new(2026, 1, 20)), "ordinary/matins/hymn-common-martyrs");
    assert_eq!(hymn(Date::new(2026, 6, 26)), "ordinary/matins/hymn-common-martyrs");
    // Virgins (p. 83*): the whole hymn for a Virgin Martyr (St Agnes), stanzas 2 and 3 left out
    // for a Virgin not a Martyr (St Martha).
    assert_eq!(hymn(Date::new(2026, 1, 21)), "ordinary/matins/hymn-common-virgin-martyr");
    assert_eq!(hymn(Date::new(2026, 7, 29)), "ordinary/matins/hymn-common-virgin");
    // Holy Women not Virgins (p. 88*): Ss Perpetua & Felicitas.
    assert_eq!(hymn(Date::new(2027, 3, 6)), "ordinary/matins/hymn-common-holy-women");
    // St Scholastica has her own hymn, Hymnis angelicis (p. 730), not the Common's.
    assert_eq!(hymn(Date::new(2026, 2, 10)), "proper/st-scholastica/hymn-matins");

    let body = |date| kinds(&compose(date, PrayerForm::Private).unwrap(), ElementType::Hymn)[0].text.clone();
    let (virgin_martyr, virgin) = (body(Date::new(2026, 1, 21)), body(Date::new(2026, 7, 29)));
    assert!(virgin_martyr.contains("This holy Virgin gained a double blessing"));
    assert!(virgin_martyr.contains("Death, and the friends of death"));
    assert!(!virgin.contains("This holy Virgin gained a double blessing"));
    assert!(!virgin.contains("Death, and the friends of death"));
    assert!(virgin.contains("By her protection, gracious God"));
}

#[test]
fn nocturn_2_chapters_and_versicles_cover_saturday_bvm_and_commons() {
    use crate::testutil::{celebrating, date, feast};
    use calendar::{Category, Season};

    let sat_bvm = compose(Date::new(2026, 7, 11), PrayerForm::Private).unwrap();
    let n2 = sat_bvm.sections.iter().find(|s| s.label == "Second Nocturn").unwrap();
    assert!(n2.elements.iter().any(|e| e.source_ref == "ordinary/matins/nocturn-2-chapter-saturday-bvm"));
    assert!(n2.elements.iter().any(|e| e.source_ref == "ordinary/matins/nocturn-2-chapter-versicle-saturday-bvm"));

    let check = |cat: Option<Category>, paschal: bool, exp_c: &str, exp_v: &str| {
        let f = feast("test-saint", cat);
        let d = celebrating(date(2026, 7, 15), Season::Pentecost, f);
        assert_eq!(super::nocturn_2_chapter_and_versicle(&d, paschal), (exp_c, exp_v));
    };
    check(Some(Category::Martyr), false, "ordinary/matins/nocturn-2-chapter-martyr", "ordinary/matins/nocturn-2-chapter-versicle-martyr");
    check(
        Some(Category::Martyr),
        true,
        "ordinary/matins/nocturn-2-chapter-martyr-pt",
        "ordinary/matins/nocturn-2-chapter-versicle-martyr-pt",
    );
    check(
        Some(Category::Martyrs),
        false,
        "ordinary/matins/nocturn-2-chapter-martyrs",
        "ordinary/matins/nocturn-2-chapter-versicle-martyrs",
    );
    check(
        Some(Category::Martyrs),
        true,
        "ordinary/matins/nocturn-2-chapter-martyr-pt",
        "ordinary/matins/nocturn-2-chapter-versicle-martyr-pt",
    );
    check(
        Some(Category::ConfessorBishop),
        false,
        "ordinary/matins/nocturn-2-chapter-confessor-bishop",
        "ordinary/matins/nocturn-2-chapter-versicle-confessor",
    );
    check(
        Some(Category::Confessor),
        false,
        "ordinary/matins/nocturn-2-chapter-confessor",
        "ordinary/matins/nocturn-2-chapter-versicle-confessor",
    );
    check(Some(Category::Virgin), false, "ordinary/matins/nocturn-2-chapter-virgin", "ordinary/matins/nocturn-2-chapter-versicle-virgin");
    check(
        Some(Category::VirginMartyr),
        false,
        "ordinary/matins/nocturn-2-chapter-virgin-martyr",
        "ordinary/matins/nocturn-2-chapter-versicle-virgin",
    );
    check(
        Some(Category::HolyWoman),
        false,
        "ordinary/matins/nocturn-2-chapter-holy-woman",
        "ordinary/matins/nocturn-2-chapter-versicle-virgin",
    );
}

#[test]
fn paschaltide_one_lesson_feria_uses_paschal_short_lesson_and_respond() {
    let mut found = false;
    for day_offset in 0..35 {
        let d = Date::new(2026, 4, 20).add_days(day_offset);
        let hour = compose(d, PrayerForm::Private).unwrap();
        if hour.decisions.iter().any(|dec| dec.rule == "context:office-form" && dec.outcome == "one-lesson") {
            let lesson = kinds(&hour, ElementType::Lesson).into_iter().find(|e| e.slot_ref == "short-lesson").unwrap();
            let resp = kinds(&hour, ElementType::ShortResponsory).into_iter().next().unwrap();
            assert_eq!(lesson.source_ref, "ordinary/matins/short-lesson-paschal", "date {d}");
            assert_eq!(resp.source_ref, "ordinary/matins/short-responsory-paschal", "date {d}");
            found = true;
            break;
        }
    }
    assert!(found, "expected a one-lesson weekday in Paschaltide 2026");
}

#[test]
fn benedict_blessing_11_and_vigil_commemoration_blessings() {
    use crate::testutil::{celebrating, date, feast};
    use calendar::{Category, Season};

    // St. Benedict (2026-03-21) takes his own Blessing 11.
    let ben = compose(Date::new(2026, 3, 21), PrayerForm::Private).unwrap();
    let blessings: Vec<&str> = kinds(&ben, ElementType::Blessing).iter().map(|e| e.source_ref.as_str()).collect();
    assert!(blessings.contains(&"ordinary/matins/blessing-11-benedict"));

    let mut sol_ben = celebrating(date(2026, 7, 11), Season::Pentecost, feast("solemnity-st-benedict", Some(Category::Confessor)));
    assert_eq!(super::blessing_11_ref(&sol_ben), "ordinary/matins/blessing-11-benedict");
    if let Some(c) = sol_ben.cal.celebration.as_mut() {
        std::sync::Arc::make_mut(c).id = "benedict-octave-day".into();
        std::sync::Arc::make_mut(c).octave_of = Some("solemnity-st-benedict".into());
    }
    assert_eq!(super::blessing_11_ref(&sol_ben), "ordinary/matins/blessing-11-benedict");

    // A three-lesson feast commemorating a Vigil uses Blessing 9 before Lesson I.
    let mut saint_day = celebrating(date(2026, 8, 9), Season::Pentecost, feast("st-roman", Some(Category::Martyr)));
    let mut vigil = feast("vigil-of-st-lawrence", Some(Category::Feria));
    vigil.is_vigil = true;
    saint_day.cal.commemorations.push(std::sync::Arc::new(vigil));
    assert_eq!(
        super::three_lesson_blessings(&saint_day, &engine().texts),
        ["ordinary/matins/blessing-9", "ordinary/matins/blessing-11-saint", "ordinary/matins/blessing-12"]
    );
}

/// Breviary Supplemental, December 8. The feast borrows the first two
/// nocturns' psalmody and gives its own third antiphon and all three versicles.
#[test]
fn conception_uses_the_supplemental_with_the_common_of_our_lady() {
    let refs = |d: Date, kind| -> Vec<String> {
        kinds(&compose(d, PrayerForm::Private).unwrap(), kind).iter().map(|e| e.source_ref.clone()).collect()
    };
    let own = |k: &str| format!("proper/conception-bvm/{k}");
    for d in [Date::new(2026, 12, 8), Date::new(2030, 12, 9), Date::new(2026, 12, 15)] {
        assert_eq!(refs(d, ElementType::Invitatory)[0], own("invitatory"), "{d}");
        assert_eq!(refs(d, ElementType::Hymn), [own("hymn-matins"), "ordinary/matins/te-decet-laus".to_string()], "{d}");
        let ants = refs(d, ElementType::Antiphon);
        for n in 1..=12 {
            let variant = if n == 11 { "-advent" } else { "" };
            let key = format!("ordinary/matins/common-bvm-ant-{n}{variant}");
            assert_eq!(ants.iter().filter(|a| **a == key).count(), 2, "{d}: antiphon {n}");
        }
        assert_eq!(ants.iter().filter(|a| **a == own("nocturn-3-antiphon")).count(), 2, "{d}");
        let versicles = refs(d, ElementType::Versicle);
        for v in ["nocturn-1-versicle", "nocturn-2-versicle", "nocturn-3-versicle"] {
            assert!(versicles.contains(&own(v)), "{d}: {v}");
        }
        let psalms = refs(d, ElementType::Psalm);
        assert!(psalms.contains(&"psalms/008".to_string()) && psalms.contains(&"psalms/087".to_string()), "{d}: {psalms:?}");
    }
    assert!(refs(Date::new(2026, 3, 25), ElementType::Antiphon).iter().any(|a| a == "ordinary/matins/common-bvm-ant-11-advent"));
    assert!(refs(Date::new(2026, 9, 8), ElementType::Antiphon).iter().any(|a| a == "ordinary/matins/common-bvm-ant-11"));
    for date in [Date::new(2026, 12, 8), Date::new(2030, 12, 9)] {
        let h = compose(date, PrayerForm::Private).unwrap();
        assert!(kinds(&h, ElementType::Invitatory)[0].text.contains("Let us celebrate the Conception"));
        let hymn = kinds(&h, ElementType::Hymn)[0];
        assert!(hymn.text.contains("Gabriel brought") && hymn.text.contains("Virgin-born"));
        assert!(kinds(&h, ElementType::Canticle).iter().any(|e| e.source_ref == "canticles/sirach-39"));
        let lessons = kinds(&h, ElementType::Lesson);
        assert_eq!(lessons[0].incipit, "Ecclus. 24:3-22");
        assert!(lessons[4].text.contains("Ambrose"));
        assert!(lessons[8].text.contains("Augustine"));
        for kind in [ElementType::Lesson, ElementType::Responsory] {
            let keys = refs(date, kind);
            let proper: Vec<_> = keys.iter().filter(|k| k.starts_with("proper/conception-bvm/")).collect();
            assert_eq!(proper.len(), 12);
            assert_eq!(proper.into_iter().collect::<std::collections::BTreeSet<_>>().len(), 12);
        }
    }
    let dec9 = Date::new(2026, 12, 9);
    assert_eq!(refs(dec9, ElementType::Invitatory)[0], own("invitatory"));
    assert_eq!(refs(dec9, ElementType::Hymn), [own("hymn-matins")]);
    assert!(!refs(dec9, ElementType::Antiphon).iter().any(|a| a.contains("matins-antiphon")));
    let dec13 = Date::new(2026, 12, 13);
    assert_eq!(refs(dec13, ElementType::Invitatory)[0], "ordinary/matins/invitatory-advent-3");
    assert_eq!(refs(dec13, ElementType::Hymn)[0], "ordinary/matins/hymn-advent");
    assert!(!refs(dec13, ElementType::Antiphon).iter().any(|a| a.starts_with("proper/conception-bvm/")));
}

#[test]
fn conception_octave_weekdays_take_dated_lessons_and_the_weekdays_turn_of_responses() {
    // Supplemental December 9, 10, 12, 14. The ordo commemorates Damasus on
    // the 11th, where the Supplemental has his full office. Leave those lessons open.
    for (date, day, first, turn) in [
        (Date::new(2026, 12, 9), 2, "Mary exults", 3),
        (Date::new(2026, 12, 10), 3, "Beloved, this is", 1),
        (Date::new(2026, 12, 12), 5, "The blessed Mother", 3),
        (Date::new(2026, 12, 14), 7, "It was stated", 1),
        // The feast transfers to Monday. Tuesday still takes December 10.
        (Date::new(2030, 12, 10), 3, "Beloved, this is", 2),
    ] {
        let h = compose(date, PrayerForm::Private).unwrap();
        let lessons = kinds(&h, ElementType::Lesson);
        assert_eq!(lessons.len(), 3, "{date}");
        assert!(lessons[0].text.contains(first), "{date}");
        let prefix = format!("proper/conception-bvm-octave-day-{day}/");
        assert!(lessons.iter().all(|e| e.source_ref.starts_with(&prefix)));
        let ants = kinds(&h, ElementType::Antiphon);
        for n in 1..=2 {
            let key = format!("{prefix}nocturn-{n}-antiphon");
            let pair: Vec<_> = ants.iter().filter(|e| e.source_ref == key).collect();
            assert_eq!(pair.len(), 2, "{date}");
            // XXIV.8. Announce only the opening before the psalms, then sing the whole.
            let opening = match day {
                2 => ["Blessed.", "O holy Mother of God."],
                3 => ["Sing for us.", "In thy grace."],
                5 => ["God shall help her.", "Thy lips, O my spouse."],
                7 => ["A fountain of gardens.", "O holy Mother of God."],
                _ => unreachable!(),
            };
            assert_eq!(pair[0].display_text(), opening[n - 1], "{date}");
            assert_eq!(pair[1].display_text(), pair[0].text, "{date}");
        }
        let vv = kinds(&h, ElementType::Versicle);
        assert!(vv.iter().any(|v| v.source_ref == format!("proper/conception-bvm/nocturn-{turn}-versicle")));
        assert!(vv.iter().any(|v| v.text.contains("Full of grace are thy lips")));
        let rr = kinds(&h, ElementType::Responsory);
        assert_eq!(rr.len(), 3);
        let set = [["i", "ii", "iii"], ["v", "vi", "vii"], ["ix", "x", "xi"]][turn - 1];
        for (r, slot) in rr.iter().zip(set) {
            assert_eq!(r.source_ref, format!("proper/conception-bvm/responsory-{slot}"));
        }
        assert!(rr[2].text.contains("V. Glory be"));
        assert_eq!(rr[2].text.lines().nth(2), rr[2].text.lines().last());
    }
    let ember = compose(Date::new(2033, 12, 14), PrayerForm::Private).unwrap();
    assert!(kinds(&ember, ElementType::Lesson).iter().all(|e| !e.source_ref.starts_with("proper/conception-bvm")));
}

/// A generated final day of an octave says all as on the Feast (St. Benedict Breviary p. 238), not
/// the weekday's invitatory and hymn.
#[test]
fn octave_days_take_the_feasts_invitatory_and_hymn() {
    let first = |d: Date, kind| kinds(&compose(d, PrayerForm::Private).unwrap(), kind)[0].source_ref.clone();
    for (d, feast) in
        [(Date::new(2027, 1, 13), "epiphany"), (Date::new(2027, 6, 17), "ascension"), (Date::new(2027, 7, 8), "corpus-christi")]
    {
        assert_eq!(first(d, ElementType::Invitatory), format!("ordinary/matins/invitatory-{feast}"), "{d}");
        assert_eq!(first(d, ElementType::Hymn), format!("ordinary/matins/hymn-{feast}"), "{d}");
    }
}

#[test]
fn proper_feast_invitatories_and_hymns_override_psalter_and_commons() {
    let first = |d: Date, kind| kinds(&compose(d, PrayerForm::Private).unwrap(), kind)[0].clone();

    // Apparition of St. Michael (2026-05-08): Paschaltide proper invitatory + Sept 29 hymn.
    assert_eq!(first(Date::new(2026, 5, 8), ElementType::Invitatory).source_ref, "proper/apparition-st-michael/invitatory");
    assert_eq!(first(Date::new(2026, 5, 8), ElementType::Hymn).source_ref, "proper/apparition-st-michael/hymn-matins");

    // Sanctoral proper invitatories & hymns (#1073).
    assert_eq!(first(Date::new(2026, 2, 2), ElementType::Invitatory).source_ref, "proper/purification-bvm/invitatory");
    assert_eq!(first(Date::new(2026, 2, 2), ElementType::Hymn).source_ref, "ordinary/matins/hymn-common-bvm");
    assert_eq!(first(Date::new(2026, 3, 19), ElementType::Invitatory).source_ref, "proper/st-joseph/invitatory");
    assert_eq!(first(Date::new(2026, 3, 19), ElementType::Hymn).source_ref, "proper/st-joseph/hymn-matins");
    assert_eq!(first(Date::new(2026, 3, 21), ElementType::Invitatory).source_ref, "ordinary/matins/invitatory-common-confessors");
    assert_eq!(first(Date::new(2026, 3, 21), ElementType::Hymn).source_ref, "proper/st-benedict/hymn-matins");
    assert_eq!(first(Date::new(2026, 3, 25), ElementType::Invitatory).source_ref, "proper/annunciation/invitatory");
    assert_eq!(first(Date::new(2026, 3, 25), ElementType::Hymn).source_ref, "ordinary/matins/hymn-common-bvm");
    assert_eq!(first(Date::new(2026, 4, 29), ElementType::Hymn).source_ref, "proper/solemnity-st-joseph/hymn-matins");
    assert_eq!(first(Date::new(2026, 6, 24), ElementType::Invitatory).source_ref, "proper/nativity-john-baptist/invitatory");
    assert_eq!(first(Date::new(2026, 6, 24), ElementType::Hymn).source_ref, "proper/nativity-john-baptist/hymn-matins");
    assert_eq!(first(Date::new(2026, 6, 25), ElementType::Invitatory).source_ref, "proper/nativity-john-baptist/invitatory");
    assert_eq!(first(Date::new(2026, 6, 25), ElementType::Hymn).source_ref, "proper/nativity-john-baptist/hymn-matins");
    assert_eq!(first(Date::new(2026, 6, 30), ElementType::Invitatory).source_ref, "proper/commemoration-st-paul-apostle/invitatory");
    assert_eq!(first(Date::new(2026, 6, 30), ElementType::Hymn).source_ref, "proper/commemoration-st-paul-apostle/hymn-matins");
    assert_eq!(first(Date::new(2026, 7, 2), ElementType::Invitatory).source_ref, "proper/visitation-bvm/invitatory");
    assert_eq!(first(Date::new(2026, 7, 20), ElementType::Invitatory).source_ref, "proper/st-elias-prophet/invitatory");
    assert_eq!(first(Date::new(2026, 8, 1), ElementType::Invitatory).source_ref, "ordinary/matins/invitatory-common-apostles");
    assert_eq!(first(Date::new(2026, 8, 1), ElementType::Hymn).source_ref, "proper/chains-st-peter/hymn-matins");
    assert_eq!(first(Date::new(2026, 8, 10), ElementType::Invitatory).source_ref, "proper/st-lawrence/invitatory");
    assert_eq!(first(Date::new(2026, 8, 10), ElementType::Hymn).source_ref, "ordinary/matins/hymn-common-martyr");

    // Assumption & Octave (Aug 15, 17): SBB p. 943 proper invitatory + Common BVM Quem terra hymn.
    for d in [Date::new(2026, 8, 15), Date::new(2026, 8, 17)] {
        assert_eq!(first(d, ElementType::Invitatory).source_ref, "proper/assumption-bvm/invitatory", "{d}");
        let h = first(d, ElementType::Hymn);
        assert_eq!(h.source_ref, "proper/assumption-bvm/hymn-matins", "{d}");
        assert!(h.text.contains("The God whom earth"), "{d}: expected Common BVM Quem terra");
    }

    assert_eq!(first(Date::new(2026, 9, 15), ElementType::Invitatory).source_ref, "proper/seven-sorrows-bvm/invitatory");
    assert_eq!(first(Date::new(2026, 10, 7), ElementType::Invitatory).source_ref, "proper/holy-rosary-bvm/invitatory");
    assert_eq!(first(Date::new(2026, 10, 7), ElementType::Hymn).source_ref, "proper/holy-rosary-bvm/hymn-matins");
}

#[test]
fn epiphany_octave_uses_the_set_for_each_nocturn_and_the_weekday_responsories() {
    // St. Benedict Breviary pp. 227–229. The sets skip Sunday but the
    // versicles and responsories turn with the civil weekday.
    for (d, first, second, verse, response) in [
        (7, "epiphany-ant-1", "epiphany-ant-2", 1, "Three are the precious gifts"),
        (8, "epiphany-ant-3", "christmas-ant-5", 2, "Arise, shine"),
        (9, "epiphany-ant-5", "epiphany-ant-6", 3, "The star which"),
        (11, "epiphany-ant-7", "epiphany-ant-8", 1, "Three are the precious gifts"),
        (12, "epiphany-ant-9", "epiphany-ant-10", 2, "Arise, shine"),
    ] {
        let hour = compose(Date::new(2027, 1, d), PrayerForm::Private).unwrap();
        for (name, ant) in [("First Nocturn", first), ("Second Nocturn", second)] {
            let section = hour.sections.iter().find(|s| s.label == name).unwrap();
            let ants: Vec<_> = section.elements.iter().filter(|e| e.kind == ElementType::Antiphon).map(|e| e.source_ref.as_str()).collect();
            assert_eq!(ants, vec![format!("ordinary/matins/{ant}"); 2]);
            assert_eq!(section.elements.iter().filter(|e| e.kind == ElementType::Psalm).count(), 6);
        }
        let vv = kinds(&hour, ElementType::Versicle);
        assert!(vv.iter().any(|e| e.source_ref == format!("ordinary/matins/epiphany-versicle-{verse}")));
        assert!(vv.iter().any(|e| e.source_ref == "ordinary/matins/nocturn-2-chapter-versicle-epiphany"));
        let rr = kinds(&hour, ElementType::Responsory);
        assert_eq!(rr.len(), 3);
        assert!(rr[0].text.contains(response), "{}", rr[0].text);
        assert!(rr[2].text.contains("Glory be to the Father"));
    }
    // Day III falling on Thursday: avoid repeating "All the world" (p. 228).
    let thursday = compose(Date::new(2025, 1, 9), PrayerForm::Private).unwrap();
    assert!(kinds(&thursday, ElementType::Versicle).iter().any(|e| e.source_ref == "ordinary/matins/epiphany-versicle-2"));
    for d in [6, 10, 13] {
        let hour = compose(Date::new(2027, 1, d), PrayerForm::Private).unwrap();
        let rr = kinds(&hour, ElementType::Responsory);
        assert_eq!(rr.len(), 12);
        assert!(rr[0].text.contains("To-day when the Lord was baptized"));
    }
}

#[test]
fn epiphany_sundays_and_ferias_take_the_responsories_after_the_octave() {
    // St. Benedict Breviary pp. 240–243. The numbered Sundays, including
    // the long season in 2027, share one sequence of twelve.
    for date in [Date::new(2027, 1, 17), Date::new(2027, 2, 21)] {
        let hour = compose(date, PrayerForm::Priest).unwrap();
        let rr = kinds(&hour, ElementType::Responsory);
        assert_eq!(rr.len(), 12);
        assert!(rr[0].text.contains("rebuke me not"));
        assert!(rr[11].text.contains("One Seraph"));
        for (idx, r) in rr.iter().enumerate() {
            assert_eq!(r.text.contains("Glory be to the Father"), (idx + 1) % 4 == 0);
        }
    }
    for (date, incipit) in [
        (Date::new(2026, 1, 16), "I will thank thee"),
        (Date::new(2026, 1, 19), "O how plentiful"),
        (Date::new(2026, 2, 3), "Hold not thy peace"),
        (Date::new(2026, 2, 4), "Cut me not off"),
        (Date::new(2026, 1, 22), "in thee have I put my trust"),
    ] {
        let hour = compose(date, PrayerForm::Deacon).unwrap();
        let rr = kinds(&hour, ElementType::Responsory);
        assert_eq!(rr.len(), 3);
        assert!(rr[0].text.contains(incipit), "{date}: {}", rr[0].text);
        assert!(rr[2].text.contains("Glory be to the Father"));
    }
    // The Saturday anticipation uses Sunday V's homily, not Saturday's
    // scripture set (2026 ordo, 7 February).
    let sat = compose(Date::new(2026, 2, 7), PrayerForm::Private).unwrap();
    assert_eq!(kinds(&sat, ElementType::Lesson)[0].source_ref, "proper/epiphany-sunday-5/lesson-ix");
    let rr = kinds(&sat, ElementType::Responsory);
    assert_eq!(rr[0].source_ref, "seasonal/epiphany/responsory-ix");
    assert_eq!(rr[2].source_ref, "seasonal/epiphany/responsory-xi");
    assert!(rr[2].text.contains("V. Glory be"));
    assert_eq!(rr[2].text.lines().nth(2), rr[2].text.lines().last());
    let sun = compose(Date::new(2026, 1, 25), PrayerForm::Private).unwrap();
    assert!(!kinds(&sun, ElementType::Responsory)[10].text.contains("V. Glory be"));
    let septuagesima = compose(Date::new(2026, 2, 8), PrayerForm::Private).unwrap();
    assert!(!kinds(&septuagesima, ElementType::Responsory).iter().any(|e| e.source_ref.starts_with("seasonal/epiphany/")));
}

fn refs(hour: &OfficeHour) -> Vec<&str> {
    hour.sections.iter().flat_map(|s| &s.elements).map(|e| e.source_ref.as_str()).collect()
}

fn incipits(hour: &OfficeHour) -> Vec<&str> {
    kinds(hour, ElementType::Lesson).into_iter().map(|e| e.incipit.as_str()).collect()
}

/// Every feast in `OWN_NOCTURNS` says what the Breviary prints for it, not its Common's.
#[test]
fn feasts_with_their_own_nocturns_say_them() {
    // The feasts a Sunday displaces in the first year are kept in the second.
    let years = [2026, 2027].map(|y| (year_days(y), MoveableDates::compute(y)));
    for (id, slots) in super::OWN_NOCTURNS {
        // March 24 is always in Lent, when the feria prevails, and the ordo gives St Cecilia an
        // office of three lessons (ordos 2024–2026).
        if matches!(*id, "st-gabriel-archangel" | "st-cecilia") {
            continue;
        }
        let (day, moveable) = years
            .iter()
            .find_map(|(days, m)| Some((days.iter().find(|d| d.celebration.as_deref().is_some_and(|c| c.id == *id))?, m)))
            .unwrap_or_else(|| panic!("{id} not kept"));
        let hour = engine().compose_hour("matins", day, moveable, PrayerForm::Private).unwrap();
        let used = refs(&hour);
        for slot in *slots {
            let key = format!("proper/{id}/{slot}");
            assert!(used.contains(&key.as_str()), "{id}: {slot} not said");
        }
    }
}

/// The weekdays of an octave say the feast's antiphons, versicle, chapter and three of its
/// responsories in turn (St. Benedict Breviary pp. 854–855, 948, 1047).
#[test]
fn weekdays_of_an_octave_say_the_feasts_own_office() {
    for (date, feast, responsories) in [
        (Date::new(2026, 8, 18), "assumption-bvm", ["v", "vi", "vii"]),
        (Date::new(2026, 11, 3), "all-saints", ["v", "vi", "vii"]),
        (Date::new(2026, 11, 4), "all-saints", ["ix", "x", "xi"]),
    ] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        let used = refs(&hour);
        assert!(used.contains(&format!("proper/{feast}/nocturn-2-chapter").as_str()), "{date}");
        assert!(used.contains(&format!("proper/{feast}/nocturn-2-chapter-versicle").as_str()), "{date}");
        let rr = kinds(&hour, ElementType::Responsory);
        let expected = responsories.map(|r| format!("proper/{feast}/responsory-{r}"));
        assert_eq!(rr.iter().map(|r| r.source_ref.as_str()).collect::<Vec<_>>(), expected, "{date}");
        assert!(rr[2].text.contains("V. Glory be to the Father"), "{date}: the third closes the nocturn");
    }
}

/// Whether the first `count` responsories are those of `source`, whichever key names them.
fn says_responsories(hour: &OfficeHour, source: &str, count: usize) -> bool {
    let rr = kinds(hour, ElementType::Responsory);
    rr.len() >= count
        && (1..=count).all(|n| rr[n - 1].text == engine().texts.get(&format!("{source}/responsory-{}", super::roman_lesson(n))))
}

/// The Octave Day of the Epiphany reads the occurring part of First Corinthians in four
/// (St. Benedict Breviary p. 238; ordos 2021–2026), and its beginning on a Sunday (p. 235).
#[test]
fn epiphany_octave_day_reads_the_occurring_scripture() {
    for (year, expected) in [
        (2030, ["1 Cor. 1:1-4", "1 Cor. 1:5-9", "1 Cor. 1:10, 11", "1 Cor. 1:12, 13"]),
        (2025, ["1 Cor. 2:1, 2", "1 Cor. 2:3-5", "1 Cor. 2:6-9", "1 Cor. 2:10-13"]),
        (2026, ["1 Cor. 5:1, 2", "1 Cor. 5:3-5", "1 Cor. 5:6-8", "1 Cor. 5:9-11"]),
        (2027, ["1 Cor. 6:1-6", "1 Cor. 6:7-11", "1 Cor. 6:12-14", "1 Cor. 6:15-18"]),
        (2028, ["1 Cor. 7:1-4", "1 Cor. 7:5, 6", "1 Cor. 7:7-9", "1 Cor. 7:10-14"]),
        (2023, ["1 Cor. 13:1-3", "1 Cor. 13:4-7", "1 Cor. 13:8-10", "1 Cor. 13:11-13"]),
        (2024, ["1 Cor. 16:1-4", "1 Cor. 16:5-9", "1 Cor. 16:10, 11", "1 Cor. 16:12-14"]),
    ] {
        let hour = compose(Date::new(year, 1, 13), PrayerForm::Private).unwrap();
        assert_eq!(incipits(&hour)[..4], expected, "{year}");
        assert!(says_responsories(&hour, "proper/epiphany", 4), "{year}");
    }
}

/// The Octave Day of All Saints reads the occurring feria in four, with its responsories
/// (St. Benedict Breviary pp. 554–556, 1053; ordos 2022–2025, November 8).
#[test]
fn all_saints_octave_day_reads_the_occurring_scripture() {
    for (year, first, weekday) in
        [(2022, "Dan. ", "tuesday"), (2023, "Ezek. 40:1", "wednesday"), (2024, "Ezek. ", "friday"), (2025, "Ezek. ", "saturday")]
    {
        let hour = compose(Date::new(year, 11, 8), PrayerForm::Private).unwrap();
        assert!(incipits(&hour)[..4].iter().all(|i| i.starts_with(&first[..4])), "{year}: {:?}", incipits(&hour));
        assert!(incipits(&hour)[0].starts_with(first), "{year}");
        let rr = kinds(&hour, ElementType::Responsory);
        assert_eq!(rr[0].source_ref, format!("proper/historia-november-1/responsory-i-{weekday}"), "{year}");
        let glorias: Vec<bool> = rr[..4].iter().map(|r| r.text.contains("Glory be")).collect();
        assert_eq!(glorias, [false, false, false, true], "{year}");
    }
}

/// The Sundays after Pentecost to the first of August (St. Benedict Breviary pp. 534–568, headed
/// there "after Trinity"; ordos 2021–2026). The ninth is reached only when Pascha is April 4, and
/// then falls on St James, so its book begins on the Tuesday.
#[test]
fn pentecost_sundays_read_samuel_and_kings_in_course() {
    for (date, first) in [
        (Date::new(2026, 6, 14), "1 Sam. 1:"),
        (Date::new(2026, 6, 21), "1 Sam. 9:"),
        (Date::new(2026, 7, 12), "2 Sam. 12:"),
        (Date::new(2026, 7, 19), "1 Kings 1:"),
        (Date::new(2029, 7, 22), "1 Kings 9:"),
        (Date::new(2010, 7, 27), "2 Kings 1:"),
        (Date::new(2026, 8, 2), "Prov. 1:"),
    ] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        assert!(incipits(&hour)[0].starts_with(first), "{date}: {}", incipits(&hour)[0]);
    }
}

/// Single days whose lessons or blessings differ from their Common or season.
#[test]
fn single_days_read_what_the_breviary_appoints() {
    let text = |date: Date, n: usize| kinds(&compose(date, PrayerForm::Private).unwrap(), ElementType::Lesson)[n - 1].text.clone();
    let incipit = |date: Date, n: usize| kinds(&compose(date, PrayerForm::Private).unwrap(), ElementType::Lesson)[n - 1].incipit.clone();
    assert!(text(Date::new(2026, 2, 24), 5).contains("Her foundations are upon the holy hills")); // pp. 38*, 738
    assert!(incipit(Date::new(2026, 5, 1), 1).starts_with("James 1:")); // pp. 439, 801
    assert!(incipit(Date::new(2026, 5, 6), 1).starts_with("1 John 1:")); // pp. 172, 814
    let july_6 = Date::new(2026, 7, 6); // pp. 890–892
    assert_eq!(incipit(july_6, 1), "1 Cor. 4:1-4");
    assert!(text(july_6, 5).contains("What thanks can we pay you, O blessed Apostles"));
    assert_eq!(incipit(july_6, 9), "Matt. 14:22");
    let hour = compose(july_6, PrayerForm::Private).unwrap();
    assert!(says_responsories(&hour, "commons/apostle", 12));
    assert!(refs(&hour).contains(&"scripture/gospels/ss-peter-paul-octave-day"));
    assert!(incipit(Date::new(2026, 11, 28), 1).starts_with("John 1:35")); // p. 1077
    // The Vigil of All Saints keeps its homily when the fifth week of October begins before it
    // and when it is anticipated on a Saturday (pp. 60*, 1039; #1184).
    for date in [Date::new(2026, 10, 31), Date::new(2029, 10, 31), Date::new(2027, 10, 30)] {
        assert!(incipit(date, 1).starts_with("Luke 6:17"), "{date}");
        assert!(text(date, 1).contains("S. Ambrose"), "{date}");
    }
}

/// The Vigil of Pentecost takes the ninth, tenth and twelfth responsories of the Ascension
/// (St. Benedict Breviary p. 478), not those of the Sunday whose Lauds it shares.
#[test]
fn vigil_of_pentecost_takes_the_ascensions_last_responsories() {
    let hour = compose(Date::new(2026, 5, 30), PrayerForm::Private).unwrap();
    let rr = kinds(&hour, ElementType::Responsory);
    for (r, opening) in rr.iter().zip(["R. I will pray the Father", "R. Thou makest the clouds", "R. If I go not away"]) {
        assert!(r.text.starts_with(opening), "{}", r.text);
    }
}

#[test]
fn christmas_eve_has_its_own_versicles_and_chapter() {
    // St. Benedict Breviary pp. 147–148. On a Sunday the versicle belongs to the third nocturn.
    let feria = compose(Date::new(2026, 12, 24), PrayerForm::Private).unwrap();
    for key in ["nocturn-versicle", "nocturn-2-chapter"] {
        assert!(refs(&feria).contains(&format!("proper/vigil-nativity/{key}").as_str()), "{key}");
    }
    assert!(kinds(&feria, ElementType::Versicle).iter().any(|v| v.text.starts_with("V. Be ye steadfast.")));
    let sunday = compose(Date::new(2028, 12, 24), PrayerForm::Private).unwrap();
    let third = sunday.sections.iter().find(|s| s.label == "Third Nocturn").unwrap();
    assert!(third.elements.iter().any(|e| e.source_ref == "proper/vigil-nativity/nocturn-versicle"));
}

#[test]
fn each_gospel_of_christmas_has_its_own_blessing() {
    // St. Benedict Breviary pp. 162–164.
    let hour = compose(Date::new(2026, 12, 25), PrayerForm::Private).unwrap();
    let blessings: Vec<&str> = kinds(&hour, ElementType::Blessing).into_iter().map(|e| e.source_ref.as_str()).collect();
    assert_eq!(
        blessings[blessings.len() - 4..],
        [
            "ordinary/matins/blessing-9",
            "ordinary/matins/blessing-12-other-gospel",
            "proper/christmas/blessing-xi",
            "proper/christmas/blessing-xii"
        ]
    );
}

#[test]
fn tenebrae_repeats_the_whole_last_responsory_of_each_nocturn() {
    // Monastic Diurnal p. 293: after the verse and its repetend, the responsory again to the verse.
    let holy_friday = MoveableDates::compute(2026).easter.add_days(-2);
    let hour = compose(holy_friday, PrayerForm::Private).unwrap();
    let rr = kinds(&hour, ElementType::Responsory);
    assert_eq!(rr.len(), 9);
    for (i, r) in rr.iter().enumerate() {
        let lines: Vec<&str> = r.text.lines().collect();
        assert_eq!(lines.len() > 3 && lines[0] == *lines.last().unwrap(), i % 3 == 2, "{}: {}", i + 1, r.text);
    }
}

/// Lent's invitatory is Sunday's only: the ferias keep the weekday's (St. Benedict Breviary p. 321;
/// 2026 ordo, "Mon. Off. in Lent"). Passiontide's is daily.
#[test]
fn lenten_ferias_keep_the_weekday_invitatory() {
    let m = MoveableDates::compute(2026);
    let invitatory = |date| refs(&compose(date, PrayerForm::Private).unwrap()).into_iter().any(|r| r.contains("invitatory-lent"));
    assert!(invitatory(m.lent1));
    assert!(!invitatory(m.lent1.add_days(2)));
}

/// "All is said as on the Epiphany" but the lessons, which begin 1 Corinthians
/// (Breviary p. 235; 2026 ordo, January 11: "As on Feast (217f), except: XII Lessons (235f)").
#[test]
fn sunday_within_the_epiphany_octave_is_said_as_the_feast() {
    for date in [Date::new(2026, 1, 11), Date::new(2027, 1, 10)] {
        let hour = compose(date, PrayerForm::Private).unwrap();
        let used = refs(&hour);
        for key in ["epiphany-ant-1", "epiphany-ant-13", "epiphany-versicle-1", "epiphany-versicle-2", "epiphany-versicle-3"] {
            assert!(used.contains(&format!("ordinary/matins/{key}").as_str()), "{date}: {key}");
        }
        assert_eq!(incipits(&hour)[..4], ["1 Cor. 1:1-4", "1 Cor. 1:5-9", "1 Cor. 1:10, 11", "1 Cor. 1:12, 13"], "{date}");
    }
}

/// When 13 January is a Sunday, the Sunday within the octave is said on the Saturday: Saturday's
/// psalms, its own antiphons and chapter, and its homily in three lessons (Breviary p. 234).
#[test]
fn sunday_within_the_epiphany_octave_said_on_saturday() {
    let hour = compose(Date::new(2030, 1, 12), PrayerForm::Private).unwrap();
    let used = refs(&hour);
    for key in [
        "ordinary/matins/christmas-ant-11",
        "ordinary/matins/epiphany-versicle-3",
        "ordinary/matins/epiphany-ant-12",
        "proper/epiphany-sunday-within-octave/chapter-sext",
        "proper/epiphany-sunday-within-octave/versicle-lauds",
        "ordinary/matins/blessing-9",
        "proper/epiphany/responsory-iii-saturday",
    ] {
        assert!(used.contains(&key), "{key}");
    }
    let lessons = kinds(&hour, ElementType::Lesson);
    let homily = ["ix", "x", "xi"].map(|n| format!("proper/epiphany-sunday-within-octave/lesson-{n}"));
    assert_eq!(lessons.iter().map(|l| l.source_ref.as_str()).collect::<Vec<_>>(), homily);
    assert!(lessons[2].text.contains("And he came to Nazareth"));
    // The beginning of 1 Corinthians is read on the Octave Day.
    assert_eq!(incipits(&compose(Date::new(2030, 1, 13), PrayerForm::Private).unwrap())[0], "1 Cor. 1:1-4");
}
