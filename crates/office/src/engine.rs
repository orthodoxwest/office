//! The Office engine: loads the corpus and hour definitions, dispatches to the hour composers, and
//! applies the passes every hour shares.

use std::collections::{HashMap, HashSet};

use calendar::traits::{self, octave_parent_id};
use calendar::{Category, DataSource, Decision, Feast, MoveableDates, Season};
use liturgy::{ElementType, GreatAntiphon, OfficeElement, OfficeHour, PrayerForm, VoiceSpan};

use crate::conclusion::apply_conclusion;
use crate::concurrence::VespersOwner;
use crate::day::Day;
use crate::hourdef::{HourElement, HourSection, parse_hour_definition, uses_triduum_form};
use crate::major::Scope;
use crate::prime::AfterPrime;
use crate::proper::{resolve_proper_collect_text, resolve_proper_text};
use crate::psalmody::{DOXOLOGY_REF_PER_OFFICE, VESPERS_OF_THE_DEAD_LABEL, psalm_doxology_ref, says_psalm_doxology};
use crate::texts::{OfficeTexts, load_texts};
use crate::{compline, lauds_psalmody, major, matins, minor, preces, prime, rubric, seasonal, vespers, voice};

pub use liturgy::{COMPOSABLE_HOURS, HOUR_NAMES};
pub const HOLY_SATURDAY_VESPERS_DEFINITION: &str = "vespers-holy-saturday";

/// Every hour definition file, including exceptional forms.
pub fn hour_definition_names() -> Vec<&'static str> {
    HOUR_NAMES
        .iter()
        .copied()
        .chain([HOLY_SATURDAY_VESPERS_DEFINITION, matins::MATINS_DEFINITION, matins::DEAD_MATINS_DEFINITION])
        .collect()
}

/// Per-composition choices. The default is private prayer with nothing after Prime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComposeOptions {
    pub form: PrayerForm,
    /// What follows Prime (a reader's setting).
    pub after_prime: AfterPrime,
}

impl Default for ComposeOptions {
    fn default() -> ComposeOptions {
        ComposeOptions { form: PrayerForm::Private, after_prime: AfterPrime::Nothing }
    }
}

/// The loaded corpus and hour definitions, immutable and shareable.
pub struct Engine {
    pub texts: OfficeTexts,
    definitions: HashMap<String, Vec<HourSection>>,
}

impl Engine {
    /// Loads everything under the data directory.
    pub fn load(src: &dyn DataSource) -> Result<Engine, String> {
        let texts = load_texts(src).map_err(|e| format!("loading text corpus: {e}"))?;
        if texts.scopes.is_none() {
            return Err(format!("missing required appointment scopes: {}", src.display_path("appointment-scopes.json")));
        }
        let mut definitions = HashMap::new();
        for name in hour_definition_names() {
            let rel = format!("office/{name}.txt");
            let path = src.display_path(&rel);
            let content = src.read(&rel)?.ok_or_else(|| format!("parsing {name} definition: {path} does not exist"))?;
            let sections = parse_hour_definition(&path, &content).map_err(|e| format!("parsing {name} definition: {e}"))?;
            definitions.insert(name.to_string(), sections);
        }
        Ok(Engine { texts, definitions })
    }

    /// Composes the named hour for the given day in the given prayer form.
    pub fn compose_hour(&self, hour_name: &str, day: &Day, moveable: &MoveableDates, form: PrayerForm) -> Result<OfficeHour, String> {
        self.compose_hour_with_options(hour_name, day, moveable, &ComposeOptions { form, after_prime: AfterPrime::Nothing })
    }

    /// Composes with the reader's choices. They stay local to this
    /// composition; the engine is unchanged.
    pub fn compose_hour_with_options(
        &self,
        hour_name: &str,
        day: &Day,
        moveable: &MoveableDates,
        options: &ComposeOptions,
    ) -> Result<OfficeHour, String> {
        self.compose(hour_name, day, moveable, options, Scope::Full)
    }

    /// The ordo needs only the condition of the section carrying Prime's Preces.
    pub(crate) fn prime_has_preces(&self, day: &Day, moveable: &MoveableDates) -> bool {
        self.definitions["prime"]
            .iter()
            .any(|s| s.has_element_type(&["preces"]) && (s.condition.is_empty() || s.condition_holds(day, Some(moveable), &self.texts)))
    }

    pub(crate) fn ordo_hour(&self, name: &str, day: &Day, moveable: &MoveableDates) -> Option<crate::summary::HourSummary> {
        let hour = self.compose(name, day, moveable, &ComposeOptions::default(), Scope::Ordo).ok()?;
        Some(crate::summary::summarize_hour(&hour))
    }

    fn compose(
        &self,
        hour_name: &str,
        day: &Day,
        moveable: &MoveableDates,
        options: &ComposeOptions,
        scope: Scope,
    ) -> Result<OfficeHour, String> {
        let form = options.form;
        if !COMPOSABLE_HOURS.contains(&hour_name) {
            return Err(format!("unknown hour: {hour_name}"));
        }
        let definition = match hour_name {
            "vespers" if vespers::is_holy_saturday_vespers(day) => HOLY_SATURDAY_VESPERS_DEFINITION,
            "matins" => matins::matins_definition(day),
            _ => hour_name,
        };
        let sections = &self.definitions[definition];
        let t = &self.texts;
        let composed = match hour_name {
            "matins" => Ok(matins::compose_matins(day, sections, t, Some(moveable))),
            "lauds" => major::compose_major_hour(day, sections, t, Some(moveable), &major::MajorHourOptions::lauds(), scope),
            "vespers" => vespers::compose_vespers(day, sections, t, Some(moveable), scope),
            "prime" => Ok(prime::compose_prime(day, sections, t, Some(moveable), options.after_prime)),
            "compline" => Ok(compline::compose_compline(day, sections, t, Some(moveable))),
            "terce" => Ok(minor::compose_minor_hour("Terce", day, sections, t, Some(moveable))),
            "sext" => Ok(minor::compose_minor_hour("Sext", day, sections, t, Some(moveable))),
            _ => Ok(minor::compose_minor_hour("None", day, sections, t, Some(moveable))),
        };
        let mut hour = composed.map_err(|e| format!("composing {hour_name}: {e}"))?;
        if definition == HOLY_SATURDAY_VESPERS_DEFINITION {
            hour.decisions.push(Decision::new(
                "context:office-form",
                "holy-saturday-vigil",
                "Diurnal pp. 360–361, Vespers apart from Mass",
            ));
        } else if definition == matins::DEAD_MATINS_DEFINITION {
            hour.decisions.push(Decision::new("context:office-form", "office-of-the-dead", "Diurnal pp. 81*–99*, three Nocturns"));
        }
        add_paschal_alleluias(&mut hour, day, hour_name);
        if scope == Scope::Full {
            crate::leader::apply_leader(&mut hour, form, t)?;
        }
        drop_empty_sections(&mut hour);
        // The ordo compares the final collect key, including aliases.
        canonicalize_source_refs(&mut hour, t);
        if scope == Scope::Full {
            collapse_uniform_antiphons(&mut hour);
            mark_psalm_doxologies(&mut hour);
            crate::posture::mark_postures(&mut hour, day, hour_name, form, moveable);
            let doubling = mark_announced_antiphons(&mut hour, day, hour_name);
            crate::unrepeated::mark_unrepeated_openings(&mut hour);
            crate::chant::attach_scores(&mut hour, t);
            append_context_decisions(&mut hour, day, hour_name, moveable);
            hour.decisions.push(doubling);
        }
        // A missing corpus entry is a composition failure, never rendered text:
        // the 28-year golden digest then fails before a regression ships.
        if let Some(marker) = hour.sections.iter().flat_map(|s| &s.elements).find_map(|e| unresolved_marker(&e.text)) {
            return Err(format!("composing {hour_name} for {}: unresolved text {marker}", day.date));
        }
        Ok(hour)
    }
}

/// Paschaltide's Alleluia on the texts that lack it. General Rubrics XXIV.7:
/// "at the end of every Antiphon is added Alleluia, when this word is not
/// found in them"; XXVII.3: "In Paschaltide, Alleluia is always added to
/// these Versicles" (after the Hymn at Lauds and Vespers, after the Chapter
/// at the Hours, and in a Commemoration, XXVII.1–2), "but it is not added to
/// the Versicles in the Preces at Prime and Compline, the Versicle Right dear
/// at Prime, or to the Verses of the Responsory". The Corpus writes most of
/// these alleluias already (the Commons' paschal forms, Diurnal p. 6* §3);
/// this supplies them where a text is borrowed from outside Paschaltide, as
/// the Apparition of St Michael takes its office from 29 September (2026
/// ordo, 8 May, "Ppr. Off. (609f)"). Our Lady's antiphon after the Hour has
/// its own seasonal form (XXIV.11), and the Office of the Dead none.
fn add_paschal_alleluias(hour: &mut OfficeHour, day: &Day, hour_name: &str) {
    if !day.is_paschaltide(hour_name) || crate::psalmody::is_office_of_the_dead(day) {
        return;
    }
    let has_alleluia = |s: &str| s.to_lowercase().contains("alleluia");
    let with_alleluia = |s: &str| {
        let body = s.trim_end().trim_end_matches(['.', ',', ';', ':']);
        if body.ends_with(['?', '!']) { format!("{body} Alleluia.") } else { format!("{body}, alleluia.") }
    };
    for elem in hour.sections.iter_mut().flat_map(|s| s.elements.iter_mut()) {
        if corpus::is_omitted(&elem.text) || elem.text.trim().is_empty() {
            continue;
        }
        let slot = elem.slot_ref.as_str();
        let antiphon = elem.kind == ElementType::Antiphon
            && (slot.starts_with("psalm-antiphon")
                || slot.starts_with("benedictus-antiphon")
                || slot.starts_with("magnificat-antiphon")
                || slot.starts_with("commemoration-antiphon"));
        let versicle = elem.kind == ElementType::Versicle
            && (slot == "versicle" || slot.starts_with("versicle-") || slot.starts_with("commemoration-versicle"));
        if antiphon && !has_alleluia(&elem.text) {
            elem.text = with_alleluia(&elem.text);
        } else if versicle {
            elem.text = elem
                .text
                .split('\n')
                .map(|line| {
                    let l = line.trim_start();
                    if (l.starts_with("V. ") || l.starts_with("R. ")) && !has_alleluia(l) { with_alleluia(line) } else { line.to_string() }
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
}

/// Review dependencies follow corpus aliases.
fn canonicalize_source_refs(hour: &mut OfficeHour, t: &OfficeTexts) {
    for section in &mut hour.sections {
        for elem in &mut section.elements {
            let original = if elem.source_refs.is_empty() && !elem.source_ref.is_empty() {
                vec![elem.source_ref.clone()]
            } else {
                elem.source_refs.clone()
            };
            let refs: Vec<String> = original.iter().map(|r| t.canonical_ref(r).unwrap_or(r).to_string()).collect();
            elem.source_refs = compact_refs(refs);
        }
    }
}

fn weekday_lower(day: &Day) -> String {
    day.date.weekday().name().to_lowercase()
}

fn append_context_decisions(hour: &mut OfficeHour, day: &Day, hour_name: &str, moveable: &MoveableDates) {
    let d = &mut hour.decisions;
    let add = |d: &mut Vec<Decision>, rule: &str, outcome: &str, detail: &str| d.push(Decision::new(rule, outcome, detail));
    add(d, "context:season", day.season.as_str(), "");
    add(d, "context:weekday", &weekday_lower(day), "");
    add(d, "occurrence", &day.resolution_rule, "");
    d.extend(day.occurrence_decisions.iter().cloned());
    match day.celebration.as_deref() {
        None => add(d, "context:office", "feria", ""),
        Some(c) => {
            add(d, "context:office", "celebration", &c.id);
            add(d, "context:rank", c.rank.as_str(), "");
            add(d, "context:category", c.category.map_or("", |c| c.as_str()), "");
        }
    }
    add(d, "context:commemorations", &day.commemorations.len().to_string(), "");
    match &day.within_octave_of {
        Some(o) => add(d, "context:octave", "within", o),
        None => add(d, "context:octave", "outside", ""),
    }
    if let Some(f) = &day.feria_commemoration {
        add(d, "context:feria-commemoration", "present", f.proper_id.as_deref().unwrap_or(""));
    }
    match hour_name {
        "prime" => add(d, "preces", preces::preces_disposition(Some(day), Some(moveable)).1, ""),
        "compline" => add(d, "preces", preces::preces_disposition(Some(&compline::compline_office_day(day)), Some(moveable)).1, ""),
        _ => {}
    }
    match hour_name {
        "vespers" => {
            let owner = match day.vespers.owner() {
                VespersOwner::NotApplicable => "not-applicable",
                VespersOwner::IIOfPreceding => "second-of-preceding",
                VespersOwner::IOfFollowing => "first-of-following",
            };
            add(d, "vespers:owner", owner, "");
            add(d, "vespers:rule", &day.vespers.rule, "");
            d.extend(day.vespers.decisions.iter().cloned());
            let office_day = vespers::vespers_office_day(day);
            append_evening_office_context_decisions(d, &office_day);
            add(d, "suffrage", preces::suffrage_disposition(Some(&office_day)).1, "");
            add_marian_decisions(d, &office_day, hour_name);
        }
        "lauds" => {
            add(d, "suffrage", preces::suffrage_disposition(Some(day)).1, "");
            add_marian_decisions(d, day, hour_name);
        }
        "compline" => {
            let office_day = compline::compline_office_day(day);
            append_evening_office_context_decisions(d, &office_day);
            add_marian_decisions(d, &office_day, hour_name);
        }
        _ => {}
    }
}

fn add_marian_decisions(d: &mut Vec<Decision>, day: &Day, hour_name: &str) {
    d.push(Decision::new("marian:selection", marian_antiphon_selection(day, hour_name), ""));
}

/// Describes the synthetic office day that drove Vespers or Compline.
fn append_evening_office_context_decisions(d: &mut Vec<Decision>, office_day: &Day) {
    let add = |d: &mut Vec<Decision>, rule: &str, outcome: &str, detail: &str| d.push(Decision::new(rule, outcome, detail));
    add(d, "office-context:season", office_day.season.as_str(), "");
    add(d, "office-context:weekday", &weekday_lower(office_day), "");
    match office_day.celebration.as_deref() {
        None => add(d, "office-context:office", "feria", ""),
        Some(c) => {
            add(d, "office-context:office", "celebration", &c.id);
            add(d, "office-context:rank", c.rank.as_str(), "");
            add(d, "office-context:category", c.category.map_or("", |c| c.as_str()), "");
        }
    }
    add(d, "office-context:commemorations", &office_day.commemorations.len().to_string(), "");
    match &office_day.within_octave_of {
        Some(o) => add(d, "office-context:octave", "within", o),
        None => add(d, "office-context:octave", "outside", ""),
    }
    add(d, "office-context:first-vespers", if office_day.first_vespers() { "yes" } else { "no" }, "");
}

/// Psalm groups "under one antiphon": within a run of psalm-bearing
/// sections, three or more consecutive equal antiphons keep only the first
/// and the last.
fn collapse_uniform_antiphons(hour: &mut OfficeHour) {
    let has_psalmody = |s: &liturgy::OfficeSection| s.elements.iter().any(|e| e.kind.is_psalmody());
    let mut start = 0;
    while start < hour.sections.len() {
        if !has_psalmody(&hour.sections[start]) {
            start += 1;
            continue;
        }
        let mut end = start;
        while end + 1 < hour.sections.len() && has_psalmody(&hour.sections[end + 1]) {
            end += 1;
        }
        let ants: Vec<(usize, usize)> = (start..=end)
            .flat_map(|si| {
                hour.sections[si].elements.iter().enumerate().filter(|(_, e)| e.kind == ElementType::Antiphon).map(move |(i, _)| (si, i))
            })
            .collect();
        let text = |p: (usize, usize)| &hour.sections[p.0].elements[p.1].text;
        let mut drop: HashSet<(usize, usize)> = HashSet::new();
        let mut lo = 0;
        while lo < ants.len() {
            let mut hi = lo;
            while hi + 1 < ants.len() && text(ants[hi + 1]) == text(ants[lo]) {
                hi += 1;
            }
            if hi - lo + 1 >= 3 {
                drop.extend(ants[lo + 1..hi].iter().copied());
            }
            lo = hi + 1;
        }
        if !drop.is_empty() {
            for (si, section) in (start..).zip(&mut hour.sections[start..=end]) {
                let elems = std::mem::take(&mut section.elements);
                section.elements = elems.into_iter().enumerate().filter(|(i, _)| !drop.contains(&(si, *i))).map(|(_, e)| e).collect();
            }
        }
        start = end + 1;
    }
}

/// Only a Double rite doubles antiphons (General Rubrics I.4, XXIV.8,
/// St. Benedict Breviary pp. 4, 25). A Sunday's own office and the later
/// Easter and Whit weekdays are Semidoubles even when given the precedence
/// of Doubles (#749). Low Sunday, Easter, Pentecost and Trinity are feasts
/// of the Lord, so they keep their Double rite.
fn antiphons_doubled(day: &Day, hour_name: &str) -> bool {
    if !matches!(hour_name, "lauds" | "vespers" | "matins") {
        return false;
    }
    let office_day = if hour_name == "vespers" { vespers::vespers_office_day(day) } else { day.clone() };
    office_day
        .celebration
        .as_deref()
        .is_some_and(|c| c.rank.is_double() && !traits::is_sunday(c) && !traits::is_semidouble_privileged_octave_day(c))
}

/// Flag the opening antiphons that are only announced. Vespers of the Dead
/// is said as a Double. The Great Antiphons are said entire before and after
/// Magnificat even on ferias (Monastic Diurnal p. 172).
fn mark_announced_antiphons(hour: &mut OfficeHour, day: &Day, hour_name: &str) -> Decision {
    if antiphons_doubled(day, hour_name) {
        return Decision::new("antiphon:doubling", "doubled", "");
    }
    let mut great_antiphon = false;
    for section in &mut hour.sections {
        if section.label == VESPERS_OF_THE_DEAD_LABEL {
            break;
        }
        for i in 1..section.elements.len() {
            if !section.elements[i].kind.is_psalmody() {
                continue;
            }
            let opening = &mut section.elements[i - 1];
            if opening.kind == ElementType::Antiphon {
                if GreatAntiphon::from_source_ref(&opening.source_ref).is_some() {
                    great_antiphon = true;
                } else {
                    opening.announce = true;
                }
            }
        }
    }
    if great_antiphon {
        Decision::new("antiphon:doubling", "mixed", "Psalm antiphons announced, Great O antiphon doubled (Diurnal p. 172)")
    } else {
        Decision::new("antiphon:doubling", "announced", "")
    }
}

/// A doxology directly after a psalm or canticle is a psalm doxology.
fn mark_psalm_doxologies(hour: &mut OfficeHour) {
    for section in &mut hour.sections {
        for i in 1..section.elements.len() {
            if section.elements[i].kind == ElementType::Doxology && section.elements[i - 1].kind.is_psalmody() {
                section.elements[i].kind = ElementType::PsalmDoxology;
            }
        }
    }
}

/// Resolves a plain element by looking up its text.
pub fn resolve_element(elem: &HourElement, t: &OfficeTexts) -> OfficeElement {
    let mut text = t.get(&elem.reference).to_string();
    if text.is_empty() {
        text = format!("[Text not found: {}]", elem.reference);
    }
    // A Pater answered "But deliver us from evil." omits its final Amen
    // (Diurnal pp. 10, 42, 86, 122, 151; #671).
    if matches!(elem.kind.as_str(), "partly-secret-prayer" | "corporate-lord-prayer" | "partly-secret-lord-prayer")
        && elem.reference.ends_with("/our-father")
        && let Some(stripped) = text.strip_suffix(" Amen.")
    {
        text = stripped.to_string();
    }
    let kind = map_element_type(&elem.kind);
    let label = match elem.kind.as_str() {
        "canticle" => canticle_label(&elem.reference, &text),
        kind => format_label(kind, &elem.reference),
    };
    let with_source = |mut e: OfficeElement| {
        e.source_ref = elem.reference.clone();
        e.source_refs = vec![elem.reference.clone()];
        e
    };
    if kind == ElementType::Chapter {
        let (r, body) = extract_chapter_ref(&text);
        let mut e = OfficeElement::new(ElementType::Chapter, body);
        e.label = r;
        return with_source(e);
    }
    if kind == ElementType::Preces {
        let mut e = OfficeElement::new(ElementType::Preces, text);
        e.label = "Preces".to_string();
        return with_source(e);
    }
    let mut oe = OfficeElement::new(kind, text);
    oe.label = label;
    oe = with_source(oe);
    if kind.is_psalmody() {
        oe.incipit = t.incipit(&elem.reference).unwrap_or("").to_string();
    }
    match elem.kind.as_str() {
        "officiant-greeting" => oe.leader_slot = "greeting".to_string(),
        "officiant-confession" => oe.leader_slot = "confession".to_string(),
        "officiant-opening" => oe.leader_slot = "opening".to_string(),
        "marian-rubric" => oe.leader_slot = "marian-kneeling".to_string(),
        "officiant-blessing" => oe.leader_slot = "chapter-blessing".to_string(),
        "secret-prayer" => oe.voice = voice::build_prayer_voice(&elem.reference, &oe.text, false),
        // The Triduum's concluding Our Father is entirely silent (p. 313).
        "silent-prayer" => oe.voice = vec![VoiceSpan::new(oe.text.clone(), false, None)],
        "partly-secret-prayer" => oe.voice = voice::build_prayer_voice(&elem.reference, &oe.text, true),
        "corporate-lord-prayer" => oe.voice = voice::build_corporate_lord_prayer_voice(&elem.reference, &oe.text, false),
        "partly-secret-lord-prayer" => oe.voice = voice::build_corporate_lord_prayer_voice(&elem.reference, &oe.text, true),
        "rubric" => oe.rubric_spans = rubric::build_rubric_spans(&elem.reference, &oe.text),
        _ => {}
    }
    oe
}

/// The seasonal Marian antiphon slug for this hour. Its boundaries fall at
/// hours of the civil day the hour is said on, so I Vespers keeps its eve.
fn marian_antiphon_selection(day: &Day, hour_name: &str) -> &'static str {
    let civil = day.civil_date();
    seasonal::marian_antiphon(civil, hour_name, &MoveableDates::compute(civil.year()))
}

fn resolve_marian_element(day: &Day, hour_name: &str, t: &OfficeTexts) -> OfficeElement {
    let key = marian_antiphon_selection(day, hour_name);
    let r = format!("ordinary/marian/{key}");
    let mut text = t.get(&r).to_string();
    if text.is_empty() {
        text = format!("[Text not found: {r}]");
    }
    let mut oe = OfficeElement::new(ElementType::Antiphon, text);
    oe.label = compline::marian_label(key).to_string();
    oe.slot_ref = "marian-antiphon".to_string();
    oe.source_ref = r.clone();
    oe.source_refs = vec![r];
    oe
}

/// Resolves and appends an element unless the corpus omits it.
pub fn append_hour_element(elems: &mut Vec<OfficeElement>, day: &Day, hour_name: &str, elem: &HourElement, t: &OfficeTexts) {
    append_resolved(elems, resolve_hour_element(day, hour_name, elem, t));
}

/// Appends an already-resolved element unless it is an omission.
pub fn append_resolved(elems: &mut Vec<OfficeElement>, oe: OfficeElement) {
    if !corpus::is_omitted(&oe.text) {
        elems.push(oe);
    }
}

fn drop_empty_sections(hour: &mut OfficeHour) {
    hour.sections.retain(|s| !s.elements.is_empty());
}

fn element(kind: ElementType, text: String, slot_ref: &str, src: &str) -> OfficeElement {
    let mut e = OfficeElement::new(kind, text);
    e.slot_ref = slot_ref.to_string();
    e.source_ref = src.to_string();
    e.source_refs = compact_refs(vec![src.to_string()]);
    e
}

/// Resolves an hour element, with proper resolution for the `proper-*` types.
/// An omitted element resolves with the omission marker as its text.
pub fn resolve_hour_element(day: &Day, hour_name: &str, elem: &HourElement, t: &OfficeTexts) -> OfficeElement {
    let r = elem.reference.as_str();
    match elem.kind.as_str() {
        "marian" => {
            if r == "seasonal" {
                resolve_marian_element(day, hour_name, t)
            } else {
                resolve_element(elem, t)
            }
        }
        "marian-rubric" => {
            let civil = day.civil_date();
            if seasonal::marian_antiphon_said_kneeling(civil, hour_name, &MoveableDates::compute(civil.year())) {
                resolve_element(elem, t)
            } else {
                let mut e = OfficeElement::new(ElementType::Rubric, corpus::OMIT_MARKER);
                e.slot_ref = r.to_string();
                e
            }
        }
        "gloria-patri" => {
            if !says_psalm_doxology(day, hour_name) {
                let mut e = OfficeElement::new(ElementType::Doxology, corpus::OMIT_MARKER);
                e.slot_ref = r.to_string();
                return e;
            }
            if r == DOXOLOGY_REF_PER_OFFICE {
                return resolve_element(&HourElement::new(&elem.kind, psalm_doxology_ref(day)), t);
            }
            resolve_element(elem, t)
        }
        "proper-antiphon" => {
            // Diurnal pp. 652–654: the weekday psalms of Prime and the
            // Little Hours of the Dead are said without antiphons.
            if crate::psalmody::is_office_of_the_dead(day) && matches!(hour_name, "prime" | "terce" | "sext" | "none") {
                return OfficeElement::new(ElementType::Antiphon, corpus::OMIT_MARKER);
            }
            let (mut text, mut src) = resolve_proper_text(day, hour_name, r, t);
            if hour_name == "lauds" && r.starts_with("psalm-antiphon-") && lauds_psalmody::uses_weekday_lauds_psalmody(day, t) {
                (text, src) = lauds_psalmody::weekday_lauds_antiphon(day, r, t);
                if text.is_empty() {
                    text = format!("[Weekday Lauds antiphon not found: {src}]");
                }
            }
            element(ElementType::Antiphon, text, r, &src)
        }
        "proper-opening-acclamation" => {
            // Diurnal p. 235: Alleluia is said for the last time at Vespers
            // of the Saturday before Septuagesima, and Compline begins the
            // season's "Praise be to thee", even when the Saturday's own
            // feast (St Matthias, 2035) keeps the day in the season before.
            let eve_key = match hour_name {
                _ if r != "alleluia" || !day.is_septuagesima_eve() => None,
                "vespers" => Some("ordinary/shared/alleluia"),
                "compline" => Some("seasonal/septuagesima/alleluia"),
                _ => None,
            };
            let (text, src) = match eve_key {
                Some(key) => (t.get(key).to_string(), key.to_string()),
                None => resolve_proper_text(day, hour_name, r, t),
            };
            element(ElementType::OpeningAcclamation, text, r, &src)
        }
        "proper-collect" => {
            let (text, src) = resolve_proper_collect_text(day, hour_name, t);
            let body = text.trim_end_matches('\n').to_string();
            // The collect of the day is always concluded (XXXIII.5).
            let (text, refs) = apply_conclusion(&text, &src, t);
            let mut e = element(ElementType::Collect, text.clone(), "collect", &src);
            e.source_refs = compact_refs(refs.clone());
            if uses_triduum_form(day, hour_name) && refs.len() == 2 {
                // The body is said "in a like voice"; the conclusion is silent
                // with no aloud response (Diurnal p. 313).
                let conclusion = text.strip_prefix(&format!("{body}\n")).unwrap_or(&text).replace("\nR. Amen.", "\nAmen.");
                e.text = format!("{body}\n{conclusion}");
                e.voice = vec![VoiceSpan::new(format!("{body}\n"), true, None), VoiceSpan::new(conclusion, false, None)];
            }
            e
        }
        "proper-hymn" => {
            let (mut text, mut src) = resolve_proper_text(day, hour_name, r, t);
            if corpus::is_omitted(&text) {
                return element(ElementType::Hymn, text, r, &src);
            }
            // Diurnal p. 34*: a feast marked m.t.v. sings the Confessor's
            // hymn with its first stanza's last lines changed, which the
            // Common keeps beside the hymn as `<hymn>-mtv`.
            if let Some(c) = day.celebration.as_deref()
                && c.hymn_mtv.applies(day.first_vespers() && hour_name == "vespers")
                && let Some(key) = t.canonical_ref(&src).map(|k| format!("{k}-mtv"))
                && !t.get(&key).is_empty()
            {
                text = t.get(&key).to_string();
                src = key;
            }
            let mut refs = vec![src.clone()];
            // A proper `hymn-doxology` entry is the feast's own ending for
            // hymns of the metre (Our Lady of Sorrows, Diurnal pp. 505, 602);
            // @omit marks a hymn whose ending "is never changed".
            let (own_dox, own_ref) = resolve_proper_text(day, hour_name, "hymn-doxology", t);
            let is_found = |r: &str| r.starts_with("seasonal/") || r.starts_with("proper/");
            let (dox, dox_ref) = match own_ref.starts_with("proper/") {
                true => (own_dox, own_ref),
                // A season's "never changed" mark (@omit) speaks for the
                // season's own hymn, not a saint's that falls in it.
                false => match hymn_doxology(day, hour_name, t) {
                    seasonal if is_found(&seasonal.1) && (src.starts_with("seasonal/") || !corpus::is_omitted(&seasonal.0)) => seasonal,
                    seasonal => commemorated_hymn_doxology(day, hour_name, t).unwrap_or(seasonal),
                },
            };
            let found = is_found(&dox_ref);
            if found && !corpus::is_omitted(&dox) && has_common_metre_ending(&text) {
                text = substitute_hymn_doxology(&text, &dox);
                refs.push(dox_ref);
            }
            let (title, body) = corpus::lines::split_hymn_title(&text);
            let mut e = OfficeElement::new(ElementType::Hymn, body);
            e.label = title.to_string();
            e.slot_ref = r.to_string();
            e.source_ref = src;
            e.source_refs = compact_refs(refs);
            e
        }
        "proper-responsory" => {
            let (text, src) = resolve_proper_text(day, hour_name, r, t);
            element(ElementType::Response, text, r, &src)
        }
        "proper-short-responsory" => {
            let (text, src) = resolve_proper_text(day, hour_name, r, t);
            element(ElementType::ShortResponsory, text, r, &src)
        }
        "proper-versicle" => {
            let (text, src) = resolve_proper_text(day, hour_name, r, t);
            element(ElementType::Versicle, text, r, &src)
        }
        "proper-chapter" => {
            let (text, src) = resolve_proper_text(day, hour_name, r, t);
            let (label, body) = extract_chapter_ref(&text);
            let mut e = element(ElementType::Chapter, body, r, &src);
            e.label = label;
            e
        }
        "versicle" if r == BENEDICAMUS_REF && says_paschal_benedicamus(day, hour_name) => {
            resolve_element(&HourElement::new(&elem.kind, BENEDICAMUS_ALLELUIA_REF), t)
        }
        _ => resolve_element(elem, t),
    }
}

pub(crate) const BENEDICAMUS_REF: &str = "shared/leader/benedicamus-domino";
const BENEDICAMUS_ALLELUIA_REF: &str = "shared/formulas/benedicamus-domino-alleluia";

/// Diurnal p. 365: "Let us bless the Lord, alleluia, alleluia" at Lauds and
/// Vespers from Easter Day "only through Lauds of Saturday before Low
/// Sunday"; that Saturday's Vespers are I Vespers of Low Sunday (2026 ordo
/// p. 18).
fn says_paschal_benedicamus(day: &Day, hour_name: &str) -> bool {
    let easter = MoveableDates::compute(day.date.year()).easter;
    matches!(hour_name, "lauds" | "vespers") && day.date >= easter && day.date < easter.add_days(7)
}

/// The seasonal hymn ending (Diurnal p. 3). Eastertide's "To thee who, dead,
/// again dost live" ends "all Hymns of the same metre through None of the
/// Vigil of the Ascension, except those which have a proper Ending" (p. 364),
/// then the Ascensiontide ending until Pentecost, and the Pentecost ending
/// through its Octave. I Vespers and Compline belong to the following day's
/// office.
fn hymn_doxology_ref(day: &Day) -> &'static str {
    let dates = MoveableDates::compute(day.date.year());
    match day.season {
        Season::Easter if day.date >= dates.ascension => "hymn-doxology-ascension",
        Season::Easter => "hymn-doxology-easter",
        Season::Pentecost if day.date < dates.pentecost.add_days(7) => "hymn-doxology-pentecost",
        Season::Advent
        | Season::Christmas
        | Season::Epiphany
        | Season::Septuagesima
        | Season::Lent
        | Season::Passiontide
        | Season::Pentecost => "hymn-doxology",
    }
}

/// General Rubrics XXIII.4: "All honour, laud, and glory be, O Jesu,
/// Virgin-born, to thee" ends the hymns (b) on Corpus Christi and throughout
/// its Octave, and (c) "whenever the Office is of Blessed Mary", as the
/// Diurnal repeats on her feasts and at the Saturday Office (pp. 414, 448,
/// 69*). Paschaltide keeps its own ending (2026 ordo p. 64, the Saturday
/// Office "Easter dox."; XXIII.4(c) says "even in Paschaltide", ruling
/// pending in #635), and so does Advent, when the Office is of the Season
/// (XXIII.10; Diurnal p. 448), which the owner's category already excludes.
/// A saint's feast or a Sunday within these Octaves keeps the ordinary
/// ending, as the ordos print it (St Joachim, 2023–2026), though XXIII.4
/// gives saints' hymns the Octave's ending (ruling pending in #635).
fn hymn_doxology(day: &Day, hour_name: &str, t: &OfficeTexts) -> (String, String) {
    const NATIVITY: &str = "seasonal/christmas/hymn-doxology";
    let reference = hymn_doxology_ref(day);
    if reference == "hymn-doxology" && day.celebration.as_deref().is_some_and(is_of_our_lady_or_corpus_christi) {
        return (t.get(NATIVITY).to_string(), NATIVITY.to_string());
    }
    // XXIII.5, Diurnal p. 3: the Epiphany ending is said "on Epiphany and
    // throughout the Octave", through 13 January (2026 ordo, "Epiph. dox."
    // through the Octave Day only); afterwards the hymns keep their own (#636).
    if day.season == Season::Epiphany && (day.date.month(), day.date.day()) > (1, 13) {
        return (String::new(), String::new());
    }
    resolve_proper_text(day, hour_name, reference, t)
}

/// A Common's hymn at Matins with the ending its day's hymns take (XXIII.4–5): the Christmas
/// ending on St Stephen's day ("Hymn as in the Common, but with Christmas Doxology", St. Benedict
/// Breviary p. 166), the Epiphany's through its Octave, Our Lady's on her feasts. `None` when the
/// hymn keeps its own.
pub(crate) fn common_hymn_with_days_ending(day: &Day, hymn: &str, t: &OfficeTexts) -> Option<(String, String)> {
    let (dox, dox_ref) = hymn_doxology(day, "matins", t);
    let found = dox_ref.starts_with("seasonal/") || dox_ref.starts_with("proper/");
    (found && !corpus::is_omitted(&dox) && has_common_metre_ending(hymn)).then(|| (substitute_hymn_doxology(hymn, &dox), dox_ref))
}

/// General Rubrics XXIII.10: "if the Office of the day lacks a proper Hymn
/// ending, the ending is taken from the first commemorated Office from among
/// the others which has a proper ending. This is observed at I and II Vespers
/// and at the Compline following them, so that the Hymn ending of any Feast
/// ... is not used if the Commemoration itself is omitted at Vespers. If
/// there is no proper Hymn ending, even of a commemorated Office, then it is
/// taken from an occurring Common Octave or from the Season." The caller asks
/// only when neither the office nor the season gives an ending, so the
/// seasonal endings of Christmas, the Epiphany Octave and Paschaltide stand
/// (XXIII.4–8). Lauds and the Hours through None take the commemorations of
/// Lauds; Vespers and the Compline after it those of Vespers (Diurnal p. 505:
/// Our Lady of Sorrows commemorated on the Friday after Passion Sunday ends
/// the Hymns "at Compline and at the Hours through None"). A commemorated
/// feast's ending is its own `hymn-doxology`, or Our Lady's (XXIII.4(c)),
/// which is never used in Advent. A day within an Octave is not counted: a
/// saint's feast within Our Lady's or Corpus Christi's Octave keeps the
/// ordinary ending as the ordos print it (St Joachim, 2023–2026; ruling
/// pending in #635).
fn commemorated_hymn_doxology(day: &Day, hour_name: &str, t: &OfficeTexts) -> Option<(String, String)> {
    const NATIVITY: &str = "seasonal/christmas/hymn-doxology";
    if crate::psalmody::is_office_of_the_dead(day) {
        return None;
    }
    let comms = match hour_name {
        "vespers" | "compline" => day.commemorations.clone(),
        _ => calendar::commemoration::lauds_commemorations(&day.cal),
    };
    comms.iter().find_map(|c| {
        if octave_parent_id(c).is_some() || crate::proper::is_synthesized_feria(c) {
            return None;
        }
        for id in crate::proper::feast_proper_ids(c) {
            let key = format!("proper/{id}/hymn-doxology");
            let text = t.get(&key);
            if !text.is_empty() {
                return (!corpus::is_omitted(text)).then(|| (text.to_string(), key));
            }
        }
        (is_of_our_lady_or_corpus_christi(c) && day.season != Season::Advent).then(|| (t.get(NATIVITY).to_string(), NATIVITY.to_string()))
    })
}

/// The Sunday within the Octave of Corpus Christi is always the II Sunday
/// after Pentecost, whose octave context may name SS Peter and Paul instead.
fn is_of_our_lady_or_corpus_christi(c: &Feast) -> bool {
    const CORPUS_CHRISTI: &str = "corpus-christi";
    c.is_category(Category::BlessedVirgin)
        || [CORPUS_CHRISTI, "pentecost-sunday-2"].contains(&c.id.as_str())
        || octave_parent_id(c) == Some(CORPUS_CHRISTI)
}

/// The seasonal endings are iambic dimeter quatrains and replace only an
/// ending of that metre: four lines of about eight syllables. Sapphic
/// (11.11.11.5), trochaic (8.7.8.7.8.7) and shorter-lined hymns keep theirs.
fn has_common_metre_ending(hymn: &str) -> bool {
    let Some(body) = hymn.trim().strip_suffix("Amen.") else { return false };
    let Some(stanza) = body.trim_end().rsplit("\n\n").next() else { return false };
    let lines: Vec<&str> = stanza.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.len() == 4 && lines.iter().all(|l| (7..=9).contains(&syllables(l)))
}

/// A rough English syllable count: vowel groups per word, less a silent
/// final "e", "es" or "ed". Close enough to tell 8 from 6 or 11.
fn syllables(line: &str) -> usize {
    line.split(|c: char| !c.is_ascii_alphabetic() && c != '\'' && c != '\u{2019}')
        .map(|w| w.to_ascii_lowercase().replace(['\'', '\u{2019}'], ""))
        .filter(|w| !w.is_empty())
        .map(|w| {
            let is_vowel = |c: char| "aeiouy".contains(c);
            let mut groups = 0;
            let mut prev = false;
            for c in w.chars() {
                let v = is_vowel(c);
                if v && !prev {
                    groups += 1;
                }
                prev = v;
            }
            let silent = (w.ends_with('e') && !w.ends_with("le") && !w.ends_with("ee"))
                || (w.ends_with("es") && !["ses", "xes", "zes", "ches", "shes", "ces", "ges"].iter().any(|s| w.ends_with(s)))
                || (w.ends_with("ed") && !w.ends_with("ted") && !w.ends_with("ded"));
            if silent && groups > 1 { groups - 1 } else { groups.max(1) }
        })
        .sum()
}

/// De-duplicates refs, dropping empty ones, keeping first occurrences.
pub fn compact_refs(refs: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    refs.into_iter().filter(|r| !r.is_empty() && seen.insert(r.clone())).collect()
}

fn map_element_type(kind: &str) -> ElementType {
    match kind {
        "psalm" => ElementType::Psalm,
        "canticle" => ElementType::Canticle,
        "hymn" | "proper-hymn" => ElementType::Hymn,
        "antiphon" | "marian" | "proper-antiphon" => ElementType::Antiphon,
        "versicle" | "officiant-greeting" | "officiant-opening" | "officiant-blessing" | "proper-versicle" => ElementType::Versicle,
        "response" | "proper-responsory" => ElementType::Response,
        "prayer" | "secret-prayer" | "silent-prayer" | "partly-secret-prayer" | "officiant-confession" => ElementType::Prayer,
        "corporate-lord-prayer" | "partly-secret-lord-prayer" => ElementType::CorporateLordPrayer,
        "preces" => ElementType::Preces,
        "gloria-patri" => ElementType::Doxology,
        "chapter" | "proper-chapter" => ElementType::Chapter,
        "collect" | "proper-collect" => ElementType::Collect,
        "blessing" => ElementType::Blessing,
        "proper-opening-acclamation" => ElementType::OpeningAcclamation,
        "proper-short-responsory" => ElementType::ShortResponsory,
        "responsory" => ElementType::Responsory,
        "lesson" => ElementType::Lesson,
        "invitatory" => ElementType::Invitatory,
        "dialogue" => ElementType::Dialogue,
        // Unknown types (and "commemorations") are rubrics.
        _ => ElementType::Rubric,
    }
}

/// A label from the ref's last path component: "Psalm 66 (67)", or a
/// title-cased hymn name. A canticle's label is its name from its text.
pub(crate) fn format_label(kind: &str, reference: &str) -> String {
    let name = reference.rsplit('/').next().unwrap_or("").replace('-', " ");
    match kind {
        "psalm" => psalm_label(&name),
        "canticle" | "hymn" => calendar::builder::title_case(&name),
        _ => String::new(),
    }
}

/// A canticle's label: the name its title block gives it, as the Diurnal names
/// it ("The Song of Moses"), else one made from its key. The words are joined
/// by no-break spaces, so a line too short for the name and its incipit moves
/// the incipit down rather than breaking the name; a name wider than a phone's
/// line may break after a "the" within it, as the Diurnal breaks "The Song of
/// the Three / Children" (p. 35).
pub fn canticle_label(reference: &str, text: &str) -> String {
    let title = corpus::lines::parse_psalm(text).title;
    if title.is_empty() {
        return format_label("canticle", reference);
    }
    let words: Vec<&str> = title.split_whitespace().collect();
    let mut label = String::with_capacity(title.len() + words.len());
    for (i, word) in words.iter().enumerate() {
        if i > 0 {
            label.push(if words[i - 1] == "the" { ' ' } else { '\u{a0}' });
        }
        label.push_str(word);
    }
    label
}

/// A psalm's label from its corpus name ("067", "018a", "119 i"): the
/// Septuagint (Vulgate) number first, as the Orthodox and Latin books number
/// the psalms, then the Coverdale psalter's Hebrew number in parentheses when
/// it differs ("Psalm 66 (67)"; "Psalm 4"). The parentheses keep the part a
/// split psalm carries in our psalter, so the reader with a Prayer Book finds
/// it ("Psalm 147 (147b)"). The numbers are joined by no-break spaces. The
/// joins and splits are those recorded in
/// data/latin-incipits.txt. Public: a printed book built on the engine names
/// psalms by its Septuagint number.
pub fn psalm_label(name: &str) -> String {
    let name = name.trim_start_matches('0');
    let digits = name.find(|c: char| !c.is_ascii_digit()).unwrap_or(name.len());
    let (number, part) = name.split_at(digits);
    let Ok(n) = number.parse::<u32>() else {
        return format!("Psalm {}", if name.is_empty() { "0" } else { name });
    };
    let hebrew = format!("{n}{part}");
    let greek = match (n, part) {
        (10, _) => format!("9{part}"),
        (11..=113 | 117..=146, _) => format!("{}{part}", n - 1),
        (114 | 115, _) => format!("113{part}"),
        // Hebrew 116 and 147 are each two psalms in the Septuagint, which our
        // halves follow.
        (116, "a") => "114".to_string(),
        (116, "b") => "115".to_string(),
        (116, _) => format!("114–115{part}"),
        (147, "a") => "146".to_string(),
        (147, "b") => "147".to_string(),
        (147, _) => format!("146–147{part}"),
        _ => hebrew.clone(),
    };
    // The numbers hold together, so a narrow column never strands the Hebrew
    // number, or a section's numeral, at the head of a line of its own.
    let number = if greek == hebrew { greek } else { format!("{greek} ({hebrew})") };
    format!("Psalm {}", number.replace(' ', "\u{a0}"))
}

/// A leading "!" line is the chapter's scripture reference.
pub(crate) fn extract_chapter_ref(text: &str) -> (String, String) {
    if let Some((first, rest)) = text.split_once('\n') {
        let first = first.trim();
        if let Some(r) = first.strip_prefix('!') {
            return (r.to_string(), rest.trim().to_string());
        }
    }
    (String::new(), text.to_string())
}

/// Replaces a hymn's final verse stanza and closing Amen with the complete
/// seasonal doxology. Amen may stand alone after a blank line.
pub(crate) fn substitute_hymn_doxology(hymn: &str, doxology: &str) -> String {
    let Some(without_amen) = hymn.trim().strip_suffix("Amen.") else {
        return hymn.to_string();
    };
    // Find the verse stanza before the Amen, not an Amen-only final block.
    let trimmed = without_amen.trim_end();
    match trimmed.rfind("\n\n") {
        None => hymn.to_string(),
        Some(i) => format!("{}{}", &trimmed[..i + 2], doxology.trim()),
    }
}

/// The first "[… not found: …]" marker in rendered text. The composer renders
/// such a marker when no corpus text resolves, and `compose_hour_with_options`
/// turns the first one into an error.
pub fn unresolved_marker(text: &str) -> Option<&str> {
    let mid = text.find(" not found: ")?;
    let start = text[..mid].rfind('[')?;
    let end = mid + text[mid..].find(']')?;
    Some(&text[start..=end])
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod behavior_tests;
