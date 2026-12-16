//! The ordo-relevant digest of a composed hour: preces, suffrage, commemorations, and the
//! gospel-canticle antiphon. Shared by the ordo, the calendar view, and `office rubrics`,
//! and by the web's and the native apps' ordo rows through `ordo_day` (which
//! `presentation::day_name` names).

use calendar::{Color, MoveableDates};
use liturgy::{ElementType, INVITATORY_ANTIPHON, OfficeHour};

use crate::concurrence::VespersOwner;
use crate::day::Day;
use crate::engine::Engine;
use crate::hourdef::HourSection;
use crate::matins::{MatinsForm, TE_DEUM, matins_form};

/// One commemoration: its name and its antiphon's incipit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommSummary {
    pub name: String,
    pub incipit: String,
    /// The corpus key of the text the commemoration's collect prints (the end of its `@use`
    /// chain), so the ordo cross-check can compare it with the ordo's "Col. NNN" page.
    pub collect: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HourSummary {
    pub color: Option<Color>,
    /// The Benedictus/Magnificat antiphon as an incipit.
    pub gospel_ant: String,
    /// The whole antiphon on one line.
    pub gospel_ant_full: String,
    pub preces: bool,
    pub suffrage: bool,
    /// The Commemoration of the Cross, said in Paschaltide where the Suffrage
    /// would be (Rubrics XXXVIII.2; the ordos' "Comm. HC").
    pub cross: bool,
    pub comms: Vec<CommSummary>,
}

fn is_gospel_antiphon(slot: &str) -> bool {
    matches!(slot, "benedictus-antiphon" | "magnificat-antiphon")
}

fn is_gospel_canticle(reference: &str) -> bool {
    matches!(reference, "canticles/benedictus" | "canticles/magnificat")
}

/// Keep the entire gospel canticle section. Holy Saturday's antiphon is
/// identified by its position before the Magnificat, without a proper slot.
pub(crate) fn contributes_to_summary(section: &HourSection) -> bool {
    section.label.contains("Suffrage")
        || section.label.contains("Commemoration of the Cross")
        || section.elements.iter().any(|e| {
            matches!(e.kind.as_str(), "preces" | "commemorations") || is_gospel_antiphon(&e.reference) || is_gospel_canticle(&e.reference)
        })
}

pub fn summarize_hour(hour: &OfficeHour) -> HourSummary {
    let mut s = HourSummary {
        color: hour.color,
        gospel_ant: String::new(),
        gospel_ant_full: String::new(),
        preces: false,
        suffrage: false,
        cross: false,
        comms: Vec::new(),
    };
    for sec in &hour.sections {
        if sec.label.contains("Suffrage") {
            s.suffrage = true;
        }
        if sec.label.contains("Commemoration of the Cross") {
            s.cross = true;
        }
        for (i, el) in sec.elements.iter().enumerate() {
            if el.kind == ElementType::Preces {
                s.preces = true;
            } else if el.kind == ElementType::Heading
                && let Some(name) = el.text.strip_prefix("Commemoration of ")
            {
                let mut c = CommSummary { name: name.to_string(), incipit: String::new(), collect: String::new() };
                for next in &sec.elements[i + 1..] {
                    if next.kind == ElementType::Heading {
                        break;
                    }
                    if next.kind == ElementType::Antiphon && c.incipit.is_empty() {
                        c.incipit = incipit(&next.text);
                    } else if next.slot_ref == "commemoration-collect" && c.collect.is_empty() {
                        c.collect = next.source_refs.first().unwrap_or(&next.source_ref).clone();
                    }
                }
                s.comms.push(c);
            } else if s.gospel_ant.is_empty() && is_gospel_antiphon(&el.slot_ref) {
                s.gospel_ant = incipit(&el.text);
                s.gospel_ant_full = el.text.replace('\n', " ");
            } else if s.gospel_ant.is_empty()
                && el.kind == ElementType::Canticle
                && is_gospel_canticle(&el.source_ref)
                && i > 0
                && sec.elements[i - 1].kind == ElementType::Antiphon
            {
                let antiphon = &sec.elements[i - 1].text;
                s.gospel_ant = incipit(antiphon);
                s.gospel_ant_full = antiphon.replace('\n', " ");
            }
        }
    }
    s
}

/// Matins as the printed ordo's Matins line gives it: how many lessons, whether *Te Deum* is
/// said, and which invitatory and hymn open it. Shared by the text ordo and `office rubrics`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatinsSummary {
    pub form: MatinsForm,
    pub te_deum: bool,
    /// The invitatory antiphon's corpus key (empty when the hour has none, as in Tenebrae).
    pub invitatory: String,
    /// The invitatory antiphon's opening, through the mediant.
    pub invitatory_incipit: String,
    /// The hymn's corpus key (empty when the hour has none: Tenebrae, the Office of the Dead).
    pub hymn: String,
    /// The hymn's Latin first line, as it heads the hymn.
    pub hymn_title: String,
}

impl MatinsSummary {
    /// The lesson count as the ordos print it ("XII Lessons"), or the form's name for the
    /// offices that are not counted so.
    pub fn lessons_label(&self) -> &'static str {
        match self.form {
            MatinsForm::TwelveLesson => "XII Lessons",
            MatinsForm::ThreeLesson => "III Lessons",
            MatinsForm::OneLesson => "I Lesson",
            MatinsForm::Dead => "Office of the Dead",
            MatinsForm::Triduum => "Tenebrae",
        }
    }
}

/// The ordo digest of a composed Matins.
pub fn summarize_matins(hour: &OfficeHour, day: &Day, moveable: &MoveableDates) -> MatinsSummary {
    let mut s = MatinsSummary {
        form: matins_form(day, Some(moveable)),
        te_deum: false,
        invitatory: String::new(),
        invitatory_incipit: String::new(),
        hymn: String::new(),
        hymn_title: String::new(),
    };
    for el in hour.sections.iter().flat_map(|sec| &sec.elements) {
        if el.source_ref == TE_DEUM {
            s.te_deum = true;
        } else if el.slot_ref == "invitatory" && s.invitatory.is_empty() {
            s.invitatory = el.source_ref.clone();
            let first = el.text.lines().next().unwrap_or("");
            s.invitatory_incipit = incipit(first.strip_prefix(INVITATORY_ANTIPHON).unwrap_or(first));
        } else if el.slot_ref == "hymn" && el.kind == ElementType::Hymn && s.hymn.is_empty() {
            s.hymn = el.source_ref.clone();
            s.hymn_title = el.label.clone();
        }
    }
    s
}

/// One day of the ordo: the calendar's facts and the digest of its composed
/// Lauds, Hours (Prime stands for the minor hours' shared preces), and Vespers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrdoDay {
    /// The rank's abbreviation ("2cl") and full name; both empty without a celebration.
    pub rank: String,
    pub rank_full: String,
    pub color: Color,
    pub fast: bool,
    pub abstinence: bool,
    pub commemorations: Vec<String>,
    pub lauds: Option<HourSummary>,
    pub hours_preces: bool,
    pub vespers: Option<HourSummary>,
    /// "II Vespers of preceding", "I Vespers of …", or empty.
    pub vespers_note: String,
}

pub fn ordo_day(day: &Day, engine: &Engine, moveable: &MoveableDates) -> OrdoDay {
    assemble_ordo_day(
        day,
        engine.ordo_hour("lauds", day, moveable),
        engine.prime_has_preces(day, moveable),
        engine.ordo_hour("vespers", day, moveable),
    )
}

fn assemble_ordo_day(day: &Day, lauds: Option<HourSummary>, hours_preces: bool, vespers: Option<HourSummary>) -> OrdoDay {
    let (rank, rank_full) = match &day.celebration {
        Some(c) => (c.rank.abbrev().to_string(), c.rank.display_name().to_string()),
        None => (String::new(), String::new()),
    };
    OrdoDay {
        rank,
        rank_full,
        color: day.color,
        fast: day.penitential.fast,
        abstinence: day.penitential.abstinence,
        // Named as the hours' headings name them ("St Paul", not "Commemoration of St Paul"),
        // so a day's commemoration can be matched to the one its Lauds or Vespers carries.
        commemorations: day.commemorations.iter().map(|c| c.commemoration_name().to_string()).collect(),
        lauds,
        hours_preces,
        vespers,
        vespers_note: match day.vespers.owner() {
            VespersOwner::IIOfPreceding => "II Vespers of preceding".to_string(),
            VespersOwner::IOfFollowing => day.vespers.feast().map(|f| format!("I Vespers of {}", f.name)).unwrap_or_default(),
            VespersOwner::NotApplicable => String::new(),
        },
    }
}

/// An antiphon's opening: through the mediant, at most nine words, without
/// trailing punctuation.
pub fn incipit(text: &str) -> String {
    let s = text.replace('\n', " ");
    let mut s = s.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some(i) = s.find('*')
        && i > 0
    {
        s = s[..i].trim();
    }
    let mut words: Vec<&str> = s.split_whitespace().collect();
    let truncated = words.len() > 9;
    words.truncate(9);
    let mut out = words.join(" ").trim_end_matches([' ', ',', ';', ':', '.']).to_string();
    if truncated {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use calendar::{CalendarData, MoveableDates, build_calendar};
    use liturgy::PrayerForm;

    use super::*;
    use crate::{resolve_office_days, testutil::TestData};

    #[test]
    fn ordo_digest_matches_full_hours_from_2026_through_2053_and_2078() {
        let data = TestData("../../data".into());
        let engine = Engine::load(&data).unwrap();
        let calendar = CalendarData::load(&data).unwrap();
        let check_year = |year| {
            let mut checked = 0;
            let cal = build_calendar(year, &calendar).unwrap();
            let offices = resolve_office_days(&cal);
            let moveable = MoveableDates::compute(year);
            for (c, o) in cal.days.into_iter().zip(offices) {
                let day = Day::new(c, o);
                let full = |name| summarize_hour(&engine.compose_hour(name, &day, &moveable, PrayerForm::Private).unwrap());
                let expected = assemble_ordo_day(&day, Some(full("lauds")), full("prime").preces, Some(full("vespers")));
                assert_eq!(ordo_day(&day, &engine, &moveable), expected, "{}", day.date);
                checked += 1;
            }
            checked
        };
        // Include 2078 for the Paschal alleluias on June 23–24.
        let checked = std::thread::scope(|scope| {
            let jobs: Vec<_> = (2026..=2053).chain([2078]).map(|year| scope.spawn(move || check_year(year))).collect();
            jobs.into_iter().map(|job| job.join().unwrap()).sum::<usize>()
        });
        assert_eq!(checked, 10_592);
    }

    fn matins_on(date: &str) -> MatinsSummary {
        let data = TestData("../../data".into());
        let engine = Engine::load(&data).unwrap();
        let cal = build_calendar(2026, &CalendarData::load(&data).unwrap()).unwrap();
        let offices = resolve_office_days(&cal);
        let moveable = MoveableDates::compute(2026);
        let (c, o) = cal.days.into_iter().zip(offices).find(|(c, _)| c.date.to_string() == date).unwrap();
        let day = Day::new(c, o);
        let hour = engine.compose_hour("matins", &day, &moveable, PrayerForm::Private).unwrap();
        summarize_matins(&hour, &day, &moveable)
    }

    #[test]
    fn matins_digest_gives_the_ordo_line() {
        // Advent I: twelve lessons with Te Deum (Breviary p. 102), Advent's invitatory and hymn.
        let advent = matins_on("2026-11-29");
        assert_eq!(advent.form, MatinsForm::TwelveLesson);
        assert!(advent.te_deum);
        assert_eq!(advent.invitatory, "ordinary/matins/invitatory-advent");
        assert_eq!(advent.hymn, "ordinary/matins/hymn-advent");
        assert!(!advent.invitatory_incipit.is_empty() && !advent.hymn_title.is_empty());
        // Quinquagesima: twelve lessons and no Te Deum (the 2017-2019 ordos' "No Te Deum").
        let quinquagesima = matins_on("2026-02-22");
        assert_eq!(quinquagesima.lessons_label(), "XII Lessons");
        assert!(!quinquagesima.te_deum);
        // A Lenten feria reads three lessons; All Souls is the Office of the Dead, without a hymn.
        assert_eq!(matins_on("2026-02-26").lessons_label(), "III Lessons");
        let souls = matins_on("2026-11-02");
        assert_eq!(souls.form, MatinsForm::Dead);
        assert!(souls.hymn.is_empty() && !souls.invitatory.is_empty());
    }

    #[test]
    fn a_days_commemorations_are_named_as_its_hours_name_them() {
        let data = TestData("../../data".into());
        let engine = Engine::load(&data).unwrap();
        let cal = build_calendar(2026, &CalendarData::load(&data).unwrap()).unwrap();
        let offices = resolve_office_days(&cal);
        let moveable = MoveableDates::compute(2026);
        let (c, o) = cal.days.into_iter().zip(offices).find(|(c, _)| c.date.to_string() == "2026-01-18").unwrap();
        let ordo = ordo_day(&Day::new(c, o), &engine, &moveable);
        // The Second Sunday after Epiphany commemorates St Paul (a feast named "Commemoration of
        // St Paul") at Lauds; the day's list and the hour's heading must agree on the name.
        let lauds: Vec<_> = ordo.lauds.unwrap().comms.into_iter().map(|c| c.name).collect();
        assert!(ordo.commemorations.iter().any(|c| c == "St Paul"), "{:?}", ordo.commemorations);
        assert!(ordo.commemorations.iter().all(|c| !c.starts_with("Commemoration of ")));
        assert!(lauds.iter().any(|c| c == "St Paul"), "{lauds:?}");
    }
}
