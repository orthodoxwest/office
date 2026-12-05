//! Benedictine Matins Scripture Lectionary (*Scriptura occurrens*) and Matins Gospels.
//!
//! Resolves the occurring Scripture book, cycle, and corpus lesson keys for Nocturn I
//! across the liturgical year (Advent, Christmas, Epiphany, Septuagesima–Passiontide,
//! Paschaltide, Trinity–July Kings, and the August–November monthly Sunday cycle using
//! the Sunday-nearest-the-1st rule), plus the occurrent Matins Gospel read after the
//! *Te Deum* on Sundays and major feasts (following the AWRV Western Rite Supplement).
//!
//! Under the 1956/1960 rubrics followed by the St. Benedict Breviary (Kalendar p. xi;
//! Appendix p. (2)), commemorations do not take a 12th or 3rd lesson at Matins.

use calendar::{Category, Date, Decision, MoveableDates, Rank, Season, Weekday};

use crate::day::Day;

/// The liturgical cycle governing Nocturn I occurring Scripture (*Scriptura occurrens*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptureCycle {
    Advent,
    Christmas,
    Epiphany,
    Septuagesima,
    Lent,
    Passiontide,
    Paschaltide,
    Kings,
    August,
    September,
    October,
    November,
}

impl ScriptureCycle {
    pub fn as_str(self) -> &'static str {
        match self {
            ScriptureCycle::Advent => "advent",
            ScriptureCycle::Christmas => "christmas",
            ScriptureCycle::Epiphany => "epiphany",
            ScriptureCycle::Septuagesima => "septuagesima",
            ScriptureCycle::Lent => "lent",
            ScriptureCycle::Passiontide => "passiontide",
            ScriptureCycle::Paschaltide => "paschaltide",
            ScriptureCycle::Kings => "kings",
            ScriptureCycle::August => "august",
            ScriptureCycle::September => "september",
            ScriptureCycle::October => "october",
            ScriptureCycle::November => "november",
        }
    }
}

/// The occurring Scripture appointment for Nocturn I on a given day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptureAppointment {
    pub cycle: ScriptureCycle,
    /// Human-readable book name (e.g. "The Book of the Prophet Isaiah").
    pub book: &'static str,
    /// Corpus prefix under `data/texts/scripture/` whose `-i`..`-iv` keys supply
    /// the KJV lessons when present (e.g. `"scripture/initia/advent-1"`).
    pub corpus_prefix: Option<&'static str>,
    /// Whether this Sunday (or transferred weekday) opens a new book (*initium*).
    pub is_initium: bool,
    /// True when a Sunday's *initium* was impeded by a feast and resumed on this weekday.
    pub resumed_initium: bool,
}

/// The Matins Gospel read after the *Te Deum* on Sundays and major feasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GospelAppointment {
    /// Corpus key under `data/texts/scripture/gospels.txt` (e.g. `"scripture/gospels/easter-sunday"`).
    pub key: &'static str,
    /// Evangelist name for the announcement ("St. Matthew", "St. Mark", "St. Luke", "St. John").
    pub evangelist: &'static str,
    /// Whether this reading is "The Beginning" (John 1:1 / Matt 1:1 / Mark 1:1 / Luke 1:1) or "The Continuation".
    pub is_beginning: bool,
}

/// The Sunday nearest `Date::new(year, month, day)` (St. Benedict Breviary pp. 3, 32, 574–604).
pub fn nearest_sunday(year: i32, month: i32, day: i32) -> Date {
    let anchor = Date::new(year, month, day);
    let wd = anchor.weekday().number(); // Sun = 0 .. Sat = 6
    if wd <= 3 { anchor.add_days(-wd) } else { anchor.add_days(7 - wd) }
}

/// Returns `(month_number, sunday_index_1_based)` when `date` falls in the August–November
/// monthly Sunday cycle (from the Sunday nearest August 1 until the Saturday before Advent I).
pub fn monthly_sunday_cycle(date: Date, moveable: &MoveableDates) -> Option<(u32, u32)> {
    let y = date.year();
    let aug1 = nearest_sunday(y, 8, 1);
    if date < aug1 || date >= moveable.advent1 {
        return None;
    }
    let sep1 = nearest_sunday(y, 9, 1);
    let oct1 = nearest_sunday(y, 10, 1);
    let nov1 = nearest_sunday(y, 11, 1);
    let (month, start) = if date < sep1 {
        (8, aug1)
    } else if date < oct1 {
        (9, sep1)
    } else if date < nov1 {
        (10, oct1)
    } else {
        (11, nov1)
    };
    let days_since = date.ordinal() - start.ordinal();
    let mut week = (days_since / 7) + 1;
    // In November, when only four Sundays fall before Advent I, Week II is omitted
    // so that Week V (the Minor Prophets) is still read in the final week before Advent.
    if month == 11 {
        let nov_weeks = (moveable.advent1.ordinal() - nov1.ordinal()) / 7;
        if nov_weeks == 4 && week >= 2 {
            week += 1;
        }
    }
    Some((month, week))
}

/// Resolves the occurring Scripture (*Scriptura occurrens*) for Nocturn I on `day`.
pub fn resolve_scripture(day: &Day, moveable: Option<&MoveableDates>) -> ScriptureAppointment {
    let computed;
    let m = match moveable {
        Some(m) => m,
        None => {
            computed = MoveableDates::compute(day.date.year());
            &computed
        }
    };
    let wd = day.date.weekday();
    let is_sunday = wd == Weekday::Sunday;
    let is_sunday_office = is_sunday && day.celebration.as_deref().is_none_or(|c| c.is_category(Category::Sunday));

    // 1. Major feasts of the Lord with proper Nocturn I Scripture.
    if let Some(c) = day.celebration.as_deref() {
        match c.id.as_str() {
            "christmas" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Christmas,
                    book: "The Book of the Prophet Isaiah",
                    corpus_prefix: Some("scripture/initia/nativity"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "epiphany" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Epiphany,
                    book: "The Book of the Prophet Isaiah",
                    corpus_prefix: Some("scripture/initia/epiphany"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "easter-sunday" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Paschaltide,
                    book: "The Epistle of St. Paul to the Romans",
                    corpus_prefix: Some("scripture/initia/easter-sunday"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "ascension" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Paschaltide,
                    book: "The Acts of the Apostles",
                    corpus_prefix: Some("scripture/initia/ascension"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "pentecost" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Paschaltide,
                    book: "The Acts of the Apostles",
                    corpus_prefix: Some("scripture/initia/pentecost-sunday"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "trinity-sunday" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Kings,
                    book: "The Book of the Prophet Isaiah",
                    corpus_prefix: Some("scripture/initia/trinity-sunday"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "circumcision" | "nativity-sunday-within-octave" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Christmas,
                    book: "The Epistle of St. Paul to the Romans",
                    corpus_prefix: Some("scripture/propers/circumcision"),
                    is_initium: c.id == "nativity-sunday-within-octave",
                    resumed_initium: false,
                };
            }
            "holy-name-jesus" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Christmas,
                    book: "The Acts of the Apostles",
                    corpus_prefix: Some("scripture/propers/holy-name-jesus"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "epiphany-octave-day" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Epiphany,
                    book: "The Book of the Prophet Isaiah",
                    corpus_prefix: Some("scripture/propers/epiphany-octave-day"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "corpus-christi" | "corpus-christi-octave-day" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::Kings,
                    book: "The First Epistle of St. Paul to the Corinthians",
                    corpus_prefix: Some("scripture/propers/corpus-christi"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "nativity-john-baptist" | "nativity-john-baptist-octave-day" => {
                return ScriptureAppointment {
                    cycle: seasonal_cycle_for(day, m),
                    book: "The Book of the Prophet Jeremiah",
                    corpus_prefix: Some("scripture/propers/nativity-john-baptist"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "transfiguration" => {
                return ScriptureAppointment {
                    cycle: seasonal_cycle_for(day, m),
                    book: "The Second Epistle General of St. Peter",
                    corpus_prefix: Some("scripture/propers/transfiguration"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "exaltation-holy-cross" | "finding-holy-cross" => {
                return ScriptureAppointment {
                    cycle: seasonal_cycle_for(day, m),
                    book: "The Epistle of St. Paul to the Galatians",
                    corpus_prefix: Some("scripture/propers/holy-cross"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "christ-the-king" => {
                return ScriptureAppointment {
                    cycle: seasonal_cycle_for(day, m),
                    book: "The Epistle of St. Paul to the Colossians",
                    corpus_prefix: Some("scripture/propers/christ-the-king"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            "all-saints" | "all-saints-octave-day" => {
                return ScriptureAppointment {
                    cycle: ScriptureCycle::November,
                    book: "The Revelation of St. John",
                    corpus_prefix: Some("scripture/propers/all-saints"),
                    is_initium: false,
                    resumed_initium: false,
                };
            }
            _ => {}
        }
        // 1b. Twelve-lesson feasts of Saints and Dedication take Common Nocturn I Scripture
        // (excluding Nativity of St. John the Baptist and its Octave Day, which have proper Jer. 1).
        if matches!(c.rank, Rank::Double1stClass | Rank::Double2ndClass | Rank::GreaterDouble)
            && !c.is_category(Category::Feria)
            && !c.is_category(Category::Sunday)
            && !calendar::traits::is_vigil(c)
            && !matches!(c.id.as_str(), "nativity-john-baptist" | "nativity-john-baptist-octave-day")
            && let Some(cat) = if c.id == "holy-innocents" { Some(Category::Martyrs) } else { c.category }
            && let Some((book, prefix)) = common_nocturn_1_scripture(cat)
        {
            return ScriptureAppointment {
                cycle: seasonal_cycle_for(day, m),
                book,
                corpus_prefix: Some(prefix),
                is_initium: false,
                resumed_initium: false,
            };
        }
    }

    // 2. August–November monthly Sunday cycle (Sunday nearest the 1st of each month).
    if let Some((month, week)) = monthly_sunday_cycle(day.date, m) {
        let (cycle, book, prefix, is_init) = match (month, week) {
            (8, 1) => (ScriptureCycle::August, "The Book of Proverbs", Some("scripture/initia/august-1"), true),
            (8, 2) => (ScriptureCycle::August, "The Book of Proverbs", Some("scripture/sundays/august-2"), false),
            (8, 3) => (ScriptureCycle::August, "Ecclesiastes", Some("scripture/initia/august-3"), true),
            (8, 4) => (ScriptureCycle::August, "The Book of Wisdom", Some("scripture/initia/august-4"), true),
            (8, _) => (ScriptureCycle::August, "The Book of Ecclesiasticus", Some("scripture/initia/august-5"), true),
            (9, 1) => (ScriptureCycle::September, "The Book of Job", Some("scripture/initia/september-1"), true),
            (9, 2) => (ScriptureCycle::September, "The Book of Job", Some("scripture/sundays/september-2"), false),
            (9, 3) => (ScriptureCycle::September, "The Book of Tobit", Some("scripture/initia/september-3"), true),
            (9, 4) => (ScriptureCycle::September, "The Book of Judith", Some("scripture/initia/september-4"), true),
            (9, _) => (ScriptureCycle::September, "The Book of Esther", Some("scripture/initia/september-5"), true),
            (10, 1) => (ScriptureCycle::October, "The First Book of the Maccabees", Some("scripture/initia/october-1"), true),
            (10, 2) => (ScriptureCycle::October, "The First Book of the Maccabees", Some("scripture/sundays/october-2"), false),
            (10, 3) => (ScriptureCycle::October, "The First Book of the Maccabees", Some("scripture/sundays/october-3"), false),
            (10, 4) => (ScriptureCycle::October, "The Second Book of the Maccabees", Some("scripture/initia/october-4"), true),
            (10, _) => (ScriptureCycle::October, "The Second Book of the Maccabees", None, false),
            (11, 1) => (ScriptureCycle::November, "The Book of the Prophet Ezekiel", Some("scripture/initia/november-1"), true),
            (11, 2) => (ScriptureCycle::November, "The Book of the Prophet Ezekiel", Some("scripture/sundays/november-2"), false),
            (11, 3) => (ScriptureCycle::November, "The Book of the Prophet Daniel", Some("scripture/initia/november-3"), true),
            (11, 4) => (ScriptureCycle::November, "The Minor Prophets", Some("scripture/initia/november-4"), true),
            (11, _) => (ScriptureCycle::November, "The Minor Prophets", Some("scripture/sundays/november-5"), false),
            _ => unreachable!(),
        };
        let sunday_prefix = if is_sunday_office { prefix } else { None };
        let resumed = !is_sunday && is_init && weekday_resumes_impeded_sunday_initium(day);
        let is_vigil = day.celebration.as_deref().is_some_and(calendar::traits::is_vigil);
        let is_major_or_dead = day
            .celebration
            .as_deref()
            .is_some_and(|c| matches!(c.rank, Rank::Double1stClass | Rank::Double2ndClass | Rank::GreaterDouble) || c.id == "all-souls");
        let nov_ferial_prefix = if month == 11 && !is_sunday && !resumed && !is_vigil && !is_major_or_dead {
            match (week, wd) {
                (1, Weekday::Monday) => Some("scripture/ferias/november-1-mon"),
                (1, Weekday::Tuesday) => Some("scripture/ferias/november-1-tue"),
                (1, Weekday::Wednesday) => Some("scripture/ferias/november-1-wed"),
                (1, Weekday::Thursday) => Some("scripture/ferias/november-1-thu"),
                (1, Weekday::Friday) => Some("scripture/ferias/november-1-fri"),
                (1, Weekday::Saturday) => Some("scripture/ferias/november-1-sat"),
                (2, Weekday::Monday) => Some("scripture/ferias/november-2-mon"),
                (2, Weekday::Tuesday) => Some("scripture/ferias/november-2-tue"),
                (2, Weekday::Friday) => Some("scripture/ferias/november-2-fri"),
                (3, Weekday::Monday) => Some("scripture/ferias/november-3-mon"),
                (3, Weekday::Tuesday) => Some("scripture/ferias/november-3-tue"),
                (3, Weekday::Wednesday) => Some("scripture/ferias/november-3-wed"),
                (3, Weekday::Thursday) => Some("scripture/ferias/november-3-thu"),
                (3, Weekday::Friday) => Some("scripture/ferias/november-3-fri"),
                (3, Weekday::Saturday) => Some("scripture/ferias/november-3-sat"),
                (4, Weekday::Monday) => Some("scripture/ferias/november-4-mon"),
                (4, Weekday::Tuesday) => Some("scripture/ferias/november-4-tue"),
                (4, Weekday::Wednesday) => Some("scripture/ferias/november-4-wed"),
                (4, Weekday::Thursday) => Some("scripture/ferias/november-4-thu"),
                (4, Weekday::Friday) => Some("scripture/ferias/november-4-fri"),
                (4, Weekday::Saturday) => Some("scripture/ferias/november-4-sat"),
                (5, Weekday::Monday) => Some("scripture/ferias/november-5-mon"),
                (5, Weekday::Tuesday) => Some("scripture/ferias/november-5-tue"),
                (5, Weekday::Wednesday) => Some("scripture/ferias/november-5-wed"),
                (5, Weekday::Thursday) => Some("scripture/ferias/november-5-thu"),
                (5, Weekday::Friday) => Some("scripture/ferias/november-5-fri"),
                (5, Weekday::Saturday) => Some("scripture/ferias/november-5-sat"),
                _ => None,
            }
        } else {
            None
        };
        let effective_prefix = if resumed { prefix } else { sunday_prefix.or(nov_ferial_prefix) };
        return ScriptureAppointment {
            cycle,
            book,
            corpus_prefix: effective_prefix,
            is_initium: (is_sunday_office && is_init) || resumed,
            resumed_initium: resumed,
        };
    }

    // 3. Seasonal temporal cycles (Advent through July).
    match day.season {
        Season::Advent => {
            let is_adv1 = day.date == m.advent1;
            let is_ember_or_vigil =
                day.celebration.as_deref().is_some_and(|c| calendar::traits::is_ember_day(c) || calendar::traits::is_vigil(c));
            let week = ((day.date.ordinal() - m.advent1.ordinal()) / 7) + 1;
            let prefix = if is_adv1 {
                Some("scripture/initia/advent-1")
            } else if day.date == m.advent1.add_days(7) {
                Some("scripture/sundays/advent-2")
            } else if day.date == m.advent1.add_days(14) {
                Some("scripture/sundays/advent-3")
            } else if day.date == m.advent1.add_days(21) {
                Some("scripture/sundays/advent-4")
            } else if !is_sunday && !is_ember_or_vigil {
                match (week, wd) {
                    (1, Weekday::Monday) => Some("scripture/ferias/advent-1-mon"),
                    (1, Weekday::Tuesday) => Some("scripture/ferias/advent-1-tue"),
                    (1, Weekday::Wednesday) => Some("scripture/ferias/advent-1-wed"),
                    (1, Weekday::Thursday) => Some("scripture/ferias/advent-1-thu"),
                    (1, Weekday::Friday) => Some("scripture/ferias/advent-1-fri"),
                    (1, Weekday::Saturday) => Some("scripture/ferias/advent-1-sat"),
                    (2, Weekday::Monday) => Some("scripture/ferias/advent-2-mon"),
                    (2, Weekday::Tuesday) => Some("scripture/ferias/advent-2-tue"),
                    (2, Weekday::Wednesday) => Some("scripture/ferias/advent-2-wed"),
                    (2, Weekday::Thursday) => Some("scripture/ferias/advent-2-thu"),
                    (2, Weekday::Friday) => Some("scripture/ferias/advent-2-fri"),
                    (2, Weekday::Saturday) => Some("scripture/ferias/advent-2-sat"),
                    (3, Weekday::Monday) => Some("scripture/ferias/advent-3-mon"),
                    (3, Weekday::Tuesday) => Some("scripture/ferias/advent-3-tue"),
                    (3, Weekday::Thursday) => Some("scripture/ferias/advent-3-thu"),
                    (4, Weekday::Monday) => Some("scripture/ferias/advent-4-mon"),
                    (4, Weekday::Tuesday) => Some("scripture/ferias/advent-4-tue"),
                    (4, Weekday::Wednesday) => Some("scripture/ferias/advent-4-wed"),
                    (4, Weekday::Thursday) => Some("scripture/ferias/advent-4-thu"),
                    (4, Weekday::Friday) => Some("scripture/ferias/advent-4-fri"),
                    _ => None,
                }
            } else {
                None
            };
            ScriptureAppointment {
                cycle: ScriptureCycle::Advent,
                book: "The Book of the Prophet Isaiah",
                corpus_prefix: prefix,
                is_initium: is_adv1,
                resumed_initium: false,
            }
        }
        Season::Christmas => ScriptureAppointment {
            cycle: ScriptureCycle::Christmas,
            book: "The Epistle of St. Paul to the Romans",
            corpus_prefix: None,
            is_initium: false,
            resumed_initium: false,
        },
        Season::Epiphany => {
            // Covers both Sunday and Saturday Jan 12 anticipation when Jan 13 falls on Sunday,
            // plus Mon–Sat of Epiphany I week (`temporal_week_id = "epiphany-sunday-within-octave"`).
            // Anticipated Sundays and borrowed Epiphany VII–VIII (`pentecost-sunday-22`/`23`)
            // resolve through `proper_id`, with VII–VIII taking Epiphany VI's Scripture cycle.
            let epiph_id = day
                .celebration
                .as_deref()
                .map(|c| c.proper_id.as_deref().unwrap_or(c.id.as_str()))
                .filter(|id| id.starts_with("epiphany-sunday-") || matches!(*id, "pentecost-sunday-22" | "pentecost-sunday-23"))
                .or(day.temporal_week_id.as_deref());
            let (book, sunday_prefix) = match epiph_id {
                Some("epiphany-sunday-1" | "epiphany-sunday-within-octave") => {
                    ("The First Epistle of St. Paul to the Corinthians", Some("scripture/initia/epiphany-1"))
                }
                Some("epiphany-sunday-2") => ("The Second Epistle of St. Paul to the Corinthians", Some("scripture/initia/epiphany-2")),
                Some("epiphany-sunday-3") => ("The Epistle of St. Paul to the Galatians", Some("scripture/initia/epiphany-3")),
                Some("epiphany-sunday-4") => ("The Epistle of St. Paul to the Ephesians", Some("scripture/initia/epiphany-4")),
                Some("epiphany-sunday-5") => ("The Epistle of St. Paul to the Philippians", Some("scripture/initia/epiphany-5")),
                Some("epiphany-sunday-6" | "pentecost-sunday-22" | "pentecost-sunday-23") => {
                    ("The Epistle of St. Paul to the Hebrews", Some("scripture/initia/epiphany-6"))
                }
                _ => ("The Epistle of St. Paul to the Romans", None),
            };
            let is_epiph_sunday = is_sunday_office
                || day.celebration.as_deref().is_some_and(|c| c.id == "epiphany-sunday-1" || c.id.ends_with("-anticipated"));
            let resumed = !is_epiph_sunday && sunday_prefix.is_some() && weekday_resumes_impeded_sunday_initium(day);
            let is_vigil_or_octave = day.celebration.as_deref().is_some_and(|c| {
                calendar::traits::is_vigil(c) || c.id == "epiphany-octave-day" || c.octave_of.as_deref() == Some("epiphany")
            });
            let ferial_prefix = if !is_epiph_sunday && !resumed && !is_vigil_or_octave {
                match (epiph_id, wd) {
                    (Some("epiphany-sunday-1" | "epiphany-sunday-within-octave"), Weekday::Monday) => {
                        Some("scripture/ferias/epiphany-1-mon")
                    }
                    (Some("epiphany-sunday-1" | "epiphany-sunday-within-octave"), Weekday::Tuesday) => {
                        Some("scripture/ferias/epiphany-1-tue")
                    }
                    (Some("epiphany-sunday-1" | "epiphany-sunday-within-octave"), Weekday::Wednesday) => {
                        Some("scripture/ferias/epiphany-1-wed")
                    }
                    (Some("epiphany-sunday-1" | "epiphany-sunday-within-octave"), Weekday::Thursday) => {
                        Some("scripture/ferias/epiphany-1-thu")
                    }
                    (Some("epiphany-sunday-1" | "epiphany-sunday-within-octave"), Weekday::Friday) => {
                        Some("scripture/ferias/epiphany-1-fri")
                    }
                    (Some("epiphany-sunday-1" | "epiphany-sunday-within-octave"), Weekday::Saturday) => {
                        Some("scripture/ferias/epiphany-1-sat")
                    }
                    (Some("epiphany-sunday-2"), Weekday::Monday) => Some("scripture/ferias/epiphany-2-mon"),
                    (Some("epiphany-sunday-2"), Weekday::Tuesday) => Some("scripture/ferias/epiphany-2-tue"),
                    (Some("epiphany-sunday-2"), Weekday::Wednesday) => Some("scripture/ferias/epiphany-2-wed"),
                    (Some("epiphany-sunday-2"), Weekday::Thursday) => Some("scripture/ferias/epiphany-2-thu"),
                    (Some("epiphany-sunday-2"), Weekday::Friday) => Some("scripture/ferias/epiphany-2-fri"),
                    (Some("epiphany-sunday-2"), Weekday::Saturday) => Some("scripture/ferias/epiphany-2-sat"),
                    (Some("epiphany-sunday-3"), Weekday::Monday) => Some("scripture/ferias/epiphany-3-mon"),
                    (Some("epiphany-sunday-3"), Weekday::Tuesday) => Some("scripture/ferias/epiphany-3-tue"),
                    (Some("epiphany-sunday-3"), Weekday::Wednesday) => Some("scripture/ferias/epiphany-3-wed"),
                    (Some("epiphany-sunday-3"), Weekday::Thursday) => Some("scripture/ferias/epiphany-3-thu"),
                    (Some("epiphany-sunday-3"), Weekday::Friday) => Some("scripture/ferias/epiphany-3-fri"),
                    (Some("epiphany-sunday-3"), Weekday::Saturday) => Some("scripture/ferias/epiphany-3-sat"),
                    (Some("epiphany-sunday-4"), Weekday::Monday) => Some("scripture/ferias/epiphany-4-mon"),
                    (Some("epiphany-sunday-4"), Weekday::Tuesday) => Some("scripture/ferias/epiphany-4-tue"),
                    (Some("epiphany-sunday-4"), Weekday::Wednesday) => Some("scripture/ferias/epiphany-4-wed"),
                    (Some("epiphany-sunday-4"), Weekday::Thursday) => Some("scripture/ferias/epiphany-4-thu"),
                    (Some("epiphany-sunday-4"), Weekday::Friday) => Some("scripture/ferias/epiphany-4-fri"),
                    (Some("epiphany-sunday-4"), Weekday::Saturday) => Some("scripture/ferias/epiphany-4-sat"),
                    (Some("epiphany-sunday-5"), Weekday::Monday) => Some("scripture/ferias/epiphany-5-mon"),
                    (Some("epiphany-sunday-5"), Weekday::Tuesday) => Some("scripture/ferias/epiphany-5-tue"),
                    (Some("epiphany-sunday-5"), Weekday::Wednesday) => Some("scripture/ferias/epiphany-5-wed"),
                    (Some("epiphany-sunday-5"), Weekday::Thursday) => Some("scripture/ferias/epiphany-5-thu"),
                    (Some("epiphany-sunday-5"), Weekday::Friday) => Some("scripture/ferias/epiphany-5-fri"),
                    (Some("epiphany-sunday-5"), Weekday::Saturday) => Some("scripture/ferias/epiphany-5-sat"),
                    (Some("epiphany-sunday-6" | "pentecost-sunday-22" | "pentecost-sunday-23"), Weekday::Monday) => {
                        Some("scripture/ferias/epiphany-6-mon")
                    }
                    (Some("epiphany-sunday-6" | "pentecost-sunday-22" | "pentecost-sunday-23"), Weekday::Tuesday) => {
                        Some("scripture/ferias/epiphany-6-tue")
                    }
                    (Some("epiphany-sunday-6" | "pentecost-sunday-22" | "pentecost-sunday-23"), Weekday::Wednesday) => {
                        Some("scripture/ferias/epiphany-6-wed")
                    }
                    (Some("epiphany-sunday-6" | "pentecost-sunday-22" | "pentecost-sunday-23"), Weekday::Thursday) => {
                        Some("scripture/ferias/epiphany-6-thu")
                    }
                    (Some("epiphany-sunday-6" | "pentecost-sunday-22" | "pentecost-sunday-23"), Weekday::Friday) => {
                        Some("scripture/ferias/epiphany-6-fri")
                    }
                    (Some("epiphany-sunday-6" | "pentecost-sunday-22" | "pentecost-sunday-23"), Weekday::Saturday) => {
                        Some("scripture/ferias/epiphany-6-sat")
                    }
                    _ => None,
                }
            } else {
                None
            };
            let prefix = if is_epiph_sunday || resumed { sunday_prefix } else { ferial_prefix };
            ScriptureAppointment {
                cycle: ScriptureCycle::Epiphany,
                book,
                corpus_prefix: prefix,
                is_initium: (is_epiph_sunday || resumed) && sunday_prefix.is_some(),
                resumed_initium: resumed,
            }
        }
        Season::Septuagesima => {
            let is_sept = day.date == m.septuagesima;
            let is_vigil = day.celebration.as_deref().is_some_and(calendar::traits::is_vigil);
            let week = ((day.date.ordinal() - m.septuagesima.ordinal()) / 7) + 1;
            let prefix = if is_sept {
                Some("scripture/initia/septuagesima")
            } else if day.date == m.septuagesima.add_days(7) {
                Some("scripture/sundays/sexagesima")
            } else if day.date == m.septuagesima.add_days(14) {
                Some("scripture/sundays/quinquagesima")
            } else if !is_sunday && !is_vigil {
                match (week, wd) {
                    (1, Weekday::Monday) => Some("scripture/ferias/septuagesima-mon"),
                    (1, Weekday::Tuesday) => Some("scripture/ferias/septuagesima-tue"),
                    (1, Weekday::Wednesday) => Some("scripture/ferias/septuagesima-wed"),
                    (1, Weekday::Thursday) => Some("scripture/ferias/septuagesima-thu"),
                    (1, Weekday::Friday) => Some("scripture/ferias/septuagesima-fri"),
                    (1, Weekday::Saturday) => Some("scripture/ferias/septuagesima-sat"),
                    (2, Weekday::Monday) => Some("scripture/ferias/sexagesima-mon"),
                    (2, Weekday::Tuesday) => Some("scripture/ferias/sexagesima-tue"),
                    (2, Weekday::Wednesday) => Some("scripture/ferias/sexagesima-wed"),
                    (2, Weekday::Thursday) => Some("scripture/ferias/sexagesima-thu"),
                    (2, Weekday::Friday) => Some("scripture/ferias/sexagesima-fri"),
                    (2, Weekday::Saturday) => Some("scripture/ferias/sexagesima-sat"),
                    (3, Weekday::Monday) => Some("scripture/ferias/quinquagesima-mon"),
                    (3, Weekday::Tuesday) => Some("scripture/ferias/quinquagesima-tue"),
                    _ => None,
                }
            } else {
                None
            };
            ScriptureAppointment {
                cycle: ScriptureCycle::Septuagesima,
                book: "The Book of Genesis",
                corpus_prefix: prefix,
                is_initium: is_sept,
                resumed_initium: false,
            }
        }
        Season::Lent => {
            let is_lent1 = day.date == m.lent1;
            let is_laetare = day.date == m.lent1.add_days(21);
            let book = match day.temporal_week_id.as_deref() {
                Some("lent-sunday-1") => "The Second Epistle of St. Paul to the Corinthians",
                Some("lent-sunday-2" | "lent-sunday-3") => "The Book of Genesis",
                Some("laetare-sunday") => "The Book of Exodus",
                _ => "The Book of Genesis",
            };
            let prefix = if is_lent1 {
                Some("scripture/initia/lent-1")
            } else if day.date == m.lent1.add_days(7) {
                Some("scripture/sundays/lent-2")
            } else if day.date == m.lent1.add_days(14) {
                Some("scripture/sundays/lent-3")
            } else if is_laetare {
                Some("scripture/initia/laetare-sunday")
            } else {
                None
            };
            ScriptureAppointment {
                cycle: ScriptureCycle::Lent,
                book,
                corpus_prefix: prefix,
                is_initium: is_lent1 || is_laetare,
                resumed_initium: false,
            }
        }
        Season::Passiontide => {
            let is_passion = day.date == m.passion_sunday;
            let prefix = if is_passion {
                Some("scripture/initia/passion-sunday")
            } else if day.date == m.passion_sunday.add_days(7) {
                Some("scripture/sundays/palm-sunday")
            } else {
                None
            };
            ScriptureAppointment {
                cycle: ScriptureCycle::Passiontide,
                book: "The Book of the Prophet Jeremiah",
                corpus_prefix: prefix,
                is_initium: is_passion,
                resumed_initium: false,
            }
        }
        Season::Easter => {
            let is_low = day.date == m.low_sunday;
            let (book, sunday_prefix, is_init) = match day.temporal_week_id.as_deref() {
                Some("low-sunday") => ("The Acts of the Apostles", None, false),
                Some("easter-sunday-2") => ("The Acts of the Apostles", Some("scripture/sundays/easter-2"), false),
                Some("easter-sunday-3") => ("The Revelation of St. John", Some("scripture/initia/easter-3"), true),
                Some("easter-sunday-4") => ("The General Epistle of St. James", Some("scripture/initia/easter-4"), true),
                Some("easter-sunday-5") => ("The Epistles of St. Peter and St. John", Some("scripture/initia/easter-5"), true),
                Some("ascension-sunday-within-octave") => {
                    ("The Epistles of St. Peter and St. John", Some("scripture/sundays/ascension-sunday"), false)
                }
                _ => ("The Acts of the Apostles", None, false),
            };
            let resumed = !is_sunday && is_init && weekday_resumes_impeded_sunday_initium(day);
            let prefix = if is_low {
                Some("scripture/initia/low-sunday")
            } else if is_sunday_office || resumed {
                sunday_prefix
            } else {
                None
            };
            ScriptureAppointment {
                cycle: ScriptureCycle::Paschaltide,
                book,
                corpus_prefix: prefix,
                is_initium: is_low || (is_sunday_office && is_init) || resumed,
                resumed_initium: resumed,
            }
        }
        Season::Pentecost => {
            // Two-week cadence per book of Kings (Pentecost II, IV, VI, VIII) so all four books
            // (1–2 Samuel, 1–2 Kings) are opened before August Week 1 under the Julian Paschalion
            // (where Pentecost IX never falls before August in 2026–2053).
            let (book, sunday_prefix, is_init) = match day.temporal_week_id.as_deref() {
                Some("pentecost-sunday-2") => ("The First Book of Samuel", Some("scripture/initia/pentecost-2"), true),
                Some("pentecost-sunday-3") => ("The First Book of Samuel", Some("scripture/sundays/pentecost-3"), false),
                Some("pentecost-sunday-4") => ("The Second Book of Samuel", Some("scripture/initia/pentecost-4"), true),
                Some("pentecost-sunday-5") => ("The Second Book of Samuel", Some("scripture/sundays/pentecost-5"), false),
                Some("pentecost-sunday-6") => ("The First Book of the Kings", Some("scripture/initia/pentecost-6"), true),
                Some("pentecost-sunday-7") => ("The First Book of the Kings", Some("scripture/sundays/pentecost-7"), false),
                Some("pentecost-sunday-8") => ("The Second Book of the Kings", Some("scripture/initia/pentecost-8"), true),
                _ => ("The Second Book of the Kings", None, false),
            };
            let resumed = !is_sunday && is_init && weekday_resumes_impeded_sunday_initium(day);
            let prefix = if is_sunday_office || resumed { sunday_prefix } else { None };
            ScriptureAppointment {
                cycle: ScriptureCycle::Kings,
                book,
                corpus_prefix: prefix,
                is_initium: (is_sunday_office && is_init) || resumed,
                resumed_initium: resumed,
            }
        }
    }
}

/// Whether a weekday actually reads the occurring Scripture (i.e. not a Double or higher feast,
/// not All Souls / Office of the Dead, and not a Vigil).
fn is_free_scripture_weekday(day: &Day) -> bool {
    match day.celebration.as_deref() {
        None => true,
        Some(c) => {
            c.id != "all-souls"
                && !calendar::traits::is_vigil(c)
                && (c.is_category(Category::Feria) || matches!(c.rank, Rank::Simple | Rank::SemiDouble))
        }
    }
}

/// Checks whether a free weekday resumes a Sunday *initium* impeded by a I/II Class feast
/// that supersedes an ordinary Sunday across Epiphany, Paschaltide, Pentecost, and
/// August–November. Selects the first free weekday after the impeded Sunday, skipping fixed
/// Monday/Tuesday blockers (e.g. St. Athanasius May 2 + Finding of the Cross May 3, Commem.
/// St. Paul Jun 30, St. Irenaeus Jul 3, St. Anne Jul 26, St. Joachim Aug 16, SS. Cornelius &
/// Cyprian Sep 16, St. Jerome Sep 30, Vigil Oct 31, All Saints Nov 1, All Souls Nov 2).
fn weekday_resumes_impeded_sunday_initium(day: &Day) -> bool {
    if !is_free_scripture_weekday(day) {
        return false;
    }
    let sunday = day.date.add_days(-day.date.weekday().number());
    let resume_offset = match (sunday.month(), sunday.day()) {
        (5, 1) => 3,   // Mon May 2 St. Athanasius (Double), Tue May 3 Finding of the Cross (2nd) -> Wed May 4
        (6, 29) => 2,  // Mon Jun 30 Commem. St. Paul (Greater Double) -> Tue Jul 1
        (7, 2) => 2,   // Mon Jul 3 St. Irenaeus (Double) -> Tue Jul 4
        (7, 25) => 2,  // Mon Jul 26 St. Anne (2nd Class) -> Tue Jul 27
        (8, 15) => 2,  // Mon Aug 16 St. Joachim (2nd Class) -> Tue Aug 17
        (9, 15) => 2,  // Mon Sep 16 SS. Cornelius & Cyprian (Double) -> Tue Sep 17
        (9, 29) => 2,  // Mon Sep 30 St. Jerome (Greater Double) -> Tue Oct 1
        (10, 30) => 4, // Mon Oct 31 Vigil, Tue Nov 1 All Saints, Wed Nov 2 All Souls -> Thu Nov 3
        (10, 31) => 3, // Mon Nov 1 All Saints, Tue Nov 2 All Souls -> Wed Nov 3
        (11, 1) => 2,  // Mon Nov 2 All Souls -> Tue Nov 3
        (2, 2) | (4, 23) | (4, 25) | (5, 3) | (6, 24) | (7, 26) | (8, 6) | (8, 16) | (8, 24) | (9, 21) | (10, 18) | (10, 25) | (10, 29) => {
            1
        }
        _ => return false,
    };
    day.date == sunday.add_days(resume_offset)
}

/// Resolves the Matins Gospel read after the *Te Deum* on Sundays and major feasts
/// (following the AWRV Western Rite Supplement, St. Benedict Breviary pp. (4)–(16)).
pub fn resolve_gospel(day: &Day, moveable: Option<&MoveableDates>) -> Option<GospelAppointment> {
    let computed;
    let m = match moveable {
        Some(m) => m,
        None => {
            computed = MoveableDates::compute(day.date.year());
            &computed
        }
    };

    let is_sunday_office =
        day.date.weekday() == Weekday::Sunday && day.celebration.as_deref().is_none_or(|c| c.is_category(Category::Sunday));
    // Last Sunday after Pentecost (Sunday immediately before Advent I): Matt. 24:15-35
    // (Western Rite Supplement p. (11)). Checked before numbered Pentecost Sundays so it always
    // takes precedence regardless of Easter date.
    if is_sunday_office && day.date == m.advent1.add_days(-7) {
        return Some(GospelAppointment { key: "scripture/gospels/pentecost-last", evangelist: "St. Matthew", is_beginning: false });
    }

    if let Some(c) = day.celebration.as_deref() {
        // Resumed Epiphany Sundays and Epiphany VII/VIII redirect via `proper_id`.
        let lookup_id = match c.proper_id.as_deref() {
            Some(p) if c.id.ends_with("-resumed") || matches!(c.id.as_str(), "epiphany-sunday-7" | "epiphany-sunday-8") => p,
            _ => c.id.as_str(),
        };
        match lookup_id {
            "advent-sunday-1" => {
                return Some(GospelAppointment { key: "scripture/gospels/advent-1", evangelist: "St. Luke", is_beginning: false });
            }
            "advent-sunday-2" => {
                return Some(GospelAppointment { key: "scripture/gospels/advent-2", evangelist: "St. Matthew", is_beginning: false });
            }
            "advent-sunday-3" => {
                return Some(GospelAppointment { key: "scripture/gospels/advent-3", evangelist: "St. John", is_beginning: false });
            }
            "advent-sunday-4" => {
                return Some(GospelAppointment { key: "scripture/gospels/advent-4", evangelist: "St. Luke", is_beginning: false });
            }
            "vigil-nativity" => {
                return Some(GospelAppointment { key: "scripture/gospels/vigil-nativity", evangelist: "St. Matthew", is_beginning: false });
            }
            "nativity-sunday-within-octave" => {
                return Some(GospelAppointment {
                    key: "scripture/gospels/nativity-sunday-within-octave",
                    evangelist: "St. Luke",
                    is_beginning: false,
                });
            }
            "christmas" => {
                return Some(GospelAppointment { key: "scripture/gospels/nativity", evangelist: "St. Luke", is_beginning: false });
            }
            "circumcision" | "holy-name-jesus" => {
                return Some(GospelAppointment { key: "scripture/gospels/circumcision", evangelist: "St. Luke", is_beginning: false });
            }
            "epiphany" => {
                return Some(GospelAppointment { key: "scripture/gospels/epiphany", evangelist: "St. Matthew", is_beginning: false });
            }
            "epiphany-octave-day" => {
                return Some(GospelAppointment {
                    key: "scripture/gospels/epiphany-octave-day",
                    evangelist: "St. John",
                    is_beginning: false,
                });
            }
            "purification-bvm" => {
                return Some(GospelAppointment { key: "scripture/gospels/purification-bvm", evangelist: "St. Luke", is_beginning: false });
            }
            "st-joseph" | "solemnity-st-joseph" => {
                return Some(GospelAppointment { key: "scripture/gospels/st-joseph", evangelist: "St. Matthew", is_beginning: false });
            }
            "annunciation" => {
                return Some(GospelAppointment { key: "scripture/gospels/annunciation", evangelist: "St. Luke", is_beginning: false });
            }
            "epiphany-sunday-1" => {
                return Some(GospelAppointment { key: "scripture/gospels/epiphany-1", evangelist: "St. Luke", is_beginning: false });
            }
            "epiphany-sunday-2" => {
                return Some(GospelAppointment { key: "scripture/gospels/epiphany-2", evangelist: "St. John", is_beginning: false });
            }
            "epiphany-sunday-3" => {
                return Some(GospelAppointment { key: "scripture/gospels/epiphany-3", evangelist: "St. Matthew", is_beginning: false });
            }
            "epiphany-sunday-4" => {
                return Some(GospelAppointment { key: "scripture/gospels/epiphany-4", evangelist: "St. Matthew", is_beginning: false });
            }
            "epiphany-sunday-5" => {
                return Some(GospelAppointment { key: "scripture/gospels/epiphany-5", evangelist: "St. Matthew", is_beginning: false });
            }
            "epiphany-sunday-6" => {
                return Some(GospelAppointment { key: "scripture/gospels/epiphany-6", evangelist: "St. Matthew", is_beginning: false });
            }
            "septuagesima" => {
                return Some(GospelAppointment { key: "scripture/gospels/septuagesima", evangelist: "St. Matthew", is_beginning: false });
            }
            "sexagesima" => {
                return Some(GospelAppointment { key: "scripture/gospels/sexagesima", evangelist: "St. Luke", is_beginning: false });
            }
            "quinquagesima" => {
                return Some(GospelAppointment { key: "scripture/gospels/quinquagesima", evangelist: "St. Luke", is_beginning: false });
            }
            "lent-sunday-1" => {
                return Some(GospelAppointment { key: "scripture/gospels/lent-1", evangelist: "St. Matthew", is_beginning: false });
            }
            "lent-sunday-2" => {
                return Some(GospelAppointment { key: "scripture/gospels/lent-2", evangelist: "St. Matthew", is_beginning: false });
            }
            "lent-sunday-3" => {
                return Some(GospelAppointment { key: "scripture/gospels/lent-3", evangelist: "St. Luke", is_beginning: false });
            }
            "laetare-sunday" => {
                return Some(GospelAppointment { key: "scripture/gospels/laetare-sunday", evangelist: "St. John", is_beginning: false });
            }
            "passion-sunday" => {
                return Some(GospelAppointment { key: "scripture/gospels/passion-sunday", evangelist: "St. John", is_beginning: false });
            }
            "palm-sunday" => {
                return Some(GospelAppointment { key: "scripture/gospels/palm-sunday", evangelist: "St. Matthew", is_beginning: false });
            }
            "easter-sunday" => {
                return Some(GospelAppointment { key: "scripture/gospels/easter-sunday", evangelist: "St. Mark", is_beginning: false });
            }
            "easter-monday" => {
                return Some(GospelAppointment { key: "scripture/gospels/easter-monday", evangelist: "St. Luke", is_beginning: false });
            }
            "easter-tuesday" => {
                return Some(GospelAppointment { key: "scripture/gospels/easter-tuesday", evangelist: "St. Luke", is_beginning: false });
            }
            "low-sunday" => {
                return Some(GospelAppointment { key: "scripture/gospels/low-sunday", evangelist: "St. John", is_beginning: false });
            }
            "easter-sunday-2" => {
                return Some(GospelAppointment { key: "scripture/gospels/easter-2", evangelist: "St. John", is_beginning: false });
            }
            "easter-sunday-3" => {
                return Some(GospelAppointment { key: "scripture/gospels/easter-3", evangelist: "St. John", is_beginning: false });
            }
            "easter-sunday-4" => {
                return Some(GospelAppointment { key: "scripture/gospels/easter-4", evangelist: "St. John", is_beginning: false });
            }
            "easter-sunday-5" => {
                return Some(GospelAppointment { key: "scripture/gospels/easter-5", evangelist: "St. John", is_beginning: false });
            }
            "ascension" | "ascension-octave-day" => {
                return Some(GospelAppointment { key: "scripture/gospels/ascension", evangelist: "St. Mark", is_beginning: false });
            }
            "ascension-sunday-within-octave" => {
                return Some(GospelAppointment { key: "scripture/gospels/ascension-sunday", evangelist: "St. John", is_beginning: false });
            }
            "pentecost" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-sunday", evangelist: "St. John", is_beginning: false });
            }
            "pentecost-octave-day-2" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-monday", evangelist: "St. John", is_beginning: false });
            }
            "pentecost-octave-day-3" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-tuesday", evangelist: "St. John", is_beginning: false });
            }
            "trinity-sunday" => {
                return Some(GospelAppointment { key: "scripture/gospels/trinity-sunday", evangelist: "St. John", is_beginning: false });
            }
            "corpus-christi" | "corpus-christi-octave-day" => {
                return Some(GospelAppointment { key: "scripture/gospels/corpus-christi", evangelist: "St. John", is_beginning: false });
            }
            "nativity-john-baptist" | "nativity-john-baptist-octave-day" => {
                return Some(GospelAppointment {
                    key: "scripture/gospels/nativity-st-john-baptist",
                    evangelist: "St. Luke",
                    is_beginning: false,
                });
            }
            "visitation-bvm" => {
                return Some(GospelAppointment { key: "scripture/gospels/visitation-bvm", evangelist: "St. Luke", is_beginning: false });
            }
            "transfiguration" => {
                return Some(GospelAppointment {
                    key: "scripture/gospels/transfiguration",
                    evangelist: "St. Matthew",
                    is_beginning: false,
                });
            }
            "exaltation-holy-cross" | "finding-holy-cross" => {
                return Some(GospelAppointment {
                    key: "scripture/gospels/exaltation-holy-cross",
                    evangelist: "St. John",
                    is_beginning: false,
                });
            }
            "christ-the-king" => {
                return Some(GospelAppointment { key: "scripture/gospels/christ-the-king", evangelist: "St. John", is_beginning: false });
            }
            "all-saints" | "all-saints-octave-day" => {
                return Some(GospelAppointment { key: "scripture/gospels/all-saints", evangelist: "St. Matthew", is_beginning: false });
            }
            "pentecost-sunday-2" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-2", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-3" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-3", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-4" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-4", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-5" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-5", evangelist: "St. Matthew", is_beginning: false });
            }
            "pentecost-sunday-6" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-6", evangelist: "St. Mark", is_beginning: false });
            }
            "pentecost-sunday-7" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-7", evangelist: "St. Matthew", is_beginning: false });
            }
            "pentecost-sunday-8" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-8", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-9" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-9", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-10" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-10", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-11" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-11", evangelist: "St. Mark", is_beginning: false });
            }
            "pentecost-sunday-12" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-12", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-13" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-13", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-14" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-14", evangelist: "St. Matthew", is_beginning: false });
            }
            "pentecost-sunday-15" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-15", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-16" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-16", evangelist: "St. Luke", is_beginning: false });
            }
            "pentecost-sunday-17" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-17", evangelist: "St. Matthew", is_beginning: false });
            }
            "pentecost-sunday-18" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-18", evangelist: "St. Matthew", is_beginning: false });
            }
            "pentecost-sunday-19" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-19", evangelist: "St. Matthew", is_beginning: false });
            }
            "pentecost-sunday-20" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-20", evangelist: "St. John", is_beginning: false });
            }
            "pentecost-sunday-21" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-21", evangelist: "St. Matthew", is_beginning: false });
            }
            "pentecost-sunday-22" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-22", evangelist: "St. Matthew", is_beginning: false });
            }
            "pentecost-sunday-23" => {
                return Some(GospelAppointment { key: "scripture/gospels/pentecost-23", evangelist: "St. Matthew", is_beginning: false });
            }
            _ => {}
        }
        // Fallback for twelve-lesson feasts of Saints, Angels, B.V.M., and Dedication: Common Gospel.
        if matches!(c.rank, Rank::Double1stClass | Rank::Double2ndClass | Rank::GreaterDouble)
            && !c.is_category(Category::Feria)
            && !c.is_category(Category::Sunday)
            && !calendar::traits::is_vigil(c)
        {
            let cat = if c.id == "holy-innocents" { Some(Category::Martyrs) } else { c.category };
            return cat.and_then(common_gospel);
        }
    }

    None
}

fn seasonal_cycle_for(day: &Day, moveable: &MoveableDates) -> ScriptureCycle {
    if let Some((month, _)) = monthly_sunday_cycle(day.date, moveable) {
        return match month {
            8 => ScriptureCycle::August,
            9 => ScriptureCycle::September,
            10 => ScriptureCycle::October,
            _ => ScriptureCycle::November,
        };
    }
    match day.season {
        Season::Advent => ScriptureCycle::Advent,
        Season::Christmas => ScriptureCycle::Christmas,
        Season::Epiphany => ScriptureCycle::Epiphany,
        Season::Septuagesima => ScriptureCycle::Septuagesima,
        Season::Lent => ScriptureCycle::Lent,
        Season::Passiontide => ScriptureCycle::Passiontide,
        Season::Easter => ScriptureCycle::Paschaltide,
        Season::Pentecost => ScriptureCycle::Kings,
    }
}

fn common_nocturn_1_scripture(category: Category) -> Option<(&'static str, &'static str)> {
    match category {
        Category::Apostle => Some(("The First Epistle of St. Paul to the Corinthians", "scripture/commons/apostle")),
        Category::Evangelist => Some(("The Book of the Prophet Ezekiel", "scripture/commons/evangelist")),
        Category::Martyr | Category::BishopMartyr => Some(("The Book of Wisdom", "scripture/commons/martyr")),
        Category::Martyrs => Some(("The Epistle of St. Paul to the Romans", "scripture/commons/martyrs")),
        Category::ConfessorBishop => Some(("The First Epistle of St. Paul to Timothy", "scripture/commons/confessor-bishop")),
        Category::ConfessorDoctor => Some(("The Book of Ecclesiasticus", "scripture/commons/confessor-doctor")),
        Category::Confessor => Some(("The Book of Wisdom", "scripture/commons/confessor")),
        Category::Virgin | Category::VirginMartyr => Some(("The First Epistle of St. Paul to the Corinthians", "scripture/commons/virgin")),
        Category::HolyWoman => Some(("The Book of Proverbs", "scripture/commons/holy-woman")),
        Category::BlessedVirgin => Some(("The Book of Proverbs", "scripture/commons/bvm")),
        Category::Dedication => Some(("The Revelation of St. John", "scripture/commons/dedication")),
        Category::Angel => Some(("The Book of Daniel", "scripture/propers/common-angel")),
        Category::Lord | Category::Feria | Category::Sunday => None,
    }
}

fn common_gospel(category: Category) -> Option<GospelAppointment> {
    let (key, evangelist) = match category {
        Category::Apostle => ("scripture/gospels/common-apostle", "St. John"),
        Category::Evangelist => ("scripture/gospels/common-evangelist", "St. Luke"),
        Category::Martyr | Category::BishopMartyr => ("scripture/gospels/common-martyr", "St. Matthew"),
        Category::Martyrs => ("scripture/gospels/common-martyrs", "St. Luke"),
        Category::ConfessorBishop => ("scripture/gospels/common-confessor-bishop", "St. Matthew"),
        Category::ConfessorDoctor => ("scripture/gospels/common-confessor-doctor", "St. Matthew"),
        Category::Confessor => ("scripture/gospels/common-confessor", "St. Luke"),
        Category::Virgin | Category::VirginMartyr => ("scripture/gospels/common-virgin", "St. Matthew"),
        Category::HolyWoman => ("scripture/gospels/common-holy-woman", "St. Matthew"),
        Category::BlessedVirgin => ("scripture/gospels/common-bvm", "St. Luke"),
        Category::Angel => ("scripture/gospels/common-angel", "St. Matthew"),
        Category::Dedication => ("scripture/gospels/common-dedication", "St. Luke"),
        Category::Lord | Category::Feria | Category::Sunday => return None,
    };
    Some(GospelAppointment { key, evangelist, is_beginning: false })
}

/// The Gospel read after the *Te Deum* of a twelve-lesson Matins, with its corpus key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatinsGospel {
    /// Corpus key under `data/texts/scripture/gospels.txt`.
    pub key: String,
    /// Evangelist name for the announcement ("St. Matthew", "St. Mark", "St. Luke", "St. John").
    pub evangelist: &'static str,
    /// "The Beginning" (the pericope opens the Gospel at 1:1) rather than "The Continuation".
    pub is_beginning: bool,
}

impl From<GospelAppointment> for MatinsGospel {
    fn from(g: GospelAppointment) -> Self {
        MatinsGospel { key: g.key.to_string(), evangelist: g.evangelist, is_beginning: g.is_beginning }
    }
}

/// A Gospel citation (`Matt. 23:34`, `Luke 1:26, 27`, `John 15:26, 27; 16:1-4`): its
/// evangelist and the verse spans it reads, each `((chapter, verse), (chapter, verse))`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GospelCitation {
    pub evangelist: &'static str,
    pub spans: Vec<((u32, u32), (u32, u32))>,
}

impl GospelCitation {
    /// Parses a citation, with or without its leading `!`. `None` outside the four Gospels.
    pub fn parse(citation: &str) -> Option<GospelCitation> {
        let c = citation.trim().trim_start_matches('!').trim_start();
        let (evangelist, rest) = [("Matt.", "St. Matthew"), ("Mark", "St. Mark"), ("Luke", "St. Luke"), ("John", "St. John")]
            .into_iter()
            .find_map(|(book, evangelist)| c.strip_prefix(book).map(|rest| (evangelist, rest)))?;
        let number = |s: &str| s.trim().trim_end_matches(['.', ',']).parse::<u32>().ok();
        let mut spans = Vec::new();
        for group in rest.split(';') {
            let (chapter, verses) = group.split_once(':')?;
            let chapter = number(chapter)?;
            for item in verses.split(',') {
                let (from, to) = item.split_once(['-', '–']).unwrap_or((item, item));
                let to = match to.split_once(':') {
                    Some((ch, v)) => (number(ch)?, number(v)?),
                    None => (chapter, number(to)?),
                };
                spans.push(((chapter, number(from)?), to));
            }
        }
        (!spans.is_empty()).then_some(GospelCitation { evangelist, spans })
    }

    /// The text's citation: its first line, when that is a `!` citation line.
    pub fn of_text(text: &str) -> Option<GospelCitation> {
        text.lines().map(str::trim).find(|l| !l.is_empty()).and_then(|l| l.strip_prefix('!')).and_then(GospelCitation::parse)
    }

    /// The first verse read, as `(chapter, verse)`.
    pub fn start(&self) -> (u32, u32) {
        self.spans[0].0
    }

    /// Whether this citation begins where `other` begins.
    pub fn begins_with(&self, other: &GospelCitation) -> bool {
        self.evangelist == other.evangelist && self.start() == other.start()
    }

    /// Whether this citation reads the verse where `other` begins.
    pub fn covers_start_of(&self, other: &GospelCitation) -> bool {
        let v = other.start();
        self.evangelist == other.evangelist && self.spans.iter().any(|&(from, to)| from <= v && v <= to)
    }
}

/// The Gospel read after the *Te Deum*: "the occurrent Gospel" (St. Benedict Breviary p. 23),
/// the one whose homily Nocturn III has just read, so it reads the verse where `homily` (Lesson
/// ix, whose `!` line cites its pericope) begins. The Breviary prints it with each office: the
/// Conception's Luke 1:26-28 (p. 690), St. Stephen's Matt. 23:34-39 (p. 170), Christmas's Matt.
/// 1:1-16, "The Beginning of the holy Gospel" (p. 164). The day's own entry
/// (`scripture/gospels/<feast id>`) comes first, then [`resolve_gospel`]'s Sunday, feast and
/// Common appointment, when either reads the homily's first verse; then any Gospel in the corpus
/// that begins at that verse (the Common of Martyrs in Paschaltide takes S. Mark's, p. 65*).
/// Where Lesson ix cites no Gospel, or none of these reads its verse, [`resolve_gospel`]'s
/// appointment stands.
pub fn matins_gospel(day: &Day, moveable: Option<&MoveableDates>, corpus: &corpus::Corpus, homily: &str) -> Option<MatinsGospel> {
    let appointed = resolve_gospel(day, moveable).map(MatinsGospel::from);
    let Some(homily) = GospelCitation::of_text(homily) else {
        return appointed;
    };
    let reads_homily = |key: &str| GospelCitation::of_text(corpus.get(key)).is_some_and(|g| g.covers_start_of(&homily));
    let found = |key: String| {
        let start = GospelCitation::of_text(corpus.get(&key)).map_or(homily.start(), |g| g.start());
        MatinsGospel { key, evangelist: homily.evangelist, is_beginning: start == (1, 1) }
    };
    if let Some(c) = day.celebration.as_deref() {
        for id in [Some(c.id.as_str()), c.proper_id.as_deref()].into_iter().flatten() {
            let key = format!("scripture/gospels/{id}");
            if reads_homily(&key) {
                return Some(found(key));
            }
        }
    }
    if let Some(g) = appointed.as_ref().filter(|g| reads_homily(&g.key)) {
        return Some(found(g.key.clone()));
    }
    corpus
        .concrete()
        .filter(|(key, text)| {
            key.starts_with("scripture/gospels/") && GospelCitation::of_text(text).is_some_and(|g| g.begins_with(&homily))
        })
        .map(|(key, _)| key)
        .min()
        .map(|key| found(key.to_string()))
        .or(appointed)
}

/// Every corpus key named by the lectionary engine, checked by `office validate`.
pub const REQUIRED_LECTIONARY_KEYS: &[&str] = &[
    "scripture/initia/advent-1-i",
    "scripture/initia/advent-1-ii",
    "scripture/initia/advent-1-iii",
    "scripture/initia/advent-1-iv",
    "scripture/initia/nativity-i",
    "scripture/initia/nativity-ii",
    "scripture/initia/nativity-iii",
    "scripture/initia/nativity-iv",
    "scripture/initia/epiphany-i",
    "scripture/initia/epiphany-ii",
    "scripture/initia/epiphany-iii",
    "scripture/initia/epiphany-iv",
    "scripture/initia/epiphany-1-i",
    "scripture/initia/epiphany-1-ii",
    "scripture/initia/epiphany-1-iii",
    "scripture/initia/epiphany-1-iv",
    "scripture/initia/epiphany-2-i",
    "scripture/initia/epiphany-2-ii",
    "scripture/initia/epiphany-2-iii",
    "scripture/initia/epiphany-2-iv",
    "scripture/initia/epiphany-3-i",
    "scripture/initia/epiphany-3-ii",
    "scripture/initia/epiphany-3-iii",
    "scripture/initia/epiphany-3-iv",
    "scripture/initia/epiphany-4-i",
    "scripture/initia/epiphany-4-ii",
    "scripture/initia/epiphany-4-iii",
    "scripture/initia/epiphany-4-iv",
    "scripture/initia/epiphany-5-i",
    "scripture/initia/epiphany-5-ii",
    "scripture/initia/epiphany-5-iii",
    "scripture/initia/epiphany-5-iv",
    "scripture/initia/epiphany-6-i",
    "scripture/initia/epiphany-6-ii",
    "scripture/initia/epiphany-6-iii",
    "scripture/initia/epiphany-6-iv",
    "scripture/initia/septuagesima-i",
    "scripture/initia/septuagesima-ii",
    "scripture/initia/septuagesima-iii",
    "scripture/initia/septuagesima-iv",
    "scripture/initia/lent-1-i",
    "scripture/initia/lent-1-ii",
    "scripture/initia/lent-1-iii",
    "scripture/initia/lent-1-iv",
    "scripture/initia/laetare-sunday-i",
    "scripture/initia/laetare-sunday-ii",
    "scripture/initia/laetare-sunday-iii",
    "scripture/initia/laetare-sunday-iv",
    "scripture/initia/passion-sunday-i",
    "scripture/initia/passion-sunday-ii",
    "scripture/initia/passion-sunday-iii",
    "scripture/initia/passion-sunday-iv",
    "scripture/initia/easter-sunday-i",
    "scripture/initia/easter-sunday-ii",
    "scripture/initia/easter-sunday-iii",
    "scripture/initia/easter-sunday-iv",
    "scripture/initia/low-sunday-i",
    "scripture/initia/low-sunday-ii",
    "scripture/initia/low-sunday-iii",
    "scripture/initia/low-sunday-iv",
    "scripture/initia/easter-3-i",
    "scripture/initia/easter-3-ii",
    "scripture/initia/easter-3-iii",
    "scripture/initia/easter-3-iv",
    "scripture/initia/easter-4-i",
    "scripture/initia/easter-4-ii",
    "scripture/initia/easter-4-iii",
    "scripture/initia/easter-4-iv",
    "scripture/initia/easter-5-i",
    "scripture/initia/easter-5-ii",
    "scripture/initia/easter-5-iii",
    "scripture/initia/easter-5-iv",
    "scripture/initia/ascension-i",
    "scripture/initia/ascension-ii",
    "scripture/initia/ascension-iii",
    "scripture/initia/ascension-iv",
    "scripture/initia/pentecost-sunday-i",
    "scripture/initia/pentecost-sunday-ii",
    "scripture/initia/pentecost-sunday-iii",
    "scripture/initia/pentecost-sunday-iv",
    "scripture/initia/trinity-sunday-i",
    "scripture/initia/trinity-sunday-ii",
    "scripture/initia/trinity-sunday-iii",
    "scripture/initia/trinity-sunday-iv",
    "scripture/initia/pentecost-2-i",
    "scripture/initia/pentecost-2-ii",
    "scripture/initia/pentecost-2-iii",
    "scripture/initia/pentecost-2-iv",
    "scripture/initia/pentecost-4-i",
    "scripture/initia/pentecost-4-ii",
    "scripture/initia/pentecost-4-iii",
    "scripture/initia/pentecost-4-iv",
    "scripture/initia/pentecost-6-i",
    "scripture/initia/pentecost-6-ii",
    "scripture/initia/pentecost-6-iii",
    "scripture/initia/pentecost-6-iv",
    "scripture/initia/pentecost-8-i",
    "scripture/initia/pentecost-8-ii",
    "scripture/initia/pentecost-8-iii",
    "scripture/initia/pentecost-8-iv",
    "scripture/initia/august-1-i",
    "scripture/initia/august-1-ii",
    "scripture/initia/august-1-iii",
    "scripture/initia/august-1-iv",
    "scripture/initia/august-3-i",
    "scripture/initia/august-3-ii",
    "scripture/initia/august-3-iii",
    "scripture/initia/august-3-iv",
    "scripture/initia/august-4-i",
    "scripture/initia/august-4-ii",
    "scripture/initia/august-4-iii",
    "scripture/initia/august-4-iv",
    "scripture/initia/august-5-i",
    "scripture/initia/august-5-ii",
    "scripture/initia/august-5-iii",
    "scripture/initia/august-5-iv",
    "scripture/initia/september-1-i",
    "scripture/initia/september-1-ii",
    "scripture/initia/september-1-iii",
    "scripture/initia/september-1-iv",
    "scripture/initia/september-3-i",
    "scripture/initia/september-3-ii",
    "scripture/initia/september-3-iii",
    "scripture/initia/september-3-iv",
    "scripture/initia/september-4-i",
    "scripture/initia/september-4-ii",
    "scripture/initia/september-4-iii",
    "scripture/initia/september-4-iv",
    "scripture/initia/september-5-i",
    "scripture/initia/september-5-ii",
    "scripture/initia/september-5-iii",
    "scripture/initia/september-5-iv",
    "scripture/initia/october-1-i",
    "scripture/initia/october-1-ii",
    "scripture/initia/october-1-iii",
    "scripture/initia/october-1-iv",
    "scripture/initia/october-4-i",
    "scripture/initia/october-4-ii",
    "scripture/initia/october-4-iii",
    "scripture/initia/october-4-iv",
    "scripture/initia/november-1-i",
    "scripture/initia/november-1-ii",
    "scripture/initia/november-1-iii",
    "scripture/initia/november-1-iv",
    "scripture/initia/november-3-i",
    "scripture/initia/november-3-ii",
    "scripture/initia/november-3-iii",
    "scripture/initia/november-3-iv",
    "scripture/initia/november-4-i",
    "scripture/initia/november-4-ii",
    "scripture/initia/november-4-iii",
    "scripture/initia/november-4-iv",
    "scripture/gospels/advent-1",
    "scripture/gospels/advent-2",
    "scripture/gospels/advent-3",
    "scripture/gospels/advent-4",
    "scripture/gospels/vigil-nativity",
    "scripture/gospels/nativity",
    "scripture/gospels/nativity-sunday-within-octave",
    "scripture/gospels/epiphany",
    "scripture/gospels/epiphany-octave-day",
    "scripture/gospels/epiphany-1",
    "scripture/gospels/epiphany-2",
    "scripture/gospels/epiphany-3",
    "scripture/gospels/epiphany-4",
    "scripture/gospels/epiphany-5",
    "scripture/gospels/epiphany-6",
    "scripture/gospels/septuagesima",
    "scripture/gospels/sexagesima",
    "scripture/gospels/quinquagesima",
    "scripture/gospels/lent-1",
    "scripture/gospels/lent-2",
    "scripture/gospels/lent-3",
    "scripture/gospels/laetare-sunday",
    "scripture/gospels/passion-sunday",
    "scripture/gospels/palm-sunday",
    "scripture/gospels/easter-sunday",
    "scripture/gospels/low-sunday",
    "scripture/gospels/easter-2",
    "scripture/gospels/easter-3",
    "scripture/gospels/easter-4",
    "scripture/gospels/easter-5",
    "scripture/gospels/ascension",
    "scripture/gospels/ascension-sunday",
    "scripture/gospels/pentecost-sunday",
    "scripture/gospels/trinity-sunday",
    "scripture/gospels/corpus-christi",
    "scripture/gospels/pentecost-2",
    "scripture/gospels/pentecost-3",
    "scripture/gospels/pentecost-4",
    "scripture/gospels/pentecost-5",
    "scripture/gospels/pentecost-6",
    "scripture/gospels/pentecost-7",
    "scripture/gospels/pentecost-8",
    "scripture/gospels/pentecost-9",
    "scripture/gospels/pentecost-10",
    "scripture/gospels/pentecost-11",
    "scripture/gospels/pentecost-12",
    "scripture/gospels/pentecost-13",
    "scripture/gospels/pentecost-14",
    "scripture/gospels/pentecost-15",
    "scripture/gospels/pentecost-16",
    "scripture/gospels/pentecost-17",
    "scripture/gospels/pentecost-18",
    "scripture/gospels/pentecost-19",
    "scripture/gospels/pentecost-20",
    "scripture/gospels/pentecost-21",
    "scripture/gospels/pentecost-22",
    "scripture/gospels/pentecost-23",
    "scripture/gospels/pentecost-last",
    "scripture/gospels/common-apostle",
    "scripture/gospels/common-evangelist",
    "scripture/gospels/common-martyr",
    "scripture/gospels/common-martyrs",
    "scripture/gospels/common-confessor-bishop",
    "scripture/gospels/common-confessor-doctor",
    "scripture/gospels/common-confessor",
    "scripture/gospels/common-virgin",
    "scripture/gospels/common-holy-woman",
    "scripture/gospels/common-bvm",
    "scripture/gospels/common-angel",
    "scripture/gospels/common-dedication",
    "scripture/gospels/circumcision",
    "scripture/gospels/purification-bvm",
    "scripture/gospels/annunciation",
    "scripture/gospels/visitation-bvm",
    "scripture/gospels/st-joseph",
    "scripture/gospels/easter-monday",
    "scripture/gospels/easter-tuesday",
    "scripture/gospels/pentecost-monday",
    "scripture/gospels/pentecost-tuesday",
    "scripture/gospels/nativity-st-john-baptist",
    "scripture/gospels/transfiguration",
    "scripture/gospels/exaltation-holy-cross",
    "scripture/gospels/christ-the-king",
    "scripture/gospels/all-saints",
    "scripture/commons/apostle-i",
    "scripture/commons/apostle-ii",
    "scripture/commons/apostle-iii",
    "scripture/commons/apostle-iv",
    "scripture/commons/evangelist-i",
    "scripture/commons/evangelist-ii",
    "scripture/commons/evangelist-iii",
    "scripture/commons/evangelist-iv",
    "scripture/commons/martyr-i",
    "scripture/commons/martyr-ii",
    "scripture/commons/martyr-iii",
    "scripture/commons/martyr-iv",
    "scripture/commons/martyrs-i",
    "scripture/commons/martyrs-ii",
    "scripture/commons/martyrs-iii",
    "scripture/commons/martyrs-iv",
    "scripture/commons/confessor-bishop-i",
    "scripture/commons/confessor-bishop-ii",
    "scripture/commons/confessor-bishop-iii",
    "scripture/commons/confessor-bishop-iv",
    "scripture/commons/confessor-doctor-i",
    "scripture/commons/confessor-doctor-ii",
    "scripture/commons/confessor-doctor-iii",
    "scripture/commons/confessor-doctor-iv",
    "scripture/commons/confessor-i",
    "scripture/commons/confessor-ii",
    "scripture/commons/confessor-iii",
    "scripture/commons/confessor-iv",
    "scripture/commons/virgin-i",
    "scripture/commons/virgin-ii",
    "scripture/commons/virgin-iii",
    "scripture/commons/virgin-iv",
    "scripture/commons/holy-woman-i",
    "scripture/commons/holy-woman-ii",
    "scripture/commons/holy-woman-iii",
    "scripture/commons/holy-woman-iv",
    "scripture/commons/bvm-i",
    "scripture/commons/bvm-ii",
    "scripture/commons/bvm-iii",
    "scripture/commons/bvm-iv",
    "scripture/commons/dedication-i",
    "scripture/commons/dedication-ii",
    "scripture/commons/dedication-iii",
    "scripture/commons/dedication-iv",
    "scripture/sundays/advent-2-i",
    "scripture/sundays/advent-2-ii",
    "scripture/sundays/advent-2-iii",
    "scripture/sundays/advent-2-iv",
    "scripture/sundays/advent-3-i",
    "scripture/sundays/advent-3-ii",
    "scripture/sundays/advent-3-iii",
    "scripture/sundays/advent-3-iv",
    "scripture/sundays/advent-4-i",
    "scripture/sundays/advent-4-ii",
    "scripture/sundays/advent-4-iii",
    "scripture/sundays/advent-4-iv",
    "scripture/sundays/sexagesima-i",
    "scripture/sundays/sexagesima-ii",
    "scripture/sundays/sexagesima-iii",
    "scripture/sundays/sexagesima-iv",
    "scripture/sundays/quinquagesima-i",
    "scripture/sundays/quinquagesima-ii",
    "scripture/sundays/quinquagesima-iii",
    "scripture/sundays/quinquagesima-iv",
    "scripture/sundays/lent-2-i",
    "scripture/sundays/lent-2-ii",
    "scripture/sundays/lent-2-iii",
    "scripture/sundays/lent-2-iv",
    "scripture/sundays/lent-3-i",
    "scripture/sundays/lent-3-ii",
    "scripture/sundays/lent-3-iii",
    "scripture/sundays/lent-3-iv",
    "scripture/sundays/palm-sunday-i",
    "scripture/sundays/palm-sunday-ii",
    "scripture/sundays/palm-sunday-iii",
    "scripture/sundays/palm-sunday-iv",
    "scripture/sundays/easter-2-i",
    "scripture/sundays/easter-2-ii",
    "scripture/sundays/easter-2-iii",
    "scripture/sundays/easter-2-iv",
    "scripture/sundays/ascension-sunday-i",
    "scripture/sundays/ascension-sunday-ii",
    "scripture/sundays/ascension-sunday-iii",
    "scripture/sundays/ascension-sunday-iv",
    "scripture/sundays/pentecost-3-i",
    "scripture/sundays/pentecost-3-ii",
    "scripture/sundays/pentecost-3-iii",
    "scripture/sundays/pentecost-3-iv",
    "scripture/sundays/pentecost-5-i",
    "scripture/sundays/pentecost-5-ii",
    "scripture/sundays/pentecost-5-iii",
    "scripture/sundays/pentecost-5-iv",
    "scripture/sundays/pentecost-7-i",
    "scripture/sundays/pentecost-7-ii",
    "scripture/sundays/pentecost-7-iii",
    "scripture/sundays/pentecost-7-iv",
    "scripture/sundays/august-2-i",
    "scripture/sundays/august-2-ii",
    "scripture/sundays/august-2-iii",
    "scripture/sundays/august-2-iv",
    "scripture/sundays/september-2-i",
    "scripture/sundays/september-2-ii",
    "scripture/sundays/september-2-iii",
    "scripture/sundays/september-2-iv",
    "scripture/sundays/october-2-i",
    "scripture/sundays/october-2-ii",
    "scripture/sundays/october-2-iii",
    "scripture/sundays/october-2-iv",
    "scripture/sundays/october-3-i",
    "scripture/sundays/october-3-ii",
    "scripture/sundays/october-3-iii",
    "scripture/sundays/october-3-iv",
    "scripture/sundays/november-2-i",
    "scripture/sundays/november-2-ii",
    "scripture/sundays/november-2-iii",
    "scripture/sundays/november-2-iv",
    "scripture/sundays/november-5-i",
    "scripture/sundays/november-5-ii",
    "scripture/sundays/november-5-iii",
    "scripture/sundays/november-5-iv",
    "scripture/ferias/advent-1-mon-i",
    "scripture/ferias/advent-1-mon-ii",
    "scripture/ferias/advent-1-mon-iii",
    "scripture/ferias/advent-1-tue-i",
    "scripture/ferias/advent-1-tue-ii",
    "scripture/ferias/advent-1-tue-iii",
    "scripture/ferias/advent-1-wed-i",
    "scripture/ferias/advent-1-wed-ii",
    "scripture/ferias/advent-1-wed-iii",
    "scripture/ferias/advent-1-thu-i",
    "scripture/ferias/advent-1-thu-ii",
    "scripture/ferias/advent-1-thu-iii",
    "scripture/ferias/advent-1-fri-i",
    "scripture/ferias/advent-1-fri-ii",
    "scripture/ferias/advent-1-fri-iii",
    "scripture/ferias/advent-1-sat-i",
    "scripture/ferias/advent-1-sat-ii",
    "scripture/ferias/advent-1-sat-iii",
    "scripture/ferias/advent-2-mon-i",
    "scripture/ferias/advent-2-mon-ii",
    "scripture/ferias/advent-2-mon-iii",
    "scripture/ferias/advent-2-tue-i",
    "scripture/ferias/advent-2-tue-ii",
    "scripture/ferias/advent-2-tue-iii",
    "scripture/ferias/advent-2-wed-i",
    "scripture/ferias/advent-2-wed-ii",
    "scripture/ferias/advent-2-wed-iii",
    "scripture/ferias/advent-2-thu-i",
    "scripture/ferias/advent-2-thu-ii",
    "scripture/ferias/advent-2-thu-iii",
    "scripture/ferias/advent-2-fri-i",
    "scripture/ferias/advent-2-fri-ii",
    "scripture/ferias/advent-2-fri-iii",
    "scripture/ferias/advent-2-sat-i",
    "scripture/ferias/advent-2-sat-ii",
    "scripture/ferias/advent-2-sat-iii",
    "scripture/ferias/advent-3-mon-i",
    "scripture/ferias/advent-3-mon-ii",
    "scripture/ferias/advent-3-mon-iii",
    "scripture/ferias/advent-3-tue-i",
    "scripture/ferias/advent-3-tue-ii",
    "scripture/ferias/advent-3-tue-iii",
    "scripture/ferias/advent-3-thu-i",
    "scripture/ferias/advent-3-thu-ii",
    "scripture/ferias/advent-3-thu-iii",
    "scripture/ferias/advent-4-mon-i",
    "scripture/ferias/advent-4-mon-ii",
    "scripture/ferias/advent-4-mon-iii",
    "scripture/ferias/advent-4-tue-i",
    "scripture/ferias/advent-4-tue-ii",
    "scripture/ferias/advent-4-tue-iii",
    "scripture/ferias/advent-4-wed-i",
    "scripture/ferias/advent-4-wed-ii",
    "scripture/ferias/advent-4-wed-iii",
    "scripture/ferias/advent-4-thu-i",
    "scripture/ferias/advent-4-thu-ii",
    "scripture/ferias/advent-4-thu-iii",
    "scripture/ferias/advent-4-fri-i",
    "scripture/ferias/advent-4-fri-ii",
    "scripture/ferias/advent-4-fri-iii",
    "scripture/ferias/septuagesima-mon-i",
    "scripture/ferias/septuagesima-mon-ii",
    "scripture/ferias/septuagesima-mon-iii",
    "scripture/ferias/septuagesima-tue-i",
    "scripture/ferias/septuagesima-tue-ii",
    "scripture/ferias/septuagesima-tue-iii",
    "scripture/ferias/septuagesima-wed-i",
    "scripture/ferias/septuagesima-wed-ii",
    "scripture/ferias/septuagesima-wed-iii",
    "scripture/ferias/septuagesima-thu-i",
    "scripture/ferias/septuagesima-thu-ii",
    "scripture/ferias/septuagesima-thu-iii",
    "scripture/ferias/septuagesima-fri-i",
    "scripture/ferias/septuagesima-fri-ii",
    "scripture/ferias/septuagesima-fri-iii",
    "scripture/ferias/septuagesima-sat-i",
    "scripture/ferias/septuagesima-sat-ii",
    "scripture/ferias/septuagesima-sat-iii",
    "scripture/ferias/sexagesima-mon-i",
    "scripture/ferias/sexagesima-mon-ii",
    "scripture/ferias/sexagesima-mon-iii",
    "scripture/ferias/sexagesima-tue-i",
    "scripture/ferias/sexagesima-tue-ii",
    "scripture/ferias/sexagesima-tue-iii",
    "scripture/ferias/sexagesima-wed-i",
    "scripture/ferias/sexagesima-wed-ii",
    "scripture/ferias/sexagesima-wed-iii",
    "scripture/ferias/sexagesima-thu-i",
    "scripture/ferias/sexagesima-thu-ii",
    "scripture/ferias/sexagesima-thu-iii",
    "scripture/ferias/sexagesima-fri-i",
    "scripture/ferias/sexagesima-fri-ii",
    "scripture/ferias/sexagesima-fri-iii",
    "scripture/ferias/sexagesima-sat-i",
    "scripture/ferias/sexagesima-sat-ii",
    "scripture/ferias/sexagesima-sat-iii",
    "scripture/ferias/quinquagesima-mon-i",
    "scripture/ferias/quinquagesima-mon-ii",
    "scripture/ferias/quinquagesima-mon-iii",
    "scripture/ferias/quinquagesima-tue-i",
    "scripture/ferias/quinquagesima-tue-ii",
    "scripture/ferias/quinquagesima-tue-iii",
    "scripture/ferias/november-1-mon-i",
    "scripture/ferias/november-1-mon-ii",
    "scripture/ferias/november-1-mon-iii",
    "scripture/ferias/november-1-tue-i",
    "scripture/ferias/november-1-tue-ii",
    "scripture/ferias/november-1-tue-iii",
    "scripture/ferias/november-1-wed-i",
    "scripture/ferias/november-1-wed-ii",
    "scripture/ferias/november-1-wed-iii",
    "scripture/ferias/november-1-thu-i",
    "scripture/ferias/november-1-thu-ii",
    "scripture/ferias/november-1-thu-iii",
    "scripture/ferias/november-1-fri-i",
    "scripture/ferias/november-1-fri-ii",
    "scripture/ferias/november-1-fri-iii",
    "scripture/ferias/november-1-sat-i",
    "scripture/ferias/november-1-sat-ii",
    "scripture/ferias/november-1-sat-iii",
    "scripture/ferias/november-2-mon-i",
    "scripture/ferias/november-2-mon-ii",
    "scripture/ferias/november-2-mon-iii",
    "scripture/ferias/november-2-tue-i",
    "scripture/ferias/november-2-tue-ii",
    "scripture/ferias/november-2-tue-iii",
    "scripture/ferias/november-2-fri-i",
    "scripture/ferias/november-2-fri-ii",
    "scripture/ferias/november-2-fri-iii",
    "scripture/ferias/november-3-mon-i",
    "scripture/ferias/november-3-mon-ii",
    "scripture/ferias/november-3-mon-iii",
    "scripture/ferias/november-3-tue-i",
    "scripture/ferias/november-3-tue-ii",
    "scripture/ferias/november-3-tue-iii",
    "scripture/ferias/november-3-wed-i",
    "scripture/ferias/november-3-wed-ii",
    "scripture/ferias/november-3-wed-iii",
    "scripture/ferias/november-3-thu-i",
    "scripture/ferias/november-3-thu-ii",
    "scripture/ferias/november-3-thu-iii",
    "scripture/ferias/november-3-fri-i",
    "scripture/ferias/november-3-fri-ii",
    "scripture/ferias/november-3-fri-iii",
    "scripture/ferias/november-3-sat-i",
    "scripture/ferias/november-3-sat-ii",
    "scripture/ferias/november-3-sat-iii",
    "scripture/ferias/november-4-mon-i",
    "scripture/ferias/november-4-mon-ii",
    "scripture/ferias/november-4-mon-iii",
    "scripture/ferias/november-4-tue-i",
    "scripture/ferias/november-4-tue-ii",
    "scripture/ferias/november-4-tue-iii",
    "scripture/ferias/november-4-wed-i",
    "scripture/ferias/november-4-wed-ii",
    "scripture/ferias/november-4-wed-iii",
    "scripture/ferias/november-4-thu-i",
    "scripture/ferias/november-4-thu-ii",
    "scripture/ferias/november-4-thu-iii",
    "scripture/ferias/november-4-fri-i",
    "scripture/ferias/november-4-fri-ii",
    "scripture/ferias/november-4-fri-iii",
    "scripture/ferias/november-4-sat-i",
    "scripture/ferias/november-4-sat-ii",
    "scripture/ferias/november-4-sat-iii",
    "scripture/ferias/november-5-mon-i",
    "scripture/ferias/november-5-mon-ii",
    "scripture/ferias/november-5-mon-iii",
    "scripture/ferias/november-5-tue-i",
    "scripture/ferias/november-5-tue-ii",
    "scripture/ferias/november-5-tue-iii",
    "scripture/ferias/november-5-wed-i",
    "scripture/ferias/november-5-wed-ii",
    "scripture/ferias/november-5-wed-iii",
    "scripture/ferias/november-5-thu-i",
    "scripture/ferias/november-5-thu-ii",
    "scripture/ferias/november-5-thu-iii",
    "scripture/ferias/november-5-fri-i",
    "scripture/ferias/november-5-fri-ii",
    "scripture/ferias/november-5-fri-iii",
    "scripture/ferias/november-5-sat-i",
    "scripture/ferias/november-5-sat-ii",
    "scripture/ferias/november-5-sat-iii",
    "scripture/ferias/epiphany-1-mon-i",
    "scripture/ferias/epiphany-1-mon-ii",
    "scripture/ferias/epiphany-1-mon-iii",
    "scripture/ferias/epiphany-1-tue-i",
    "scripture/ferias/epiphany-1-tue-ii",
    "scripture/ferias/epiphany-1-tue-iii",
    "scripture/ferias/epiphany-1-wed-i",
    "scripture/ferias/epiphany-1-wed-ii",
    "scripture/ferias/epiphany-1-wed-iii",
    "scripture/ferias/epiphany-1-thu-i",
    "scripture/ferias/epiphany-1-thu-ii",
    "scripture/ferias/epiphany-1-thu-iii",
    "scripture/ferias/epiphany-1-fri-i",
    "scripture/ferias/epiphany-1-fri-ii",
    "scripture/ferias/epiphany-1-fri-iii",
    "scripture/ferias/epiphany-1-sat-i",
    "scripture/ferias/epiphany-1-sat-ii",
    "scripture/ferias/epiphany-1-sat-iii",
    "scripture/ferias/epiphany-2-mon-i",
    "scripture/ferias/epiphany-2-mon-ii",
    "scripture/ferias/epiphany-2-mon-iii",
    "scripture/ferias/epiphany-2-tue-i",
    "scripture/ferias/epiphany-2-tue-ii",
    "scripture/ferias/epiphany-2-tue-iii",
    "scripture/ferias/epiphany-2-wed-i",
    "scripture/ferias/epiphany-2-wed-ii",
    "scripture/ferias/epiphany-2-wed-iii",
    "scripture/ferias/epiphany-2-thu-i",
    "scripture/ferias/epiphany-2-thu-ii",
    "scripture/ferias/epiphany-2-thu-iii",
    "scripture/ferias/epiphany-2-fri-i",
    "scripture/ferias/epiphany-2-fri-ii",
    "scripture/ferias/epiphany-2-fri-iii",
    "scripture/ferias/epiphany-2-sat-i",
    "scripture/ferias/epiphany-2-sat-ii",
    "scripture/ferias/epiphany-2-sat-iii",
    "scripture/ferias/epiphany-3-mon-i",
    "scripture/ferias/epiphany-3-mon-ii",
    "scripture/ferias/epiphany-3-mon-iii",
    "scripture/ferias/epiphany-3-tue-i",
    "scripture/ferias/epiphany-3-tue-ii",
    "scripture/ferias/epiphany-3-tue-iii",
    "scripture/ferias/epiphany-3-wed-i",
    "scripture/ferias/epiphany-3-wed-ii",
    "scripture/ferias/epiphany-3-wed-iii",
    "scripture/ferias/epiphany-3-thu-i",
    "scripture/ferias/epiphany-3-thu-ii",
    "scripture/ferias/epiphany-3-thu-iii",
    "scripture/ferias/epiphany-3-fri-i",
    "scripture/ferias/epiphany-3-fri-ii",
    "scripture/ferias/epiphany-3-fri-iii",
    "scripture/ferias/epiphany-3-sat-i",
    "scripture/ferias/epiphany-3-sat-ii",
    "scripture/ferias/epiphany-3-sat-iii",
    "scripture/ferias/epiphany-4-mon-i",
    "scripture/ferias/epiphany-4-mon-ii",
    "scripture/ferias/epiphany-4-mon-iii",
    "scripture/ferias/epiphany-4-tue-i",
    "scripture/ferias/epiphany-4-tue-ii",
    "scripture/ferias/epiphany-4-tue-iii",
    "scripture/ferias/epiphany-4-wed-i",
    "scripture/ferias/epiphany-4-wed-ii",
    "scripture/ferias/epiphany-4-wed-iii",
    "scripture/ferias/epiphany-4-thu-i",
    "scripture/ferias/epiphany-4-thu-ii",
    "scripture/ferias/epiphany-4-thu-iii",
    "scripture/ferias/epiphany-4-fri-i",
    "scripture/ferias/epiphany-4-fri-ii",
    "scripture/ferias/epiphany-4-fri-iii",
    "scripture/ferias/epiphany-4-sat-i",
    "scripture/ferias/epiphany-4-sat-ii",
    "scripture/ferias/epiphany-4-sat-iii",
    "scripture/ferias/epiphany-5-mon-i",
    "scripture/ferias/epiphany-5-mon-ii",
    "scripture/ferias/epiphany-5-mon-iii",
    "scripture/ferias/epiphany-5-tue-i",
    "scripture/ferias/epiphany-5-tue-ii",
    "scripture/ferias/epiphany-5-tue-iii",
    "scripture/ferias/epiphany-5-wed-i",
    "scripture/ferias/epiphany-5-wed-ii",
    "scripture/ferias/epiphany-5-wed-iii",
    "scripture/ferias/epiphany-5-thu-i",
    "scripture/ferias/epiphany-5-thu-ii",
    "scripture/ferias/epiphany-5-thu-iii",
    "scripture/ferias/epiphany-5-fri-i",
    "scripture/ferias/epiphany-5-fri-ii",
    "scripture/ferias/epiphany-5-fri-iii",
    "scripture/ferias/epiphany-5-sat-i",
    "scripture/ferias/epiphany-5-sat-ii",
    "scripture/ferias/epiphany-5-sat-iii",
    "scripture/ferias/epiphany-6-mon-i",
    "scripture/ferias/epiphany-6-mon-ii",
    "scripture/ferias/epiphany-6-mon-iii",
    "scripture/ferias/epiphany-6-tue-i",
    "scripture/ferias/epiphany-6-tue-ii",
    "scripture/ferias/epiphany-6-tue-iii",
    "scripture/ferias/epiphany-6-wed-i",
    "scripture/ferias/epiphany-6-wed-ii",
    "scripture/ferias/epiphany-6-wed-iii",
    "scripture/ferias/epiphany-6-thu-i",
    "scripture/ferias/epiphany-6-thu-ii",
    "scripture/ferias/epiphany-6-thu-iii",
    "scripture/ferias/epiphany-6-fri-i",
    "scripture/ferias/epiphany-6-fri-ii",
    "scripture/ferias/epiphany-6-fri-iii",
    "scripture/ferias/epiphany-6-sat-i",
    "scripture/ferias/epiphany-6-sat-ii",
    "scripture/ferias/epiphany-6-sat-iii",
    "scripture/propers/circumcision-i",
    "scripture/propers/circumcision-ii",
    "scripture/propers/circumcision-iii",
    "scripture/propers/circumcision-iv",
    "scripture/propers/holy-name-jesus-i",
    "scripture/propers/holy-name-jesus-ii",
    "scripture/propers/holy-name-jesus-iii",
    "scripture/propers/holy-name-jesus-iv",
    "scripture/propers/epiphany-octave-day-i",
    "scripture/propers/epiphany-octave-day-ii",
    "scripture/propers/epiphany-octave-day-iii",
    "scripture/propers/epiphany-octave-day-iv",
    "scripture/propers/corpus-christi-i",
    "scripture/propers/corpus-christi-ii",
    "scripture/propers/corpus-christi-iii",
    "scripture/propers/corpus-christi-iv",
    "scripture/propers/nativity-john-baptist-i",
    "scripture/propers/nativity-john-baptist-ii",
    "scripture/propers/nativity-john-baptist-iii",
    "scripture/propers/nativity-john-baptist-iv",
    "scripture/propers/transfiguration-i",
    "scripture/propers/transfiguration-ii",
    "scripture/propers/transfiguration-iii",
    "scripture/propers/transfiguration-iv",
    "scripture/propers/holy-cross-i",
    "scripture/propers/holy-cross-ii",
    "scripture/propers/holy-cross-iii",
    "scripture/propers/holy-cross-iv",
    "scripture/propers/christ-the-king-i",
    "scripture/propers/christ-the-king-ii",
    "scripture/propers/christ-the-king-iii",
    "scripture/propers/christ-the-king-iv",
    "scripture/propers/all-saints-i",
    "scripture/propers/all-saints-ii",
    "scripture/propers/all-saints-iii",
    "scripture/propers/all-saints-iv",
    "scripture/propers/common-angel-i",
    "scripture/propers/common-angel-ii",
    "scripture/propers/common-angel-iii",
    "scripture/propers/common-angel-iv",
];

/// Records machine-readable lectionary decisions for `office review explain`.
pub fn record_lectionary_decisions(decisions: &mut Vec<Decision>, scripture: &ScriptureAppointment, gospel: Option<&MatinsGospel>) {
    decisions.push(Decision::new("matins:scripture-cycle", scripture.cycle.as_str(), scripture.book));
    if scripture.resumed_initium {
        decisions.push(Decision::new("matins:initium-transfer", "resumed-on-weekday", scripture.book));
    }
    if let Some(g) = gospel {
        decisions.push(Decision::new("matins:gospel", &g.key, g.evangelist));
    }
}

#[cfg(test)]
mod tests {
    use calendar::{CalendarData, Date, MoveableDates, build_calendar};

    use super::*;
    use crate::{Day, Engine, resolve_office_days, testutil::TestData};

    fn load_year(year: i32) -> (Vec<Day>, MoveableDates) {
        let data = CalendarData::load(&TestData("../../data".into())).unwrap();
        let cal = build_calendar(year, &data).unwrap();
        let offices = resolve_office_days(&cal);
        let days = cal.days.into_iter().zip(offices).map(|(c, o)| Day::new(c, o)).collect();
        (days, MoveableDates::compute(year))
    }

    #[test]
    fn nearest_sunday_uses_wednesday_thursday_boundary() {
        // 2026-08-01 is Saturday -> nearest Sunday is Aug 2.
        assert_eq!(nearest_sunday(2026, 8, 1), Date::new(2026, 8, 2));
        // 2029-08-01 is Wednesday -> nearest Sunday is Jul 29 (3 days back).
        assert_eq!(nearest_sunday(2029, 8, 1), Date::new(2029, 7, 29));
        // 2030-08-01 is Thursday -> nearest Sunday is Aug 4 (3 days forward).
        assert_eq!(nearest_sunday(2030, 8, 1), Date::new(2030, 8, 4));
        // 2026-11-01 is Sunday -> Nov 1 itself.
        assert_eq!(nearest_sunday(2026, 11, 1), Date::new(2026, 11, 1));
    }

    #[test]
    fn november_four_sunday_rule_omits_week_two() {
        // 2026: Nov 1 is Sunday, Advent I is Nov 29 -> 4 Sundays in November (1, 8, 15, 22).
        // Week II is omitted so Sundays map to Weeks 1, 3, 4, 5.
        let m26 = MoveableDates::compute(2026);
        assert_eq!(monthly_sunday_cycle(Date::new(2026, 11, 1), &m26), Some((11, 1)));
        assert_eq!(monthly_sunday_cycle(Date::new(2026, 11, 8), &m26), Some((11, 3)));
        assert_eq!(monthly_sunday_cycle(Date::new(2026, 11, 15), &m26), Some((11, 4)));
        assert_eq!(monthly_sunday_cycle(Date::new(2026, 11, 22), &m26), Some((11, 5)));
        assert_eq!(monthly_sunday_cycle(Date::new(2026, 11, 29), &m26), None);

        // 2027: Nov 1 is Monday -> nearest Sunday is Oct 31; Advent I is Nov 28 -> 4 Sundays.
        // 2028: Nov 1 is Wednesday -> nearest Sunday is Oct 29; Advent I is Dec 3 -> 5 Sundays!
        let m28 = MoveableDates::compute(2028);
        assert_eq!(monthly_sunday_cycle(Date::new(2028, 10, 29), &m28), Some((11, 1)));
        assert_eq!(monthly_sunday_cycle(Date::new(2028, 11, 5), &m28), Some((11, 2)));
        assert_eq!(monthly_sunday_cycle(Date::new(2028, 11, 12), &m28), Some((11, 3)));
        assert_eq!(monthly_sunday_cycle(Date::new(2028, 11, 19), &m28), Some((11, 4)));
        assert_eq!(monthly_sunday_cycle(Date::new(2028, 11, 26), &m28), Some((11, 5)));
    }

    #[test]
    fn all_twelve_scripture_cycles_appear_in_2026() {
        let (days, m) = load_year(2026);
        let at_date = |date: Date| resolve_scripture(&days[date.ordinal() as usize - 1], Some(&m));
        assert_eq!(at_date(m.advent1).cycle, ScriptureCycle::Advent);
        assert_eq!(at_date(Date::new(2026, 12, 25)).cycle, ScriptureCycle::Christmas);
        assert_eq!(at_date(Date::new(2026, 1, 11)).cycle, ScriptureCycle::Epiphany);
        assert_eq!(at_date(m.septuagesima).cycle, ScriptureCycle::Septuagesima);
        assert_eq!(at_date(m.lent1).cycle, ScriptureCycle::Lent);
        assert_eq!(at_date(m.passion_sunday).cycle, ScriptureCycle::Passiontide);
        assert_eq!(at_date(m.easter).cycle, ScriptureCycle::Paschaltide);
        assert_eq!(at_date(m.trinity_sunday.add_days(7)).cycle, ScriptureCycle::Kings);
        assert_eq!(at_date(Date::new(2026, 8, 2)).cycle, ScriptureCycle::August);
        assert_eq!(at_date(Date::new(2026, 8, 30)).cycle, ScriptureCycle::September);
        assert_eq!(at_date(Date::new(2026, 10, 4)).cycle, ScriptureCycle::October);
        assert_eq!(at_date(Date::new(2026, 11, 3)).cycle, ScriptureCycle::November);
    }

    #[test]
    fn major_feasts_and_laetare_resolve_expected_scripture_and_gospel() {
        let (days, m) = load_year(2026);
        let day = |d: Date| &days[d.ordinal() as usize - 1];

        // Christmas Day (id = "christmas"): Isaiah + Luke 2:1-14.
        let xmas = day(Date::new(2026, 12, 25));
        assert_eq!(resolve_scripture(xmas, Some(&m)).corpus_prefix, Some("scripture/initia/nativity"));
        assert_eq!(resolve_gospel(xmas, Some(&m)).map(|g| g.key), Some("scripture/gospels/nativity"));

        // Pentecost Sunday (id = "pentecost"): Acts + John 14:23-31.
        let pent = day(m.pentecost);
        let ps = resolve_scripture(pent, Some(&m));
        assert_eq!(ps.cycle, ScriptureCycle::Paschaltide);
        assert_eq!(ps.corpus_prefix, Some("scripture/initia/pentecost-sunday"));
        assert_eq!(resolve_gospel(pent, Some(&m)).map(|g| g.key), Some("scripture/gospels/pentecost-sunday"));

        // Low Sunday (Category::Lord): Acts + John 20:19-31.
        let low = day(m.low_sunday);
        assert_eq!(resolve_scripture(low, Some(&m)).corpus_prefix, Some("scripture/initia/low-sunday"));
        assert_eq!(resolve_gospel(low, Some(&m)).map(|g| g.key), Some("scripture/gospels/low-sunday"));

        // Laetare Sunday week (id = "laetare-sunday"): Exodus.
        let laetare = day(m.lent1.add_days(21));
        assert_eq!(resolve_scripture(laetare, Some(&m)).book, "The Book of Exodus");

        // Epiphany I anticipated to Saturday Jan 12 when Jan 13 falls on Sunday (2030).
        let (days30, m30) = load_year(2030);
        let sat12 = &days30[Date::new(2030, 1, 12).ordinal() as usize - 1];
        assert_eq!(resolve_scripture(sat12, Some(&m30)).corpus_prefix, Some("scripture/initia/epiphany-1"));
    }

    #[test]
    fn impeded_sunday_initium_transfers_to_first_free_weekday() {
        // 2026-11-01 is Sunday (All Saints, 1st Class), Nov 2 is All Souls (Dead),
        // so Ezekiel's November initium is resumed on Tuesday Nov 3.
        let (days26, m26) = load_year(2026);
        let nov1 = resolve_scripture(&days26[Date::new(2026, 11, 1).ordinal() as usize - 1], Some(&m26));
        assert_eq!(nov1.corpus_prefix, Some("scripture/propers/all-saints"));
        assert!(!nov1.is_initium);
        let nov3 = resolve_scripture(&days26[Date::new(2026, 11, 3).ordinal() as usize - 1], Some(&m26));
        assert!(nov3.resumed_initium);
        assert!(nov3.is_initium);
        assert_eq!(nov3.corpus_prefix, Some("scripture/initia/november-1"));

        // 2027-08-15 is Assumption Sunday (Aug Week 3 Ecclesiastes), Mon Aug 16 is St. Joachim (2nd Class),
        // so St. Joachim must NOT resume the initium; Tuesday Aug 17 resumes it.
        let (days27, m27) = load_year(2027);
        let aug16 = resolve_scripture(&days27[Date::new(2027, 8, 16).ordinal() as usize - 1], Some(&m27));
        assert!(!aug16.resumed_initium);
        let aug17 = resolve_scripture(&days27[Date::new(2027, 8, 17).ordinal() as usize - 1], Some(&m27));
        assert!(aug17.resumed_initium);

        // 2030-09-29 is St. Michael Sunday (Oct Week 1 = 1 Maccabees), Mon Sep 30 is St. Jerome (Greater Double),
        // so St. Jerome must NOT get 1 Maccabees (he takes Common of Confessors); Tuesday Oct 1 resumes 1 Maccabees.
        let (days30, m30) = load_year(2030);
        let sep30 = resolve_scripture(&days30[Date::new(2030, 9, 30).ordinal() as usize - 1], Some(&m30));
        assert!(!sep30.resumed_initium);
        assert_eq!(sep30.corpus_prefix, Some("scripture/commons/confessor"));
        let oct1 = resolve_scripture(&days30[Date::new(2030, 10, 1).ordinal() as usize - 1], Some(&m30));
        assert!(oct1.resumed_initium);
        assert_eq!(oct1.corpus_prefix, Some("scripture/initia/october-1"));

        // 2028-10-29 is Christ the King Sunday (Nov Week 1 = Ezekiel), Mon Oct 30 resumes Ezekiel.
        let (days28, m28) = load_year(2028);
        let oct30 = resolve_scripture(&days28[Date::new(2028, 10, 30).ordinal() as usize - 1], Some(&m28));
        assert!(oct30.resumed_initium);
        assert_eq!(oct30.corpus_prefix, Some("scripture/initia/november-1"));

        // 2032-10-31 is Christ the King Sunday, Mon Nov 1 All Saints, Tue Nov 2 All Souls -> Wed Nov 3 resumes Ezekiel.
        let (days32, m32) = load_year(2032);
        let nov3_32 = resolve_scripture(&days32[Date::new(2032, 11, 3).ordinal() as usize - 1], Some(&m32));
        assert!(nov3_32.resumed_initium);
        assert_eq!(nov3_32.corpus_prefix, Some("scripture/initia/november-1"));

        // 2030-09-15 is Seven Sorrows Sunday (Sep Week 3 Tobit), Mon Sep 16 is SS. Cornelius & Cyprian (Double) -> Tue Sep 17 resumes Tobit.
        let sep17 = resolve_scripture(&days30[Date::new(2030, 9, 17).ordinal() as usize - 1], Some(&m30));
        assert!(sep17.resumed_initium);
        assert_eq!(sep17.corpus_prefix, Some("scripture/initia/september-3"));

        // 2026-01-14 (Wednesday in Epiphany I week) keeps 1 Corinthians, not Romans.
        let jan14 = resolve_scripture(&days26[Date::new(2026, 1, 14).ordinal() as usize - 1], Some(&m26));
        assert_eq!(jan14.book, "The First Epistle of St. Paul to the Corinthians");
    }

    #[test]
    fn twenty_eight_year_sweep_resolves_and_exercises_every_required_key() {
        use std::collections::BTreeSet;
        let engine = Engine::load(&TestData("../../data".into())).unwrap();
        let data = CalendarData::load(&TestData("../../data".into())).unwrap();
        let texts = &engine.texts;
        let mut seen = BTreeSet::new();
        for year in 2026..=2053 {
            let cal = build_calendar(year, &data).unwrap();
            let offices = resolve_office_days(&cal);
            let m = MoveableDates::compute(year);
            for (c, o) in cal.days.into_iter().zip(offices) {
                let day = Day::new(c, o);
                let s = resolve_scripture(&day, Some(&m));
                if let Some(prefix) = s.corpus_prefix {
                    let romans: &[&str] =
                        if prefix.starts_with("scripture/ferias/") { &["i", "ii", "iii"] } else { &["i", "ii", "iii", "iv"] };
                    for roman in romans {
                        let key = format!("{prefix}-{roman}");
                        assert!(REQUIRED_LECTIONARY_KEYS.contains(&key.as_str()), "{key} missing from REQUIRED_LECTIONARY_KEYS");
                        assert!(!texts.get(&key).is_empty(), "{year} {}: missing {key}", day.date);
                        seen.insert(key);
                    }
                }
                if let Some(g) = resolve_gospel(&day, Some(&m)) {
                    assert!(REQUIRED_LECTIONARY_KEYS.contains(&g.key), "{} missing from REQUIRED_LECTIONARY_KEYS", g.key);
                    assert!(!texts.get(g.key).is_empty(), "{year} {}: missing {}", day.date, g.key);
                    seen.insert(g.key.to_string());
                }
            }
        }
        for &key in REQUIRED_LECTIONARY_KEYS {
            assert!(seen.contains(key), "dead lectionary key never reached in 2026–2053: {key}");
        }
    }
}
