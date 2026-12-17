//! Vespers: the owner of the evening, the psalmody day, and Vespers of the Dead appended on the eve
//! of All Souls.

use calendar::{Color, Decision, MoveableDates};
use liturgy::OfficeHour;

use crate::concurrence::VespersOffice;
use crate::day::{Day, Evening};
use crate::hourdef::HourSection;
use crate::major::{MajorHourOptions, Scope, compose_major_hour};
use crate::psalmody::{VESPERS_OF_THE_DEAD_LABEL, dead_office_day, resolve_vespers_psalmody};
use crate::texts::OfficeTexts;

/// The civil day selects the abbreviated Holy Saturday form.
pub fn is_holy_saturday_vespers(day: &Day) -> bool {
    day.celebration_is("holy-saturday")
}

fn vespers_options() -> MajorHourOptions {
    MajorHourOptions { hour_name: "vespers", title: "Vespers", office_day: vespers_office_day, psalmody_day: vespers_psalmody_day }
}

pub fn compose_vespers(
    day: &Day,
    sections: &[HourSection],
    t: &OfficeTexts,
    moveable: Option<&MoveableDates>,
    scope: Scope,
) -> Result<OfficeHour, String> {
    if scope == Scope::Full {
        resolve_vespers_psalmody(&vespers_psalmody_day(day), t)?;
    }
    let mut hour = compose_major_hour(day, sections, t, moveable, &vespers_options(), scope)?;
    if day.celebration_is("holy-thursday") {
        hour.color = Some(Color::Violet); // 2026 ordo p. 53
    }
    if day.vespers.appended_office_of_the_dead() {
        append_vespers_of_the_dead(&mut hour, day, sections, t, moveable, scope)?;
    }
    Ok(hour)
}

fn append_vespers_of_the_dead(
    hour: &mut OfficeHour,
    day: &Day,
    sections: &[HourSection],
    t: &OfficeTexts,
    moveable: Option<&MoveableDates>,
    scope: Scope,
) -> Result<(), String> {
    let mut dead = compose_major_hour(&dead_office_day(day), sections, t, moveable, &vespers_options(), scope)?;
    // Diurnal pp. 642–643; 2026 ordo, November 1: the prayers themselves
    // implement the immediate transition, without a second opening.
    if let Some(first) = dead.sections.iter_mut().find(|s| !s.elements.is_empty()) {
        first.label = VESPERS_OF_THE_DEAD_LABEL.to_string();
    }
    // The page goes bare where the Office of the Dead begins, as the evening's Compline is.
    for section in &mut dead.sections {
        section.bare = dead.bare;
    }
    hour.sections.extend(dead.sections);
    hour.decisions.extend(dead.decisions);
    hour.decisions.push(Decision::new("vespers:appended-office-of-the-dead", "included", "all-souls"));
    Ok(())
}

/// The office supplying the psalms: the outgoing office when the incoming
/// Simple begins only at the Chapter (General Rubrics III).
pub fn vespers_psalmody_day(day: &Day) -> Day {
    if !day.vespers.psalmody_from_preceding() {
        return vespers_office_day(day);
    }
    let mut d = day.clone();
    d.commemorations = Vec::new();
    d
}

/// The office that owns the evening's Vespers.
pub fn vespers_office_day(day: &Day) -> Day {
    let mut office_day = day.clone();
    let v = &day.vespers;
    office_day.commemorations = v.commemorations.clone();
    match &v.office {
        VespersOffice::Unowned => {
            // No adjacent celebration owns Vespers: today's office with
            // tomorrow's occurrence commemorations (XIV.9). Rogation and
            // September Ember propers end at None (XIII.18).
            if matches!(
                day.celebration_id(),
                Some("rogation-monday" | "september-ember-wednesday" | "september-ember-friday" | "september-ember-saturday")
            ) {
                office_day.celebration = None;
                office_day.color = day.season.color();
            }
        }
        VespersOffice::First { feast, color, season, within_octave_of, psalms: _ } => {
            office_day.celebration = Some(feast.clone());
            office_day.color = *color;
            office_day.season = *season;
            office_day.date = day.date.add_days(1);
            office_day.tempora = None;
            office_day.within_octave_of = within_octave_of.clone();
            office_day.evening = Some(Evening::First);
        }
        VespersOffice::Second { feast, color, season, following_commemorated, following_octave_of: _ } => {
            office_day.celebration = Some(feast.clone());
            office_day.color = *color;
            office_day.season = *season;
            office_day.evening = Some(Evening::Second { following_commemorated: following_commemorated.clone() });
        }
    }
    office_day
}
