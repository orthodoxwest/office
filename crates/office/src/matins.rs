//! Matins, the night office (Benedictine Monastic Breviary).
//!
//! Composes all forms of Benedictine Matins:
//! - Office of the Dead (`matins-dead.txt`, Monastic Diurnal pp. 81*–99*) on All Souls' Day;
//! - Sacred Triduum (bare, without Opening, Invitatory, Hymn, Gloria Patri, Te Deum, or Closing);
//! - Twelve-Lesson Offices (three Nocturns: 6 psalms, 6 psalms, 3 seasonal canticles; Te Deum,
//!   Gospel, and Te decet laus when appointed) on Sundays, Doubles of I/II Class, Greater Doubles,
//!   and the Easter and Pentecost Octaves;
//! - Three-Lesson Offices (two Nocturns: 6 psalms + 3 lessons in Nocturn I, 6 psalms + Chapter &
//!   Versicle in Nocturn II) on Winter weekdays, Lenten/Ember/Rogation ferias, Vigils, days within
//!   common Octaves, and the Saturday Office of the B.V.M.;
//! - One-Lesson Offices (two Nocturns: 6 psalms + Short Lesson & Short Responsory in Nocturn I,
//!   6 psalms + Chapter & Versicle in Nocturn II) on Summer weekdays from the Monday after Low
//!   Sunday until the First Sunday in November exclusive.
//!
//! The hour stays out of [`liturgy::HOUR_NAMES`] while in unlisted web preview (`/preview/matins`).

use calendar::{Category, Date, Decision, MoveableDates, Rank, Season, Weekday};
use liturgy::{ElementType, INVITATORY_ANTIPHON, OfficeElement, OfficeHour, OfficeSection};

use crate::day::Day;
use crate::engine::{
    append_hour_element, append_resolved, canticle_label, compact_refs, extract_chapter_ref, format_label, resolve_element,
};
use crate::hourdef::{HourElement, HourSection, uses_triduum_form};
use crate::major::record_condition_decision;
use crate::preces::uses_festal_lauds_psalmody;
use crate::prime::new_hour;
use crate::psalmody::{DOXOLOGY_GLORIA_PATRI, is_office_of_the_dead};
use crate::texts::OfficeTexts;

/// The ordinary Matins hour definition (`data/office/matins.txt`).
pub const MATINS_DEFINITION: &str = "matins";

/// The Office of the Dead's own definition (`data/office/matins-dead.txt`).
pub const DEAD_MATINS_DEFINITION: &str = "matins-dead";

/// Psalm 95 in the strophes between which the invitatory's antiphon is said
/// (Monastic Diurnal pp. 82*–83*).
pub const INVITATORY_PSALM: &str = "ordinary/matins/invitatory-psalm";

/// What ordinary Matins says after the invitatory psalm (Monastic Breviary p. 3).
pub const INVITATORY_DOXOLOGY_GLORIA: &str = "ordinary/matins/invitatory-gloria-patri";

/// What the Office of the Dead says after the invitatory psalm in place of
/// the Glory be (Monastic Diurnal p. 83*).
pub const INVITATORY_DOXOLOGY_DEAD: &str = "shared/formulas/rest-eternal-invitatory";

const INVITATORY_POSTURE_RUBRIC: &str = "ordinary/matins/invitatory-posture-rubric";
const PASCHAL_ANTIPHON: &str = "shared/formulas/paschal-psalm-antiphon";
const OUR_FATHER: &str = "ordinary/shared/our-father";
const KYRIE: &str = "ordinary/shared/kyrie";
const LET_US_PRAY: &str = "shared/leader/let-us-pray";
const GREETING_CLERGY: &str = "shared/leader/greeting-clergy";
const ASK_BLESSING_PRIVATE: &str = "ordinary/matins/ask-blessing-private";
const TU_AUTEM: &str = "ordinary/matins/tu-autem";
const TE_DEUM: &str = "canticles/te-deum";
const TE_DECET_LAUS: &str = "ordinary/matins/te-decet-laus";
const GOSPEL_RUBRIC: &str = "ordinary/matins/gospel-rubric";

/// The structural form of Benedictine Matins on a given day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatinsForm {
    Dead,
    Triduum,
    TwelveLesson,
    ThreeLesson,
    OneLesson,
}

impl MatinsForm {
    pub fn as_str(self) -> &'static str {
        match self {
            MatinsForm::Dead => "office-of-the-dead",
            MatinsForm::Triduum => "triduum",
            MatinsForm::TwelveLesson => "twelve-lesson",
            MatinsForm::ThreeLesson => "three-lesson",
            MatinsForm::OneLesson => "one-lesson",
        }
    }
}

/// The definition Matins is composed from on this day.
pub fn matins_definition(day: &Day) -> &'static str {
    if is_office_of_the_dead(day) { DEAD_MATINS_DEFINITION } else { MATINS_DEFINITION }
}

/// The Sunday nearest `Date::new(year, month, day)` (e.g., First Sunday in October or November
/// per the Monastic Breviary rubrics, pp. 3, 32).
fn nearest_sunday(year: i32, month: i32, day: i32) -> Date {
    let anchor = Date::new(year, month, day);
    let wd = anchor.weekday().number(); // Sun = 0 .. Sat = 6
    if wd <= 3 { anchor.add_days(-wd) } else { anchor.add_days(7 - wd) }
}

/// Whether `day` falls in the Monastic Breviary's Winter season for Matins lessons:
/// from the Monday after the First Sunday in November through Easter (Breviary pp. 32–33).
pub fn is_winter_matins(day: &Day, moveable: Option<&MoveableDates>) -> bool {
    let first_nov_sunday = nearest_sunday(day.date.year(), 11, 1);
    let winter_start = first_nov_sunday.add_days(1);
    if day.date >= winter_start {
        return true;
    }
    let summer_start = match moveable {
        Some(m) => m.low_sunday.add_days(1),
        None => MoveableDates::compute(day.date.year()).low_sunday.add_days(1),
    };
    day.date < summer_start
}

/// Whether Sunday uses the Summer Matins hymn (*Nocte surgentes*): from the Second Sunday
/// after Trinity until the First Sunday in October exclusive (Breviary pp. 3–4).
fn uses_summer_sunday_hymn(day: &Day, moveable: Option<&MoveableDates>) -> bool {
    let m = match moveable {
        Some(m) => m.clone(),
        None => MoveableDates::compute(day.date.year()),
    };
    let start = m.trinity_sunday.add_days(14);
    let end = nearest_sunday(day.date.year(), 10, 1);
    day.date >= start && day.date < end
}

/// Classifies the day's Benedictine Matins form (Monastic Breviary pp. 32–33, 411).
pub fn matins_form(day: &Day, moveable: Option<&MoveableDates>) -> MatinsForm {
    if is_office_of_the_dead(day) {
        return MatinsForm::Dead;
    }
    if uses_triduum_form(day, "matins") {
        return MatinsForm::Triduum;
    }
    if day.date.weekday() == Weekday::Sunday {
        return MatinsForm::TwelveLesson;
    }
    if let Some(c) = day.celebration.as_deref()
        && matches!(c.rank, Rank::Double1stClass | Rank::Double2ndClass | Rank::GreaterDouble)
    {
        return MatinsForm::TwelveLesson;
    }
    if matches!(day.within_octave_of.as_deref(), Some("easter-sunday" | "pentecost-sunday")) {
        return MatinsForm::TwelveLesson;
    }
    if is_winter_matins(day, moveable) {
        return MatinsForm::ThreeLesson;
    }
    if day.within_octave_of.is_some() {
        return MatinsForm::ThreeLesson;
    }
    if let Some(c) = day.celebration.as_deref()
        && (c.is_vigil || c.id.contains("ember") || c.id.contains("rogation") || c.id.starts_with("saturday-office-bvm"))
    {
        return MatinsForm::ThreeLesson;
    }
    MatinsForm::OneLesson
}

/// Whether *Te Deum*, the Matins Gospel, and *Te decet laus* are said after Nocturn III
/// (Monastic Breviary pp. 22–23): in 12-lesson offices, except on Sundays in Advent and
/// from Septuagesima through Palm Sunday.
pub fn says_te_deum(day: &Day, form: MatinsForm) -> bool {
    if form != MatinsForm::TwelveLesson {
        return false;
    }
    let sunday_of_season =
        day.date.weekday() == Weekday::Sunday && day.celebration.as_deref().is_none_or(|c| c.is_category(Category::Sunday));
    !(sunday_of_season && matches!(day.season, Season::Advent | Season::Septuagesima | Season::Lent | Season::Passiontide))
}

pub fn compose_matins(day: &Day, sections: &[HourSection], t: &OfficeTexts, moveable: Option<&MoveableDates>) -> OfficeHour {
    let mut hour = new_hour("Matins", day);
    let form = matins_form(day, moveable);
    if form == MatinsForm::Triduum {
        hour.bare = true;
    }
    if form != MatinsForm::Dead {
        hour.decisions.push(Decision::new("context:office-form", form.as_str(), "Benedictine Matins"));
    }

    for section in sections {
        if !section.condition.is_empty() {
            let included = section.condition_holds(day, moveable, t);
            record_condition_decision(&mut hour, &section.condition, included, &section.name);
            if !included {
                continue;
            }
        }
        if section.elements.len() == 1 && section.elements[0].kind == "matins-body" {
            compose_ordinary_body(&mut hour, day, form, t, moveable);
            continue;
        }
        let mut elems = Vec::new();
        for elem in &section.elements {
            match elem.kind.as_str() {
                "invitatory" => append_resolved(&mut elems, invitatory_element(&elem.reference, day, t)),
                "lesson" => append_resolved(&mut elems, lesson_element(&elem.reference, t)),
                _ => append_hour_element(&mut elems, day, "matins", elem, t),
            }
        }
        hour.sections.push(OfficeSection { label: section.label.clone(), collapsible: section.collapsible, bare: false, elements: elems });
    }
    hour
}

/// Composes the liturgical body of ordinary Matins: Invitatory, Hymn, Nocturns I–III,
/// Te Deum / Gospel / Te decet laus, and Collect.
fn compose_ordinary_body(hour: &mut OfficeHour, day: &Day, form: MatinsForm, t: &OfficeTexts, moveable: Option<&MoveableDates>) {
    let triduum = form == MatinsForm::Triduum;
    let paschal = day.is_paschaltide("matins");
    let wd = day.date.weekday();
    let wd_name = weekday_slug(wd);

    // 1. Invitatory & Hymn (omitted during the Sacred Triduum).
    if !triduum {
        let inv_ref = format!("ordinary/matins/invitatory-{wd_name}");
        let inv_elems = vec![plain_element(ElementType::Rubric, INVITATORY_POSTURE_RUBRIC, t), invitatory_element(&inv_ref, day, t)];
        hour.sections.push(OfficeSection { label: "Invitatory".into(), collapsible: false, bare: false, elements: inv_elems });

        let hymn_ref = if wd == Weekday::Sunday {
            if uses_summer_sunday_hymn(day, moveable) { "ordinary/matins/hymn-sunday-summer" } else { "ordinary/matins/hymn-sunday-winter" }
        } else {
            weekday_hymn_ref(wd)
        };
        let mut hymn_elems = Vec::new();
        let hymn_elem = HourElement { kind: "hymn".into(), reference: hymn_ref.into() };
        append_hour_element(&mut hymn_elems, day, "matins", &hymn_elem, t);
        hour.sections.push(OfficeSection { label: "Hymn".into(), collapsible: false, bare: false, elements: hymn_elems });
    }

    // 2. First Nocturn (6 psalms, versicle, Lord's Prayer, Absolution, Lessons).
    let mut n1 = Vec::new();
    let n1_psalms = nocturn_1_psalms(day, wd, t);
    let n1_ants = nocturn_1_antiphons(wd);
    append_nocturn_psalmody(&mut n1, &n1_psalms, &n1_ants, paschal, triduum, t);
    let n1_versicle = nocturn_versicle_ref(day, 1, wd, paschal);
    n1.push(plain_element(ElementType::Versicle, n1_versicle, t));
    if !triduum {
        append_partly_secret_pater(&mut n1, day, t);
        let abs_ref = if form == MatinsForm::TwelveLesson { "ordinary/matins/absolution-1" } else { weekday_absolution_ref(wd) };
        n1.push(plain_element(ElementType::Prayer, abs_ref, t));
        match form {
            MatinsForm::TwelveLesson => {
                append_lessons_or_blessings(
                    &mut n1,
                    day,
                    &[1, 2, 3, 4],
                    &[
                        "ordinary/matins/blessing-1",
                        "ordinary/matins/blessing-2",
                        "ordinary/matins/blessing-3",
                        "ordinary/matins/blessing-4",
                    ],
                    "ordinary/matins/lessons-rubric-nocturn-1",
                    t,
                );
            }
            MatinsForm::ThreeLesson => {
                let blessings = weekday_three_lesson_blessings(wd);
                append_lessons_or_blessings(&mut n1, day, &[1, 2, 3], &blessings, "ordinary/matins/lessons-rubric-ferial-winter", t);
            }
            MatinsForm::OneLesson => {
                append_summer_short_lesson(&mut n1, wd, t);
            }
            MatinsForm::Dead | MatinsForm::Triduum => {}
        }
    } else {
        n1.push(plain_element(ElementType::Rubric, "ordinary/matins/lessons-rubric-ferial-winter", t));
    }
    hour.sections.push(OfficeSection { label: "First Nocturn".into(), collapsible: false, bare: false, elements: n1 });

    // 3. Second Nocturn (6 psalms + either Lessons V–VIII or Ferial Chapter, Versicle, Kyrie, Pater).
    let mut n2 = Vec::new();
    let n2_psalms = nocturn_2_psalms(day, wd, t);
    let n2_single_alleluia = if wd == Weekday::Sunday {
        paschal
    } else {
        // On weekdays Nocturn II is said under one "Alleluia" antiphon throughout the year
        // and in Paschaltide, and under three ferial antiphons from Septuagesima to Easter
        // (Monastic Breviary pp. 33–34).
        !matches!(day.season, Season::Septuagesima | Season::Lent | Season::Passiontide)
    };
    let n2_ants = nocturn_2_antiphons(day, wd, t);
    append_nocturn_psalmody(&mut n2, &n2_psalms, &n2_ants, n2_single_alleluia && !triduum, triduum, t);

    if form == MatinsForm::TwelveLesson || triduum {
        let n2_versicle = nocturn_versicle_ref(day, 2, wd, paschal);
        n2.push(plain_element(ElementType::Versicle, n2_versicle, t));
        if !triduum {
            append_partly_secret_pater(&mut n2, day, t);
            n2.push(plain_element(ElementType::Prayer, "ordinary/matins/absolution-2", t));
            append_lessons_or_blessings(
                &mut n2,
                day,
                &[5, 6, 7, 8],
                &["ordinary/matins/blessing-5", "ordinary/matins/blessing-6", "ordinary/matins/blessing-7", "ordinary/matins/blessing-8"],
                "ordinary/matins/lessons-rubric-nocturn-2",
                t,
            );
        } else {
            n2.push(plain_element(ElementType::Rubric, "ordinary/matins/lessons-rubric-nocturn-2", t));
        }
    } else {
        // Two-Nocturn office: Chapter, Versicle, Kyrie, partly-secret Our Father (Breviary pp. 39–40).
        let (chap_ref, vers_ref) = ferial_nocturn_2_chapter_and_versicle(day, paschal);
        let chap_elem = HourElement { kind: "chapter".into(), reference: chap_ref.into() };
        append_hour_element(&mut n2, day, "matins", &chap_elem, t);
        n2.push(plain_element(ElementType::Versicle, vers_ref, t));
        append_dialogue(&mut n2, day, KYRIE, t);
        append_partly_secret_pater(&mut n2, day, t);
    }
    hour.sections.push(OfficeSection { label: "Second Nocturn".into(), collapsible: false, bare: false, elements: n2 });

    // 4. Third Nocturn (12-Lesson Offices and Triduum).
    if form == MatinsForm::TwelveLesson || triduum {
        let mut n3 = Vec::new();
        let canticles = nocturn_3_canticles(day, paschal);
        let n3_ant = if matches!(day.season, Season::Septuagesima | Season::Lent | Season::Passiontide) {
            "ordinary/matins/nocturn-3-antiphon-sunday-septuagesima"
        } else {
            PASCHAL_ANTIPHON
        };
        n3.push(antiphon_element(n3_ant, "nocturn-3-antiphon", t));
        for cant_ref in canticles {
            n3.push(canticle_element(cant_ref, t));
            if !triduum {
                n3.push(plain_element(ElementType::Doxology, DOXOLOGY_GLORIA_PATRI, t));
            }
        }
        n3.push(antiphon_element(n3_ant, "nocturn-3-antiphon", t));

        let n3_versicle = nocturn_versicle_ref(day, 3, wd, paschal);
        n3.push(plain_element(ElementType::Versicle, n3_versicle, t));
        if !triduum {
            append_partly_secret_pater(&mut n3, day, t);
            n3.push(plain_element(ElementType::Prayer, "ordinary/matins/absolution-3", t));
            let b11 = blessing_11_ref(day);
            append_lessons_or_blessings(
                &mut n3,
                day,
                &[9, 10, 11, 12],
                &["ordinary/matins/blessing-9", "ordinary/matins/blessing-10", b11, "ordinary/matins/blessing-12"],
                "ordinary/matins/lessons-rubric-nocturn-3",
                t,
            );
        } else {
            n3.push(plain_element(ElementType::Rubric, "ordinary/matins/lessons-rubric-nocturn-3", t));
        }
        hour.sections.push(OfficeSection { label: "Third Nocturn".into(), collapsible: false, bare: false, elements: n3 });
    }

    // 5. Te Deum, Matins Gospel, and Te decet laus (when appointed).
    let with_te_deum = says_te_deum(day, form);
    if with_te_deum {
        let td = vec![
            canticle_element(TE_DEUM, t),
            plain_element(ElementType::Rubric, GOSPEL_RUBRIC, t),
            plain_element(ElementType::Prayer, TE_DECET_LAUS, t),
        ];
        hour.sections.push(OfficeSection { label: "Te Deum".into(), collapsible: false, bare: false, elements: td });
    }

    // 6. Collect (as at Lauds; without greeting immediately after Te decet laus per Breviary p. 23).
    let mut collect_elems = Vec::new();
    if !with_te_deum && !triduum {
        let greeting = HourElement { kind: "officiant-greeting".into(), reference: GREETING_CLERGY.into() };
        append_hour_element(&mut collect_elems, day, "matins", &greeting, t);
    }
    if !triduum {
        collect_elems.push(plain_element(ElementType::Prayer, LET_US_PRAY, t));
    }
    let collect = HourElement { kind: "proper-collect".into(), reference: "collect".into() };
    append_hour_element(&mut collect_elems, day, "matins", &collect, t);
    hour.sections.push(OfficeSection { label: "Collect".into(), collapsible: false, bare: false, elements: collect_elems });
}

fn append_nocturn_psalmody(
    elems: &mut Vec<OfficeElement>,
    psalms: &[&'static str; 6],
    antiphons: &[&'static str; 3],
    single_alleluia: bool,
    triduum: bool,
    t: &OfficeTexts,
) {
    if single_alleluia {
        elems.push(antiphon_element(PASCHAL_ANTIPHON, "psalm-antiphon-1", t));
        for psalm_ref in psalms {
            elems.push(psalm_element(psalm_ref, t));
            if !triduum {
                elems.push(plain_element(ElementType::Doxology, DOXOLOGY_GLORIA_PATRI, t));
            }
        }
        elems.push(antiphon_element(PASCHAL_ANTIPHON, "psalm-antiphon-1", t));
        return;
    }
    for (pair_idx, ant_ref) in antiphons.iter().enumerate() {
        let slot = format!("psalm-antiphon-{}", pair_idx + 1);
        elems.push(antiphon_element(ant_ref, &slot, t));
        for p in &psalms[pair_idx * 2..pair_idx * 2 + 2] {
            elems.push(psalm_element(p, t));
            if !triduum {
                elems.push(plain_element(ElementType::Doxology, DOXOLOGY_GLORIA_PATRI, t));
            }
        }
        elems.push(antiphon_element(ant_ref, &slot, t));
    }
}

fn append_summer_short_lesson(elems: &mut Vec<OfficeElement>, wd: Weekday, t: &OfficeTexts) {
    let blessing_ref = match wd {
        Weekday::Monday | Weekday::Thursday => "ordinary/matins/blessing-4",
        Weekday::Tuesday | Weekday::Friday => "ordinary/matins/blessing-8",
        Weekday::Wednesday | Weekday::Saturday | Weekday::Sunday => "ordinary/matins/blessing-12",
    };
    elems.push(ask_blessing_element(t));
    elems.push(plain_element(ElementType::Blessing, blessing_ref, t));

    let wd_slug = weekday_slug(wd);
    let lesson_ref = format!("ordinary/matins/short-lesson-{wd_slug}");
    let (reference, body) = extract_chapter_ref(&text_of(t, &lesson_ref));
    let mut e = OfficeElement::new(ElementType::Lesson, body);
    e.label = "Short Lesson".to_string();
    e.incipit = reference;
    e.slot_ref = "short-lesson".to_string();
    e.source_ref = lesson_ref.clone();
    e.source_refs = vec![lesson_ref];
    elems.push(e);

    elems.push(plain_element(ElementType::Versicle, TU_AUTEM, t));

    let sr_ref = format!("ordinary/matins/short-responsory-{wd_slug}");
    let mut sr = OfficeElement::new(ElementType::ShortResponsory, text_of(t, &sr_ref));
    sr.slot_ref = "short-responsory".to_string();
    sr.source_ref = sr_ref.clone();
    sr.source_refs = vec![sr_ref];
    elems.push(sr);
}

fn append_lessons_or_blessings(
    elems: &mut Vec<OfficeElement>,
    day: &Day,
    numbers: &[usize],
    blessings: &[&str],
    rubric_ref: &str,
    t: &OfficeTexts,
) {
    let mut found_any = false;
    for (&num, &blessing_ref) in numbers.iter().zip(blessings.iter()) {
        let roman = roman_lesson(num);
        let lesson_slot = format!("lesson-{roman}");
        let (lesson_text, lesson_src) = crate::proper::lookup_feast_proper_text(day, "matins", &lesson_slot, t);
        if lesson_text.is_empty() || corpus::is_omitted(&lesson_text) {
            continue;
        }
        found_any = true;
        elems.push(ask_blessing_element(t));
        elems.push(plain_element(ElementType::Blessing, blessing_ref, t));
        elems.push(lesson_element(&lesson_src, t));
        elems.push(plain_element(ElementType::Versicle, TU_AUTEM, t));
        let resp_slot = format!("responsory-{roman}");
        let (resp_text, resp_src) = crate::proper::lookup_feast_proper_text(day, "matins", &resp_slot, t);
        if !resp_text.is_empty() && !corpus::is_omitted(&resp_text) {
            let mut r = OfficeElement::new(ElementType::Responsory, resp_text);
            r.slot_ref = resp_slot;
            r.source_ref = resp_src.clone();
            r.source_refs = vec![resp_src];
            elems.push(r);
        }
    }
    if !found_any {
        for &blessing_ref in blessings {
            elems.push(ask_blessing_element(t));
            elems.push(plain_element(ElementType::Blessing, blessing_ref, t));
        }
        elems.push(plain_element(ElementType::Rubric, rubric_ref, t));
    }
}

fn ask_blessing_element(t: &OfficeTexts) -> OfficeElement {
    let mut e = OfficeElement::new(ElementType::Versicle, text_of(t, ASK_BLESSING_PRIVATE));
    e.leader_slot = "matins-ask-blessing".to_string();
    e.source_ref = ASK_BLESSING_PRIVATE.to_string();
    e.source_refs = vec![ASK_BLESSING_PRIVATE.to_string()];
    e
}

fn append_partly_secret_pater(elems: &mut Vec<OfficeElement>, day: &Day, t: &OfficeTexts) {
    let elem = HourElement { kind: "partly-secret-lord-prayer".into(), reference: OUR_FATHER.into() };
    append_hour_element(elems, day, "matins", &elem, t);
}

fn append_dialogue(elems: &mut Vec<OfficeElement>, day: &Day, reference: &str, t: &OfficeTexts) {
    let elem = HourElement { kind: "dialogue".into(), reference: reference.into() };
    append_hour_element(elems, day, "matins", &elem, t);
}

fn plain_element(kind: ElementType, reference: &str, t: &OfficeTexts) -> OfficeElement {
    let mut e = OfficeElement::new(kind, text_of(t, reference));
    e.source_ref = reference.to_string();
    e.source_refs = vec![reference.to_string()];
    e
}

fn antiphon_element(reference: &str, slot: &str, t: &OfficeTexts) -> OfficeElement {
    let mut e = OfficeElement::new(ElementType::Antiphon, text_of(t, reference));
    e.slot_ref = slot.to_string();
    e.source_ref = reference.to_string();
    e.source_refs = vec![reference.to_string()];
    e
}

fn psalm_element(reference: &str, t: &OfficeTexts) -> OfficeElement {
    let elem = HourElement { kind: "psalm".into(), reference: reference.into() };
    resolve_element(&elem, t)
}

fn canticle_element(reference: &str, t: &OfficeTexts) -> OfficeElement {
    let text = text_of(t, reference);
    let mut e = OfficeElement::new(ElementType::Canticle, text.clone());
    e.label = canticle_label(reference, &text);
    e.incipit = t.incipit(reference).unwrap_or("").to_string();
    e.source_ref = reference.to_string();
    e.source_refs = vec![reference.to_string()];
    e
}

fn weekday_slug(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Sunday => "sunday",
        Weekday::Monday => "monday",
        Weekday::Tuesday => "tuesday",
        Weekday::Wednesday => "wednesday",
        Weekday::Thursday => "thursday",
        Weekday::Friday => "friday",
        Weekday::Saturday => "saturday",
    }
}

fn weekday_hymn_ref(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Sunday => "ordinary/matins/hymn-sunday-winter",
        Weekday::Monday => "ordinary/matins/hymn-monday",
        Weekday::Tuesday => "ordinary/matins/hymn-tuesday",
        Weekday::Wednesday => "ordinary/matins/hymn-wednesday",
        Weekday::Thursday => "ordinary/matins/hymn-thursday",
        Weekday::Friday => "ordinary/matins/hymn-friday",
        Weekday::Saturday => "ordinary/matins/hymn-saturday",
    }
}

fn weekday_absolution_ref(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Monday | Weekday::Thursday | Weekday::Sunday => "ordinary/matins/absolution-1",
        Weekday::Tuesday | Weekday::Friday => "ordinary/matins/absolution-2",
        Weekday::Wednesday | Weekday::Saturday => "ordinary/matins/absolution-3",
    }
}

fn weekday_three_lesson_blessings(wd: Weekday) -> [&'static str; 3] {
    match wd {
        Weekday::Monday | Weekday::Thursday | Weekday::Sunday => {
            ["ordinary/matins/blessing-1", "ordinary/matins/blessing-2", "ordinary/matins/blessing-3"]
        }
        Weekday::Tuesday | Weekday::Friday => ["ordinary/matins/blessing-5", "ordinary/matins/blessing-6", "ordinary/matins/blessing-7"],
        Weekday::Wednesday | Weekday::Saturday => {
            ["ordinary/matins/blessing-10", "ordinary/matins/blessing-11", "ordinary/matins/blessing-12"]
        }
    }
}

fn blessing_11_ref(day: &Day) -> &'static str {
    let Some(c) = day.celebration.as_deref() else {
        return "ordinary/matins/blessing-11";
    };
    match c.category {
        Some(Category::BlessedVirgin) => "ordinary/matins/blessing-11-bvm",
        Some(Category::Martyrs) => "ordinary/matins/blessing-11-saints",
        Some(
            Category::Apostle
            | Category::Evangelist
            | Category::Martyr
            | Category::BishopMartyr
            | Category::ConfessorBishop
            | Category::ConfessorDoctor
            | Category::Confessor
            | Category::Virgin
            | Category::VirginMartyr
            | Category::HolyWoman,
        ) => "ordinary/matins/blessing-11-saint",
        Some(Category::Sunday | Category::Feria | Category::Lord | Category::Angel | Category::Dedication) | None => {
            "ordinary/matins/blessing-11"
        }
    }
}

/// First Nocturn psalms by weekday (Monastic Breviary pp. 4–88).
/// On Friday, Psalm 93 yields to Psalm 76 when Lauds uses festal psalmody (Breviary p. 76).
fn nocturn_1_psalms(day: &Day, wd: Weekday, t: &OfficeTexts) -> [&'static str; 6] {
    match wd {
        Weekday::Sunday => ["psalms/021", "psalms/022", "psalms/023", "psalms/024", "psalms/025", "psalms/026"],
        Weekday::Monday => ["psalms/033", "psalms/034", "psalms/035", "psalms/037a", "psalms/037b", "psalms/038"],
        Weekday::Tuesday => ["psalms/046", "psalms/047", "psalms/048", "psalms/049", "psalms/050", "psalms/052"],
        Weekday::Wednesday => ["psalms/060", "psalms/061", "psalms/062", "psalms/066", "psalms/068a", "psalms/068b"],
        Weekday::Thursday => ["psalms/074", "psalms/075", "psalms/077", "psalms/078a", "psalms/078b", "psalms/079"],
        Weekday::Friday => {
            let fifth = if uses_festal_lauds_psalmody(day, t) { "psalms/076" } else { "psalms/093" };
            ["psalms/086", "psalms/087", "psalms/089a", "psalms/089b", fifth, "psalms/094"]
        }
        Weekday::Saturday => ["psalms/102", "psalms/103", "psalms/104a", "psalms/104b", "psalms/105a", "psalms/105b"],
    }
}

/// Second Nocturn psalms by weekday (Monastic Breviary pp. 10–93).
/// On Friday, Psalm 100 yields to Psalm 92 when Lauds uses festal psalmody (Breviary p. 81).
fn nocturn_2_psalms(day: &Day, wd: Weekday, t: &OfficeTexts) -> [&'static str; 6] {
    match wd {
        Weekday::Sunday => ["psalms/027", "psalms/028", "psalms/029", "psalms/030", "psalms/031", "psalms/032"],
        Weekday::Monday => ["psalms/039", "psalms/040", "psalms/041", "psalms/042", "psalms/044", "psalms/045"],
        Weekday::Tuesday => ["psalms/053", "psalms/054", "psalms/055", "psalms/056", "psalms/058", "psalms/059"],
        Weekday::Wednesday => ["psalms/069a", "psalms/069b", "psalms/070", "psalms/071", "psalms/072", "psalms/073"],
        Weekday::Thursday => ["psalms/080", "psalms/081", "psalms/082", "psalms/083", "psalms/084", "psalms/085"],
        Weekday::Friday => {
            let fifth = if uses_festal_lauds_psalmody(day, t) { "psalms/092" } else { "psalms/100" };
            ["psalms/096", "psalms/097", "psalms/098", "psalms/099", fifth, "psalms/101"]
        }
        Weekday::Saturday => ["psalms/106a", "psalms/106b", "psalms/107a", "psalms/107b", "psalms/108", "psalms/109"],
    }
}

fn nocturn_1_antiphons(wd: Weekday) -> [&'static str; 3] {
    match wd {
        Weekday::Sunday => [
            "ordinary/matins/nocturn-1-antiphon-1-sunday",
            "ordinary/matins/nocturn-1-antiphon-2-sunday",
            "ordinary/matins/nocturn-1-antiphon-3-sunday",
        ],
        Weekday::Monday => [
            "ordinary/matins/nocturn-1-antiphon-1-monday",
            "ordinary/matins/nocturn-1-antiphon-2-monday",
            "ordinary/matins/nocturn-1-antiphon-3-monday",
        ],
        Weekday::Tuesday => [
            "ordinary/matins/nocturn-1-antiphon-1-tuesday",
            "ordinary/matins/nocturn-1-antiphon-2-tuesday",
            "ordinary/matins/nocturn-1-antiphon-3-tuesday",
        ],
        Weekday::Wednesday => [
            "ordinary/matins/nocturn-1-antiphon-1-wednesday",
            "ordinary/matins/nocturn-1-antiphon-2-wednesday",
            "ordinary/matins/nocturn-1-antiphon-3-wednesday",
        ],
        Weekday::Thursday => [
            "ordinary/matins/nocturn-1-antiphon-1-thursday",
            "ordinary/matins/nocturn-1-antiphon-2-thursday",
            "ordinary/matins/nocturn-1-antiphon-3-thursday",
        ],
        Weekday::Friday => [
            "ordinary/matins/nocturn-1-antiphon-1-friday",
            "ordinary/matins/nocturn-1-antiphon-2-friday",
            "ordinary/matins/nocturn-1-antiphon-3-friday",
        ],
        Weekday::Saturday => [
            "ordinary/matins/nocturn-1-antiphon-1-saturday",
            "ordinary/matins/nocturn-1-antiphon-2-saturday",
            "ordinary/matins/nocturn-1-antiphon-3-saturday",
        ],
    }
}

fn nocturn_2_antiphons(day: &Day, wd: Weekday, t: &OfficeTexts) -> [&'static str; 3] {
    match wd {
        Weekday::Sunday => [
            "ordinary/matins/nocturn-2-antiphon-1-sunday",
            "ordinary/matins/nocturn-2-antiphon-2-sunday",
            "ordinary/matins/nocturn-2-antiphon-3-sunday",
        ],
        Weekday::Monday => [
            "ordinary/matins/nocturn-2-antiphon-1-monday",
            "ordinary/matins/nocturn-2-antiphon-2-monday",
            "ordinary/matins/nocturn-2-antiphon-3-monday",
        ],
        Weekday::Tuesday => [
            "ordinary/matins/nocturn-2-antiphon-1-tuesday",
            "ordinary/matins/nocturn-2-antiphon-2-tuesday",
            "ordinary/matins/nocturn-2-antiphon-3-tuesday",
        ],
        Weekday::Wednesday => [
            "ordinary/matins/nocturn-2-antiphon-1-wednesday",
            "ordinary/matins/nocturn-2-antiphon-2-wednesday",
            "ordinary/matins/nocturn-2-antiphon-3-wednesday",
        ],
        Weekday::Thursday => [
            "ordinary/matins/nocturn-2-antiphon-1-thursday",
            "ordinary/matins/nocturn-2-antiphon-2-thursday",
            "ordinary/matins/nocturn-2-antiphon-3-thursday",
        ],
        Weekday::Friday => {
            let third = if uses_festal_lauds_psalmody(day, t) {
                "ordinary/matins/nocturn-2-antiphon-3-friday-festal"
            } else {
                "ordinary/matins/nocturn-2-antiphon-3-friday"
            };
            ["ordinary/matins/nocturn-2-antiphon-1-friday", "ordinary/matins/nocturn-2-antiphon-2-friday", third]
        }
        Weekday::Saturday => [
            "ordinary/matins/nocturn-2-antiphon-1-saturday",
            "ordinary/matins/nocturn-2-antiphon-2-saturday",
            "ordinary/matins/nocturn-2-antiphon-3-saturday",
        ],
    }
}

/// Seasonal Third Nocturn Old Testament canticles (Monastic Breviary pp. 15–20).
fn nocturn_3_canticles(day: &Day, paschal: bool) -> [&'static str; 3] {
    if paschal {
        return ["canticles/isaiah-63", "canticles/hosea-6", "canticles/zephaniah-3"];
    }
    match day.season {
        Season::Advent => ["canticles/isaiah-40", "canticles/isaiah-42", "canticles/isaiah-49"],
        Season::Lent | Season::Passiontide => ["canticles/jeremiah-14", "canticles/lamentations-5", "canticles/ezekiel-36"],
        Season::Christmas | Season::Epiphany | Season::Septuagesima | Season::Easter | Season::Pentecost => {
            ["canticles/isaiah-33a", "canticles/isaiah-33b", "canticles/sirach-36b"]
        }
    }
}

fn nocturn_versicle_ref(day: &Day, nocturn: usize, wd: Weekday, paschal: bool) -> &'static str {
    if paschal {
        return match nocturn {
            1 => "ordinary/matins/nocturn-1-versicle-paschal",
            2 => "ordinary/matins/nocturn-2-versicle-paschal",
            _ => "ordinary/matins/nocturn-3-versicle-paschal",
        };
    }
    match day.season {
        Season::Advent => match nocturn {
            1 => "ordinary/matins/nocturn-1-versicle-advent",
            2 => "ordinary/matins/nocturn-2-versicle-advent",
            _ => "ordinary/matins/nocturn-3-versicle-advent",
        },
        Season::Lent => match nocturn {
            1 => "ordinary/matins/nocturn-1-versicle-lent",
            2 => "ordinary/matins/nocturn-2-versicle-lent",
            _ => "ordinary/matins/nocturn-3-versicle-lent",
        },
        Season::Passiontide => match nocturn {
            1 => "ordinary/matins/nocturn-1-versicle-passiontide",
            2 => "ordinary/matins/nocturn-2-versicle-passiontide",
            _ => "ordinary/matins/nocturn-3-versicle-passiontide",
        },
        Season::Christmas | Season::Epiphany | Season::Septuagesima | Season::Easter | Season::Pentecost => match nocturn {
            1 => match wd {
                Weekday::Sunday => "ordinary/matins/nocturn-1-versicle-sunday",
                Weekday::Monday => "ordinary/matins/nocturn-1-versicle-monday",
                Weekday::Tuesday => "ordinary/matins/nocturn-1-versicle-tuesday",
                Weekday::Wednesday => "ordinary/matins/nocturn-1-versicle-wednesday",
                Weekday::Thursday => "ordinary/matins/nocturn-1-versicle-thursday",
                Weekday::Friday => "ordinary/matins/nocturn-1-versicle-friday",
                Weekday::Saturday => "ordinary/matins/nocturn-1-versicle-saturday",
            },
            2 => "ordinary/matins/nocturn-2-versicle-sunday",
            _ => "ordinary/matins/nocturn-3-versicle-sunday",
        },
    }
}

fn ferial_nocturn_2_chapter_and_versicle(day: &Day, paschal: bool) -> (&'static str, &'static str) {
    if paschal {
        return ("ordinary/matins/nocturn-2-chapter-paschal", "ordinary/matins/nocturn-2-chapter-versicle-paschal");
    }
    match day.season {
        Season::Advent => ("ordinary/matins/nocturn-2-chapter-advent", "ordinary/matins/nocturn-2-chapter-versicle-advent"),
        Season::Lent => ("ordinary/matins/nocturn-2-chapter-lent", "ordinary/matins/nocturn-2-chapter-versicle-lent"),
        Season::Passiontide => ("ordinary/matins/nocturn-2-chapter-passiontide", "ordinary/matins/nocturn-2-chapter-versicle-passiontide"),
        Season::Christmas | Season::Epiphany | Season::Septuagesima | Season::Easter | Season::Pentecost => {
            ("ordinary/matins/nocturn-2-chapter", "ordinary/matins/nocturn-2-chapter-versicle")
        }
    }
}

fn roman_lesson(n: usize) -> &'static str {
    match n {
        1 => "i",
        2 => "ii",
        3 => "iii",
        4 => "iv",
        5 => "v",
        6 => "vi",
        7 => "vii",
        8 => "viii",
        9 => "ix",
        10 => "x",
        11 => "xi",
        _ => "xii",
    }
}

/// The text of `reference`, or the marker that fails the composition.
fn text_of(t: &OfficeTexts, reference: &str) -> String {
    match t.get(reference) {
        "" => format!("[Text not found: {reference}]"),
        text => text.to_string(),
    }
}

/// The invitatory: its antiphon said twice, then said whole and in its second
/// half by turns after the strophes of Psalm 95, and after the doxology half
/// and then whole (Monastic Diurnal pp. 82*–83*; Monastic Breviary pp. 2–3).
fn invitatory_element(reference: &str, day: &Day, t: &OfficeTexts) -> OfficeElement {
    let dead = is_office_of_the_dead(day);
    let mut whole = text_of(t, reference);
    if !dead && day.is_paschaltide("matins") && !whole.to_lowercase().contains("alleluia") {
        let trimmed = whole.trim_end().trim_end_matches(['.', ',', ';', ':']);
        whole = format!("{trimmed}, alleluia.");
    }
    let half = whole.split_once(" * ").map_or(whole.as_str(), |(_, second)| second).trim().to_string();
    let psalm = text_of(t, INVITATORY_PSALM);
    let mut strophes: Vec<String> = psalm.split("\n\n").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    // Monastic Breviary p. 2 (Monday Invitatory): when the invitatory itself is
    // "O come, * let us sing unto the Lord.", the opening clause of Psalm 95 is not
    // repeated immediately after it.
    if !dead
        && whole.starts_with("O come, * let us sing unto the Lord")
        && let Some(first) = strophes.first_mut()
        && let Some(rest) = first.strip_prefix("O come, let us sing unto the Lord: † ")
    {
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            *first = format!("{}{}", c.to_uppercase(), chars.as_str());
        }
    }
    let doxology_ref = if dead { INVITATORY_DOXOLOGY_DEAD } else { INVITATORY_DOXOLOGY_GLORIA };
    let doxology = text_of(t, doxology_ref);
    let ant = |s: &str| format!("{INVITATORY_ANTIPHON}{s}");
    let mut lines = vec![ant(&whole), ant(&whole)];
    for (i, strophe) in strophes.iter().enumerate() {
        lines.push(strophe.clone());
        lines.push(ant(if i % 2 == 0 { &whole } else { &half }));
    }
    lines.push(doxology.trim().to_string());
    lines.push(ant(&half));
    lines.push(ant(&whole));
    let mut e = OfficeElement::new(ElementType::Invitatory, lines.join("\n"));
    e.label = format_label("psalm", "psalms/095");
    e.incipit = t.incipit("psalms/095").unwrap_or("").to_string();
    e.slot_ref = "invitatory".to_string();
    e.source_ref = reference.to_string();
    e.source_refs = compact_refs(vec![reference.to_string(), INVITATORY_PSALM.to_string(), doxology_ref.to_string()]);
    e
}

/// A lesson: its heading from the key's numeral ("lesson-iv" is Lesson IV),
/// its reference from the text's leading `!` line, as a chapter's.
fn lesson_element(reference: &str, t: &OfficeTexts) -> OfficeElement {
    let (cite, body) = extract_chapter_ref(&text_of(t, reference));
    let slot = reference.rsplit('/').next().unwrap_or("");
    let mut e = OfficeElement::new(ElementType::Lesson, body);
    e.label = match slot.strip_prefix("lesson-") {
        Some(numeral) => format!("Lesson {}", numeral.to_uppercase()),
        None => "Lesson".to_string(),
    };
    e.incipit = cite;
    e.slot_ref = slot.to_string();
    e.source_ref = reference.to_string();
    e.source_refs = vec![reference.to_string()];
    e
}

/// Every corpus key required by ordinary Matins composition, validated by `office validate`.
pub const REQUIRED_MATINS_KEYS: &[&str] = &[
    INVITATORY_PSALM,
    INVITATORY_DOXOLOGY_GLORIA,
    INVITATORY_DOXOLOGY_DEAD,
    INVITATORY_POSTURE_RUBRIC,
    PASCHAL_ANTIPHON,
    OUR_FATHER,
    KYRIE,
    LET_US_PRAY,
    GREETING_CLERGY,
    ASK_BLESSING_PRIVATE,
    "ordinary/matins/ask-blessing-choir",
    TU_AUTEM,
    TE_DEUM,
    TE_DECET_LAUS,
    GOSPEL_RUBRIC,
    "ordinary/matins/opening-lips",
    "ordinary/matins/invitatory-sunday",
    "ordinary/matins/invitatory-monday",
    "ordinary/matins/invitatory-tuesday",
    "ordinary/matins/invitatory-wednesday",
    "ordinary/matins/invitatory-thursday",
    "ordinary/matins/invitatory-friday",
    "ordinary/matins/invitatory-saturday",
    "ordinary/matins/hymn-sunday-winter",
    "ordinary/matins/hymn-sunday-summer",
    "ordinary/matins/hymn-monday",
    "ordinary/matins/hymn-tuesday",
    "ordinary/matins/hymn-wednesday",
    "ordinary/matins/hymn-thursday",
    "ordinary/matins/hymn-friday",
    "ordinary/matins/hymn-saturday",
    "ordinary/matins/absolution-1",
    "ordinary/matins/absolution-2",
    "ordinary/matins/absolution-3",
    "ordinary/matins/blessing-1",
    "ordinary/matins/blessing-2",
    "ordinary/matins/blessing-3",
    "ordinary/matins/blessing-4",
    "ordinary/matins/blessing-5",
    "ordinary/matins/blessing-6",
    "ordinary/matins/blessing-7",
    "ordinary/matins/blessing-8",
    "ordinary/matins/blessing-9",
    "ordinary/matins/blessing-10",
    "ordinary/matins/blessing-11",
    "ordinary/matins/blessing-11-saint",
    "ordinary/matins/blessing-11-saints",
    "ordinary/matins/blessing-11-bvm",
    "ordinary/matins/blessing-12",
    "ordinary/matins/lessons-rubric-nocturn-1",
    "ordinary/matins/lessons-rubric-nocturn-2",
    "ordinary/matins/lessons-rubric-nocturn-3",
    "ordinary/matins/lessons-rubric-ferial-winter",
    "canticles/isaiah-33a",
    "canticles/isaiah-33b",
    "canticles/sirach-36b",
    "canticles/isaiah-40",
    "canticles/isaiah-42",
    "canticles/isaiah-49",
    "canticles/jeremiah-14",
    "canticles/lamentations-5",
    "canticles/ezekiel-36",
    "canticles/isaiah-63",
    "canticles/hosea-6",
    "canticles/zephaniah-3",
    "psalms/003",
    "psalms/037a",
    "psalms/037b",
    "psalms/068a",
    "psalms/068b",
    "psalms/069a",
    "psalms/069b",
    "psalms/076",
    "psalms/078a",
    "psalms/078b",
    "psalms/089a",
    "psalms/089b",
    "psalms/092",
    "psalms/104a",
    "psalms/104b",
    "psalms/105a",
    "psalms/105b",
    "psalms/106a",
    "psalms/106b",
    "psalms/107a",
    "psalms/107b",
];

#[cfg(test)]
#[path = "matins_tests.rs"]
mod tests;
