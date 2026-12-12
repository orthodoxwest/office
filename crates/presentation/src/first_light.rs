//! Easter's first light belongs to the reader's return after the Vigil.
//! It never changes the Office's own season, which turns at Saturday Vespers.

use calendar::{Date, MoveableDates};

/// The three inclusive boundaries, in the local civil calendar. The web takes
/// these dates with the page so a cached copy can consult the device clock.
pub fn dates(year: i32) -> [Date; 3] {
    let m = MoveableDates::compute(year);
    [m.ash_wednesday, m.easter, m.low_sunday]
}

/// Only today's home or hour can receive the light. Until two in the morning
/// Pray Now may still open the preceding evening's Compline.
pub fn welcomes(today: Date, page: Date, hour: &str, clock: i8) -> bool {
    let [_, easter, last] = dates(today.year());
    let (current, _, offset) = crate::current_hour_entry(clock);
    (easter..=last).contains(&today) && (page == today || (hour == current && page == today.add_days(offset)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use calendar::{Season, computus::determine_season};

    #[test]
    fn the_fast_and_the_whole_octave_follow_this_years_pascha() {
        for year in 2000..=2099 {
            let [start, easter, end] = dates(year);
            let m = MoveableDates::compute(year);
            assert_eq!(determine_season(start.add_days(-1), &m), Season::Septuagesima);
            assert_eq!(determine_season(start, &m), Season::Lent);
            assert_eq!(determine_season(easter.add_days(-1), &m), Season::Passiontide);
            assert_eq!(end.days_since(easter), 7);
            for n in -1..=8 {
                let day = easter.add_days(n);
                assert_eq!(welcomes(day, day, "", 12), (0..=7).contains(&n));
            }
        }
    }

    #[test]
    fn local_midnight_and_the_previous_compline() {
        let [_, sunday, _] = dates(2026);
        let saturday = sunday.add_days(-1);
        assert!(!welcomes(saturday, saturday, "vespers", 18));
        assert!(!welcomes(saturday, sunday, "lauds", 23));
        assert!(welcomes(sunday, saturday, "compline", 0));
        assert!(welcomes(sunday, saturday, "compline", 1));
        assert!(!welcomes(sunday, saturday, "compline", 2));
        assert!(!welcomes(sunday, saturday, "vespers", 1));
        assert!(!welcomes(sunday, saturday, "", 1));
        assert!(welcomes(sunday, sunday, "lauds", 5));
    }
}
