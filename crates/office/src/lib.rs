//! The Office: what only the Office resolves from the shared calendar
//! (Vespers concurrence, the Compline Marian antiphon, the historia weeks),
//! and the hour composers.
//!
//! Like the calendar crate, this crate does no file, network, or clock access.

pub mod chant;
pub(crate) mod commemoration;
pub(crate) mod compline;
pub(crate) mod conclusion;
pub mod concurrence;
pub mod day;
pub mod engine;
pub mod feast;
pub(crate) mod hourdef;
pub(crate) mod hymn;
pub(crate) mod lauds_psalmody;
pub(crate) mod leader;
pub(crate) mod lectionary;
pub(crate) mod major;
pub mod matins;
pub(crate) mod minor;
pub(crate) mod posture;
pub(crate) mod preces;
pub mod prime;
pub mod proper;
pub mod psalmody;
pub(crate) mod rubric;
pub(crate) mod scopes;
pub mod seasonal;
pub mod summary;
pub mod texts;
pub mod trace;
pub(crate) mod unrepeated;
pub mod validate;
pub(crate) mod vespers;
pub(crate) mod voice;

#[cfg(test)]
mod preces_tests;
#[cfg(test)]
mod proper_tests;
#[cfg(test)]
mod testutil;

use calendar::YearCalendar;

pub use concurrence::{VespersDesignation, VespersOffice, VespersOwner, VespersPsalms};
pub use day::{Day, Evening};
pub use engine::{COMPOSABLE_HOURS, ComposeOptions, Engine, HOUR_NAMES};

/// The Office-only resolution of one day.
#[derive(Clone, Debug)]
pub struct OfficeDay {
    pub vespers: VespersDesignation,
    /// The feasts kept on the following civil day, which Prime's Martyrology announces.
    pub tomorrow: Vec<calendar::FeastRef>,
}

/// Resolves the Office days of a built calendar year, in order. The Marian
/// antiphon turns at an hour, not a day, and is chosen per hour
/// (`seasonal::marian_antiphon`).
pub fn resolve_office_days(cal: &YearCalendar) -> Vec<OfficeDay> {
    let tomorrows = cal.days.iter().skip(1).chain([&cal.following_jan1]).map(|d| d.kept.clone());
    concurrence::resolve_vespers(&cal.days, &cal.following_jan1)
        .into_iter()
        .zip(tomorrows)
        .map(|(vespers, tomorrow)| OfficeDay { vespers, tomorrow })
        .collect()
}

#[cfg(test)]
mod requirements_tests;
