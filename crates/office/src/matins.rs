//! Matins, the night office (Benedictine St. Benedict Breviary).
//!
//! Composes all forms of Benedictine Matins:
//! - Office of the Dead (`matins-dead.txt`, Monastic Diurnal pp. 81*–99*) on All Souls' Day;
//! - Sacred Triduum: Tenebrae (Maundy Thursday, Good Friday, Holy Saturday; Monastic Diurnal
//!   pp. 285–355), anticipated the evening before with three Nocturns of three psalms each
//!   (without Gloria Patri), Lamentations in Nocturn I, and Epistles in Nocturn III;
//! - Twelve-Lesson Offices (three Nocturns: 6 psalms, 6 psalms, 3 seasonal canticles; Te Deum,
//!   Gospel, and Te decet laus) on Sundays, Doubles of I/II Class, Greater Doubles, and Easter and
//!   Pentecost with the Monday and Tuesday after them;
//! - Three-Lesson Offices (two Nocturns: 6 psalms + 3 lessons in Nocturn I, 6 psalms + Chapter &
//!   Versicle in Nocturn II) on Winter weekdays, Lenten/Ember/Rogation ferias, Vigils, days within
//!   common Octaves, and the Saturday Office of the B.V.M.;
//! - One-Lesson Offices (two Nocturns: 6 psalms + Short Lesson & Short Responsory in Nocturn I,
//!   6 psalms + Chapter & Versicle in Nocturn II) on Summer weekdays from the Monday after Low
//!   Sunday until the First Sunday in November exclusive.
//!
//! The hour stays out of [`liturgy::HOUR_NAMES`] while in unlisted web preview (`/preview/matins`).

use calendar::model::{CommemorationClass, FeastRef, OctaveClass};
use calendar::{Category, Decision, Feast, MoveableDates, Rank, Season, Weekday, traits};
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

/// What ordinary Matins says after the invitatory psalm (St. Benedict Breviary p. 3).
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
pub const TE_DEUM: &str = "canticles/te-deum";
const TE_DECET_LAUS: &str = "ordinary/matins/te-decet-laus";
const GOSPEL_RUBRIC: &str = "ordinary/matins/gospel-rubric";
const TENEBRAE_RUBRIC: &str = "ordinary/matins/tenebrae-rubric";
const TENEBRAE_OPENING_RUBRIC: &str = "ordinary/matins/tenebrae-opening-rubric";
const TENEBRAE_CLOSING_RUBRIC: &str = "ordinary/matins/tenebrae-closing-rubric";
const LESSON_PLACEHOLDER: &str = "ordinary/matins/lesson-placeholder";
const RESPONSORY_PLACEHOLDER: &str = "ordinary/matins/responsory-placeholder";
const GOSPEL_ANNOUNCEMENT: &str = "ordinary/matins/gospel-announcement";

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

/// Whether `day` falls in the St. Benedict Breviary's Winter season for Matins lessons:
/// from the Monday after the First Sunday in November through Easter (Breviary pp. 32–33).
pub fn is_winter_matins(day: &Day, moveable: Option<&MoveableDates>) -> bool {
    let first_nov_sunday = crate::lectionary::nearest_sunday(day.date.year(), 11, 1);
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
    let end = crate::lectionary::nearest_sunday(day.date.year(), 10, 1);
    day.date >= start && day.date < end
}

/// Classifies the day's Benedictine Matins form (St. Benedict Breviary pp. 25, 31–33, 411; checked
/// day by day against the 2026 ordo's Matins lines).
///
/// - Sundays, and feasts of the I or II Class and Greater Doubles, have twelve lessons, except
///   privileged ferias and Vigils, whatever their rank (Ash Wednesday, Holy Week, the Vigils of
///   the Nativity and Pentecost) and Wednesday to Saturday in the Easter and Pentecost octaves,
///   which have three.
/// - The Friday after the Octave of the Ascension has three lessons in summer (p. 31).
/// - Lesser Doubles and the Saturday Office of Our Lady have three lessons in winter and the one
///   lesson in summer, even within a common octave. A commemorated common Vigil or the Friday
///   after the Ascension octave gives a Lesser Double three lessons even in summer (pp. 33, 1*).
/// - Vigils, Ember and Rogation days, and the days within octaves have three.
/// - Other days have three in winter and one in summer.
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
    let summer = !is_winter_matins(day, moveable);
    if let Some(c) = day.celebration.as_deref() {
        let feria_or_vigil = c.is_category(Category::Feria) || traits::is_vigil(c);
        if !feria_or_vigil
            && matches!(c.rank, Rank::Double1stClass | Rank::Double2ndClass | Rank::GreaterDouble)
            && !is_later_day_of_easter_or_pentecost_octave(day, c)
        {
            return MatinsForm::TwelveLesson;
        }
        if traits::is_simple_octave_day(c) || c.commemoration_class == CommemorationClass::PostAscensionFeria {
            return MatinsForm::ThreeLesson;
        }
        if lesser_double(c) || traits::is_saturday_bvm(c) {
            return if summer && commemorated_readings(day).is_none() { MatinsForm::OneLesson } else { MatinsForm::ThreeLesson };
        }
        if traits::is_vigil(c) || traits::is_ember_day(c) || traits::is_rogation_day(c) {
            return MatinsForm::ThreeLesson;
        }
    }
    if !summer || day.within_octave_of.is_some() {
        return MatinsForm::ThreeLesson;
    }
    if crate::lectionary::resolve_scripture(day, moveable).resumed_initium {
        return MatinsForm::ThreeLesson;
    }
    MatinsForm::OneLesson
}

/// Wednesday to Saturday within the Easter and Pentecost octaves (days IV–VII of an octave of
/// the first privileged class), which read three lessons while Monday and Tuesday keep twelve
/// (2026 ordo, Apr 15–18 and Jun 3–6).
fn is_later_day_of_easter_or_pentecost_octave(day: &Day, c: &Feast) -> bool {
    c.octave_class == OctaveClass::PrivilegedFirst
        && traits::is_day_within_octave(c)
        && matches!(day.date.weekday(), Weekday::Wednesday | Weekday::Thursday | Weekday::Friday | Weekday::Saturday)
}

/// Whether *Te Deum* is said after Nocturn III: in every twelve-lesson office, "on all Sundays
/// & xii Lesson Feasts" (St. Benedict Breviary p. 22), Advent's Sundays included (p. 102),
/// except the Sundays from Septuagesima through Palm Sunday (the ordo's "No Te Deum"). The
/// Gospel and *Te decet laus* follow in every twelve-lesson office whether or not it is said.
pub fn says_te_deum(day: &Day, form: MatinsForm) -> bool {
    if form != MatinsForm::TwelveLesson {
        return false;
    }
    let sunday_of_season =
        day.date.weekday() == Weekday::Sunday && day.celebration.as_deref().is_none_or(|c| c.is_category(Category::Sunday));
    !(sunday_of_season && matches!(day.season, Season::Septuagesima | Season::Lent | Season::Passiontide))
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
    if form == MatinsForm::Triduum {
        compose_tenebrae(hour, day, t);
        return;
    }
    let paschal = day.is_paschaltide("matins");
    let wd = day.date.weekday();
    let scripture = crate::lectionary::resolve_scripture(day, moveable);
    // The Gospel after the Te Deum is the one whose homily Lesson ix reads (p. 23).
    let gospel = (form == MatinsForm::TwelveLesson)
        .then(|| crate::lectionary::matins_gospel(day, moveable, &t.corpus, &resolve_matins_slot(day, "lesson-ix", t).0))
        .flatten();
    crate::lectionary::record_lectionary_decisions(&mut hour.decisions, &scripture, gospel.as_ref());

    // 1. Invitatory & Hymn.
    {
        let inv_proper = lookup_matins_proper_key(day, "invitatory", t);
        let inv_ref = inv_proper.as_deref().unwrap_or_else(|| matins_invitatory_ref(day, wd, moveable));
        let inv_elems = vec![plain_element(ElementType::Rubric, INVITATORY_POSTURE_RUBRIC, t), invitatory_element(inv_ref, day, t)];
        hour.sections.push(OfficeSection { label: "Invitatory".into(), collapsible: false, bare: false, elements: inv_elems });

        let hymn_proper = lookup_matins_proper_key(day, "hymn-matins", t);
        let hymn_ref = hymn_proper.as_deref().unwrap_or_else(|| matins_hymn_ref(day, wd, moveable));
        // Headed by its Latin first line, as Lauds' and Vespers' hymns are.
        let mut text = text_of(t, hymn_ref);
        let mut hymn_refs = vec![hymn_ref.to_string()];
        // A Common's hymn takes the day's ending, unless the Breviary keeps its own; Paschaltide's
        // Commons print their own, with the Ascensiontide ending from Ascension until Pentecost.
        if hymn_proper.is_none()
            && common_matins_hymn(day).is_some()
            && let Some((with_ending, dox_ref)) = if paschal {
                ascensiontide_common_hymn(day, hymn_ref, &text, moveable, t)
            } else if FIXED_ENDING_COMMON_HYMNS.contains(&hymn_ref) {
                None
            } else {
                crate::engine::common_hymn_with_days_ending(day, &text, t)
            }
        {
            text = with_ending;
            hymn_refs.push(dox_ref);
        }
        let (title, body) = corpus::lines::split_hymn_title(&text);
        let mut hymn = OfficeElement::new(ElementType::Hymn, body.to_string());
        hymn.label = title.to_string();
        hymn.slot_ref = "hymn".to_string();
        hymn.source_ref = hymn_ref.to_string();
        hymn.source_refs = hymn_refs;
        let hymn_elems = vec![hymn];
        // Unlabelled, as Lauds' is: the hymn block carries its own heading.
        hour.sections.push(OfficeSection { label: String::new(), collapsible: false, bare: false, elements: hymn_elems });
    }

    // 2. First Nocturn (6 psalms, versicle, Lord's Prayer, Absolution, Lessons).
    let common_psalmody = (form == MatinsForm::TwelveLesson).then(|| festal_nocturn_psalmody(day, paschal)).flatten();
    let conception = is_conception_weekday(day);
    let octave_week = octave_week_psalmody(day);
    let mut n1 = Vec::new();
    let n1_psalms = common_psalmody.as_ref().map_or_else(|| nocturn_1_psalms(day, wd, t), |c| c.n1_psalms);
    let n1_ants: &[(&'static str, usize)] = common_psalmody.as_ref().map_or_else(|| nocturn_1_antiphons(day, wd, paschal), |c| c.n1_ants);
    let n1_ants = own_nocturn_antiphons(day, common_psalmody.is_some(), 1, n1_ants, t);
    let n1_ants: Vec<(&str, usize)> = n1_ants.iter().map(|(r, n)| (r.as_str(), *n)).collect();
    let n1_single_alleluia =
        if let Some(c) = common_psalmody.as_ref() { paschal && !c.keep_paschal_ants } else { paschal && wd != Weekday::Sunday };
    let own_ant = conception.then(|| lookup_matins_proper_key(day, "nocturn-1-antiphon", t)).flatten();
    let n1_single = own_ant.as_deref().or_else(|| octave_week.map(|p| p.n1_ant(day))).or(n1_single_alleluia.then_some(PASCHAL_ANTIPHON));
    append_nocturn_psalmody(&mut n1, &n1_psalms, &n1_ants, n1_single, t);
    // General Rubrics VII.4. The same weekday pair governs the versicle and the responses.
    let turn = if conception { weekday_versicle_turn(wd) + 1 } else { 1 };
    let own_n1_versicle = own_nocturn_versicle(day, common_psalmody.is_some() || conception, turn, t);
    let n1_versicle = if let Some(own) = own_n1_versicle.as_deref() {
        own
    } else if let Some(c) = common_psalmody.as_ref() {
        c.n1_versicle
    } else if let Some(p) = octave_week {
        p.versicle(day)
    } else if form == MatinsForm::TwelveLesson {
        nocturn_versicle_ref(day, 1, wd, paschal)
    } else {
        weekday_versicle_ref(day, wd, paschal)
    };
    n1.push(plain_element(ElementType::Versicle, n1_versicle, t));
    {
        append_partly_secret_pater(&mut n1, day, t);
        let abs_ref = if form == MatinsForm::TwelveLesson {
            "ordinary/matins/absolution-1"
        } else if day.celebration.as_deref().is_some_and(traits::is_saturday_bvm) {
            "proper/saturday-office-bvm/absolution-matins"
        } else {
            weekday_absolution_ref(wd)
        };
        n1.push(plain_element(ElementType::Prayer, abs_ref, t));
        match form {
            MatinsForm::TwelveLesson => {
                let n1_note = format!("[Preview TODO: Lessons I–IV from {} not yet in corpus.]", scripture.book);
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
                    scripture.corpus_prefix.map(|p| (p, false)),
                    &n1_note,
                    t,
                );
            }
            MatinsForm::ThreeLesson => {
                let blessings = three_lesson_blessings(day, t);
                let n1_note = format!("[Preview TODO: Three lessons from {} not yet in corpus.]", scripture.book);
                append_lessons_or_blessings(
                    &mut n1,
                    day,
                    &[1, 2, 3],
                    &blessings,
                    scripture.corpus_prefix.map(|p| (p, scripture.resumed_initium)),
                    &n1_note,
                    t,
                );
            }
            MatinsForm::OneLesson => {
                append_summer_short_lesson(&mut n1, day, paschal, t);
            }
            MatinsForm::Dead | MatinsForm::Triduum => {}
        }
    }
    hour.sections.push(OfficeSection { label: "First Nocturn".into(), collapsible: false, bare: false, elements: n1 });

    // 3. Second Nocturn (6 psalms + either Lessons V–VIII or Ferial Chapter, Versicle, Kyrie, Pater).
    let mut n2 = Vec::new();
    let n2_psalms = common_psalmody.as_ref().map_or_else(|| nocturn_2_psalms(day, wd, t), |c| c.n2_psalms);
    let n2_single_alleluia = if let Some(c) = common_psalmody.as_ref() {
        paschal && !c.keep_paschal_ants
    } else if wd == Weekday::Sunday {
        false
    } else {
        // On weekdays Nocturn II is said under one "Alleluia" antiphon throughout the year
        // and in Paschaltide, and under three ferial antiphons from Septuagesima to Easter
        // (St. Benedict Breviary pp. 33–34).
        !matches!(day.season, Season::Septuagesima | Season::Lent | Season::Passiontide)
    };
    let n2_ants: Vec<(&'static str, usize)> =
        if let Some(c) = common_psalmody.as_ref() { c.n2_ants.to_vec() } else { nocturn_2_antiphons(day, wd, paschal, t) };
    let n2_ants = own_nocturn_antiphons(day, common_psalmody.is_some(), 7, &n2_ants, t);
    let n2_ants: Vec<(&str, usize)> = n2_ants.iter().map(|(r, n)| (r.as_str(), *n)).collect();
    let own_ant = conception.then(|| lookup_matins_proper_key(day, "nocturn-2-antiphon", t)).flatten();
    let n2_single = own_ant.as_deref().or_else(|| octave_week.map(|p| p.n2_ant(day))).or(n2_single_alleluia.then_some(PASCHAL_ANTIPHON));
    append_nocturn_psalmody(&mut n2, &n2_psalms, &n2_ants, n2_single, t);

    if form == MatinsForm::TwelveLesson {
        let own_n2_versicle = own_nocturn_versicle(day, common_psalmody.is_some(), 2, t);
        let n2_versicle = own_n2_versicle
            .as_deref()
            .unwrap_or_else(|| common_psalmody.as_ref().map_or_else(|| nocturn_versicle_ref(day, 2, wd, paschal), |c| c.n2_versicle));
        n2.push(plain_element(ElementType::Versicle, n2_versicle, t));
        append_partly_secret_pater(&mut n2, day, t);
        n2.push(plain_element(ElementType::Prayer, "ordinary/matins/absolution-2", t));
        append_lessons_or_blessings(
            &mut n2,
            day,
            &[5, 6, 7, 8],
            &["ordinary/matins/blessing-5", "ordinary/matins/blessing-6", "ordinary/matins/blessing-7", "ordinary/matins/blessing-8"],
            None,
            "[Preview TODO: Lessons V–VIII (patristic sermon or saint's life) not yet in corpus.]",
            t,
        );
    } else {
        // Two-Nocturn office: Chapter, Versicle, Kyrie, partly-secret Our Father (Breviary pp. 39–40).
        let (chap_ref, vers_ref) = if conception {
            // December 12 prints a slightly different Ecclus. 24:19–20.
            let chapter = if day.celebration_is("conception-bvm-octave-day-5") {
                "proper/conception-bvm-octave-day-5/nocturn-2-chapter"
            } else {
                "ordinary/matins/nocturn-2-chapter-saturday-bvm"
            };
            (chapter, "commons/blessed-virgin/versicle-lauds")
        } else {
            octave_week.map_or_else(|| nocturn_2_chapter_and_versicle(day, paschal), |p| (p.chapter, p.chapter_versicle(day)))
        };
        let chap_elem = HourElement { kind: "chapter".into(), reference: chap_ref.into() };
        append_hour_element(&mut n2, day, "matins", &chap_elem, t);
        n2.push(plain_element(ElementType::Versicle, vers_ref, t));
        append_dialogue(&mut n2, day, KYRIE, t);
        append_partly_secret_pater(&mut n2, day, t);
    }
    hour.sections.push(OfficeSection { label: "Second Nocturn".into(), collapsible: false, bare: false, elements: n2 });

    // 4. Third Nocturn (12-Lesson Offices).
    if form == MatinsForm::TwelveLesson {
        let mut n3 = Vec::new();
        let canticles = common_psalmody.as_ref().map_or_else(|| nocturn_3_canticles(day, paschal), |c| c.n3_canticles);
        // The feast's own antiphon before the Common's (Conception, Supplemental, December 8).
        let proper_n3_ant = lookup_matins_proper_key(day, "nocturn-3-antiphon", t);
        let n3_ant: &str = if let Some(ref key) = proper_n3_ant {
            key.as_str()
        } else if let Some(c) = common_psalmody.as_ref() {
            c.n3_ant
        } else if wd == Weekday::Sunday && day.season == Season::Advent {
            "ordinary/matins/nocturn-3-antiphon-advent"
        } else if matches!(day.season, Season::Septuagesima | Season::Lent | Season::Passiontide) {
            "ordinary/matins/nocturn-3-antiphon-sunday-septuagesima"
        } else {
            PASCHAL_ANTIPHON
        };
        let mut n3_ant_elem = antiphon_element(n3_ant, "nocturn-3-antiphon", t);
        if paschal && !n3_ant_elem.text.to_lowercase().contains("alleluia") {
            let trimmed = n3_ant_elem.text.trim_end().trim_end_matches(['.', ',', ';', ':']);
            n3_ant_elem.text = format!("{trimmed}, alleluia.");
        }
        n3.push(n3_ant_elem.clone());
        for cant_ref in canticles {
            n3.push(canticle_element(cant_ref, t));
            n3.push(plain_element(ElementType::Doxology, DOXOLOGY_GLORIA_PATRI, t));
        }
        n3.push(n3_ant_elem);

        let own_n3_versicle = own_nocturn_versicle(day, common_psalmody.is_some(), 3, t);
        let n3_versicle = own_n3_versicle
            .as_deref()
            .unwrap_or_else(|| common_psalmody.as_ref().map_or_else(|| nocturn_versicle_ref(day, 3, wd, paschal), |c| c.n3_versicle));
        n3.push(plain_element(ElementType::Versicle, n3_versicle, t));
        append_partly_secret_pater(&mut n3, day, t);
        n3.push(plain_element(ElementType::Prayer, "ordinary/matins/absolution-3", t));
        let blessings = third_nocturn_blessings(day);
        append_lessons_or_blessings(
            &mut n3,
            day,
            &[9, 10, 11, 12],
            &blessings,
            None,
            "[Preview TODO: Lessons IX–XII (Gospel homily) not yet in corpus.]",
            t,
        );
        hour.sections.push(OfficeSection { label: "Third Nocturn".into(), collapsible: false, bare: false, elements: n3 });
    }

    // 5. Te Deum (when appointed), then the Matins Gospel and Te decet laus: every twelve-lesson
    // office reads the Gospel and says Te decet laus, the Sundays from Septuagesima to Palm
    // Sunday included (Septuagesima, St. Benedict Breviary p. 291; pp. 22–23).
    if form == MatinsForm::TwelveLesson {
        if says_te_deum(day, form) {
            hour.sections.push(OfficeSection {
                label: "Te Deum".into(),
                collapsible: false,
                bare: false,
                elements: vec![canticle_element(TE_DEUM, t)],
            });
        }
        // Breviary p. 23 puts the clergy greeting before the Gospel, without
        // the private substitute used for the ordinary closing greeting.
        let mut greeting = plain_element(ElementType::Versicle, GREETING_CLERGY, t);
        greeting.leader_slot = "matins-gospel-greeting".into();
        let mut gospel_elems = vec![greeting];
        if let Some(g) = &gospel
            && !t.get(&g.key).is_empty()
        {
            let kind_word = if g.is_beginning { "Beginning" } else { "Continuation" };
            let announce = format!(
                "V. The {kind_word} of the holy Gospel according to {}.\nR. Glory be to thee, O Lord.",
                breviary_name(g.evangelist)
            );
            let mut ann = OfficeElement::new(ElementType::Versicle, announce);
            ann.slot_ref = "gospel-announcement".to_string();
            gospel_elems.push(ann);
            let (cite, body) = extract_chapter_ref(&text_of(t, &g.key));
            let mut ge = OfficeElement::new(ElementType::Lesson, format!("{body}\nR. Amen."));
            ge.incipit = cite;
            ge.slot_ref = "matins-gospel".to_string();
            ge.source_ref = g.key.clone();
            ge.source_refs = vec![g.key.clone()];
            gospel_elems.push(ge);
        } else {
            // "The Continuation (or The Beginning) of the holy Gospel according to N. R. Glory be
            // to thee, O Lord." (p. 23).
            gospel_elems.push(plain_element(ElementType::Versicle, GOSPEL_ANNOUNCEMENT, t));
            let mut r = plain_element(ElementType::Rubric, GOSPEL_RUBRIC, t);
            r.text = format!("{} [Preview TODO: Matins Gospel for this feast not yet in corpus.]", r.text);
            gospel_elems.push(r);
        }
        // A short metrical hymn (p. 23, "Then follows the Hymn:"), set in its lines and headed
        // by its Latin first words, as the hour's other hymns are.
        let mut te_decet = plain_element(ElementType::Hymn, TE_DECET_LAUS, t);
        te_decet.label = "Te decet laus".to_string();
        gospel_elems.push(te_decet);
        hour.sections.push(OfficeSection { label: "The Holy Gospel".into(), collapsible: false, bare: false, elements: gospel_elems });
    }

    // 6. Collect (as at Lauds; without the greeting straight after Te decet laus, p. 23).
    let mut collect_elems = Vec::new();
    if form != MatinsForm::TwelveLesson {
        let greeting = HourElement { kind: "officiant-greeting".into(), reference: GREETING_CLERGY.into() };
        append_hour_element(&mut collect_elems, day, "matins", &greeting, t);
    }
    collect_elems.push(plain_element(ElementType::Prayer, LET_US_PRAY, t));
    let collect = HourElement { kind: "proper-collect".into(), reference: "collect".into() };
    append_hour_element(&mut collect_elems, day, "matins", &collect, t);
    hour.sections.push(OfficeSection { label: "Collect".into(), collapsible: false, bare: false, elements: collect_elems });
}

struct TenebraeNocturn {
    label: &'static str,
    psalms: [(&'static str, &'static str); 3],
    versicle: &'static str,
    lessons: [usize; 3],
    lesson_keys: Option<[&'static str; 3]>,
}

const TENEBRAE_AUGUSTINE_NOTE: &str = "[Preview TODO: Lessons IV–VI (Treatise of St. Augustine on the Psalms) not yet in corpus.]";

const TENEBRAE_THURSDAY: [TenebraeNocturn; 3] = [
    TenebraeNocturn {
        label: "First Nocturn",
        psalms: [
            ("ordinary/matins/tenebrae-thursday-ant-1", "psalms/069"),
            ("ordinary/matins/tenebrae-thursday-ant-2", "psalms/070"),
            ("ordinary/matins/tenebrae-thursday-ant-3", "psalms/071"),
        ],
        versicle: "ordinary/matins/tenebrae-thursday-versicle-1",
        lessons: [1, 2, 3],
        lesson_keys: Some([
            "scripture/propers/tenebrae-thursday-i",
            "scripture/propers/tenebrae-thursday-ii",
            "scripture/propers/tenebrae-thursday-iii",
        ]),
    },
    TenebraeNocturn {
        label: "Second Nocturn",
        psalms: [
            ("ordinary/matins/tenebrae-thursday-ant-4", "psalms/072"),
            ("ordinary/matins/tenebrae-thursday-ant-5", "psalms/073"),
            ("ordinary/matins/tenebrae-thursday-ant-6", "psalms/074"),
        ],
        versicle: "ordinary/matins/tenebrae-thursday-versicle-2",
        lessons: [4, 5, 6],
        lesson_keys: None,
    },
    TenebraeNocturn {
        label: "Third Nocturn",
        psalms: [
            ("ordinary/matins/tenebrae-thursday-ant-7", "psalms/075"),
            ("ordinary/matins/tenebrae-thursday-ant-8", "psalms/076"),
            ("ordinary/matins/tenebrae-thursday-ant-9", "psalms/077"),
        ],
        versicle: "ordinary/matins/tenebrae-thursday-versicle-3",
        lessons: [7, 8, 9],
        lesson_keys: Some([
            "scripture/propers/tenebrae-thursday-vii",
            "scripture/propers/tenebrae-thursday-viii",
            "scripture/propers/tenebrae-thursday-ix",
        ]),
    },
];

const TENEBRAE_FRIDAY: [TenebraeNocturn; 3] = [
    TenebraeNocturn {
        label: "First Nocturn",
        psalms: [
            ("ordinary/matins/tenebrae-friday-ant-1", "psalms/002"),
            ("ordinary/matins/tenebrae-friday-ant-2", "psalms/022"),
            ("ordinary/matins/tenebrae-friday-ant-3", "psalms/027"),
        ],
        versicle: "ordinary/matins/tenebrae-friday-versicle-1",
        lessons: [1, 2, 3],
        lesson_keys: Some([
            "scripture/propers/tenebrae-friday-i",
            "scripture/propers/tenebrae-friday-ii",
            "scripture/propers/tenebrae-friday-iii",
        ]),
    },
    TenebraeNocturn {
        label: "Second Nocturn",
        psalms: [
            ("ordinary/matins/tenebrae-friday-ant-4", "psalms/038"),
            ("ordinary/matins/tenebrae-friday-ant-5", "psalms/040"),
            ("ordinary/matins/tenebrae-friday-ant-6", "psalms/054"),
        ],
        versicle: "ordinary/matins/tenebrae-friday-versicle-2",
        lessons: [4, 5, 6],
        lesson_keys: None,
    },
    TenebraeNocturn {
        label: "Third Nocturn",
        psalms: [
            ("ordinary/matins/tenebrae-friday-ant-7", "psalms/059"),
            ("ordinary/matins/tenebrae-friday-ant-8", "psalms/088"),
            ("ordinary/matins/tenebrae-friday-ant-9", "psalms/094"),
        ],
        versicle: "ordinary/matins/tenebrae-friday-versicle-3",
        lessons: [7, 8, 9],
        lesson_keys: Some([
            "scripture/propers/tenebrae-friday-vii",
            "scripture/propers/tenebrae-friday-viii",
            "scripture/propers/tenebrae-friday-ix",
        ]),
    },
];

const TENEBRAE_SATURDAY: [TenebraeNocturn; 3] = [
    TenebraeNocturn {
        label: "First Nocturn",
        psalms: [
            ("ordinary/matins/tenebrae-saturday-ant-1", "psalms/004"),
            ("ordinary/matins/tenebrae-saturday-ant-2", "psalms/015"),
            ("ordinary/matins/tenebrae-saturday-ant-3", "psalms/016"),
        ],
        versicle: "ordinary/matins/tenebrae-saturday-versicle-1",
        lessons: [1, 2, 3],
        lesson_keys: Some([
            "scripture/propers/tenebrae-saturday-i",
            "scripture/propers/tenebrae-saturday-ii",
            "scripture/propers/tenebrae-saturday-iii",
        ]),
    },
    TenebraeNocturn {
        label: "Second Nocturn",
        psalms: [
            ("ordinary/matins/tenebrae-saturday-ant-4", "psalms/024"),
            ("ordinary/matins/tenebrae-saturday-ant-5", "psalms/027"),
            ("ordinary/matins/tenebrae-saturday-ant-6", "psalms/030"),
        ],
        versicle: "ordinary/matins/tenebrae-saturday-versicle-2",
        lessons: [4, 5, 6],
        lesson_keys: None,
    },
    TenebraeNocturn {
        label: "Third Nocturn",
        psalms: [
            ("ordinary/matins/tenebrae-saturday-ant-7", "psalms/054"),
            ("ordinary/matins/tenebrae-saturday-ant-8", "psalms/076"),
            ("ordinary/matins/tenebrae-saturday-ant-9", "psalms/088"),
        ],
        versicle: "ordinary/matins/tenebrae-saturday-versicle-3",
        lessons: [7, 8, 9],
        lesson_keys: Some([
            "scripture/propers/tenebrae-saturday-vii",
            "scripture/propers/tenebrae-saturday-viii",
            "scripture/propers/tenebrae-saturday-ix",
        ]),
    },
];

/// Composes Tenebrae (Matins of the Sacred Triduum: Maundy Thursday, Good Friday, Holy Saturday;
/// Monastic Diurnal pp. 285–355). Omits the Opening Versicles, Invitatory, Hymn, Gloria Patri,
/// Absolutions, Blessings, Tu autem, Te Deum, Gospel, and Te decet laus.
fn compose_tenebrae(hour: &mut OfficeHour, day: &Day, t: &OfficeTexts) {
    let nocturns = match day.date.weekday() {
        Weekday::Thursday => &TENEBRAE_THURSDAY,
        Weekday::Friday => &TENEBRAE_FRIDAY,
        Weekday::Saturday | Weekday::Sunday | Weekday::Monday | Weekday::Tuesday | Weekday::Wednesday => &TENEBRAE_SATURDAY,
    };

    hour.sections.push(OfficeSection {
        label: "Tenebrae".into(),
        collapsible: false,
        bare: true,
        elements: vec![
            plain_element(ElementType::Rubric, TENEBRAE_RUBRIC, t),
            plain_element(ElementType::Rubric, TENEBRAE_OPENING_RUBRIC, t),
        ],
    });

    for nocturn in nocturns {
        let mut elems = Vec::new();
        for (idx, (ant_ref, psalm_ref)) in nocturn.psalms.iter().enumerate() {
            let slot = format!("psalm-antiphon-{}", idx + 1);
            elems.push(antiphon_element(ant_ref, &slot, t));
            elems.push(psalm_element(psalm_ref, t));
            elems.push(antiphon_element(ant_ref, &slot, t));
        }
        elems.push(plain_element(ElementType::Versicle, nocturn.versicle, t));
        let pater = HourElement { kind: "secret-prayer".into(), reference: OUR_FATHER.into() };
        append_hour_element(&mut elems, day, "matins", &pater, t);

        let mut first_missing = true;
        for (i, &num) in nocturn.lessons.iter().enumerate() {
            let roman = roman_lesson(num);
            let lesson_slot = format!("lesson-{roman}");
            let (mut lesson_text, mut lesson_src) = crate::proper::lookup_feast_proper_text(day, "matins", &lesson_slot, t);
            if (lesson_text.is_empty() || corpus::is_omitted(&lesson_text))
                && let Some(keys) = nocturn.lesson_keys
            {
                let key = keys[i];
                let text = t.get(key);
                if !text.is_empty() && !corpus::is_omitted(text) {
                    lesson_text = text.to_string();
                    lesson_src = key.to_string();
                }
            }
            let numeral = roman.to_uppercase();
            if !lesson_text.is_empty() && !corpus::is_omitted(&lesson_text) {
                elems.push(lesson_element_numbered(&lesson_text, &lesson_src, roman));
            } else {
                let mut place = numbered_rubric(LESSON_PLACEHOLDER, &numeral, t);
                if first_missing && nocturn.lesson_keys.is_none() {
                    place.text = format!("{TENEBRAE_AUGUSTINE_NOTE} {}", place.text);
                }
                first_missing = false;
                elems.push(place);
            }

            let resp_slot = format!("responsory-{roman}");
            let (mut resp_text, resp_src) = crate::proper::lookup_feast_proper_text(day, "matins", &resp_slot, t);
            // The nocturn's last responsory is repeated down to its verse (Diurnal p. 293).
            if i + 1 == nocturn.lessons.len() {
                resp_text = closing_response(&resp_text, true);
            }
            push_responsory_or_placeholder(&mut elems, resp_text, resp_src, resp_slot, &numeral, t);
        }
        hour.sections.push(OfficeSection { label: nocturn.label.into(), collapsible: false, bare: true, elements: elems });
    }

    let mut closing = vec![plain_element(ElementType::Rubric, TENEBRAE_CLOSING_RUBRIC, t)];
    let collect = HourElement { kind: "proper-collect".into(), reference: "collect".into() };
    append_hour_element(&mut closing, day, "matins", &collect, t);
    hour.sections.push(OfficeSection { label: "Collect".into(), collapsible: false, bare: true, elements: closing });
}

fn append_nocturn_psalmody(
    elems: &mut Vec<OfficeElement>,
    psalms: &[&'static str; 6],
    antiphons: &[(&str, usize)],
    single_antiphon: Option<&str>,
    t: &OfficeTexts,
) {
    let single;
    let antiphons = if let Some(key) = single_antiphon {
        single = [(key, psalms.len())];
        &single[..]
    } else {
        antiphons
    };
    assert_eq!(antiphons.iter().map(|(_, n)| n).sum::<usize>(), psalms.len(), "each psalm falls under one antiphon");
    let mut next = 0;
    for (idx, (ant_ref, count)) in antiphons.iter().enumerate() {
        let slot = format!("psalm-antiphon-{}", idx + 1);
        elems.push(antiphon_element(ant_ref, &slot, t));
        let group = &psalms[next..next + count];
        next += count;
        for p in group {
            elems.push(psalm_element(p, t));
            elems.push(plain_element(ElementType::Doxology, DOXOLOGY_GLORIA_PATRI, t));
        }
        elems.push(antiphon_element(ant_ref, &slot, t));
    }
}

fn append_summer_short_lesson(elems: &mut Vec<OfficeElement>, day: &Day, paschal: bool, t: &OfficeTexts) {
    let wd = day.date.weekday();
    let blessing_ref = match wd {
        Weekday::Saturday if day.celebration.as_deref().is_some_and(traits::is_saturday_bvm) => BVM_BLESSINGS[2],
        Weekday::Monday | Weekday::Thursday => "ordinary/matins/blessing-4",
        Weekday::Tuesday | Weekday::Friday => "ordinary/matins/blessing-8",
        Weekday::Wednesday | Weekday::Saturday | Weekday::Sunday => "ordinary/matins/blessing-12",
    };
    elems.push(ask_blessing_element(t));
    elems.push(plain_element(ElementType::Blessing, blessing_ref, t));

    // A saint has the same lesson and full responsory as Lesson iii in winter, under
    // the single blessing. A twelve-lesson proper's Lesson iii is not a Vita.
    if short_sanctoral_office(day) {
        let (lesson, source) = resolve_matins_slot(day, "lesson-iii", t);
        if !lesson.is_empty() && !corpus::is_omitted(&lesson) {
            let mut element = lesson_element_numbered(&lesson, &source, "iii");
            element.label = "Single Lesson".into();
            element.slot_ref = "short-lesson".into();
            elems.push(element);
        } else {
            elems.push(numbered_rubric(LESSON_PLACEHOLDER, "I", t));
        }
        elems.push(plain_element(ElementType::Versicle, TU_AUTEM, t));
        let (response, source) = resolve_matins_slot(day, "responsory-iii", t);
        push_responsory_or_placeholder(elems, response, source, "responsory-i".into(), "I", t);
        return;
    }
    let wd_slug = weekday_slug(wd);
    let lesson_ref =
        if paschal { "ordinary/matins/short-lesson-paschal".to_string() } else { format!("ordinary/matins/short-lesson-{wd_slug}") };
    let (reference, body) = extract_chapter_ref(&text_of(t, &lesson_ref));
    let mut e = OfficeElement::new(ElementType::Lesson, body);
    e.label = "Short Lesson".to_string();
    e.incipit = reference;
    e.slot_ref = "short-lesson".to_string();
    e.source_ref = lesson_ref.clone();
    e.source_refs = vec![lesson_ref];
    elems.push(e);

    elems.push(plain_element(ElementType::Versicle, TU_AUTEM, t));

    let sr_ref = if paschal {
        "ordinary/matins/short-responsory-paschal".to_string()
    } else {
        format!("ordinary/matins/short-responsory-{wd_slug}")
    };
    let mut sr = OfficeElement::new(ElementType::ShortResponsory, text_of(t, &sr_ref));
    sr.slot_ref = "short-responsory".to_string();
    sr.source_ref = sr_ref.clone();
    sr.source_refs = vec![sr_ref];
    elems.push(sr);
}

// The 2026 ordo (Dec 29) specifies the homily on pp. 186–187, with the
// divisions and responsories of p. 182. The actual Sunday uses the Supplement.
const NATIVITY_WEEKDAY_LESSON_II: &str = "proper/nativity-sunday-within-octave/book-lesson-x";
const NATIVITY_WEEKDAY_CONTINUATION: &str = "proper/nativity-sunday-within-octave/book-lesson-xi";
const NATIVITY_WEEKDAY_SLOTS: &[(&str, &str)] = &[
    ("lesson-i", "proper/nativity-sunday-within-octave/book-lesson-ix"),
    ("lesson-ii", NATIVITY_WEEKDAY_LESSON_II),
    ("lesson-iii", "proper/nativity-sunday-within-octave/book-lesson-xii"),
    ("responsory-i", "proper/nativity-sunday-within-octave/responsory-x"),
    ("responsory-ii", "proper/nativity-sunday-within-octave/responsory-xi"),
    ("responsory-iii", "proper/nativity-sunday-within-octave/responsory-xii"),
];

// The Sunday within the Epiphany octave, said on the Saturday when the Octave Day is a Sunday:
// the Sunday's homily "read as 3 Lessons", with Saturday's responsories (p. 234).
const EPIPHANY_SATURDAY_LESSON_III: &str = "proper/epiphany-sunday-within-octave/lesson-xi";
const EPIPHANY_SATURDAY_CONTINUATION: &str = "proper/epiphany-sunday-within-octave/lesson-xii";
const EPIPHANY_SATURDAY_SLOTS: &[(&str, &str)] = &[
    ("lesson-i", "proper/epiphany-sunday-within-octave/lesson-ix"),
    ("lesson-ii", "proper/epiphany-sunday-within-octave/lesson-x"),
    ("lesson-iii", EPIPHANY_SATURDAY_LESSON_III),
    ("responsory-i", "proper/epiphany/responsory-i-saturday"),
    ("responsory-ii", "proper/epiphany/responsory-ii-saturday"),
    ("responsory-iii", "proper/epiphany/responsory-iii-saturday"),
];

/// The second half of a homily whose last two lessons are read as one.
fn lesson_continuation(key: &str) -> Option<&'static str> {
    match key {
        NATIVITY_WEEKDAY_LESSON_II => Some(NATIVITY_WEEKDAY_CONTINUATION),
        EPIPHANY_SATURDAY_LESSON_III => Some(EPIPHANY_SATURDAY_CONTINUATION),
        _ => None,
    }
}

/// The three lessons and responsories of a Sunday office kept on a weekday of its octave.
fn weekday_sunday_slots(day: &Day) -> &'static [(&'static str, &'static str)] {
    if crate::lectionary::is_weekday_nativity_sunday(day) {
        NATIVITY_WEEKDAY_SLOTS
    } else if crate::lectionary::is_saturday_epiphany_sunday(day) {
        EPIPHANY_SATURDAY_SLOTS
    } else {
        &[]
    }
}

/// A Matins lesson or responsory slot (`lesson-i`..`lesson-xii`, `responsory-i`..`responsory-xii`),
/// by tier: the feast's own Proper (its ProperID, Paschal and redirect forms), then the Common of
/// Saints (its Paschal form in Eastertide; "N." is the saint's name), then the season's weekday
/// appointment for a feria, Sunday or day within an octave (Lenten, Ember, Vigil and Octave
/// weekday Gospel homilies), which stands above the occurring Scripture the caller falls back to.
/// A tier holding `@omit` ends the search, so a lower tier never fills what a higher one omits.
/// Empty when no tier has the slot.
pub(crate) fn resolve_matins_slot(day: &Day, slot: &str, t: &OfficeTexts) -> (String, String) {
    if let Some(&(_, key)) = weekday_sunday_slots(day).iter().find(|&&(name, _)| name == slot) {
        let mut text = t.get(key).to_string();
        if let Some(rest) = lesson_continuation(key) {
            text.push_str("\n\n");
            text.push_str(t.get(rest));
        }
        return (text, key.to_string());
    }
    if crate::lectionary::sylvester_resumes_romans(day) && matches!(slot, "lesson-i" | "lesson-ii" | "responsory-i" | "responsory-ii") {
        let key = format!("proper/nativity-sunday-within-octave/{slot}");
        return (t.get(&key).to_string(), key);
    }
    // The occurring Scripture goes with its own responsories, with the Gloria
    // reserved for the fourth on a XII-lesson feast (Breviary pp. 104–105, 682).
    if matches!(slot, "responsory-i" | "responsory-ii" | "responsory-iii" | "responsory-iv")
        && let Some((week, _)) = crate::lectionary::advent_festal_feria(day)
    {
        let form = if matches!(slot, "responsory-iii" | "responsory-iv") { "-festal" } else { "" };
        let key = format!("proper/{week}/{slot}{form}-{}", day.civil_weekday_name());
        return (t.get(&key).to_string(), key);
    }
    // The Octave Day of All Saints takes the occurring feria's responsories, and the fourth the
    // Breviary names for a XII-lesson feast (pp. 554–556, XXX.3). Its third has no Gloria.
    if matches!(slot, "responsory-i" | "responsory-ii" | "responsory-iii" | "responsory-iv")
        && day.date.weekday() != Weekday::Sunday
        && day.celebration.as_deref().is_some_and(|c| c.id == "all-saints-octave-day")
    {
        let key = format!("proper/historia-november-1/{slot}-{}", day.civil_weekday_name());
        let text = t.get(&key);
        return if slot == "responsory-iv" {
            (closing_response(text, false), key)
        } else {
            (text.lines().take(3).collect::<Vec<_>>().join("\n"), key)
        };
    }
    if let Some(index) = ["responsory-i", "responsory-ii", "responsory-iii"].iter().position(|&s| s == slot)
        && let Some(prefix) = octave_week_responsories(day)
    {
        let number = 4 * weekday_versicle_turn(day.date.weekday()) + index + 1;
        let key = format!("{prefix}/responsory-{}", roman_lesson(number));
        let text = t.get(&key);
        return (if index == 2 { closing_response(text, false) } else { text.to_string() }, key);
    }
    // A borrowed third response now closes the nocturn (XXX.2).
    if slot == "responsory-iii" && day.celebration.as_deref().is_some_and(traits::is_simple_octave_day) {
        let (text, key) = resolve_ordinary_slot(day, slot, t);
        return (closing_response(&text, false), key);
    }
    // The octave's three responsories run by weekday pair, ahead of the
    // parent feast's twelve (St. Benedict Breviary pp. 228–229).
    if slot.starts_with("responsory-")
        && day.celebration.as_deref().is_some_and(|c| traits::is_day_within_octave(c) && traits::octave_parent_id(c) == Some("epiphany"))
    {
        let key = format!("proper/epiphany/{slot}-{}", day.civil_weekday_name());
        return (t.get(&key).to_string(), key);
    }
    // The anticipated Saturday reads the Sunday's homily and its responsories
    // (p. 240, 2026 ordo Feb 7), not Saturday's Scripture or responsories.
    if day.season == Season::Epiphany
        && day.celebration.as_deref().is_some_and(traits::is_anticipated_sunday)
        && let Some((kind, number)) = slot.split_once('-')
        && let Some(mapped) = match number {
            "i" => Some("ix"),
            "ii" => Some("x"),
            "iii" => Some("xi"),
            _ => None,
        }
    {
        let target = format!("{kind}-{mapped}");
        if kind == "lesson" {
            return crate::proper::lookup_feast_proper_text(day, "matins", &target, t);
        }
        let key = format!("seasonal/epiphany/{target}");
        let text = t.get(&key);
        return (if slot == "responsory-iii" { closing_response(text, false) } else { text.to_string() }, key);
    }
    // Christmas Eve on Sunday (Breviary p. 148): Nocturns I–II take Advent IV's lessons and
    // responsories; Nocturn III reads the Vigil's three lessons/responsories as IX–XI.
    if day.celebration.as_deref().is_some_and(|c| c.id == "vigil-nativity") && day.date.weekday() == Weekday::Sunday {
        if matches!(slot, "lesson-i" | "lesson-ii" | "lesson-iii" | "lesson-iv") {
            return (String::new(), String::new());
        }
        let mapped = match slot {
            "lesson-v" | "lesson-vi" | "lesson-vii" | "lesson-viii" | "responsory-i" | "responsory-ii" | "responsory-iii"
            | "responsory-iv" | "responsory-v" | "responsory-vi" | "responsory-vii" | "responsory-viii" => {
                Some(format!("proper/advent-sunday-4/{slot}"))
            }
            "lesson-ix" => Some("proper/vigil-nativity/lesson-i".to_string()),
            "lesson-x" => Some("proper/vigil-nativity/lesson-ii".to_string()),
            "lesson-xi" => Some("proper/vigil-nativity/lesson-iii".to_string()),
            "responsory-ix" => Some("proper/vigil-nativity/responsory-i".to_string()),
            "responsory-x" => Some("proper/vigil-nativity/responsory-ii".to_string()),
            "responsory-xi" => Some("proper/vigil-nativity/responsory-iii".to_string()),
            _ => None,
        };
        if let Some(key) = mapped {
            let text = t.get(&key);
            if !text.is_empty() {
                return (text.to_string(), key);
            }
        }
    }
    // The Lenten feria's first homily lesson and responsory displace even the
    // feast's own xii (Breviary pp. 748, 755, 761, 773; Supplement 1 p. 87).
    if matches!(slot, "lesson-xii" | "responsory-xii")
        && let Some(feria) = lenten_feria(day)
    {
        let key = if slot == "responsory-xii" {
            lenten_final_response(day)
        } else if crate::proper::is_synthesized_feria(feria) {
            day.temporal_week_id.as_ref().map(|week| format!("proper/{week}/lesson-i-{}", day.civil_weekday_name()))
        } else {
            Some(format!("proper/{}/lesson-i", feria.id))
        };
        if let Some(key) = key {
            let text = t.get(&key);
            if !text.is_empty() {
                let body =
                    if slot == "responsory-xii" { closing_response(text, day.season == Season::Passiontide) } else { text.to_string() };
                return (body, key);
            }
        }
    }

    if short_sanctoral_office(day) {
        // The first two readings belong to the commemorated Vigil or post-Ascension
        // Friday when present. The Friday prints its own Matins appointments even
        // though other hours redirect to Sunday's proper (pp. 476–477).
        if matches!(slot, "lesson-i" | "lesson-ii" | "responsory-i" | "responsory-ii")
            && let Some(other) = commemorated_readings(day)
        {
            let key = format!("proper/{}/{slot}", other.id);
            let text = t.get(&key);
            if !text.is_empty() {
                return (text.to_string(), key);
            }
            if slot.starts_with("responsory-") {
                return resolve_feria_slot(day, slot, t);
            }
            let mut reading_day = day.clone();
            reading_day.celebration = Some(other.clone());
            return resolve_ordinary_slot(&reading_day, slot, t);
        }
        if slot == "lesson-iii" && day.celebration.as_deref().is_some_and(traits::is_saturday_bvm) {
            return crate::proper::lookup_feast_proper_text(day, "matins", &format!("lesson-iii-{:02}", day.date.month()), t);
        }
        // Some feasts are ranked lower in the ordo than in the Breviary. Their
        // twelve-lesson proper has Scripture in iii and a different set of RRs.
        // For Cecilia the 2025 ordo (p. 117) appoints v–vi as the short Vita.
        let long_proper = lookup_matins_proper_key(day, "lesson-iv", t).is_some();
        if long_proper && matches!(slot, "lesson-i" | "lesson-ii") {
            return resolve_feria_slot(day, slot, t);
        }
        if long_proper && slot == "lesson-iii" {
            return crate::proper::lookup_feast_proper_text(day, "matins", "lesson-single", t);
        }
        if matches!(slot, "responsory-i" | "responsory-ii" | "responsory-iii") {
            if !long_proper {
                let proper = crate::proper::lookup_feast_proper_text(day, "matins", slot, t);
                if !proper.0.is_empty() {
                    return proper;
                }
            }
            if slot != "responsory-iii" {
                return resolve_feria_slot(day, slot, t);
            }
            if let Some(key) = lesser_responsory(day) {
                return (text_of(t, key), key.into());
            }
        }
    }
    resolve_ordinary_slot(day, slot, t)
}

fn resolve_ordinary_slot(day: &Day, slot: &str, t: &OfficeTexts) -> (String, String) {
    // A vigil's own homily and responsories come before the month's (pp. 1034, 1039) and before
    // those of a Sunday whose office it shares at the other hours (Pentecost, p. 478).
    if (slot.starts_with("lesson-") || slot.starts_with("responsory-"))
        && let Some(c) = day.celebration.as_deref().filter(|c| traits::is_vigil(c))
    {
        let key = format!("proper/{}/{slot}", c.id);
        let text = t.get(&key);
        if !text.is_empty() {
            return (text.to_string(), key);
        }
    }
    // In August–November, per-annum Sundays and ordinary ferias take their Nocturn II
    // sermons and responsories from the governing historia week before the Sunday's
    // Nocturn III proper (or the Trinity/Kings seasonal default).
    if (crate::proper::is_per_annum_sunday(day.celebration.as_deref())
        || (is_temporal_or_octave_day(day) && day.within_octave_of.is_none()))
        && let Some(id) = crate::seasonal::historia_week_id(day.date)
    {
        let prefix = format!("proper/historia-{id}/");
        if day.date.weekday() != Weekday::Sunday {
            let key = format!("{prefix}{slot}-{}", day.civil_weekday_name());
            let text = t.get(&key);
            if !text.is_empty() {
                return (text.to_string(), key);
            }
        }
        let key = format!("{prefix}{slot}");
        let text = t.get(&key);
        if !text.is_empty() {
            return (text.to_string(), key);
        }
    }
    let found = crate::proper::lookup_feast_proper_text(day, "matins", slot, t);
    if !found.0.is_empty() {
        return found;
    }
    if let Some(c) = day.celebration.as_deref()
        && !crate::proper::is_synthesized_feria(c)
    {
        if c.is_vigil
            && matches!(
                c.vigil_of.as_deref(),
                Some(
                    "st-andrew"
                        | "st-matthias"
                        | "st-james-greater"
                        | "st-bartholomew"
                        | "st-matthew"
                        | "ss-simon-jude"
                        | "st-thomas-apostle"
                )
            )
            && matches!(slot, "lesson-i" | "lesson-ii" | "lesson-iii")
        {
            let key = format!("commons/vigil-apostles/{slot}");
            let text = t.get(&key);
            if !text.is_empty() {
                return (text.to_string(), key);
            }
        }
        let (text, key) = crate::proper::lookup_commons_text(matins_category(c), day.saints_season("matins"), "matins", slot, t);
        if !text.is_empty() {
            let name = crate::proper::feast_proper_name(c);
            return (crate::proper::substitute_proper_name(&text, &name), key);
        }
    }
    if let Some(week) = &day.temporal_week_id
        && day.date.weekday() != Weekday::Sunday
        && is_temporal_or_octave_day(day)
    {
        let key = format!("proper/{week}/{slot}-{}", day.civil_weekday_name());
        let text = t.get(&key);
        if !text.is_empty() {
            return (text.to_string(), key);
        }
    }
    if day.season == Season::Epiphany && matches!(slot, "lesson-v" | "lesson-vi" | "lesson-vii" | "lesson-viii") {
        let key = format!("proper/epiphany-sunday-6/{slot}");
        let text = t.get(&key);
        if !text.is_empty() {
            return (text.to_string(), key);
        }
    }
    if is_temporal_or_octave_day(day) && crate::proper::seasonal_appointment_applies(day, "matins", slot, t) {
        return crate::proper::lookup_seasonal_text(day, "matins", slot, t);
    }
    (String::new(), String::new())
}

fn lesser_double(c: &Feast) -> bool {
    c.rank == Rank::Double && !c.is_category(Category::Feria) && !traits::is_vigil(c)
}

fn short_sanctoral_office(day: &Day) -> bool {
    day.date.weekday() != Weekday::Sunday && day.celebration.as_deref().is_some_and(|c| lesser_double(c) || traits::is_saturday_bvm(c))
}

/// A commemorated common Vigil or Friday after the Ascension octave supplies Lessons
/// i and ii even in summer. Lesson iii remains the saint's (Breviary pp. 33, 1*).
fn commemorated_readings(day: &Day) -> Option<&FeastRef> {
    day.commemorations.iter().find(|c| {
        (traits::is_vigil(c) && !traits::is_privileged_vigil(c)) || c.commemoration_class == CommemorationClass::PostAscensionFeria
    })
}

/// When a long responsory moves to the end of a nocturn, supply the Gloria
/// and repeat, or in Passiontide the whole opening up to the verse (General
/// Rubrics XXX.2, Breviary p. 375). Already complete endings stay intact.
fn closing_response(text: &str, passiontide: bool) -> String {
    let mut lines = text.lines();
    let (Some(opening), Some(verse), Some(repeat), None) = (lines.next(), lines.next(), lines.next(), lines.next()) else {
        return text.to_string();
    };
    if !opening.starts_with("R. ") || !verse.starts_with("V. ") || !repeat.starts_with("R. ") {
        return text.to_string();
    }
    if passiontide {
        format!("{text}\n{opening}")
    } else {
        format!("{text}\nV. Glory be to the Father, and to the Son, and to the Holy Ghost.\n{repeat}")
    }
}

/// On a feast with a second homily, the weekday rubric specifies the response
/// after XII. The default is Sunday I (XXX.7). Some days explicitly appoint
/// the feria's I, including Monday's borrowed Sunday IV or VIII.
fn lenten_final_response(day: &Day) -> Option<String> {
    use Weekday::*;
    let week = day.temporal_week_id.as_deref()?;
    let which = match (week, day.date.weekday()) {
        // Breviary pp. 317, 327, 331, 342, 348, 355–356, 367–369, 381–382.
        (_, Monday)
        | ("quinquagesima" | "lent-sunday-1", Thursday)
        | ("lent-sunday-2", Saturday)
        | ("lent-sunday-3" | "laetare-sunday" | "passion-sunday", Tuesday) => {
            return Some(format!("proper/{week}/responsory-i-{}", day.civil_weekday_name()));
        }
        // Sunday I is expressly excluded during Passion week (pp. 374, 384–386).
        ("passion-sunday", _) => "ii",
        _ => "i",
    };
    Some(format!("proper/{week}/responsory-{which}"))
}

/// Privileged Lenten ferias and Ember days can be actual calendar candidates, not
/// just the synthetic commemoration added after occurrence.
fn lenten_feria(day: &Day) -> Option<&FeastRef> {
    if !matches!(day.season, Season::Lent | Season::Passiontide) || day.date.weekday() == Weekday::Sunday {
        return None;
    }
    day.feria_commemoration.iter().chain(&day.commemorations).find(|f| f.is_category(Category::Feria) && !traits::is_vigil(f))
}

/// The single responsories of the Lesser Doubles (Breviary pp. 127*–132*).
/// The numbered Common responsories belong to twelve-lesson offices.
fn lesser_responsory(day: &Day) -> Option<&'static str> {
    match saint_common_category(day)? {
        Category::Martyr | Category::BishopMartyr | Category::Martyrs if day.is_paschaltide("matins") => {
            Some("ordinary/matins/lesser-martyrs-paschal")
        }
        Category::Martyr | Category::BishopMartyr => Some("ordinary/matins/lesser-martyr"),
        Category::Martyrs => Some("ordinary/matins/lesser-martyrs"),
        Category::Confessor | Category::ConfessorBishop if day.is_paschaltide("matins") => Some("ordinary/matins/lesser-confessor-paschal"),
        Category::Confessor | Category::ConfessorBishop => Some("ordinary/matins/lesser-confessor"),
        Category::ConfessorDoctor if day.is_paschaltide("matins") => Some("ordinary/matins/lesser-doctor-paschal"),
        Category::ConfessorDoctor => Some("ordinary/matins/lesser-doctor"),
        Category::VirginMartyr => Some("ordinary/matins/lesser-virgin-martyr"),
        Category::Virgin | Category::HolyWoman => Some("ordinary/matins/lesser-virgin"),
        Category::Lord
        | Category::BlessedVirgin
        | Category::Angel
        | Category::Apostle
        | Category::Evangelist
        | Category::Dedication
        | Category::Feria
        | Category::Sunday => None,
    }
}

fn resolve_feria_slot(day: &Day, slot: &str, t: &OfficeTexts) -> (String, String) {
    let mut feria = day.clone();
    feria.celebration = None;
    feria.within_octave_of = None;
    resolve_ordinary_slot(&feria, slot, t)
}

/// Each lesson with the blessing before it, "But thou, O Lord" after it, and its responsory
/// (St. Benedict Breviary pp. 9, 14–15, 22). Where the day's lesson is not in the corpus, a
/// rubric stands in its place and in its responsory's, so each blessing still sits before its own
/// lesson. When none of the lessons is in the corpus, the preview's note heads the first
/// lesson's place.
fn append_lessons_or_blessings(
    elems: &mut Vec<OfficeElement>,
    day: &Day,
    numbers: &[usize],
    blessings: &[&str],
    scripture: Option<(&str, bool)>,
    missing_note: &str,
    t: &OfficeTexts,
) {
    let mut found_any = false;
    let mut first_placeholder = None;
    // When a summer feria resumes the beginning of a book, keep the first
    // three Sunday responsories (XXIX.2, XXX.6). The third now closes the
    // nocturn and takes the Gloria (XXX.2). Placement itself is still #1038.
    let resumed_easter_week =
        day.temporal_week_id.as_deref().filter(|_| day.season == Season::Easter && scripture.is_some_and(|(_, resumed)| resumed));
    for (&num, &blessing_ref) in numbers.iter().zip(blessings.iter()) {
        let roman = roman_lesson(num);
        let lesson_slot = format!("lesson-{roman}");
        // A missing Vita or monthly Marian lesson cannot be filled with Scripture iii.
        let feast_lesson = num == 3 && short_sanctoral_office(day);
        let scripture_hit = scripture.filter(|_| !feast_lesson).and_then(|(prefix, prefer)| {
            let key = format!("{prefix}-{roman}");
            let text = t.get(&key);
            (!text.is_empty() && !corpus::is_omitted(text)).then(|| (text.to_string(), key, prefer))
        });
        let (lesson_text, lesson_src) = match (scripture_hit, resolve_matins_slot(day, &lesson_slot, t)) {
            (Some((text, key, true)), _) => (text, key),
            (Some((text, key, false)), (ref p, _)) if p.is_empty() || corpus::is_omitted(p) => (text, key),
            (_, proper) => proper,
        };
        let has_lesson = !lesson_text.is_empty() && !corpus::is_omitted(&lesson_text);
        elems.push(ask_blessing_element(t));
        elems.push(plain_element(ElementType::Blessing, blessing_ref, t));
        let numeral = roman.to_uppercase();
        if has_lesson {
            found_any = true;
            // Breviary p. 100. A Gospel citation opens a homily, even in a
            // three-lesson office or when Christmas has four distinct homilies.
            if let Some(gospel) = crate::lectionary::GospelCitation::of_text(&lesson_text) {
                let mut announcement = OfficeElement::new(
                    ElementType::Prayer,
                    format!("The Lesson from the Holy Gospel according to {}.", breviary_name(gospel.evangelist)),
                );
                announcement.slot_ref = "homily-announcement".into();
                elems.push(announcement);
            }
            elems.push(lesson_element_numbered(&lesson_text, &lesson_src, roman));
        } else {
            first_placeholder.get_or_insert(elems.len());
            elems.push(numbered_rubric(LESSON_PLACEHOLDER, &numeral, t));
        }
        elems.push(plain_element(ElementType::Versicle, TU_AUTEM, t));
        let resp_slot = format!("responsory-{roman}");
        let (resp_text, resp_src) = if let Some(week) = resumed_easter_week {
            let suffix = if num == 3 { "-resumed" } else { "" };
            let key = format!("proper/{week}/{resp_slot}{suffix}");
            (text_of(t, &key), key)
        } else {
            resolve_matins_slot(day, &resp_slot, t)
        };
        // Passion Sunday, p. 375. Each nocturn of a Sunday or feria ends
        // with the opening response again. Feasts retain their own IV and VIII.
        let resp_text = if day.season == Season::Passiontide && is_temporal_or_octave_day(day) && numbers.last() == Some(&num) {
            closing_response(&resp_text, true)
        } else {
            resp_text
        };
        push_responsory_or_placeholder(elems, resp_text, resp_src, resp_slot, &numeral, t);
    }
    if !found_any && let Some(i) = first_placeholder {
        elems[i].text = format!("{missing_note} {}", elems[i].text);
    }
}

fn push_responsory_or_placeholder(elems: &mut Vec<OfficeElement>, text: String, src: String, slot: String, numeral: &str, t: &OfficeTexts) {
    if !text.is_empty() && !corpus::is_omitted(&text) {
        let mut r = OfficeElement::new(ElementType::Responsory, text);
        r.slot_ref = slot;
        r.source_ref = src.clone();
        r.source_refs = vec![src];
        elems.push(r);
    } else {
        elems.push(numbered_rubric(RESPONSORY_PLACEHOLDER, numeral, t));
    }
}

/// A placeholder rubric naming its lesson or responsory: the text's "N" becomes the numeral.
fn numbered_rubric(reference: &str, numeral: &str, t: &OfficeTexts) -> OfficeElement {
    let mut e = plain_element(ElementType::Rubric, reference, t);
    e.text = e.text.replacen(" N", &format!(" {numeral}"), 1);
    e
}

/// Print the Breviary's "S." as in the attributions, leaving the lectionary's names intact.
fn breviary_name(evangelist: &str) -> String {
    evangelist.replacen("St. ", "S. ", 1)
}

fn lesson_element_numbered(text: &str, reference: &str, roman: &str) -> OfficeElement {
    let (cite, mut body) = extract_chapter_ref(text);
    // The KJV marks the divine name with capitals. Keep the KJV source intact and
    // use the Breviary’s casing in the Scripture lessons (e.g. Advent I, pp. 97–98).
    if reference.starts_with("scripture/") && body.contains("LORD") {
        body = body.replace("LORD", "Lord");
    }
    let mut e = OfficeElement::new(ElementType::Lesson, body);
    e.label = format!("Lesson {}", roman.to_uppercase());
    e.incipit = cite;
    e.slot_ref = format!("lesson-{roman}");
    e.source_ref = reference.to_string();
    e.source_refs = vec![reference.to_string()];
    if let Some(rest) = lesson_continuation(reference) {
        e.source_refs.push(rest.to_string());
    }
    e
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
    if kind == ElementType::Rubric {
        e.rubric_spans = crate::rubric::build_rubric_spans(reference, &e.text);
    }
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

fn weekday_invitatory_ref(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Sunday => "ordinary/matins/invitatory-sunday",
        Weekday::Monday => "ordinary/matins/invitatory-monday",
        Weekday::Tuesday => "ordinary/matins/invitatory-tuesday",
        Weekday::Wednesday => "ordinary/matins/invitatory-wednesday",
        Weekday::Thursday => "ordinary/matins/invitatory-thursday",
        Weekday::Friday => "ordinary/matins/invitatory-friday",
        Weekday::Saturday => "ordinary/matins/invitatory-saturday",
    }
}

#[derive(Clone, Copy)]
struct CommonNocturnPsalmody {
    n1_psalms: [&'static str; 6],
    n1_ants: &'static [(&'static str, usize)],
    n1_versicle: &'static str,
    n2_psalms: [&'static str; 6],
    n2_ants: &'static [(&'static str, usize)],
    n2_versicle: &'static str,
    n3_canticles: [&'static str; 3],
    n3_ant: &'static str,
    n3_versicle: &'static str,
    keep_paschal_ants: bool,
}

macro_rules! ants_n1 {
    ($slug:literal) => {
        &[
            (concat!("ordinary/matins/", $slug, "-ant-1"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-2"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-3"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-4"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-5"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-6"), 1),
        ]
    };
}

macro_rules! ants_n2 {
    ($slug:literal) => {
        &[
            (concat!("ordinary/matins/", $slug, "-ant-7"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-8"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-9"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-10"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-11"), 1),
            (concat!("ordinary/matins/", $slug, "-ant-12"), 1),
        ]
    };
}

macro_rules! feast_versicles {
    ($id:literal) => {
        [
            concat!("proper/", $id, "/nocturn-1-versicle"),
            concat!("proper/", $id, "/nocturn-2-versicle"),
            concat!("proper/", $id, "/nocturn-3-versicle"),
        ]
    };
}

macro_rules! standard_psalmody {
    ($slug:literal, $n1:expr, $n2:expr, $cants:expr) => {
        CommonNocturnPsalmody {
            n1_psalms: $n1,
            n1_ants: ants_n1!($slug),
            n1_versicle: concat!("ordinary/matins/", $slug, "-versicle-1"),
            n2_psalms: $n2,
            n2_ants: ants_n2!($slug),
            n2_versicle: concat!("ordinary/matins/", $slug, "-versicle-2"),
            n3_canticles: $cants,
            n3_ant: concat!("ordinary/matins/", $slug, "-ant-13"),
            n3_versicle: concat!("ordinary/matins/", $slug, "-versicle-3"),
            keep_paschal_ants: false,
        }
    };
}

const HOLY_WOMAN_N1_ANTS: &[(&str, usize)] = &[
    ("ordinary/matins/common-virgin-ant-1", 1),
    ("ordinary/matins/common-holy-women-ant-2", 1),
    ("ordinary/matins/common-virgin-ant-3", 1),
    ("ordinary/matins/common-virgin-ant-4", 1),
    ("ordinary/matins/common-virgin-ant-5", 1),
    ("ordinary/matins/common-virgin-ant-6", 1),
];

/// The Matins of the days within an octave, and of the ferias that borrow its form: the weekday
/// psalms under one antiphon per Nocturn. The antiphons go by the number of the day whose office
/// is of the octave, the versicles by the weekday.
struct OctaveWeekPsalmody {
    n1_ants: &'static [&'static str],
    n2_ants: &'static [&'static str],
    versicles: [&'static str; 3],
    /// The day and weekday turn whose versicle would repeat the preceding antiphon, and so takes
    /// the next turn's.
    next_versicle: &'static [(usize, usize)],
    chapter: &'static str,
    chapter_versicle: &'static str,
    /// The day whose chapter versicle would repeat the preceding antiphon, with the one it takes.
    other_chapter_versicle: Option<(usize, &'static str)>,
}

impl OctaveWeekPsalmody {
    fn n1_ant(&self, day: &Day) -> &'static str {
        self.n1_ants[(octave_office(day) - 1) % self.n1_ants.len()]
    }

    fn n2_ant(&self, day: &Day) -> &'static str {
        self.n2_ants[(octave_office(day) - 1) % self.n2_ants.len()]
    }

    fn versicle(&self, day: &Day) -> &'static str {
        let turn = weekday_versicle_turn(day.date.weekday());
        let repeats = self.next_versicle.contains(&(octave_office(day), turn));
        self.versicles[if repeats { (turn + 1) % 3 } else { turn }]
    }

    fn chapter_versicle(&self, day: &Day) -> &'static str {
        match self.other_chapter_versicle {
            Some((n, versicle)) if n == octave_office(day) => versicle,
            _ => self.chapter_versicle,
        }
    }
}

fn octave_office(day: &Day) -> usize {
    day.octave_office.unwrap_or(1)
}

// Wednesday through Saturday in Easter and Whitsun weeks. The chapter and its versicle stay
// Wednesday's. St. Benedict Breviary pp. 418–424, 498–505.
const EASTER_WEEK_PSALMODY: OctaveWeekPsalmody = OctaveWeekPsalmody {
    n1_ants: &["ordinary/matins/easter-week-ant-1"],
    n2_ants: &["ordinary/matins/easter-week-ant-2"],
    versicles: VERSICLES_PASCHAL,
    next_versicle: &[],
    chapter: "ordinary/matins/nocturn-2-chapter-easter-week",
    chapter_versicle: "ordinary/matins/nocturn-2-chapter-versicle-easter-week",
    other_chapter_versicle: None,
};

const WHITSUN_WEEK_PSALMODY: OctaveWeekPsalmody = OctaveWeekPsalmody {
    n1_ants: &["ordinary/matins/pentecost-ant-1"],
    n2_ants: &["ordinary/matins/pentecost-week-ant-2"],
    versicles: ["ordinary/matins/pentecost-versicle-1", "ordinary/matins/pentecost-versicle-2", "ordinary/matins/pentecost-versicle-3"],
    next_versicle: &[],
    chapter: "ordinary/matins/nocturn-2-chapter-pentecost-week",
    chapter_versicle: "ordinary/matins/nocturn-2-chapter-versicle-pentecost-week",
    other_chapter_versicle: None,
};

// pp. 182–183 (December 29, the Sunday's office) and 191–192 (December 30 and 31): the same
// antiphons and first versicle every day.
const NATIVITY_WEEK_PSALMODY: OctaveWeekPsalmody = OctaveWeekPsalmody {
    n1_ants: &["ordinary/matins/christmas-ant-10"],
    n2_ants: &["proper/christmas/octave-nocturn-2-antiphon"],
    versicles: ["ordinary/matins/christmas-versicle-1", "ordinary/matins/christmas-versicle-1", "ordinary/matins/christmas-versicle-1"],
    next_versicle: &[],
    chapter: "proper/christmas/nocturn-2-chapter",
    chapter_versicle: "proper/christmas/nocturn-2-chapter-versicle",
    other_chapter_versicle: None,
};

const NATIVITY_SUNDAY_WEEKDAY_PSALMODY: OctaveWeekPsalmody =
    OctaveWeekPsalmody { chapter: "proper/nativity-sunday-within-octave/nocturn-2-chapter", ..NATIVITY_WEEK_PSALMODY };

// p. 234.
const EPIPHANY_SUNDAY_SATURDAY_PSALMODY: OctaveWeekPsalmody = OctaveWeekPsalmody {
    n1_ants: &["ordinary/matins/christmas-ant-11"],
    n2_ants: &["ordinary/matins/epiphany-ant-12"],
    versicles: ["ordinary/matins/epiphany-versicle-3", "ordinary/matins/epiphany-versicle-3", "ordinary/matins/epiphany-versicle-3"],
    next_versicle: &[],
    chapter: "proper/epiphany-sunday-within-octave/chapter-sext",
    chapter_versicle: "proper/epiphany-sunday-within-octave/versicle-lauds",
    other_chapter_versicle: None,
};

const ASCENSION_WEEK_PSALMODY: OctaveWeekPsalmody = OctaveWeekPsalmody {
    n1_ants: &[
        "ordinary/matins/ascension-ant-1",
        "ordinary/matins/ascension-ant-3",
        "ordinary/matins/ascension-ant-5",
        "ordinary/matins/ascension-ant-7",
        "ordinary/matins/ascension-ant-9",
    ],
    n2_ants: &[
        "ordinary/matins/ascension-ant-2",
        "ordinary/matins/ascension-ant-4",
        "ordinary/matins/ascension-ant-6",
        "ordinary/matins/ascension-ant-8",
        "ordinary/matins/ascension-ant-10",
    ],
    versicles: VERSICLES_ASCENSION,
    next_versicle: &[],
    chapter: "proper/ascension/nocturn-2-chapter",
    chapter_versicle: "proper/ascension/nocturn-2-chapter-versicle",
    other_chapter_versicle: Some((2, "ordinary/matins/nocturn-2-versicle-ascension")),
};

/// The days within an octave, by the octave's feast.
const OCTAVE_WEEKS: &[(&str, OctaveWeekPsalmody)] = &[
    ("easter-sunday", EASTER_WEEK_PSALMODY),
    ("pentecost", WHITSUN_WEEK_PSALMODY),
    ("christmas", NATIVITY_WEEK_PSALMODY),
    // pp. 227–229.
    (
        "epiphany",
        OctaveWeekPsalmody {
            n1_ants: &[
                "ordinary/matins/epiphany-ant-1",
                "ordinary/matins/epiphany-ant-3",
                "ordinary/matins/epiphany-ant-5",
                "ordinary/matins/epiphany-ant-7",
                "ordinary/matins/epiphany-ant-9",
            ],
            n2_ants: &[
                "ordinary/matins/epiphany-ant-2",
                "ordinary/matins/christmas-ant-5",
                "ordinary/matins/epiphany-ant-6",
                "ordinary/matins/epiphany-ant-8",
                "ordinary/matins/epiphany-ant-10",
            ],
            versicles: [
                "ordinary/matins/epiphany-versicle-1",
                "ordinary/matins/epiphany-versicle-2",
                "ordinary/matins/epiphany-versicle-3",
            ],
            next_versicle: &[(3, 0), (5, 2)],
            chapter: "ordinary/matins/nocturn-2-chapter-epiphany",
            chapter_versicle: "ordinary/matins/nocturn-2-chapter-versicle-epiphany",
            other_chapter_versicle: None,
        },
    ),
    ("ascension", ASCENSION_WEEK_PSALMODY), // pp. 464–465
    // pp. 531–532.
    (
        "corpus-christi",
        OctaveWeekPsalmody {
            n1_ants: &[
                "ordinary/matins/corpus-christi-ant-1",
                "ordinary/matins/corpus-christi-ant-3",
                "ordinary/matins/corpus-christi-ant-5",
                "ordinary/matins/corpus-christi-ant-7",
                "ordinary/matins/corpus-christi-ant-9",
            ],
            n2_ants: &[
                "ordinary/matins/corpus-christi-ant-2",
                "ordinary/matins/corpus-christi-ant-4",
                "ordinary/matins/corpus-christi-ant-6",
                "ordinary/matins/corpus-christi-ant-8",
                "proper/corpus-christi/octave-nocturn-2-antiphon-5",
            ],
            versicles: [
                "ordinary/matins/corpus-christi-versicle-1",
                "ordinary/matins/corpus-christi-versicle-2",
                "ordinary/matins/corpus-christi-versicle-3",
            ],
            next_versicle: &[],
            chapter: "proper/corpus-christi/nocturn-2-chapter",
            chapter_versicle: "proper/corpus-christi/nocturn-2-chapter-versicle",
            other_chapter_versicle: None,
        },
    ),
    // pp. 854–855.
    (
        "nativity-john-baptist",
        OctaveWeekPsalmody {
            n1_ants: &[
                "proper/nativity-john-baptist/matins-antiphon-1",
                "proper/nativity-john-baptist/matins-antiphon-3",
                "proper/nativity-john-baptist/matins-antiphon-5",
            ],
            n2_ants: &[
                "proper/nativity-john-baptist/matins-antiphon-2",
                "proper/nativity-john-baptist/matins-antiphon-4",
                "proper/nativity-john-baptist/matins-antiphon-6",
            ],
            versicles: feast_versicles!("nativity-john-baptist"),
            next_versicle: &[],
            chapter: "proper/nativity-john-baptist/nocturn-2-chapter",
            chapter_versicle: "proper/nativity-john-baptist/nocturn-2-chapter-versicle",
            other_chapter_versicle: None,
        },
    ),
    // pp. 886–887.
    (
        "ss-peter-paul",
        OctaveWeekPsalmody {
            n1_ants: &["ordinary/matins/common-apostles-ant-1", "ordinary/matins/common-apostles-ant-3"],
            n2_ants: &["ordinary/matins/common-apostles-ant-2", "proper/ss-peter-paul/octave-nocturn-2-antiphon-2"],
            versicles: [
                "ordinary/matins/common-apostles-versicle-1",
                "ordinary/matins/common-apostles-versicle-2",
                "ordinary/matins/common-apostles-versicle-3",
            ],
            next_versicle: &[(1, 0), (2, 1)],
            chapter: "proper/ss-peter-paul/nocturn-2-chapter",
            chapter_versicle: "proper/ss-peter-paul/nocturn-2-chapter-versicle",
            other_chapter_versicle: None,
        },
    ),
    // pp. 947–949.
    (
        "assumption-bvm",
        OctaveWeekPsalmody {
            n1_ants: &[
                "proper/assumption-bvm/matins-antiphon-1",
                "ordinary/matins/common-bvm-ant-1",
                "ordinary/matins/common-bvm-ant-5",
                "ordinary/matins/common-bvm-ant-7",
                "ordinary/matins/common-bvm-ant-9",
            ],
            n2_ants: &[
                "proper/assumption-bvm/matins-antiphon-2",
                "ordinary/matins/common-bvm-ant-4",
                "ordinary/matins/common-bvm-ant-6",
                "ordinary/matins/common-bvm-ant-8",
                "ordinary/matins/common-bvm-ant-10",
            ],
            versicles: feast_versicles!("assumption-bvm"),
            next_versicle: &[(1, 0)],
            chapter: "proper/assumption-bvm/nocturn-2-chapter",
            chapter_versicle: "proper/assumption-bvm/nocturn-2-chapter-versicle",
            other_chapter_versicle: None,
        },
    ),
    // pp. 1047–1048.
    (
        "all-saints",
        OctaveWeekPsalmody {
            n1_ants: &[
                "proper/all-saints/matins-antiphon-1",
                "proper/all-saints/matins-antiphon-3",
                "proper/all-saints/matins-antiphon-5",
                "proper/all-saints/matins-antiphon-7",
                "proper/all-saints/octave-nocturn-1-antiphon-5",
                "proper/all-saints/matins-antiphon-11",
            ],
            n2_ants: &[
                "proper/all-saints/matins-antiphon-2",
                "proper/all-saints/matins-antiphon-4",
                "proper/all-saints/matins-antiphon-6",
                "proper/all-saints/matins-antiphon-8",
                "proper/all-saints/matins-antiphon-10",
                "proper/all-saints/matins-antiphon-12",
            ],
            versicles: feast_versicles!("all-saints"),
            next_versicle: &[],
            chapter: "proper/all-saints/nocturn-2-chapter",
            chapter_versicle: "proper/all-saints/nocturn-2-chapter-versicle",
            other_chapter_versicle: None,
        },
    ),
];

/// Two ferias after the Ascension's octave keep its form under their own antiphons.
const POST_ASCENSION_FERIAS: &[(&str, OctaveWeekPsalmody)] = &[
    // pp. 476–477.
    (
        "friday-after-ascension-octave",
        OctaveWeekPsalmody {
            chapter: "proper/friday-after-ascension-octave/nocturn-2-chapter",
            other_chapter_versicle: None,
            ..ASCENSION_WEEK_PSALMODY
        },
    ),
    // pp. 478–479.
    (
        "vigil-pentecost",
        OctaveWeekPsalmody {
            n1_ants: &["ordinary/matins/ascension-ant-3"],
            n2_ants: &["ordinary/matins/ascension-ant-4"],
            chapter: "proper/friday-after-ascension-octave/nocturn-2-chapter",
            chapter_versicle: "ordinary/matins/nocturn-2-versicle-ascension",
            other_chapter_versicle: None,
            ..ASCENSION_WEEK_PSALMODY
        },
    ),
];

/// The octaves whose weekdays take three of a feast's twelve responsories, those of the nocturn
/// that the weekday's versicle comes from. The Conception's follow the General Rubrics (XXX.2, 4);
/// the rest are printed (St. Benedict Breviary pp. 854, 886, 948, 1047). Ss Peter and Paul take
/// the Common of Apostles.
const OCTAVE_WEEK_RESPONSORIES: &[(&str, &str)] = &[
    ("conception-bvm", "proper/conception-bvm"),
    ("nativity-john-baptist", "proper/nativity-john-baptist"),
    ("ss-peter-paul", "commons/apostle"),
    ("assumption-bvm", "proper/assumption-bvm"),
    ("all-saints", "proper/all-saints"),
];

/// Only the actual three-lesson octave offices use this turn. A transferred
/// feast, Sunday or Ember day may fall on the same date. The numbered
/// celebration, unlike its rotating proper set, keeps the Supplemental date.
fn is_conception_weekday(day: &Day) -> bool {
    day.celebration.as_deref().is_some_and(|c| traits::is_day_within_octave(c) && traits::octave_parent_id(c) == Some("conception-bvm"))
}

fn octave_week_responsories(day: &Day) -> Option<&'static str> {
    let c = day.celebration.as_deref().filter(|c| traits::is_day_within_octave(c))?;
    let parent = traits::octave_parent_id(c)?;
    OCTAVE_WEEK_RESPONSORIES.iter().find(|(id, _)| *id == parent).map(|&(_, prefix)| prefix)
}

fn octave_week_psalmody(day: &Day) -> Option<&'static OctaveWeekPsalmody> {
    let c = day.celebration.as_deref()?;
    if crate::lectionary::is_weekday_nativity_sunday(day) {
        return Some(&NATIVITY_SUNDAY_WEEKDAY_PSALMODY);
    }
    if crate::lectionary::is_saturday_epiphany_sunday(day) {
        return Some(&EPIPHANY_SUNDAY_SATURDAY_PSALMODY);
    }
    let find = |table: &'static [(&str, OctaveWeekPsalmody)], id: &str| table.iter().find(|(k, _)| *k == id).map(|(_, p)| p);
    if day.date.weekday() == Weekday::Sunday {
        return None;
    }
    if let Some(p) = find(POST_ASCENSION_FERIAS, &c.id) {
        return Some(p);
    }
    if !traits::is_day_within_octave(c)
        || (c.octave_class == OctaveClass::PrivilegedFirst && !is_later_day_of_easter_or_pentecost_octave(day, c))
    {
        return None;
    }
    find(OCTAVE_WEEKS, traits::octave_parent_id(c)?)
}

/// The season the versicles and chapter of the Psalter follow. Lent's begin on its first Sunday:
/// Ash Wednesday and the three days after keep those through the year (St. Benedict Breviary
/// pp. 39, 315).
fn psalter_season(day: &Day) -> Season {
    if day.season == Season::Lent && day.temporal_week_id.as_deref() == Some("quinquagesima") { Season::Septuagesima } else { day.season }
}

const NATIVITY_CANTICLES: [&str; 3] = ["canticles/isaiah-9", "canticles/isaiah-26", "canticles/isaiah-66"];
const VIRGIN_N2_PSALMS: [&str; 6] = ["psalms/085", "psalms/087", "psalms/096", "psalms/097", "psalms/098", "psalms/099"];
const ANGELS_N1_PSALMS: [&str; 6] = ["psalms/008", "psalms/011", "psalms/015", "psalms/019", "psalms/024", "psalms/034"];
const ANGELS_N2_PSALMS: [&str; 6] = ["psalms/090", "psalms/096", "psalms/097", "psalms/098", "psalms/099", "psalms/103"];
const PSALTER_CANTICLES: [&str; 3] = ["canticles/isaiah-33a", "canticles/isaiah-33b", "canticles/sirach-36b"];
const HABAKKUK_CANTICLES: [&str; 3] = ["canticles/habakkuk-3a", "canticles/habakkuk-3b", "canticles/habakkuk-3c"];
const MARTYR_CANTICLES: [&str; 3] = ["canticles/sirach-14", "canticles/jeremiah-17", "canticles/sirach-31"];
const MARTYR_N1_PSALMS: [&str; 6] = ["psalms/001", "psalms/002", "psalms/004", "psalms/005", "psalms/008", "psalms/011"];

const NATIVITY_PSALMODY: CommonNocturnPsalmody = standard_psalmody!(
    "christmas",
    ["psalms/002", "psalms/019", "psalms/024", "psalms/045", "psalms/048", "psalms/072"],
    ["psalms/085", "psalms/089", "psalms/096", "psalms/097", "psalms/098", "psalms/099"],
    NATIVITY_CANTICLES
);

const VIRGIN_PSALMODY: CommonNocturnPsalmody = CommonNocturnPsalmody {
    n1_psalms: ["psalms/008", "psalms/019", "psalms/024", "psalms/045", "psalms/046", "psalms/048"],
    n1_ants: ants_n1!("common-virgin"),
    n1_versicle: "ordinary/matins/common-bvm-versicle-1",
    n2_psalms: VIRGIN_N2_PSALMS,
    n2_ants: ants_n2!("common-virgin"),
    n2_versicle: "ordinary/matins/common-bvm-versicle-2",
    n3_canticles: ["canticles/sirach-39", "canticles/isaiah-61b", "canticles/isaiah-62"],
    n3_ant: "ordinary/matins/common-virgin-ant-13",
    n3_versicle: "ordinary/matins/common-bvm-versicle-3",
    keep_paschal_ants: false,
};

const FESTAL_PSALMODY: &[(&[&str], CommonNocturnPsalmody)] = &[
    (&["christmas"], NATIVITY_PSALMODY),
    // pp. 195–198: the Nativity with proper antiphons, the Virgin's second set of psalms,
    // and a proper third versicle. The Holy Name exchanges Psalms 48 and 87 (pp. 201, 203).
    (&["circumcision"], CommonNocturnPsalmody { n2_psalms: VIRGIN_N2_PSALMS, ..NATIVITY_PSALMODY }),
    (
        &["holy-name-jesus"],
        standard_psalmody!(
            "holy-name",
            ["psalms/008", "psalms/019", "psalms/024", "psalms/045", "psalms/046", "psalms/087"],
            ["psalms/085", "psalms/048", "psalms/096", "psalms/097", "psalms/098", "psalms/099"],
            NATIVITY_CANTICLES
        ),
    ),
    // pp. 702–705: One Martyr's first set, her own second set, the Virgin's versicles and canticles.
    (
        &["st-agnes-rome"],
        CommonNocturnPsalmody {
            n1_psalms: MARTYR_N1_PSALMS,
            n2_psalms: ["psalms/015", "psalms/045", "psalms/046", "psalms/048", "psalms/085", "psalms/087"],
            ..VIRGIN_PSALMODY
        },
    ),
    (
        &["epiphany", "epiphany-octave-day", "epiphany-sunday-1"], // p. 235
        CommonNocturnPsalmody {
            n1_psalms: ["psalms/029", "psalms/046", "psalms/047", "psalms/048", "psalms/066", "psalms/072"],
            n1_ants: &[
                ("ordinary/matins/epiphany-ant-1", 1),
                ("ordinary/matins/epiphany-ant-2", 1),
                ("ordinary/matins/epiphany-ant-3", 1),
                ("ordinary/matins/christmas-ant-5", 1),
                ("ordinary/matins/epiphany-ant-5", 1),
                ("ordinary/matins/epiphany-ant-6", 1),
            ],
            n1_versicle: "ordinary/matins/epiphany-versicle-1",
            n2_psalms: ["psalms/086", "psalms/087", "psalms/096", "psalms/097", "psalms/098", "psalms/099"],
            n2_ants: &[
                ("ordinary/matins/epiphany-ant-7", 1),
                ("ordinary/matins/epiphany-ant-8", 1),
                ("ordinary/matins/epiphany-ant-9", 1),
                ("ordinary/matins/epiphany-ant-10", 1),
                ("ordinary/matins/christmas-ant-11", 1),
                ("ordinary/matins/epiphany-ant-12", 1),
            ],
            n2_versicle: "ordinary/matins/epiphany-versicle-2",
            n3_canticles: NATIVITY_CANTICLES,
            n3_ant: "ordinary/matins/epiphany-ant-13",
            n3_versicle: "ordinary/matins/epiphany-versicle-3",
            keep_paschal_ants: false,
        },
    ),
    (
        &["easter-sunday", "easter-monday", "easter-tuesday"], // pp. 410, 415
        CommonNocturnPsalmody {
            n1_psalms: ["psalms/001", "psalms/002", "psalms/008", "psalms/016", "psalms/024", "psalms/028"],
            n1_ants: &[("ordinary/matins/easter-ant-1", 6)],
            n1_versicle: "ordinary/matins/nocturn-1-versicle-paschal",
            n2_psalms: ["psalms/030", "psalms/064", "psalms/066", "psalms/076", "psalms/088", "psalms/108"],
            n2_ants: &[("ordinary/matins/easter-ant-2", 6)],
            n2_versicle: "ordinary/matins/nocturn-2-versicle-paschal",
            n3_canticles: ["canticles/isaiah-63", "canticles/hosea-6", "canticles/zephaniah-3"],
            n3_ant: "ordinary/matins/easter-ant-3",
            n3_versicle: "ordinary/matins/nocturn-3-versicle-paschal",
            keep_paschal_ants: true,
        },
    ),
    (
        &["finding-holy-cross"],
        // pp. 806–812: one proper antiphon over each Nocturn in Paschaltide.
        CommonNocturnPsalmody {
            n1_psalms: ["psalms/001", "psalms/002", "psalms/004", "psalms/005", "psalms/008", "psalms/015"],
            n1_ants: &[("ordinary/matins/finding-holy-cross-ant-1", 6)],
            n1_versicle: "ordinary/matins/finding-holy-cross-versicle-1",
            n2_psalms: ["psalms/023", "psalms/027", "psalms/076", "psalms/096", "psalms/097", "psalms/098"],
            n2_ants: &[("ordinary/matins/finding-holy-cross-ant-2", 6)],
            n2_versicle: "ordinary/matins/finding-holy-cross-versicle-2",
            n3_canticles: HABAKKUK_CANTICLES,
            n3_ant: "ordinary/matins/finding-holy-cross-ant-3",
            n3_versicle: "ordinary/matins/finding-holy-cross-versicle-3",
            keep_paschal_ants: true,
        },
    ),
    (
        &["ascension", "ascension-octave-day", "ascension-sunday-within-octave"],
        CommonNocturnPsalmody {
            n1_psalms: ["psalms/008", "psalms/011", "psalms/019", "psalms/021", "psalms/024", "psalms/030"],
            n1_ants: ants_n1!("ascension"),
            n1_versicle: "ordinary/matins/nocturn-1-versicle-ascension",
            n2_psalms: ["psalms/046", "psalms/047", "psalms/096", "psalms/097", "psalms/099", "psalms/103"],
            n2_ants: ants_n2!("ascension"),
            n2_versicle: "ordinary/matins/nocturn-2-versicle-ascension",
            n3_canticles: ["canticles/isaiah-63", "canticles/hosea-6", "canticles/zephaniah-3"],
            n3_ant: "ordinary/matins/ascension-ant-13",
            n3_versicle: "ordinary/matins/nocturn-3-versicle-ascension",
            keep_paschal_ants: true,
        },
    ),
    (
        &["pentecost", "pentecost-octave-day-2", "pentecost-octave-day-3"], // pp. 492, 495
        CommonNocturnPsalmody {
            n1_psalms: ["psalms/001", "psalms/008", "psalms/019", "psalms/024", "psalms/027", "psalms/029"],
            n1_ants: &[("ordinary/matins/pentecost-ant-1", 6)],
            n1_versicle: "ordinary/matins/pentecost-versicle-1",
            n2_psalms: ["psalms/033", "psalms/046", "psalms/047", "psalms/048", "psalms/096", "psalms/098"],
            n2_ants: &[("ordinary/matins/pentecost-ant-2", 6)],
            n2_versicle: "ordinary/matins/pentecost-versicle-2",
            n3_canticles: ["canticles/isaiah-63", "canticles/hosea-6", "canticles/zephaniah-3"],
            n3_ant: "ordinary/matins/pentecost-ant-3",
            n3_versicle: "ordinary/matins/pentecost-versicle-3",
            keep_paschal_ants: true,
        },
    ),
    (
        &["trinity-sunday"],
        standard_psalmody!(
            "trinity",
            ["psalms/008", "psalms/019", "psalms/024", "psalms/029", "psalms/033", "psalms/046"],
            ["psalms/047", "psalms/048", "psalms/072", "psalms/096", "psalms/097", "psalms/098"],
            PSALTER_CANTICLES
        ),
    ),
    (
        &["corpus-christi", "corpus-christi-octave-day"],
        standard_psalmody!(
            "corpus-christi",
            ["psalms/001", "psalms/004", "psalms/016", "psalms/020", "psalms/023", "psalms/042"],
            ["psalms/043", "psalms/081", "psalms/084", "psalms/085", "psalms/087", "psalms/099"],
            ["canticles/proverbs-9", "canticles/jeremiah-31", "canticles/wisdom-16"]
        ),
    ),
    // pp. 928–932, 973–976, 987–991, 996–999, 1020–1025.
    (
        &["transfiguration"],
        standard_psalmody!(
            "transfiguration",
            ["psalms/008", "psalms/029", "psalms/045", "psalms/046", "psalms/047", "psalms/048"],
            ["psalms/076", "psalms/084", "psalms/087", "psalms/089", "psalms/097", "psalms/104"],
            PSALTER_CANTICLES
        ),
    ),
    (
        &["exaltation-holy-cross"],
        standard_psalmody!(
            "exaltation-holy-cross",
            MARTYR_N1_PSALMS,
            ["psalms/021", "psalms/023", "psalms/096", "psalms/097", "psalms/098", "psalms/099"],
            HABAKKUK_CANTICLES
        ),
    ),
    (&["dedication-st-michael"], standard_psalmody!("st-michael", ANGELS_N1_PSALMS, ANGELS_N2_PSALMS, PSALTER_CANTICLES)),
    (&["guardian-angels"], standard_psalmody!("guardian-angels", ANGELS_N1_PSALMS, ANGELS_N2_PSALMS, PSALTER_CANTICLES)),
    (
        &["christ-the-king"],
        standard_psalmody!(
            "christ-the-king",
            ["psalms/002", "psalms/008", "psalms/024", "psalms/029", "psalms/045", "psalms/047"],
            ["psalms/048", "psalms/072", "psalms/096", "psalms/097", "psalms/098", "psalms/099"],
            ["canticles/1-chronicles-29", "canticles/hannah-a", "canticles/hannah-b"]
        ),
    ),
    // The rest say the psalms below under the antiphons and versicles in `OWN_NOCTURNS`.
    // p. 722: One Martyr's first set, her own second set, the Virgins' canticles.
    (
        &["st-agatha"],
        CommonNocturnPsalmody {
            n1_psalms: MARTYR_N1_PSALMS,
            n2_psalms: ["psalms/015", "psalms/016", "psalms/045", "psalms/085", "psalms/087", "psalms/096"],
            ..VIRGIN_PSALMODY
        },
    ),
    // p. 849: One Martyr's, "except that after Ant. 9, Ps. 34 is said in place of Ps. 24".
    (
        &["nativity-john-baptist", "nativity-john-baptist-octave-day"],
        standard_psalmody!(
            "common-martyr",
            MARTYR_N1_PSALMS,
            ["psalms/015", "psalms/021", "psalms/034", "psalms/064", "psalms/065", "psalms/092"],
            MARTYR_CANTICLES
        ),
    ),
    // pp. 936–937: One Martyr's with Psalm 17, and without Psalm 65.
    (
        &["st-lawrence"],
        standard_psalmody!(
            "common-martyr",
            MARTYR_N1_PSALMS,
            ["psalms/015", "psalms/017", "psalms/021", "psalms/024", "psalms/064", "psalms/092"],
            MARTYR_CANTICLES
        ),
    ),
    // pp. 775–785, 979–981: the Compassion's psalms, with the Psalter's first set of canticles.
    (
        &["seven-sorrows-bvm"],
        standard_psalmody!(
            "common-bvm",
            ["psalms/002", "psalms/015", "psalms/013", "psalms/041", "psalms/056", "psalms/057"],
            ["psalms/064", "psalms/070", "psalms/082", "psalms/088", "psalms/090", "psalms/109"],
            HABAKKUK_CANTICLES
        ),
    ),
    // pp. 763–767, 1028–1032.
    (
        &["st-gabriel-archangel", "st-raphael-archangel"],
        standard_psalmody!("st-michael", ANGELS_N1_PSALMS, ANGELS_N2_PSALMS, PSALTER_CANTICLES),
    ),
    // pp. 1040–1044, with the canticles of Many Martyrs.
    (
        &["all-saints", "all-saints-octave-day"],
        standard_psalmody!(
            "common-martyrs",
            ["psalms/001", "psalms/004", "psalms/005", "psalms/008", "psalms/015", "psalms/024"],
            ["psalms/031", "psalms/032", "psalms/034", "psalms/061", "psalms/084", "psalms/097"],
            ["canticles/wisdom-3a", "canticles/wisdom-3", "canticles/wisdom-10"]
        ),
    ),
];

const ALL_ANTIPHONS: &[&str] = &[
    "matins-antiphon-1",
    "matins-antiphon-2",
    "matins-antiphon-3",
    "matins-antiphon-4",
    "matins-antiphon-5",
    "matins-antiphon-6",
    "matins-antiphon-7",
    "matins-antiphon-8",
    "matins-antiphon-9",
    "matins-antiphon-10",
    "matins-antiphon-11",
    "matins-antiphon-12",
    "nocturn-3-antiphon",
];
const ALL_VERSICLES: &[&str] = &["nocturn-1-versicle", "nocturn-2-versicle", "nocturn-3-versicle"];

/// The feasts whose Nocturns the Breviary prints with antiphons and versicles of their own. The
/// composer looks for them on any feast and takes the Common's for one that is missing, so they
/// are listed here for `office validate` to require. Absent versicles are the Common's.
const OWN_NOCTURNS: &[(&str, &[&str])] = &[
    ("st-andrew", ALL_ANTIPHONS),                     // pp. 674–678
    ("conversion-st-paul", ALL_ANTIPHONS),            // pp. 708–712
    ("commemoration-st-paul-apostle", ALL_ANTIPHONS), // the Conversion's; 2026 ordo, June 30
    ("st-agatha", ALL_ANTIPHONS),                     // pp. 722–726
    ("st-scholastica", ALL_ANTIPHONS),                // pp. 730–734
    ("st-joseph", ALL_ANTIPHONS),                     // pp. 751–754
    ("st-joseph", ALL_VERSICLES),
    ("st-benedict", ALL_ANTIPHONS), // pp. 756–760
    ("st-benedict", ALL_VERSICLES),
    ("st-gabriel-archangel", ALL_ANTIPHONS), // pp. 763–767
    ("st-gabriel-archangel", ALL_VERSICLES),
    ("annunciation", &["nocturn-3-antiphon"]), // p. 772
    ("nativity-john-baptist", ALL_ANTIPHONS),  // pp. 847–851
    ("nativity-john-baptist", ALL_VERSICLES),
    ("visitation-bvm", &["nocturn-3-antiphon"]), // p. 884
    ("st-lawrence", ALL_ANTIPHONS),              // pp. 935–938
    ("assumption-bvm", &["matins-antiphon-1", "matins-antiphon-2", "matins-antiphon-3", "nocturn-3-antiphon"]), // pp. 943–946
    ("assumption-bvm", ALL_VERSICLES),
    ("seven-sorrows-bvm", ALL_ANTIPHONS), // pp. 979–981
    ("seven-sorrows-bvm", ALL_VERSICLES),
    ("holy-rosary-bvm", ALL_ANTIPHONS), // pp. 1004–1008
    ("holy-rosary-bvm", ALL_VERSICLES),
    ("st-raphael-archangel", ALL_ANTIPHONS), // pp. 1027–1032
    ("st-raphael-archangel", ALL_VERSICLES),
    ("all-saints", ALL_ANTIPHONS), // pp. 1040–1044
    ("all-saints", ALL_VERSICLES),
    ("st-martin-tours", ALL_ANTIPHONS), // pp. 1055–1058
    ("st-martin-tours", ALL_VERSICLES),
    ("st-cecilia", ALL_ANTIPHONS), // pp. 1069–1072
];

const COMMON_PSALMODY: &[(&[Category], CommonNocturnPsalmody)] = &[
    (
        &[Category::Apostle, Category::Evangelist],
        standard_psalmody!(
            "common-apostles",
            ["psalms/019", "psalms/034", "psalms/045", "psalms/047", "psalms/061", "psalms/064"],
            ["psalms/075", "psalms/096", "psalms/097", "psalms/098", "psalms/099", "psalms/101"],
            ["canticles/isaiah-61a", "canticles/wisdom-3", "canticles/wisdom-10"]
        ),
    ),
    (
        &[Category::Martyr, Category::BishopMartyr],
        standard_psalmody!(
            "common-martyr",
            MARTYR_N1_PSALMS,
            ["psalms/015", "psalms/021", "psalms/024", "psalms/064", "psalms/065", "psalms/092"],
            MARTYR_CANTICLES
        ),
    ),
    (
        &[Category::Martyrs],
        standard_psalmody!(
            "common-martyrs",
            ["psalms/001", "psalms/002", "psalms/011", "psalms/015", "psalms/016", "psalms/024"],
            ["psalms/033", "psalms/034", "psalms/046", "psalms/061", "psalms/064", "psalms/079"],
            ["canticles/wisdom-3a", "canticles/wisdom-3", "canticles/wisdom-10"]
        ),
    ),
    (
        &[Category::ConfessorBishop, Category::ConfessorDoctor, Category::Confessor],
        standard_psalmody!(
            "common-confessor",
            MARTYR_N1_PSALMS,
            ["psalms/015", "psalms/021", "psalms/024", "psalms/096", "psalms/097", "psalms/098"],
            MARTYR_CANTICLES
        ),
    ),
    (
        &[Category::BlessedVirgin],
        standard_psalmody!(
            "common-bvm",
            ["psalms/008", "psalms/019", "psalms/024", "psalms/045", "psalms/046", "psalms/048"],
            VIRGIN_N2_PSALMS,
            ["canticles/sirach-39", "canticles/isaiah-61b", "canticles/isaiah-62"]
        ),
    ),
    (&[Category::Virgin, Category::VirginMartyr, Category::HolyWoman], VIRGIN_PSALMODY),
    (
        &[Category::Dedication],
        standard_psalmody!(
            "common-dedication",
            ["psalms/005", "psalms/011", "psalms/024", "psalms/029", "psalms/046", "psalms/048"],
            ["psalms/084", "psalms/087", "psalms/088", "psalms/091", "psalms/096", "psalms/099"],
            ["canticles/tobit-13b", "canticles/isaiah-2", "canticles/jeremiah-7"]
        ),
    ),
];

fn festal_nocturn_psalmody(day: &Day, paschal: bool) -> Option<CommonNocturnPsalmody> {
    if let Some(id) = day.celebration.as_deref().map(|c| c.id.as_str())
        && let Some(&(_, p)) = FESTAL_PSALMODY.iter().find(|&&(ids, _)| ids.contains(&id))
    {
        return Some(p);
    }
    common_nocturn_psalmody(day, paschal)
}

fn common_nocturn_psalmody(day: &Day, paschal: bool) -> Option<CommonNocturnPsalmody> {
    if day.celebration.as_deref().is_some_and(traits::is_saturday_bvm) {
        return None;
    }
    let cat = saint_common_category(day)?;
    let mut p = COMMON_PSALMODY.iter().find(|&&(cats, _)| cats.contains(&cat)).map(|&(_, p)| p)?;
    if paschal && matches!(cat, Category::Apostle | Category::Evangelist | Category::Martyr | Category::BishopMartyr | Category::Martyrs) {
        p.n3_ant = "ordinary/matins/common-paschal-saints-ant-13";
        p.n3_versicle = "ordinary/matins/common-paschal-saints-versicle-3";
    } else if cat == Category::Confessor {
        p.n3_versicle = "ordinary/matins/common-confessor-not-bishop-versicle-3";
    } else if cat == Category::HolyWoman {
        p.n1_ants = HOLY_WOMAN_N1_ANTS;
        p.n3_ant = "ordinary/matins/common-holy-women-ant-13";
    }
    Some(p)
}

fn is_temporal_or_octave_day(day: &Day) -> bool {
    day.celebration
        .as_deref()
        .is_none_or(|c| c.is_category(Category::Sunday) || c.is_category(Category::Feria) || traits::is_day_within_octave(c))
}

fn is_feast_or_its_octave_office(day: &Day, id: &str) -> bool {
    // `traits::octave_parent_id` names the feast of a generated octave day too
    // (`epiphany-octave-day`): "All is said as on the Feast" (St. Benedict Breviary p. 238).
    day.celebration.as_deref().is_some_and(|c| c.id == id || traits::octave_parent_id(c) == Some(id))
        || (is_temporal_or_octave_day(day) && day.within_octave_of.as_deref() == Some(id))
}

// Jerome takes the Common of Doctors at Matins (Breviary p. 993 and
// September 30 in the 2026 ordo). Keep his daytime Confessor office.
fn matins_category(c: &Feast) -> Option<Category> {
    if c.id == "st-jerome" { Some(Category::ConfessorDoctor) } else { c.category }
}

fn saint_common_category(day: &Day) -> Option<Category> {
    let c = day.celebration.as_deref()?;
    if traits::is_vigil(c) {
        return None;
    }
    if matches!(c.id.as_str(), "holy-innocents" | "octave-day-holy-innocents") {
        return Some(Category::Martyrs);
    }
    let cat = matins_category(c)?;
    if matches!(cat, Category::Lord | Category::Angel | Category::Feria | Category::Sunday) {
        return None;
    }
    Some(cat)
}

fn common_matins_invitatory(day: &Day) -> Option<&'static str> {
    if day.celebration.as_deref().is_some_and(traits::is_saturday_bvm) {
        return Some("ordinary/matins/invitatory-saturday-bvm");
    }
    let paschal = day.is_paschaltide("matins");
    match saint_common_category(day)? {
        Category::Apostle | Category::Evangelist => Some("ordinary/matins/invitatory-common-apostles"),
        Category::Martyr | Category::BishopMartyr | Category::Martyrs => {
            if paschal {
                Some("ordinary/matins/invitatory-common-martyrs-pt")
            } else {
                Some("ordinary/matins/invitatory-common-martyrs")
            }
        }
        Category::ConfessorBishop | Category::ConfessorDoctor | Category::Confessor => Some("ordinary/matins/invitatory-common-confessors"),
        Category::Virgin | Category::VirginMartyr => Some("ordinary/matins/invitatory-common-virgins"),
        Category::HolyWoman => Some("ordinary/matins/invitatory-common-holy-women"),
        Category::Dedication => Some("ordinary/matins/invitatory-common-dedication"),
        Category::BlessedVirgin => Some("ordinary/matins/invitatory-common-bvm"),
        Category::Lord | Category::Angel | Category::Feria | Category::Sunday => None,
    }
}

/// The Common hymns whose ending "is never changed" (St. Benedict Breviary pp. 33*, 53*): the
/// Apostles' and the Many Martyrs' *Aeterna Christi munera* keep it in Christmastide, through the
/// Epiphany's Octave and in Paschaltide. St John's day (p. 175) and his Octave Day take the
/// Apostles' hymn as the Common prints it, where St Stephen's (p. 166) says "with Christmas Doxology".
const FIXED_ENDING_COMMON_HYMNS: [&str; 2] = ["ordinary/matins/hymn-common-apostles", "ordinary/matins/hymn-common-martyrs"];

/// Paschaltide's Common hymns that the Breviary ends "From Ascension until Pentecost" with
/// "All glory, Lord, to thee we pay, Ascending o'er the stars today" (Apostles p. 41*, One Martyr
/// p. 62*); the Many Martyrs' keeps its own (p. 62*: "in the former case with Doxology").
const ASCENSIONTIDE_ENDING_COMMON_HYMNS: [&str; 2] = ["ordinary/matins/hymn-common-apostles-pt", "ordinary/matins/hymn-common-martyr-pt"];
const ASCENSIONTIDE_HYMN_ENDING: &str = "seasonal/easter/hymn-doxology-ascension";

/// A Paschaltide Common hymn with its Ascensiontide ending, from Ascension Day until Pentecost.
fn ascensiontide_common_hymn(
    day: &Day,
    hymn_ref: &str,
    hymn: &str,
    moveable: Option<&MoveableDates>,
    t: &OfficeTexts,
) -> Option<(String, String)> {
    if !ASCENSIONTIDE_ENDING_COMMON_HYMNS.contains(&hymn_ref) {
        return None;
    }
    let computed;
    let m = match moveable {
        Some(m) => m,
        None => {
            computed = MoveableDates::compute(day.date.year());
            &computed
        }
    };
    let ending = t.get(ASCENSIONTIDE_HYMN_ENDING);
    (day.date >= m.ascension && day.date < m.pentecost && !ending.is_empty())
        .then(|| (crate::engine::substitute_hymn_doxology(hymn, ending), ASCENSIONTIDE_HYMN_ENDING.to_string()))
}

fn common_matins_hymn(day: &Day) -> Option<&'static str> {
    let paschal = day.is_paschaltide("matins");
    match saint_common_category(day)? {
        Category::Apostle | Category::Evangelist => {
            if paschal {
                Some("ordinary/matins/hymn-common-apostles-pt")
            } else {
                Some("ordinary/matins/hymn-common-apostles")
            }
        }
        Category::Martyr | Category::BishopMartyr => {
            if paschal {
                Some("ordinary/matins/hymn-common-martyr-pt")
            } else {
                Some("ordinary/matins/hymn-common-martyr")
            }
        }
        Category::ConfessorBishop | Category::ConfessorDoctor | Category::Confessor => {
            if day.celebration.as_deref().is_some_and(|c| c.hymn_mtv.applies(false)) {
                Some("ordinary/matins/hymn-common-confessor-mtv")
            } else {
                Some("ordinary/matins/hymn-common-confessor")
            }
        }
        Category::Dedication => Some("ordinary/matins/hymn-common-dedication"),
        Category::BlessedVirgin => Some("ordinary/matins/hymn-common-bvm"),
        Category::Martyrs => Some("ordinary/matins/hymn-common-martyrs"),
        Category::Virgin => Some("ordinary/matins/hymn-common-virgin"),
        Category::VirginMartyr => Some("ordinary/matins/hymn-common-virgin-martyr"),
        Category::HolyWoman => Some("ordinary/matins/hymn-common-holy-women"),
        Category::Lord | Category::Angel | Category::Feria | Category::Sunday => None,
    }
}

/// A feast's own Matins antiphons, `matins-antiphon-1` to `-12` numbered by psalm as the Breviary
/// numbers them, replace its base antiphons slot by slot. The feast can also appoint psalms
/// in FESTAL_PSALMODY (S. Agnes, pp. 702–703). Only a feast's office of its own
/// psalmody takes them, not a three-lesson day said with the psalter's.
fn own_nocturn_antiphons(day: &Day, festal: bool, first_psalm: usize, ants: &[(&str, usize)], t: &OfficeTexts) -> Vec<(String, usize)> {
    let mut psalm = first_psalm;
    ants.iter()
        .map(|&(common, count)| {
            let own = if festal { lookup_matins_proper_key(day, &format!("matins-antiphon-{psalm}"), t) } else { None };
            // The Common of Our Lady changes Ant. 11 for Advent and
            // the Annunciation (Breviary p. 116*). A proper still wins.
            let common =
                if common == "ordinary/matins/common-bvm-ant-11" && (day.season == Season::Advent || day.celebration_is("annunciation")) {
                    "ordinary/matins/common-bvm-ant-11-advent"
                } else {
                    common
                };
            psalm += count;
            (own.unwrap_or_else(|| common.to_string()), count)
        })
        .collect()
}

/// A feast's own versicle closing a Nocturn's psalmody (`nocturn-1-versicle` …), over the
/// Common's (Conception, Supplemental, December 8).
fn own_nocturn_versicle(day: &Day, festal: bool, nocturn: usize, t: &OfficeTexts) -> Option<String> {
    if !festal {
        return None;
    }
    lookup_matins_proper_key(day, &format!("nocturn-{nocturn}-versicle"), t)
}

/// The celebration's own text for a Matins slot. A day within an octave reaches the feast's texts
/// through its own proper ids; a Sunday or feria that only commemorates the octave keeps its own
/// office (2026 ordo, 8 November and 13 December: "Sun. Off."; Ember Wednesday in Advent on the
/// Conception's octave day).
fn lookup_matins_proper_key(day: &Day, slot: &str, t: &OfficeTexts) -> Option<String> {
    let found = crate::proper::lookup_feast_proper_text(day, "matins", slot, t);
    (!found.0.is_empty() && !corpus::is_omitted(&found.0)).then_some(found.1)
}

/// Resolves the Matins Invitatory antiphon (Common of Saints and seasonal/festal propers matching
/// the St. Benedict Breviary verbatim, falling back to the weekday/Sunday Psalter).
fn matins_invitatory_ref(day: &Day, wd: Weekday, moveable: Option<&MoveableDates>) -> &'static str {
    if let Some(common) = common_matins_invitatory(day) {
        return common;
    }
    let computed;
    let m = match moveable {
        Some(m) => m,
        None => {
            computed = MoveableDates::compute(day.date.year());
            &computed
        }
    };
    if is_feast_or_its_octave_office(day, "christmas")
        || day.celebration.as_deref().is_some_and(|c| matches!(c.id.as_str(), "circumcision" | "vigil-epiphany"))
    {
        return "ordinary/matins/invitatory-christmas";
    }
    if is_feast_or_its_octave_office(day, "epiphany") {
        return "ordinary/matins/invitatory-epiphany";
    }
    if is_feast_or_its_octave_office(day, "easter-sunday") || day.date == m.low_sunday {
        return "ordinary/matins/invitatory-easter";
    }
    if is_feast_or_its_octave_office(day, "ascension")
        || (is_temporal_or_octave_day(day) && day.date >= m.ascension && day.date < m.pentecost)
    {
        return "ordinary/matins/invitatory-ascension";
    }
    if is_feast_or_its_octave_office(day, "pentecost") {
        return "ordinary/matins/invitatory-pentecost";
    }
    if day.celebration.as_deref().is_some_and(|c| c.id == "trinity-sunday") {
        return "ordinary/matins/invitatory-trinity";
    }
    if is_feast_or_its_octave_office(day, "corpus-christi") {
        return "ordinary/matins/invitatory-corpus-christi";
    }
    let is_temporal = day.celebration.as_deref().is_none_or(|c| c.is_category(Category::Sunday) || c.is_category(Category::Feria));
    if is_temporal {
        match day.season {
            Season::Advent if day.date >= m.advent1.add_days(14) && day.celebration.as_deref().is_none_or(|c| !traits::is_vigil(c)) => {
                return "ordinary/matins/invitatory-advent-3";
            }
            Season::Advent => return "ordinary/matins/invitatory-advent",
            // The Sundays' only; their ferias keep the weekday's (pp. 286, 321, 325).
            Season::Septuagesima if wd == Weekday::Sunday => return "ordinary/matins/invitatory-septuagesima",
            Season::Lent if wd == Weekday::Sunday => return "ordinary/matins/invitatory-lent-sunday",
            Season::Passiontide => return "ordinary/matins/invitatory-passiontide",
            Season::Easter if wd == Weekday::Sunday => return "ordinary/matins/invitatory-easter",
            Season::Easter => return "ordinary/matins/invitatory-paschal-feria",
            Season::Christmas | Season::Epiphany | Season::Septuagesima | Season::Lent | Season::Pentecost => {}
        }
    }
    weekday_invitatory_ref(wd)
}

/// Resolves the Matins Hymn (pre-1929 public-domain Common of Saints and seasonal/festal hymns
/// matching the St. Benedict Breviary verbatim, falling back to the Psalter).
fn matins_hymn_ref(day: &Day, wd: Weekday, moveable: Option<&MoveableDates>) -> &'static str {
    if let Some(common) = common_matins_hymn(day) {
        return common;
    }
    let computed;
    let m = match moveable {
        Some(m) => m,
        None => {
            computed = MoveableDates::compute(day.date.year());
            &computed
        }
    };
    if is_feast_or_its_octave_office(day, "christmas")
        || day.celebration.as_deref().is_some_and(|c| matches!(c.id.as_str(), "circumcision" | "vigil-epiphany"))
        || (is_temporal_or_octave_day(day) && day.season == Season::Christmas)
    {
        return "ordinary/matins/hymn-christmas";
    }
    if is_feast_or_its_octave_office(day, "epiphany") {
        return "ordinary/matins/hymn-epiphany";
    }
    if is_feast_or_its_octave_office(day, "easter-sunday") || day.date == m.low_sunday {
        return "ordinary/matins/hymn-easter";
    }
    if is_feast_or_its_octave_office(day, "corpus-christi") {
        return "ordinary/matins/hymn-corpus-christi";
    }
    if is_feast_or_its_octave_office(day, "pentecost") {
        return "ordinary/matins/hymn-pentecost";
    }
    if is_feast_or_its_octave_office(day, "ascension")
        || (is_temporal_or_octave_day(day) && day.date >= m.ascension && day.date < m.pentecost)
    {
        return "ordinary/matins/hymn-ascension";
    }
    let is_temporal = day.celebration.as_deref().is_none_or(|c| c.is_category(Category::Sunday) || c.is_category(Category::Feria));
    if is_temporal {
        match day.season {
            Season::Advent => return "ordinary/matins/hymn-advent",
            Season::Lent if day.date >= m.lent1 => return "ordinary/matins/hymn-lent",
            Season::Passiontide => return "ordinary/matins/hymn-passiontide",
            Season::Easter => return "ordinary/matins/hymn-easter",
            Season::Christmas | Season::Epiphany | Season::Septuagesima | Season::Lent | Season::Pentecost => {}
        }
    }
    if wd == Weekday::Sunday {
        if uses_summer_sunday_hymn(day, Some(m)) { "ordinary/matins/hymn-sunday-summer" } else { "ordinary/matins/hymn-sunday-winter" }
    } else {
        weekday_hymn_ref(wd)
    }
}

fn weekday_absolution_ref(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Monday | Weekday::Thursday | Weekday::Sunday => "ordinary/matins/absolution-1",
        Weekday::Tuesday | Weekday::Friday => "ordinary/matins/absolution-2",
        Weekday::Wednesday | Weekday::Saturday => "ordinary/matins/absolution-3",
    }
}

const BVM_BLESSINGS: [&str; 3] = [
    "proper/saturday-office-bvm/blessing-1-matins",
    "proper/saturday-office-bvm/blessing-2-matins",
    "proper/saturday-office-bvm/blessing-3-matins",
];

/// The blessings before the three lessons (St. Benedict Breviary pp. 32–33, 47, 56):
/// - a feria reading three lessons of Scripture takes its weekday's set;
/// - Gospel homilies on ferias in Lent and Passiontide, Ember days, Rogation Monday,
///   Vigils and the days within the privileged octaves of Our Lord take ix, xi and xii;
/// - the Saturday Office of Our Lady has its own set (p. 121*);
/// - a feast and the days within a common octave, whose third
///   lesson is the feast's, take x, the feast's xi ("May he (or she or they) whose Feast…") and
///   xii.
fn three_lesson_blessings(day: &Day, t: &OfficeTexts) -> [&'static str; 3] {
    if let Some(c) = day.celebration.as_deref() {
        let homily = crate::lectionary::is_weekday_nativity_sunday(day)
            || crate::lectionary::is_saturday_epiphany_sunday(day)
            || (day.season == Season::Epiphany && traits::is_anticipated_sunday(c))
            || traits::is_vigil(c)
            || traits::is_ember_day(c)
            || traits::is_rogation_day(c)
            // Holy Tuesday and Wednesday read Jeremiah with the weekday blessings (pp. 393–396).
            || (c.is_category(Category::Feria)
                && matches!(day.season, Season::Lent | Season::Passiontide)
                && crate::lectionary::GospelCitation::of_text(&resolve_matins_slot(day, "lesson-i", t).0).is_some())
            || (traits::is_day_within_octave(c)
                && c.is_category(Category::Lord)
                && !matches!(c.octave_class, OctaveClass::Common | OctaveClass::Simple));
        if homily {
            return ["ordinary/matins/blessing-9", "ordinary/matins/blessing-11", "ordinary/matins/blessing-12"];
        }
        if traits::is_saturday_bvm(c) {
            return BVM_BLESSINGS;
        }
        if !c.is_category(Category::Feria) {
            if day.commemorations.iter().any(|cm| traits::is_vigil(cm)) {
                return ["ordinary/matins/blessing-9", blessing_11_ref(day), "ordinary/matins/blessing-12"];
            }
            return ["ordinary/matins/blessing-10", blessing_11_ref(day), "ordinary/matins/blessing-12"];
        }
    }
    match day.date.weekday() {
        Weekday::Monday | Weekday::Thursday | Weekday::Sunday => {
            ["ordinary/matins/blessing-1", "ordinary/matins/blessing-2", "ordinary/matins/blessing-3"]
        }
        Weekday::Tuesday | Weekday::Friday => ["ordinary/matins/blessing-5", "ordinary/matins/blessing-6", "ordinary/matins/blessing-7"],
        Weekday::Wednesday | Weekday::Saturday => {
            ["ordinary/matins/blessing-10", "ordinary/matins/blessing-11", "ordinary/matins/blessing-12"]
        }
    }
}

/// The blessings before Lessons ix–xii. Each of the four Gospels of Christmas has its own (St.
/// Benedict Breviary pp. 162–164), and so has a second Gospel homily (pp. 22, 134*).
fn third_nocturn_blessings(day: &Day) -> [&'static str; 4] {
    if day.celebration_is("christmas") {
        return ["ordinary/matins/blessing-9", BLESSING_OTHER_GOSPEL, CHRISTMAS_BLESSINGS[0], CHRISTMAS_BLESSINGS[1]];
    }
    let twelfth = if lenten_feria(day).is_some() { BLESSING_OTHER_GOSPEL } else { "ordinary/matins/blessing-12" };
    ["ordinary/matins/blessing-9", "ordinary/matins/blessing-10", blessing_11_ref(day), twelfth]
}

const BLESSING_OTHER_GOSPEL: &str = "ordinary/matins/blessing-12-other-gospel";
const CHRISTMAS_BLESSINGS: [&str; 2] = ["proper/christmas/blessing-xi", "proper/christmas/blessing-xii"];

fn blessing_11_ref(day: &Day) -> &'static str {
    let Some(c) = day.celebration.as_deref() else {
        return "ordinary/matins/blessing-11";
    };
    if matches!(c.id.as_str(), "st-benedict" | "solemnity-st-benedict")
        || matches!(c.octave_of.as_deref(), Some("st-benedict" | "solemnity-st-benedict"))
        || (traits::is_day_within_octave(c) && matches!(day.within_octave_of.as_deref(), Some("st-benedict" | "solemnity-st-benedict")))
    {
        return "ordinary/matins/blessing-11-benedict";
    }
    if traits::is_day_within_octave(c)
        && matches!(day.within_octave_of.as_deref(), Some("assumption-bvm" | "nativity-bvm" | "conception-bvm"))
    {
        return "ordinary/matins/blessing-11-bvm";
    }
    // "May they whose Feast" (pp. 1045, 1047).
    if c.id == "all-saints" || traits::octave_parent_id(c) == Some("all-saints") {
        return "ordinary/matins/blessing-11-saints";
    }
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
            | Category::Confessor,
        ) => "ordinary/matins/blessing-11-saint",
        // "May he (or she or they) whose Feast…" (St. Benedict Breviary p. 33).
        Some(Category::Virgin | Category::VirginMartyr | Category::HolyWoman) => "ordinary/matins/blessing-11-saint-woman",
        Some(Category::Sunday | Category::Feria | Category::Lord | Category::Angel | Category::Dedication) | None => {
            "ordinary/matins/blessing-11"
        }
    }
}

const NOCTURN_1_WEEKDAY_PSALMS: [[&str; 6]; 7] = [
    ["psalms/021", "psalms/022", "psalms/023", "psalms/024", "psalms/025", "psalms/026"],
    ["psalms/033", "psalms/034", "psalms/035", "psalms/037a", "psalms/037b", "psalms/038"],
    ["psalms/046", "psalms/047", "psalms/048", "psalms/049", "psalms/050", "psalms/052"],
    ["psalms/060", "psalms/061", "psalms/062", "psalms/066", "psalms/068a", "psalms/068b"],
    ["psalms/074", "psalms/075", "psalms/077", "psalms/078a", "psalms/078b", "psalms/079"],
    ["psalms/086", "psalms/087", "psalms/089a", "psalms/089b", "psalms/093", "psalms/094"],
    ["psalms/102", "psalms/103", "psalms/104a", "psalms/104b", "psalms/105a", "psalms/105b"],
];

const NOCTURN_2_WEEKDAY_PSALMS: [[&str; 6]; 7] = [
    ["psalms/027", "psalms/028", "psalms/029", "psalms/030", "psalms/031", "psalms/032"],
    ["psalms/039", "psalms/040", "psalms/041", "psalms/042", "psalms/044", "psalms/045"],
    ["psalms/053", "psalms/054", "psalms/055", "psalms/056", "psalms/058", "psalms/059"],
    ["psalms/069a", "psalms/069b", "psalms/070", "psalms/071", "psalms/072", "psalms/073"],
    ["psalms/080", "psalms/081", "psalms/082", "psalms/083", "psalms/084", "psalms/085"],
    ["psalms/096", "psalms/097", "psalms/098", "psalms/099", "psalms/100", "psalms/101"],
    ["psalms/106a", "psalms/106b", "psalms/107a", "psalms/107b", "psalms/108", "psalms/109"],
];

/// First Nocturn psalms by weekday (St. Benedict Breviary pp. 4–88).
/// On Friday, Psalm 93 yields to Psalm 76 when Lauds uses festal psalmody (Breviary p. 76).
fn nocturn_1_psalms(day: &Day, wd: Weekday, t: &OfficeTexts) -> [&'static str; 6] {
    let mut psalms = NOCTURN_1_WEEKDAY_PSALMS[wd.number() as usize];
    if wd == Weekday::Friday && uses_festal_lauds_psalmody(day, t) {
        psalms[4] = "psalms/076";
    }
    psalms
}

/// Second Nocturn psalms by weekday (St. Benedict Breviary pp. 10–93).
/// On Friday, Psalm 100 yields to Psalm 92 when Lauds uses festal psalmody (Breviary p. 81).
fn nocturn_2_psalms(day: &Day, wd: Weekday, t: &OfficeTexts) -> [&'static str; 6] {
    let mut psalms = NOCTURN_2_WEEKDAY_PSALMS[wd.number() as usize];
    if wd == Weekday::Friday && uses_festal_lauds_psalmody(day, t) {
        psalms[4] = "psalms/092";
    }
    psalms
}

macro_rules! nocturn_ants_3 {
    ($n:literal, $slug:literal) => {
        &[
            (concat!("ordinary/matins/nocturn-", $n, "-antiphon-1-", $slug), 2),
            (concat!("ordinary/matins/nocturn-", $n, "-antiphon-2-", $slug), 2),
            (concat!("ordinary/matins/nocturn-", $n, "-antiphon-3-", $slug), 2),
        ]
    };
}

macro_rules! nocturn_ants_4 {
    ($slug:literal) => {
        &[
            (concat!("ordinary/matins/nocturn-1-antiphon-1-", $slug), 2),
            (concat!("ordinary/matins/nocturn-1-antiphon-2-", $slug), 1),
            (concat!("ordinary/matins/nocturn-1-antiphon-3-", $slug), 2),
            (concat!("ordinary/matins/nocturn-1-antiphon-4-", $slug), 1),
        ]
    };
}

/// First Nocturn antiphons with the number of psalms each covers. Monday and Thursday have four
/// (St. Benedict Breviary pp. 26–31: Pss. 33–34, 35, 37 i–ii, 38; pp. 62–68: Pss. 74–75, 77,
/// 78 i–ii, 79); the other days three, each over two psalms.
fn nocturn_1_antiphons(day: &Day, wd: Weekday, paschal: bool) -> &'static [(&'static str, usize)] {
    match wd {
        Weekday::Sunday if paschal => &[("ordinary/matins/nocturn-1-antiphon-paschal", 6)],
        Weekday::Sunday if day.season == Season::Advent => nocturn_ants_3!("1", "advent"),
        Weekday::Sunday => nocturn_ants_3!("1", "sunday"),
        Weekday::Monday => nocturn_ants_4!("monday"),
        Weekday::Tuesday => nocturn_ants_3!("1", "tuesday"),
        Weekday::Wednesday => nocturn_ants_3!("1", "wednesday"),
        Weekday::Thursday => nocturn_ants_4!("thursday"),
        Weekday::Friday => nocturn_ants_3!("1", "friday"),
        Weekday::Saturday => nocturn_ants_3!("1", "saturday"),
    }
}

fn nocturn_2_antiphons(day: &Day, wd: Weekday, paschal: bool, t: &OfficeTexts) -> Vec<(&'static str, usize)> {
    match wd {
        Weekday::Sunday if paschal => vec![("ordinary/matins/nocturn-2-antiphon-paschal", 6)],
        Weekday::Sunday if day.season == Season::Advent => nocturn_ants_3!("2", "advent").to_vec(),
        Weekday::Sunday => nocturn_ants_3!("2", "sunday").to_vec(),
        Weekday::Monday => nocturn_ants_3!("2", "monday").to_vec(),
        Weekday::Tuesday => nocturn_ants_3!("2", "tuesday").to_vec(),
        Weekday::Wednesday => nocturn_ants_3!("2", "wednesday").to_vec(),
        Weekday::Thursday => nocturn_ants_3!("2", "thursday").to_vec(),
        Weekday::Friday => {
            let third = if uses_festal_lauds_psalmody(day, t) {
                "ordinary/matins/nocturn-2-antiphon-3-friday-festal"
            } else {
                "ordinary/matins/nocturn-2-antiphon-3-friday"
            };
            vec![("ordinary/matins/nocturn-2-antiphon-1-friday", 2), ("ordinary/matins/nocturn-2-antiphon-2-friday", 2), (third, 2)]
        }
        Weekday::Saturday => nocturn_ants_3!("2", "saturday").to_vec(),
    }
}

const NOCTURN_3_CANTICLE_SETS: [[&str; 3]; 5] = [
    HABAKKUK_CANTICLES,
    ["canticles/isaiah-63", "canticles/hosea-6", "canticles/zephaniah-3"],
    ["canticles/isaiah-40", "canticles/isaiah-42", "canticles/isaiah-49"],
    ["canticles/jeremiah-14", "canticles/lamentations-5", "canticles/ezekiel-36"],
    PSALTER_CANTICLES,
];

/// Seasonal and festal Third Nocturn Old Testament canticles (St. Benedict Breviary pp. 15–21).
fn nocturn_3_canticles(day: &Day, paschal: bool) -> [&'static str; 3] {
    if day.celebration.as_deref().is_some_and(|c| {
        !c.is_category(Category::Sunday) && !c.is_category(Category::Feria) && !traits::is_day_within_octave(c) && !traits::is_vigil(c)
    }) {
        return NOCTURN_3_CANTICLE_SETS[0];
    }
    if paschal {
        return NOCTURN_3_CANTICLE_SETS[1];
    }
    match day.season {
        Season::Advent => NOCTURN_3_CANTICLE_SETS[2],
        Season::Lent | Season::Passiontide => NOCTURN_3_CANTICLE_SETS[3],
        Season::Christmas | Season::Epiphany | Season::Septuagesima | Season::Easter | Season::Pentecost => NOCTURN_3_CANTICLE_SETS[4],
    }
}

macro_rules! versicle_triplet {
    ($slug:literal) => {
        [
            concat!("ordinary/matins/nocturn-1-versicle-", $slug),
            concat!("ordinary/matins/nocturn-2-versicle-", $slug),
            concat!("ordinary/matins/nocturn-3-versicle-", $slug),
        ]
    };
}

const VERSICLES_ASCENSION: [&str; 3] = versicle_triplet!("ascension");
const VERSICLES_PASCHAL: [&str; 3] = versicle_triplet!("paschal");
const VERSICLES_ADVENT: [&str; 3] = versicle_triplet!("advent");
const VERSICLES_LENT: [&str; 3] = versicle_triplet!("lent");
const VERSICLES_PASSIONTIDE: [&str; 3] = versicle_triplet!("passiontide");

const NOCTURN_1_WEEKDAY_VERSICLES: [&str; 7] = [
    "ordinary/matins/nocturn-1-versicle-sunday",
    "ordinary/matins/nocturn-1-versicle-monday",
    "ordinary/matins/nocturn-1-versicle-tuesday",
    "ordinary/matins/nocturn-1-versicle-wednesday",
    "ordinary/matins/nocturn-1-versicle-thursday",
    "ordinary/matins/nocturn-1-versicle-friday",
    "ordinary/matins/nocturn-1-versicle-saturday",
];

fn nocturn_versicle_ref(day: &Day, nocturn: usize, wd: Weekday, paschal: bool) -> &'static str {
    if nocturn == 3 && day.celebration_is("vigil-nativity") {
        return CHRISTMAS_EVE_VERSICLE;
    }
    let idx = nocturn.saturating_sub(1).min(2);
    if paschal {
        return VERSICLES_PASCHAL[idx];
    }
    match psalter_season(day) {
        Season::Advent => VERSICLES_ADVENT[idx],
        Season::Lent => VERSICLES_LENT[idx],
        Season::Passiontide => VERSICLES_PASSIONTIDE[idx],
        Season::Christmas | Season::Epiphany | Season::Septuagesima | Season::Easter | Season::Pentecost => match nocturn {
            1 => NOCTURN_1_WEEKDAY_VERSICLES[wd.number() as usize],
            2 => "ordinary/matins/nocturn-2-versicle-sunday",
            _ => "ordinary/matins/nocturn-3-versicle-sunday",
        },
    }
}

fn weekday_versicle_turn(wd: Weekday) -> usize {
    match wd {
        Weekday::Monday | Weekday::Thursday | Weekday::Sunday => 0,
        Weekday::Tuesday | Weekday::Friday => 1,
        Weekday::Wednesday | Weekday::Saturday => 2,
    }
}

/// Christmas Eve: Nocturn I of the ferial office, Nocturn III on a Sunday (St. Benedict Breviary
/// pp. 147–148).
const CHRISTMAS_EVE_VERSICLE: &str = "proper/vigil-nativity/nocturn-versicle";

/// The versicle closing Nocturn I of a three- or one-lesson office (St. Benedict Breviary
/// pp. 31–32, 46, 55, 68, 78, 88). Through the year it is the weekday's own. In Advent's ferial
/// office, Lent, Passiontide and Paschaltide the weekdays take the season's three Nocturn
/// versicles in turn, Monday and Thursday the first, Tuesday and Friday the second, Wednesday and
/// Saturday the third; the Ascension's octave has three of its own in the same turn. Feasts of
/// three or one lesson and the Saturday Office of Our Lady keep the weekday's versicle of the
/// year in Advent (pp. 32, 46, 55).
fn weekday_versicle_ref(day: &Day, wd: Weekday, paschal: bool) -> &'static str {
    if day.celebration_is("vigil-nativity") {
        return CHRISTMAS_EVE_VERSICLE;
    }
    let turn = weekday_versicle_turn(wd);
    let seasonal = if day.within_octave_of.as_deref() == Some("ascension") {
        Some(VERSICLES_ASCENSION)
    } else if paschal {
        Some(VERSICLES_PASCHAL)
    } else {
        let festal = day.celebration.as_deref().is_some_and(|c| !c.is_category(Category::Feria) && !traits::is_vigil(c));
        match psalter_season(day) {
            Season::Advent if !festal => Some(VERSICLES_ADVENT),
            Season::Lent => Some(VERSICLES_LENT),
            Season::Passiontide => Some(VERSICLES_PASSIONTIDE),
            Season::Advent | Season::Christmas | Season::Epiphany | Season::Septuagesima | Season::Easter | Season::Pentecost => None,
        }
    };
    if let Some(refs) = seasonal {
        return refs[turn];
    }
    NOCTURN_1_WEEKDAY_VERSICLES[wd.number() as usize]
}

fn nocturn_2_chapter_and_versicle(day: &Day, paschal: bool) -> (&'static str, &'static str) {
    // #864: the Solemnity's Sext versicle already includes the Paschal alleluias.
    if day.celebration_is("solemnity-st-joseph-octave-day") {
        return ("proper/solemnity-st-joseph/chapter-sext", "proper/solemnity-st-joseph/versicle-sext");
    }
    if day.celebration_is("vigil-nativity") {
        return ("proper/vigil-nativity/nocturn-2-chapter", "proper/vigil-nativity/nocturn-2-chapter-versicle");
    }
    if day.celebration.as_deref().is_some_and(traits::is_saturday_bvm) {
        return ("ordinary/matins/nocturn-2-chapter-saturday-bvm", "ordinary/matins/nocturn-2-chapter-versicle-saturday-bvm");
    }
    if let Some(cat) = saint_common_category(day) {
        match cat {
            Category::Martyr | Category::BishopMartyr => {
                if paschal {
                    return ("ordinary/matins/nocturn-2-chapter-martyr-pt", "ordinary/matins/nocturn-2-chapter-versicle-martyr-pt");
                }
                return ("ordinary/matins/nocturn-2-chapter-martyr", "ordinary/matins/nocturn-2-chapter-versicle-martyr");
            }
            Category::Martyrs => {
                if paschal {
                    return ("ordinary/matins/nocturn-2-chapter-martyr-pt", "ordinary/matins/nocturn-2-chapter-versicle-martyr-pt");
                }
                return ("ordinary/matins/nocturn-2-chapter-martyrs", "ordinary/matins/nocturn-2-chapter-versicle-martyrs");
            }
            Category::ConfessorBishop | Category::ConfessorDoctor => {
                return ("ordinary/matins/nocturn-2-chapter-confessor-bishop", "ordinary/matins/nocturn-2-chapter-versicle-confessor");
            }
            Category::Confessor => {
                return ("ordinary/matins/nocturn-2-chapter-confessor", "ordinary/matins/nocturn-2-chapter-versicle-confessor");
            }
            Category::Virgin => {
                return ("ordinary/matins/nocturn-2-chapter-virgin", "ordinary/matins/nocturn-2-chapter-versicle-virgin");
            }
            Category::VirginMartyr => {
                return ("ordinary/matins/nocturn-2-chapter-virgin-martyr", "ordinary/matins/nocturn-2-chapter-versicle-virgin");
            }
            Category::HolyWoman => {
                return ("ordinary/matins/nocturn-2-chapter-holy-woman", "ordinary/matins/nocturn-2-chapter-versicle-virgin");
            }
            Category::BlessedVirgin => {
                return ("ordinary/matins/nocturn-2-chapter-saturday-bvm", "ordinary/matins/nocturn-2-chapter-versicle-saturday-bvm");
            }
            Category::Apostle
            | Category::Evangelist
            | Category::Dedication
            | Category::Lord
            | Category::Angel
            | Category::Feria
            | Category::Sunday => {}
        }
    }
    if paschal {
        return ("ordinary/matins/nocturn-2-chapter-paschal", "ordinary/matins/nocturn-2-chapter-versicle-paschal");
    }
    match psalter_season(day) {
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
/// and then whole (Monastic Diurnal pp. 82*–83*; St. Benedict Breviary pp. 2–3).
fn invitatory_element(reference: &str, day: &Day, t: &OfficeTexts) -> OfficeElement {
    let dead = is_office_of_the_dead(day);
    let mut whole = text_of(t, reference);
    if !dead && let Some(c) = day.celebration.as_deref() {
        let name = crate::proper::feast_proper_name(c);
        whole = crate::proper::substitute_proper_name(&whole, &name);
    }
    if !dead && day.is_paschaltide("matins") && !whole.to_lowercase().contains("alleluia") {
        let trimmed = whole.trim_end().trim_end_matches(['.', ',', ';', ':']);
        whole = format!("{trimmed}, alleluia.");
    }
    // The half begins a sentence of its own, capitalized as the Breviary prints
    // it ("Let us heartily rejoice * In the strength of our salvation", p. 2).
    let half = capitalize_first(whole.split_once(" * ").map_or(whole.as_str(), |(_, second)| second).trim());
    let psalm = text_of(t, INVITATORY_PSALM);
    let mut strophes: Vec<String> = psalm.split("\n\n").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    // St. Benedict Breviary p. 2 (Monday Invitatory): when the invitatory itself is
    // "O come, * let us sing unto the Lord.", the opening clause of Psalm 95 is not
    // repeated immediately after it.
    if !dead
        && whole.starts_with("O come, * let us sing unto the Lord")
        && let Some(first) = strophes.first_mut()
        && let Some(rest) = first.strip_prefix("O come, let us sing unto the Lord: † ")
    {
        *first = capitalize_first(rest);
    }
    // The other two that quote the psalm leave their words out of it in the same way: Septuagesima's
    // in the first strophe (p. 286) and Passiontide's in the fourth (p. 380).
    let quoted = match reference {
        "ordinary/matins/invitatory-septuagesima" => Some((0, "Let us come before his presence with thanksgiving, † ")),
        "ordinary/matins/invitatory-passiontide" => Some((3, "To-day if ye will hear his voice, harden not your hearts, † ")),
        _ => None,
    };
    if let Some((i, clause)) = quoted
        && let Some(strophe) = strophes.get_mut(i)
        && let Some((before, after)) = strophe.split_once(clause)
    {
        *strophe = if before.is_empty() { capitalize_first(after) } else { format!("{before}{after}") };
    }
    let doxology_ref = if dead { INVITATORY_DOXOLOGY_DEAD } else { INVITATORY_DOXOLOGY_GLORIA };
    let doxology = text_of(t, doxology_ref);
    let ant = |s: &str| format!("{INVITATORY_ANTIPHON}{s}");
    let mut lines = vec![ant(&whole), ant(&whole)];
    for (i, strophe) in strophes.iter().enumerate() {
        lines.push(strophe.clone());
        lines.push(ant(if i % 2 == 0 { &whole } else { &half }));
    }
    // Passiontide's has no *Gloria Patri*: the whole is said once more in its place (p. 380).
    if reference != "ordinary/matins/invitatory-passiontide" {
        lines.push(doxology.trim().to_string());
        lines.push(ant(&half));
    }
    lines.push(ant(&whole));
    let mut e = OfficeElement::new(ElementType::Invitatory, lines.join("\n"));
    e.label = format_label("psalm", "psalms/095");
    e.incipit = t.incipit("psalms/095").unwrap_or("").to_string();
    e.slot_ref = "invitatory".to_string();
    e.source_ref = reference.to_string();
    e.source_refs = compact_refs(vec![reference.to_string(), INVITATORY_PSALM.to_string(), doxology_ref.to_string()]);
    e
}

/// `s` with its first letter in capitals.
fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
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

/// Every corpus key required by ordinary Matins composition, derived from the composer's tables
/// for `office validate`.
pub fn required_keys() -> Vec<String> {
    let mut keys = std::collections::BTreeSet::new();
    let mut add = |k: &str| {
        keys.insert(k.to_string());
    };

    for k in [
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
        BLESSING_OTHER_GOSPEL,
        CHRISTMAS_BLESSINGS[0],
        CHRISTMAS_BLESSINGS[1],
        CHRISTMAS_EVE_VERSICLE,
        "proper/vigil-nativity/nocturn-2-chapter",
        "proper/vigil-nativity/nocturn-2-chapter-versicle",
        "ordinary/matins/lesser-martyrs-paschal",
        "ordinary/matins/lesser-martyr",
        "ordinary/matins/lesser-martyrs",
        "ordinary/matins/lesser-confessor",
        "ordinary/matins/lesser-doctor",
        "ordinary/matins/lesser-confessor-paschal",
        "ordinary/matins/lesser-doctor-paschal",
        "ordinary/matins/lesser-virgin-martyr",
        "ordinary/matins/lesser-virgin",
        "proper/saturday-office-bvm/absolution-matins",
        "proper/saturday-office-bvm/responsory-iii",
        "proper/saturday-office-bvm/responsory-iii-easter",
        TU_AUTEM,
        TE_DEUM,
        TE_DECET_LAUS,
        GOSPEL_RUBRIC,
        TENEBRAE_RUBRIC,
        TENEBRAE_OPENING_RUBRIC,
        TENEBRAE_CLOSING_RUBRIC,
        LESSON_PLACEHOLDER,
        RESPONSORY_PLACEHOLDER,
        GOSPEL_ANNOUNCEMENT,
        "ordinary/matins/opening-lips-rubric",
        "ordinary/matins/opening-lips",
        "ordinary/matins/common-paschal-saints-ant-13",
        "ordinary/matins/common-paschal-saints-versicle-3",
        "ordinary/matins/common-confessor-not-bishop-versicle-3",
        "ordinary/matins/common-holy-women-ant-13",
        "ordinary/matins/nocturn-1-antiphon-4-monday",
        "ordinary/matins/nocturn-1-antiphon-4-thursday",
        "ordinary/matins/nocturn-1-antiphon-paschal",
        "ordinary/matins/nocturn-2-antiphon-paschal",
        "ordinary/matins/nocturn-2-antiphon-3-friday-festal",
        "ordinary/matins/nocturn-2-versicle-sunday",
        "ordinary/matins/nocturn-3-versicle-sunday",
        "ordinary/matins/common-bvm-ant-11-advent",
        "ordinary/matins/nocturn-3-antiphon-advent",
        "ordinary/matins/nocturn-3-antiphon-sunday-septuagesima",
        "ordinary/matins/nocturn-2-chapter",
        "ordinary/matins/nocturn-2-chapter-versicle",
        "psalms/003",
        "psalms/076",
        "psalms/092",
        "psalms/095",
    ] {
        add(k);
    }

    for n in [2, 3, 5, 7] {
        for slot in ["nocturn-1-antiphon", "nocturn-2-antiphon", "lesson-i", "lesson-ii", "lesson-iii"] {
            add(&format!("proper/conception-bvm-octave-day-{n}/{slot}"));
        }
    }
    add("proper/conception-bvm-octave-day-5/nocturn-2-chapter");
    add("commons/blessed-virgin/versicle-lauds");
    for p in OCTAVE_WEEKS.iter().chain(POST_ASCENSION_FERIAS).map(|(_, p)| p).chain([&NATIVITY_SUNDAY_WEEKDAY_PSALMODY]) {
        for &key in p.n1_ants.iter().chain(p.n2_ants) {
            add(key);
        }
        for key in [p.chapter, p.chapter_versicle].into_iter().chain(p.versicles).chain(p.other_chapter_versicle.map(|(_, k)| k)) {
            add(key);
        }
    }
    for (_, prefix) in OCTAVE_WEEK_RESPONSORIES {
        for n in [1, 2, 3, 5, 6, 7, 9, 10, 11] {
            add(&format!("{prefix}/responsory-{}", roman_lesson(n)));
        }
    }
    for (id, slots) in OWN_NOCTURNS {
        for slot in *slots {
            add(&format!("proper/{id}/{slot}"));
        }
    }
    for k in BVM_BLESSINGS {
        add(k);
    }
    for month in 1..=12 {
        // The Breviary gives no March reading.
        if month != 3 {
            add(&format!("proper/saturday-office-bvm/lesson-iii-{month:02}"));
        }
    }
    for week in ["easter-sunday-3", "easter-sunday-4", "easter-sunday-5"] {
        for slot in ["responsory-i", "responsory-ii", "responsory-iii-resumed"] {
            add(&format!("proper/{week}/{slot}"));
        }
    }
    for &(_, key) in NATIVITY_WEEKDAY_SLOTS.iter().chain(EPIPHANY_SATURDAY_SLOTS) {
        add(key);
    }
    add(NATIVITY_WEEKDAY_CONTINUATION);
    add(EPIPHANY_SATURDAY_CONTINUATION);
    add("proper/nativity-sunday-within-octave/responsory-i");
    add("proper/nativity-sunday-within-octave/responsory-ii");
    for &(week, wd, _) in crate::lectionary::ADVENT_FESTAL_FERIAS {
        for slot in ["responsory-i", "responsory-ii", "responsory-iii-festal", "responsory-iv-festal"] {
            add(&format!("proper/{week}/{slot}-{}", weekday_slug(wd)));
        }
    }
    for p in FESTAL_PSALMODY.iter().map(|&(_, p)| p).chain(COMMON_PSALMODY.iter().map(|&(_, p)| p)) {
        for k in p.n1_psalms.into_iter().chain(p.n2_psalms).chain(p.n3_canticles) {
            add(k);
        }
        for &(k, _) in p.n1_ants.iter().chain(p.n2_ants) {
            add(k);
        }
        for k in [p.n1_versicle, p.n2_versicle, p.n3_ant, p.n3_versicle] {
            add(k);
        }
    }
    for &(k, _) in HOLY_WOMAN_N1_ANTS {
        add(k);
    }
    for nocturn in TENEBRAE_THURSDAY.iter().chain(&TENEBRAE_FRIDAY).chain(&TENEBRAE_SATURDAY) {
        for &(ant, psalm) in &nocturn.psalms {
            add(ant);
            add(psalm);
        }
        add(nocturn.versicle);
        if let Some(lessons) = nocturn.lesson_keys {
            for k in lessons {
                add(k);
            }
        }
    }
    for psalms in NOCTURN_1_WEEKDAY_PSALMS.iter().chain(&NOCTURN_2_WEEKDAY_PSALMS) {
        for k in psalms {
            add(k);
        }
    }
    for set in &NOCTURN_3_CANTICLE_SETS {
        for k in set {
            add(k);
        }
    }
    for triplet in [VERSICLES_ASCENSION, VERSICLES_PASCHAL, VERSICLES_ADVENT, VERSICLES_LENT, VERSICLES_PASSIONTIDE] {
        for k in triplet {
            add(k);
        }
    }
    for k in NOCTURN_1_WEEKDAY_VERSICLES {
        add(k);
    }

    const WEEKDAYS: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
    for wd in WEEKDAYS {
        add(&format!("ordinary/matins/invitatory-{wd}"));
        if wd != "sunday" {
            for n in 1..=3 {
                add(&format!("proper/epiphany/responsory-{}-{wd}", roman_lesson(n)));
            }
            for n in 1..=4 {
                add(&format!("seasonal/epiphany/responsory-{}-matins-{wd}", roman_lesson(n)));
            }
            add(&format!("ordinary/matins/hymn-{wd}"));
            add(&format!("ordinary/matins/short-lesson-{wd}"));
            add(&format!("ordinary/matins/short-responsory-{wd}"));
        }
    }
    add("ordinary/matins/short-lesson-paschal");
    add("ordinary/matins/short-responsory-paschal");

    for slug in [
        "advent",
        "advent-3",
        "christmas",
        "epiphany",
        "septuagesima",
        "lent-sunday",
        "passiontide",
        "easter",
        "paschal-feria",
        "ascension",
        "pentecost",
        "trinity",
        "corpus-christi",
        "common-apostles",
        "common-martyrs",
        "common-martyrs-pt",
        "common-confessors",
        "common-virgins",
        "common-holy-women",
        "common-dedication",
        "common-bvm",
        "saturday-bvm",
    ] {
        add(&format!("ordinary/matins/invitatory-{slug}"));
    }
    for slug in [
        "sunday-winter",
        "sunday-summer",
        "advent",
        "christmas",
        "epiphany",
        "lent",
        "passiontide",
        "easter",
        "ascension",
        "pentecost",
        "corpus-christi",
        "common-apostles",
        "common-apostles-pt",
        "common-martyr",
        "common-martyr-pt",
        "common-martyrs",
        "common-confessor",
        "common-confessor-mtv",
        "common-dedication",
        "common-bvm",
        "common-virgin-martyr",
        "common-virgin",
        "common-holy-women",
    ] {
        add(&format!("ordinary/matins/hymn-{slug}"));
    }
    for n in 1..=3 {
        add(&format!("ordinary/matins/absolution-{n}"));
    }
    for n in 1..=12 {
        add(&format!("ordinary/matins/blessing-{n}"));
        add(&format!("seasonal/epiphany/responsory-{}", roman_lesson(n)));
    }
    for suffix in ["saint", "saints", "bvm", "benedict", "saint-woman"] {
        add(&format!("ordinary/matins/blessing-11-{suffix}"));
    }
    for nocturn in 1..=2 {
        for idx in 1..=3 {
            for slug in WEEKDAYS.into_iter().chain(std::iter::once("advent")) {
                add(&format!("ordinary/matins/nocturn-{nocturn}-antiphon-{idx}-{slug}"));
            }
        }
    }
    for slug in [
        "advent",
        "confessor",
        "confessor-bishop",
        "epiphany",
        "holy-woman",
        "lent",
        "martyr",
        "martyr-pt",
        "martyrs",
        "paschal",
        "passiontide",
        "saturday-bvm",
        "virgin",
        "virgin-martyr",
    ] {
        add(&format!("ordinary/matins/nocturn-2-chapter-{slug}"));
    }
    for slug in
        ["advent", "confessor", "epiphany", "lent", "martyr", "martyr-pt", "martyrs", "paschal", "passiontide", "saturday-bvm", "virgin"]
    {
        add(&format!("ordinary/matins/nocturn-2-chapter-versicle-{slug}"));
    }

    keys.into_iter().collect()
}

#[cfg(test)]
#[path = "matins_tests.rs"]
mod tests;
