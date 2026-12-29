//! Proper text resolution: feast proper, Common, weekly temporal texts, seasonal default, weekday
//! ordinary, ordinary, shared.

use calendar::{Category, Date, Feast, MoveableDates, Season, Weekday};

use crate::day::Day;
use crate::texts::OfficeTexts;

/// Strips a trailing "-N" numeric suffix ("psalm-antiphon-2" → "psalm-antiphon").
pub fn base_proper_ref(reference: &str) -> &str {
    let b = reference.as_bytes();
    let mut i = b.len();
    while i > 0 && b[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i > 0 && i < b.len() && b[i - 1] == b'-' {
        return &reference[..i - 1];
    }
    reference
}

pub fn ref_candidates(reference: &str) -> Vec<String> {
    let base = base_proper_ref(reference);
    if base == reference { vec![reference.to_string()] } else { vec![reference.to_string(), base.to_string()] }
}

pub fn hour_ref_candidates(hour_name: &str, reference: &str) -> Vec<String> {
    ref_candidates(reference).into_iter().map(|c| format!("{c}-{hour_name}")).collect()
}

/// The proper IDs to try for a feast, in order.
pub fn feast_proper_ids(feast: &Feast) -> Vec<String> {
    if feast.id.is_empty() {
        return Vec::new();
    }
    match &feast.proper_id {
        Some(p) if *p != feast.id => {
            // Days within an octave try day-specific texts, then the set,
            // then the parent; other redirects win outright.
            if let Some(i) = feast.id.find("-octave-day")
                && i > 0
            {
                return vec![feast.id.clone(), p.clone(), feast.id[..i].to_string()];
            }
            vec![p.clone(), feast.id.clone()]
        }
        _ => vec![feast.id.clone()],
    }
}

pub fn feast_proper_ids_opt(feast: Option<&Feast>) -> Vec<String> {
    feast.map(feast_proper_ids).unwrap_or_default()
}

/// An engine-generated feria with no proper of its own.
pub fn is_synthesized_feria(feast: &Feast) -> bool {
    feast.id == "privileged-lenten-feria" || feast.id == calendar::model::FERIA_COMMEMORATION_ID
}

/// An ordinary numbered Sunday after Epiphany or Pentecost (resumed and
/// anticipated included), excluding those always within an octave.
pub fn is_per_annum_sunday(f: Option<&Feast>) -> bool {
    let Some(f) = f else { return false };
    if !f.is_category(Category::Sunday) {
        return false;
    }
    // The Sunday within the Octave of the Epiphany redirects to its proper
    // `epiphany-sunday-within-octave` ahead of its own id, so every id is
    // checked for the exclusion before any is matched: anticipated on the
    // Saturday, its Friday I Vespers take its own Magnificat antiphon
    // (Diurnal p. 229; the 2019 ordo commemorates the Sunday with it) (#646).
    let ids = feast_proper_ids(f);
    if ids.iter().any(|id| id == "epiphany-sunday-1" || id == "pentecost-sunday-2") {
        return false;
    }
    ids.iter().any(|id| id.starts_with("epiphany-sunday-") || id.starts_with("pentecost-sunday-"))
}

/// The first non-empty text among `prefix + reference`.
pub fn first_text<S: AsRef<str>>(t: &OfficeTexts, prefix: &str, refs: &[S]) -> (String, String) {
    for r in refs {
        let key = format!("{prefix}{}", r.as_ref());
        let text = t.get(&key);
        if !text.is_empty() {
            return (text.to_string(), key);
        }
    }
    (String::new(), String::new())
}

/// A weekday appointment within a season, above the season's shared text.
pub fn lookup_seasonal_text(day: &Day, hour_name: &str, reference: &str, t: &OfficeTexts) -> (String, String) {
    let prefix = format!("seasonal/{}/", day.season);
    let weekday = day.civil_weekday_name();
    for candidate in hour_ref_candidates(hour_name, reference) {
        let key = format!("{prefix}{candidate}-{weekday}");
        let text = t.get(&key);
        if !text.is_empty() {
            return (text.to_string(), key);
        }
    }
    lookup_section_text(&prefix, None, hour_name, reference, t)
}

pub(crate) fn season_ref_candidates(refs: &[String], season: Option<Season>) -> Vec<String> {
    match season {
        None => Vec::new(),
        Some(s) => refs.iter().map(|r| format!("{r}-{s}")).collect(),
    }
}

/// Resolves a section within one tier: the hour's own text (its seasonal
/// form first), then the generic text's seasonal form, then the generic. A
/// seasonal form varies the text it qualifies, so it never displaces a text
/// the hour takes in that one's place: Vespers of a Confessor Bishop omit
/// Lauds' fourth antiphon (Diurnal pp. 33*, 39*), in Septuagesima and Lent
/// as at other times (#663).
pub fn lookup_section_text(prefix: &str, season: Option<Season>, hour_name: &str, reference: &str, t: &OfficeTexts) -> (String, String) {
    let hour_candidates = if hour_name.is_empty() { Vec::new() } else { hour_ref_candidates(hour_name, reference) };
    let ref_cands = ref_candidates(reference);
    for list in [season_ref_candidates(&hour_candidates, season), hour_candidates] {
        let found = first_text(t, prefix, &list);
        if !found.0.is_empty() {
            return paschal_common_form(found, season, t);
        }
    }
    // Vespers that take their antiphons from Lauds say them "omitting the
    // fourth" (the Benedicite's), so the fourth psalm takes Lauds' fifth: the
    // Diurnal's standing formula, printed some fifty times (pp. 162, 223, 451,
    // 657, 16*, 46* …) and never otherwise. A tier with no fifth antiphon
    // keeps its fourth.
    if hour_name == "vespers" && reference == LAUDS_FOURTH {
        // Only the fifth itself: the generic `psalm-antiphon` is not Lauds' fifth.
        let fifth = vec![LAUDS_FIFTH.to_string()];
        for list in [season_ref_candidates(&fifth, season), fifth] {
            let found = first_text(t, prefix, &list);
            if !found.0.is_empty() {
                return paschal_common_form(found, season, t);
            }
        }
    }
    let seasonal = season_ref_candidates(&ref_cands, season);
    for list in [seasonal, ref_cands] {
        let found = first_text(t, prefix, &list);
        if !found.0.is_empty() {
            return paschal_common_form(found, season, t);
        }
    }
    (String::new(), String::new())
}

const LAUDS_FOURTH: &str = "psalm-antiphon-4";
const LAUDS_FIFTH: &str = "psalm-antiphon-5";

/// In Paschaltide an `@use` into a Common reads that Common's paschal form
/// when it has one, as the Common tier itself does (Diurnal p. 6*, §3): the
/// first hop of the alias chain into `commons/{cat}/{key}` that has a
/// `commons/{cat}-paschal/{key}` takes it. A key already in a paschal tier
/// is left alone. The paschal form follows the target's slot, so a proper
/// borrowing another slot's Common text for its words names a shared/ key
/// instead (validate.rs, `validate_paschal_redirects`).
fn paschal_common_form(found: (String, String), season: Option<Season>, t: &OfficeTexts) -> (String, String) {
    if season != Some(Season::Easter) {
        return found;
    }
    let is_paschal = |key: &str| key.split('/').any(|seg| seg.ends_with("-paschal"));
    let mut key = found.1.as_str();
    while !is_paschal(key)
        && let Some(target) = t.alias_target(key)
    {
        if let Some((cat, rest)) = target.strip_prefix("commons/").and_then(|r| r.split_once('/'))
            && !cat.ends_with("-paschal")
        {
            let paschal = format!("commons/{cat}-paschal/{rest}");
            let text = t.get(&paschal);
            if !text.is_empty() {
                return (text.to_string(), paschal);
            }
        }
        key = target;
    }
    found
}

/// Replaces the placeholder "N." with the saint's name.
pub fn substitute_proper_name(text: &str, name: &str) -> String {
    if name.is_empty() { text.to_string() } else { text.replace("N.", name) }
}

/// The name used for "N.": the explicit ProperName, else derived from the title.
pub fn feast_proper_name(feast: &Feast) -> String {
    match &feast.proper_name {
        Some(n) => n.clone(),
        None => derive_proper_name_from_title(&feast.name),
    }
}

/// "St Apollinaris of Ravenna, Bishop & Martyr" → "Apollinaris".
/// Leave groups intact. Surnames and liturgical prose need an explicit ProperName.
pub fn derive_proper_name_from_title(title: &str) -> String {
    let mut name = unranked_saint_name(title);
    if name.contains([',', '&']) || name.contains(" and ") || name.starts_with("The ") {
        return name.to_string();
    }
    if let Some(cut) = [" of ", " the ", " before "].iter().filter_map(|m| name.find(m)).min() {
        name = &name[..cut];
    }
    name = name.trim();
    if let Some((given, suffix)) = name.rsplit_once(' ')
        && !suffix.is_empty()
        && suffix.chars().all(|c| "IVXLCDM".contains(c))
    {
        name = given;
    }
    name.trim().to_string()
}

/// Remove feast prefixes and ranks, retaining qualifiers for data validation.
pub fn unranked_saint_name(name: &str) -> &str {
    let mut name = name.trim();
    for prefix in ["Commemoration of ", "The Second Feast of ", "The Feast of ", "Vigil of "] {
        if let Some(rest) = name.strip_prefix(prefix) {
            name = rest;
            break;
        }
    }
    for prefix in ["Ss. ", "Ss ", "SS. ", "SS ", "St. ", "St ", "Saints ", "Saint "] {
        if let Some(rest) = name.strip_prefix(prefix) {
            name = rest;
            break;
        }
    }
    const MARKERS: [&str; 20] = [
        ", Bishop",
        ", Abbot",
        ", Priest",
        ", Virgin",
        ", Martyr",
        ", Confessor",
        ", Pope",
        ", Doctor",
        ", Apostle",
        ", Evangelist",
        ", Widow",
        ", King",
        ", Queen",
        ", Hermit",
        ", Deacon",
        ", Monk",
        ", Nun",
        ", Penitent",
        ", Empress",
        ", Protomartyr",
    ];
    if let Some(cut) = MARKERS.iter().filter_map(|m| name.find(m)).min() {
        name = &name[..cut];
    }
    name.trim()
}

/// The Common tier: paschal variant in Eastertide, then the regular Common.
pub fn lookup_commons_text(
    category: Option<Category>,
    season: Season,
    hour_name: &str,
    reference: &str,
    t: &OfficeTexts,
) -> (String, String) {
    let Some(category) = category else { return (String::new(), String::new()) };
    let cat = category.as_str();
    if season == Season::Easter {
        let found = lookup_section_text(&format!("commons/{cat}-paschal/"), None, hour_name, reference, t);
        if !found.0.is_empty() {
            return found;
        }
    }
    lookup_section_text(&format!("commons/{cat}/"), Some(season), hour_name, reference, t)
}

/// Diurnal p. 6* §3: "in Paschaltide there is a special Common of Apostles,
/// Evangelists, and Martyrs", while the other Commons are said "as out of
/// Paschaltide" with Alleluia added. So a Martyr's Proper antiphon that is
/// written for the rest of the year (it has no Alleluia) yields in
/// Paschaltide to the Paschal Common of Martyrs' antiphon for the same place:
/// Ss John and Paul, commemorated in the Octave of Pentecost, take "Light
/// perpetual" at Vespers and "Daughters of Jerusalem" at Lauds (2021 and 2024
/// ordos, 25-26 June), not their own "The righteous" and "These are the holy
/// ones" (pp. 542-543). The Apostles' own antiphons are not displaced so (St
/// Paul's "O holy Apostle Paul" is no Common's): no ordo shows one in
/// Paschaltide, and they take Paschaltide's Alleluia instead (XXIV.7).
/// Nor does a feast with an office of its own, whose Proper gives its psalm
/// antiphons: St John Baptist's Nativity (Category martyr) keeps "When
/// Zacharias" and "The mouth of Zacharias" for its octave in the Octave of
/// Pentecost (2051, 30 June to 1 July).
pub fn paschal_common_antiphon(
    feast: &Feast,
    season: Season,
    hour_name: &str,
    reference: &str,
    found: (String, String),
    t: &OfficeTexts,
) -> (String, String) {
    let special_common = matches!(feast.category, Some(Category::Martyr | Category::Martyrs | Category::BishopMartyr));
    if season != Season::Easter
        || !special_common
        || !base_proper_ref(reference).contains("antiphon")
        || !found.1.starts_with("proper/")
        || found.0.to_lowercase().contains("alleluia")
    {
        return found;
    }
    let own_office = found
        .1
        .rsplit_once('/')
        .is_some_and(|(dir, _)| ["psalm-antiphon", "psalm-antiphon-1"].iter().any(|k| !t.get(&format!("{dir}/{k}")).trim().is_empty()));
    if own_office {
        return found;
    }
    let common = lookup_commons_text(feast.category, season, hour_name, reference, t);
    if !common.0.is_empty() && common.1.contains("-paschal/") { common } else { found }
}

/// Matins takes the Lauds collect with the Little Hours unless the Proper
/// appoints a separate collect for Matins (Expectation of Our Lady, #657).
pub fn resolve_proper_collect_text(day: &Day, hour_name: &str, t: &OfficeTexts) -> (String, String) {
    if hour_name == "matins" {
        let own = lookup_feast_proper_text(day, "", "collect-matins", t);
        if !own.0.is_empty() {
            return own;
        }
    }
    match hour_name {
        "matins" | "terce" | "sext" | "none" => resolve_proper_text(day, "lauds", "collect", t),
        _ => resolve_proper_text(day, hour_name, "collect", t),
    }
}

fn proper_name_of(day: &Day) -> String {
    day.celebration.as_deref().map(feast_proper_name).unwrap_or_default()
}

fn ferial_vespers_antiphon(day: &Day, hour_name: &str, reference: &str, t: &OfficeTexts) -> bool {
    hour_name == "vespers"
        && base_proper_ref(reference).starts_with("psalm-antiphon")
        && crate::psalmody::uses_weekday_vespers_antiphons(day, t)
}

/// Only the feast's own proper and its redirects.
pub fn lookup_feast_proper_text(day: &Day, hour_name: &str, reference: &str, t: &OfficeTexts) -> (String, String) {
    let hour_candidates = hour_ref_candidates(hour_name, reference);
    let ref_cands = ref_candidates(reference);
    let proper_name = proper_name_of(day);
    let Some(celebration) = day.celebration.as_deref() else { return (String::new(), String::new()) };
    if ferial_vespers_antiphon(day, hour_name, reference, t) || celebration.id.is_empty() || is_synthesized_feria(celebration) {
        return (String::new(), String::new());
    }
    // From Septuagesima to Holy Week a Sunday's or feria's own psalm
    // antiphons are said at Lauds and the Hours; its Vespers keeps the
    // psalter's unless the proper names Vespers ("Ants. and Psalms of
    // Sunday", Diurnal pp. 237, 280; "of Monday", pp. 282-284; 2026 ordo, "Sun.
    // Off. (110-115)", "Mon. Ps. (114-21)") (#776). A Sunday within an
    // octave is said as on the Feast (Ascension, 2026 ordo, 24 May).
    if hour_name == "vespers"
        && base_proper_ref(reference).starts_with("psalm-antiphon")
        && is_sunday_or_feria(Some(celebration))
        && matches!(day.season, Season::Septuagesima | Season::Lent | Season::Passiontide)
    {
        for feast_id in feast_proper_ids(celebration) {
            let (text, resolved) = first_text(t, &format!("proper/{feast_id}/"), &hour_candidates);
            if !text.is_empty() {
                return (substitute_proper_name(&text, &proper_name), resolved);
            }
        }
        return (String::new(), String::new());
    }
    let season = day.saints_season(hour_name);
    for feast_id in feast_proper_ids(celebration) {
        if season == Season::Easter {
            let prefix = format!("proper/{feast_id}-paschal/");
            for list in [&hour_candidates, &ref_cands] {
                let (text, resolved) = first_text(t, &prefix, list);
                if !text.is_empty() {
                    return (substitute_proper_name(&text, &proper_name), resolved);
                }
            }
        }
        let found = lookup_section_text(&format!("proper/{feast_id}/"), Some(season), hour_name, reference, t);
        if !found.0.is_empty() {
            let (text, resolved) = paschal_common_antiphon(celebration, season, hour_name, reference, found, t);
            return (substitute_proper_name(&text, &proper_name), resolved);
        }
    }
    (String::new(), String::new())
}

fn is_sunday_or_feria(f: Option<&Feast>) -> bool {
    match f {
        None => true,
        Some(f) => f.is_category(Category::Sunday) || f.is_category(Category::Feria),
    }
}

/// Resolves a proper text through every tier; returns the text and the key
/// it came from, or a "[Proper text not found: …]" marker.
pub fn resolve_proper_text(day: &Day, hour_name: &str, reference: &str, t: &OfficeTexts) -> (String, String) {
    // At I Vespers prefer a "-first" variant within the proper office.
    if day.first_vespers() && hour_name == "vespers" && !reference.ends_with("-first") {
        let (text, resolved) = resolve_proper_text(day, hour_name, &format!("{reference}-first"), t);
        if !text.starts_with("[Proper text not found") {
            // A Common's or seasonal I Vespers text cannot displace the feast's
            // own text shared by both Vespers.
            if resolved.starts_with("commons/") || resolved.starts_with("seasonal/") {
                let own = lookup_feast_proper_text(day, hour_name, reference, t);
                if !own.0.is_empty() {
                    return own;
                }
            }
            return (text, resolved);
        }
    }

    let hour_candidates = hour_ref_candidates(hour_name, reference);
    let ref_cands = ref_candidates(reference);
    let weekday = day.civil_weekday_name();
    let proper_name = proper_name_of(day);
    let ferial_vespers_antiphon = ferial_vespers_antiphon(day, hour_name, reference, t);
    let celebration = day.celebration.as_deref();

    // Dec 21 and 23: a fixed Benedictus antiphon replaces the Advent one.
    if hour_name == "lauds"
        && reference == "benedictus-antiphon"
        && is_sunday_or_feria(celebration)
        && let Some(key) = advent_date_benedictus_ref(day)
    {
        let text = t.get(&key);
        if !text.is_empty() {
            return (text.to_string(), key);
        }
    }

    // 0. The Greater ("O") Antiphons at Vespers of December 17–23.
    let greater_antiphon = || -> (String, String) {
        if hour_name != "vespers" || !reference.starts_with("magnificat-antiphon") {
            return (String::new(), String::new());
        }
        let Some(o_day) = greater_antiphon_day(day) else { return (String::new(), String::new()) };
        for cand in &ref_cands {
            let date_ref = format!("seasonal/advent/{cand}-december-{o_day}");
            let text = t.get(&date_ref);
            if !text.is_empty() {
                return (text.to_string(), date_ref);
            }
        }
        (String::new(), String::new())
    };
    if is_sunday_or_feria(celebration) {
        let (text, date_ref) = greater_antiphon();
        if !text.is_empty() {
            return (substitute_proper_name(&text, &proper_name), date_ref);
        }
    }

    // 0.7. Saturday evening before a per-annum Sunday: the historia, the
    // Sunday's own -first proper, then the ferial Saturday antiphon.
    if hour_name == "vespers"
        && day.first_vespers()
        && reference.starts_with("magnificat-antiphon")
        && reference.ends_with("-first")
        && is_per_annum_sunday(celebration)
    {
        if day.is_sunday_first_vespers() {
            if let Some(id) = crate::seasonal::historia_week_id(day.date) {
                let key = format!("proper/historia-{id}/magnificat-antiphon-first");
                let text = t.get(&key);
                if !text.is_empty() {
                    return (text.to_string(), key);
                }
            }
            for feast_id in feast_proper_ids_opt(celebration) {
                let key = format!("proper/{feast_id}/magnificat-antiphon-first");
                let text = t.get(&key);
                if !text.is_empty() {
                    return (text.to_string(), key);
                }
            }
        }
        let ferial = format!("ordinary/vespers/magnificat-antiphon-{weekday}");
        let text = t.get(&ferial);
        if !text.is_empty() {
            return (text.to_string(), ferial);
        }
    }

    // 0.8. I Vespers of a Sunday takes the Saturday psalter, unless a feast
    // on the Sunday has its own Vespers psalmody (the Assumption, 2021 ordo,
    // 14 August).
    if hour_name == "vespers"
        && day.is_sunday_first_vespers()
        && let Some(c) = celebration
        && reference.starts_with("psalm-antiphon")
        && !reference.ends_with("-first")
        && !crate::psalmody::uses_festal_vespers_psalmody(day, t)
    {
        for feast_id in feast_proper_ids(c) {
            if day.season == Season::Easter {
                let (text, resolved) = first_text(t, &format!("proper/{feast_id}-paschal/"), &hour_candidates);
                if !text.is_empty() {
                    return (substitute_proper_name(&text, &proper_name), resolved);
                }
            }
            let (text, resolved) = first_text(t, &format!("proper/{feast_id}/"), &hour_candidates);
            if !text.is_empty() {
                return (substitute_proper_name(&text, &proper_name), resolved);
            }
        }
        if day.season == Season::Easter {
            let prefix = format!("seasonal/{}/", day.season);
            for list in [&hour_candidates, &ref_cands] {
                let found = first_text(t, &prefix, list);
                if !found.0.is_empty() {
                    return found;
                }
            }
        }
        for cand in &ref_cands {
            let saturday_ref = format!("ordinary/vespers/{cand}-saturday");
            let text = t.get(&saturday_ref);
            if !text.is_empty() {
                return (text.to_string(), saturday_ref);
            }
        }
    }

    // 1. Feast-specific proper.
    let own = lookup_feast_proper_text(day, hour_name, reference, t);
    if !own.0.is_empty() {
        return own;
    }

    // 1.5. The O antiphon outranks a feast's Commons antiphon.
    let (text, date_ref) = greater_antiphon();
    if !text.is_empty() {
        return (substitute_proper_name(&text, &proper_name), date_ref);
    }

    // 2. Common of Saints.
    if !ferial_vespers_antiphon
        && let Some(c) = celebration
        && !is_synthesized_feria(c)
    {
        let (text, resolved) = lookup_commons_text(c.category, day.saints_season(hour_name), hour_name, reference, t);
        if !text.is_empty() {
            return (substitute_proper_name(&text, &proper_name), resolved);
        }
    }

    // 2.5. Weekly temporal texts from the governing Sunday's proper.
    if let Some(week) = &day.temporal_week_id
        && weekday != "sunday"
    {
        let prefix = format!("proper/{week}/");
        // An hour's own weekday text first: a Lenten feria's Vespers collect
        // differs from its Lauds collect (Diurnal pp. 244-278).
        let wd_refs: Vec<String> = hour_candidates.iter().chain(&ref_cands).map(|c| format!("{c}-{weekday}")).collect();
        let (text, resolved) = first_text(t, &prefix, &wd_refs);
        if !text.is_empty() {
            return (substitute_proper_name(&text, &proper_name), resolved);
        }
        // A feria's collect is the Sunday collect.
        if base_proper_ref(reference) == "collect" && (hour_name == "lauds" || hour_name == "vespers") {
            let (text, resolved) = first_text(t, &prefix, &ref_cands);
            if !text.is_empty() {
                return (substitute_proper_name(&text, &proper_name), resolved);
            }
        }
    }

    // 2.7. An Advent feria's antiphons at Lauds and the Hours.
    if is_sunday_or_feria(celebration)
        && let Some(n) = reference.strip_prefix("psalm-antiphon-").and_then(|n| n.parse::<u32>().ok())
        && let Some(key) = advent_ferial_psalm_antiphon_ref(day, hour_name, n)
    {
        let text = t.get(&key);
        if !text.is_empty() {
            return (text.to_string(), key);
        }
    }

    // 3. Seasonal default. Seasonal "-first" entries model the Saturday
    // books before Sundays only.
    let seasonal_sunday_first = reference.ends_with("-first") && hour_name == "vespers";
    if (!seasonal_sunday_first || day.is_sunday_first_vespers()) && seasonal_appointment_applies(day, hour_name, reference, t) {
        let (text, resolved) = lookup_seasonal_text(day, hour_name, reference, t);
        if !text.is_empty() {
            return (substitute_proper_name(&text, &proper_name), resolved);
        }
    }

    // 4. Weekday ordinary; the Sunday Lauds hymn varies with summer.
    for cand in &ref_cands {
        let mut wd = weekday.clone();
        if hour_name == "lauds" && cand == "hymn" && weekday == "sunday" && crate::hymn::sunday_lauds_hymn_is_summer(day.date) {
            wd = "sunday-summer".to_string();
        }
        let weekday_ref = format!("ordinary/{hour_name}/{cand}-{wd}");
        let text = t.get(&weekday_ref);
        if !text.is_empty() {
            return (substitute_proper_name(text, &proper_name), weekday_ref);
        }
    }
    // 5. Ordinary.
    for cand in &ref_cands {
        let ordinary_ref = format!("ordinary/{hour_name}/{cand}");
        let text = t.get(&ordinary_ref);
        if !text.is_empty() {
            return (substitute_proper_name(text, &proper_name), ordinary_ref);
        }
    }
    // 6. Shared ordinary.
    for cand in &ref_cands {
        let shared_ref = format!("ordinary/shared/{cand}");
        let text = t.get(&shared_ref);
        if !text.is_empty() {
            return (substitute_proper_name(text, &proper_name), shared_ref);
        }
    }
    (format!("[Proper text not found: {reference}]"), reference.to_string())
}

/// An Advent feria's psalm antiphon at Lauds or the Hours (Diurnal pp. 162–164,
/// 173–176). From 17 to 23 December Lauds and the Hours take the weekday's set;
/// Saturday takes the set of the weekday on which St Thomas (21 Dec.) falls, its
/// 3rd and 4th antiphons replaced by "The word of the Lord" (when 21 Dec. is a
/// Sunday, Monday's set: 2025 ordo, 20 Dec.). Before 17 December the Hours repeat
/// the week's Sunday Lauds antiphons ("First Week, Ant.", pp. 163–164).
pub fn advent_ferial_psalm_antiphon_ref(day: &Day, hour_name: &str, n: u32) -> Option<String> {
    let weekday = day.civil_weekday();
    if day.season != Season::Advent || day.first_vespers() || weekday == Weekday::Sunday {
        return None;
    }
    if !matches!(hour_name, "lauds" | "prime" | "terce" | "sext" | "none") {
        return None;
    }
    let date = day.date;
    if date.month() == 12 && (17..=23).contains(&date.day()) {
        let (set, n) = if weekday == Weekday::Saturday {
            // Saturday Lauds has four antiphons; its last is the set's fifth.
            let n = if hour_name == "lauds" && n == 4 { 5 } else { n };
            if n == 3 || n == 4 {
                return Some("seasonal/advent/psalm-antiphon-late-saturday".to_string());
            }
            let thomas = Date::new(date.year(), 12, 21).weekday();
            (if matches!(thomas, Weekday::Sunday | Weekday::Saturday) { Weekday::Monday } else { thomas }, n)
        } else {
            (weekday, n)
        };
        return Some(format!("seasonal/advent/psalm-antiphon-{n}-late-{}", set.name().to_lowercase()));
    }
    if hour_name == "lauds" {
        return None; // Lauds keeps the Psalter's antiphons until 17 December (p. 162).
    }
    let week = day.temporal_week_id.as_deref().filter(|w| w.starts_with("advent-sunday-"))?;
    Some(format!("proper/{week}/psalm-antiphon-{n}"))
}

/// The December date whose O Antiphon belongs to this evening, if Dec 17–23.
/// At I Vespers the office day carries tomorrow's date, so step back.
pub fn greater_antiphon_day(day: &Day) -> Option<u32> {
    if day.season != Season::Advent || day.date.month() != 12 {
        return None;
    }
    let mut o_day = day.date.day();
    if day.first_vespers() {
        o_day -= 1;
    }
    (17..=23).contains(&o_day).then_some(o_day)
}

/// The date-fixed Benedictus antiphon of December 21 or 23.
pub fn advent_date_benedictus_ref(day: &Day) -> Option<String> {
    if day.season != Season::Advent || day.date.month() != 12 {
        return None;
    }
    let d = day.date.day();
    (d == 21 || d == 23).then(|| format!("seasonal/advent/benedictus-antiphon-december-{d}"))
}

/// The date-fixed Advent antiphon a de Tempore commemoration takes.
pub fn advent_date_commemoration_antiphon(day: &Day, comm: &Feast, hour_name: &str, reference: &str, t: &OfficeTexts) -> (String, String) {
    if reference != "commemoration-antiphon" || !(comm.is_category(Category::Sunday) || comm.is_category(Category::Feria)) {
        return (String::new(), String::new());
    }
    let key = match hour_name {
        "vespers" => match greater_antiphon_day(day) {
            Some(o) => format!("seasonal/advent/magnificat-antiphon-december-{o}"),
            None => return (String::new(), String::new()),
        },
        "lauds" => match advent_date_benedictus_ref(day) {
            Some(k) => k,
            None => return (String::new(), String::new()),
        },
        _ => return (String::new(), String::new()),
    };
    let text = t.get(&key);
    if text.is_empty() { (String::new(), String::new()) } else { (text.to_string(), key) }
}

/// Whether an appointment scope admits the seasonal fallback tier.
pub fn seasonal_appointment_applies(day: &Day, hour_name: &str, reference: &str, t: &OfficeTexts) -> bool {
    let Some(scope) = t.seasonal_appointment_scope(day.season, hour_name, base_proper_ref(reference)) else { return true };
    let easter = MoveableDates::compute(day.date.year()).easter;
    scope.allows(day.date, easter, day.civil_weekday(), day.is_ferial())
}
