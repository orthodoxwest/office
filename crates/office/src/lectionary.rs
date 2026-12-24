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
    /// Corpus prefix whose `-i`..`-iv` keys supply Scripture when appointed.
    /// Homilies in place of the occurring Scripture are resolved as proper lessons.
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

/// Major feasts of the Lord and selected saints with proper Nocturn I Scripture.
/// `None` for cycle means the day's seasonal cycle applies.
const PROPER_NOCTURN_1_SCRIPTURE: &[(&[&str], Option<ScriptureCycle>, &str, &str)] = &[
    (&["christmas"], Some(ScriptureCycle::Christmas), "The Book of the Prophet Isaiah", "scripture/initia/nativity"),
    (&["epiphany"], Some(ScriptureCycle::Epiphany), "The Book of the Prophet Isaiah", "scripture/initia/epiphany"),
    (&["easter-sunday"], Some(ScriptureCycle::Paschaltide), "The Epistle of St. Paul to the Romans", "scripture/initia/easter-sunday"),
    (&["ascension"], Some(ScriptureCycle::Paschaltide), "The Acts of the Apostles", "scripture/initia/ascension"),
    (&["pentecost"], Some(ScriptureCycle::Paschaltide), "The Acts of the Apostles", "scripture/initia/pentecost-sunday"),
    (&["trinity-sunday"], Some(ScriptureCycle::Kings), "The Book of the Prophet Isaiah", "scripture/initia/trinity-sunday"),
    (&["circumcision"], Some(ScriptureCycle::Christmas), "The Epistle of St. Paul to the Romans", "scripture/propers/circumcision"),
    (
        &["nativity-sunday-within-octave"],
        Some(ScriptureCycle::Christmas),
        "The Epistle of St. Paul to the Romans",
        "proper/nativity-sunday-within-octave/lesson",
    ),
    // S. Maurus borrows only S. Benedict’s Scripture. His responsories are of a Confessor (p. 696).
    (&["st-maurus"], None, "The Book of Ecclesiasticus", "proper/st-benedict/lesson"),
    // The first nocturns of Lawrence and Jerome follow the Commons on pp. 935 and 993.
    (&["st-lawrence"], None, "The Book of Ecclesiasticus", "scripture/commons/virgin-martyr"),
    (&["st-jerome"], None, "The Book of Ecclesiasticus", "scripture/commons/confessor-doctor"),
    (&["holy-name-jesus"], Some(ScriptureCycle::Christmas), "The Acts of the Apostles", "scripture/propers/holy-name-jesus"),
    (
        &["corpus-christi", "corpus-christi-octave-day"],
        Some(ScriptureCycle::Kings),
        "The First Epistle of St. Paul to the Corinthians",
        "scripture/propers/corpus-christi",
    ),
    (
        // The Beheading repeats the June 24 lessons with its own responsories (p. 965).
        &["nativity-john-baptist", "nativity-john-baptist-octave-day", "beheading-john-baptist"],
        None,
        "The Book of the Prophet Jeremiah",
        "scripture/propers/nativity-john-baptist",
    ),
    (&["transfiguration"], None, "The Second Epistle General of St. Peter", "scripture/propers/transfiguration"),
    (&["exaltation-holy-cross", "finding-holy-cross"], None, "The Epistle of St. Paul to the Galatians", "scripture/propers/holy-cross"),
    (&["christ-the-king"], None, "The Epistle of St. Paul to the Colossians", "scripture/propers/christ-the-king"),
    (
        // Its Octave Day reads the occurring feria (`november_festal_feria`).
        &["all-saints"],
        Some(ScriptureCycle::November),
        "The Revelation of St. John",
        "scripture/propers/all-saints",
    ),
];

const COMMON_NOCTURN_1_SCRIPTURE: &[(&[Category], &str, &str)] = &[
    (&[Category::Apostle], "The First Epistle of St. Paul to the Corinthians", "scripture/commons/apostle"),
    (&[Category::Evangelist], "The Book of the Prophet Ezekiel", "scripture/commons/evangelist"),
    // A single martyr who was not a bishop takes the lessons of Many Martyrs (p. 44*).
    (&[Category::BishopMartyr], "The Acts of the Apostles", "scripture/commons/martyr"),
    (&[Category::Martyr, Category::Martyrs], "The Epistle of St. Paul to the Romans", "scripture/commons/martyrs"),
    (&[Category::ConfessorBishop], "The Epistles of St. Paul to Timothy and Titus", "scripture/commons/confessor-bishop"),
    (&[Category::ConfessorDoctor], "The Book of Ecclesiasticus", "scripture/commons/confessor-doctor"),
    (&[Category::Confessor], "The Book of Ecclesiasticus", "scripture/commons/confessor"),
    (&[Category::VirginMartyr], "The Book of Ecclesiasticus", "scripture/commons/virgin-martyr"),
    (&[Category::Virgin], "The First Epistle of St. Paul to the Corinthians", "scripture/commons/virgin"),
    (&[Category::HolyWoman], "The Book of Proverbs", "scripture/commons/holy-woman"),
    (&[Category::BlessedVirgin], "The Book of Proverbs", "scripture/commons/bvm"),
    (&[Category::Dedication], "The Second Book of Chronicles", "scripture/commons/dedication"),
    (&[Category::Angel], "The Book of Daniel", "scripture/propers/common-angel"),
];

macro_rules! ferial_week {
    ($slug:literal) => {
        [
            Some(concat!("scripture/ferias/", $slug, "-mon")),
            Some(concat!("scripture/ferias/", $slug, "-tue")),
            Some(concat!("scripture/ferias/", $slug, "-wed")),
            Some(concat!("scripture/ferias/", $slug, "-thu")),
            Some(concat!("scripture/ferias/", $slug, "-fri")),
            Some(concat!("scripture/ferias/", $slug, "-sat")),
        ]
    };
}

const NOV_FERIAL_PREFIXES: [[Option<&str>; 6]; 5] = [
    ferial_week!("november-1"),
    // The second week is read only when it begins on November 5, so a feast always holds its
    // Wednesday (the Octave Day of All Saints), Thursday (the Archbasilica) and Saturday (S. Martin).
    [
        Some("scripture/ferias/november-2-mon"),
        Some("scripture/ferias/november-2-tue"),
        None,
        None,
        Some("scripture/ferias/november-2-fri"),
        None,
    ],
    ferial_week!("november-3"),
    ferial_week!("november-4"),
    ferial_week!("november-5"),
];

// The Octave Day of All Saints takes the occurring Scripture in four lessons, divided at the
// Breviary's ¶ (pp. 608–620; ordos 2023–2025, November 8). It can fall on these six ferias.
// On a Sunday the Sunday office prevails.
const NOVEMBER_FESTAL_FERIAS: &[(u32, Weekday, &str)] = &[
    (1, Weekday::Thursday, "scripture/november-festal/november-1-thu"),
    (1, Weekday::Friday, "scripture/november-festal/november-1-fri"),
    (1, Weekday::Saturday, "scripture/november-festal/november-1-sat"),
    (2, Weekday::Wednesday, "scripture/november-festal/november-2-wed"),
    (3, Weekday::Monday, "scripture/november-festal/november-3-mon"),
    (3, Weekday::Tuesday, "scripture/november-festal/november-3-tue"),
];

fn november_festal_feria(day: &Day, moveable: &MoveableDates) -> Option<&'static str> {
    if day.celebration.as_deref()?.id != "all-saints-octave-day" {
        return None;
    }
    let (month, week) = monthly_sunday_cycle(day.date, moveable)?;
    NOVEMBER_FESTAL_FERIAS.iter().find(|&&(w, wd, _)| month == 11 && w == week && wd == day.date.weekday()).map(|&(.., prefix)| prefix)
}

// The Octave Day of the Epiphany reads the occurring part of First Corinthians in four lessons,
// divided at the Breviary's ¶, and its beginning on a Sunday (pp. 235, 238, 243–248; ordos
// 2021–2026, January 13).
const EPIPHANY_FESTAL_DAYS: &[(Weekday, &str)] = &[
    (Weekday::Sunday, "scripture/initia/epiphany-1"),
    (Weekday::Monday, "scripture/epiphany-festal/epiphany-1-mon"),
    (Weekday::Tuesday, "scripture/epiphany-festal/epiphany-1-tue"),
    (Weekday::Wednesday, "scripture/epiphany-festal/epiphany-1-wed"),
    (Weekday::Thursday, "scripture/epiphany-festal/epiphany-1-thu"),
    (Weekday::Friday, "scripture/epiphany-festal/epiphany-1-fri"),
    (Weekday::Saturday, "scripture/epiphany-festal/epiphany-1-sat"),
];

fn epiphany_festal_day(day: &Day) -> Option<&'static str> {
    if day.celebration.as_deref()?.id != "epiphany-octave-day" {
        return None;
    }
    EPIPHANY_FESTAL_DAYS.iter().find(|&&(wd, _)| wd == day.date.weekday()).map(|&(_, prefix)| prefix)
}

// S. Ambrose takes the occurring Scripture in four lessons (Breviary pp. 104–105,
// 682). December 7 can fall on the last three ferias of Advent I or the first
// three of Advent II. On a Sunday the Advent office prevails.
pub(crate) const ADVENT_FESTAL_FERIAS: &[(&str, Weekday, &str)] = &[
    ("advent-sunday-1", Weekday::Thursday, "scripture/advent-festal/advent-1-thu"),
    ("advent-sunday-1", Weekday::Friday, "scripture/advent-festal/advent-1-fri"),
    ("advent-sunday-1", Weekday::Saturday, "scripture/advent-festal/advent-1-sat"),
    ("advent-sunday-2", Weekday::Monday, "scripture/advent-festal/advent-2-mon"),
    ("advent-sunday-2", Weekday::Tuesday, "scripture/advent-festal/advent-2-tue"),
    ("advent-sunday-2", Weekday::Wednesday, "scripture/advent-festal/advent-2-wed"),
];

pub(crate) fn advent_festal_feria(day: &Day) -> Option<(&'static str, &'static str)> {
    if day.celebration.as_deref()?.id != "st-ambrose" {
        return None;
    }
    let week = day.temporal_week_id.as_deref()?;
    ADVENT_FESTAL_FERIAS.iter().find(|&&(id, wd, _)| id == week && wd == day.date.weekday()).map(|&(id, _, prefix)| (id, prefix))
}

const ADVENT_FERIAL_PREFIXES: [[Option<&str>; 6]; 4] = [
    ferial_week!("advent-1"),
    ferial_week!("advent-2"),
    [Some("scripture/ferias/advent-3-mon"), Some("scripture/ferias/advent-3-tue"), None, Some("scripture/ferias/advent-3-thu"), None, None],
    [
        Some("scripture/ferias/advent-4-mon"),
        Some("scripture/ferias/advent-4-tue"),
        Some("scripture/ferias/advent-4-wed"),
        Some("scripture/ferias/advent-4-thu"),
        Some("scripture/ferias/advent-4-fri"),
        None,
    ],
];

const EPIPHANY_FERIAL_PREFIXES: [[Option<&str>; 6]; 6] = [
    ferial_week!("epiphany-1"),
    ferial_week!("epiphany-2"),
    ferial_week!("epiphany-3"),
    ferial_week!("epiphany-4"),
    ferial_week!("epiphany-5"),
    ferial_week!("epiphany-6"),
];

const SEPTUAGESIMA_FERIAL_PREFIXES: [[Option<&str>; 6]; 3] = [
    ferial_week!("septuagesima"),
    ferial_week!("sexagesima"),
    [Some("scripture/ferias/quinquagesima-mon"), Some("scripture/ferias/quinquagesima-tue"), None, None, None, None],
];

struct MonthlySunday {
    month: u32,
    week: u32,
    cycle: ScriptureCycle,
    book: &'static str,
    prefix: Option<&'static str>,
    is_init: bool,
}

const fn monthly_sunday(
    month: u32,
    week: u32,
    cycle: ScriptureCycle,
    book: &'static str,
    prefix: Option<&'static str>,
    is_init: bool,
) -> MonthlySunday {
    MonthlySunday { month, week, cycle, book, prefix, is_init }
}

const MONTHLY_SUNDAYS: &[MonthlySunday] = &[
    monthly_sunday(8, 1, ScriptureCycle::August, "The Book of Proverbs", Some("scripture/initia/august-1"), true),
    monthly_sunday(8, 2, ScriptureCycle::August, "Ecclesiastes", Some("scripture/initia/august-2"), true),
    monthly_sunday(8, 3, ScriptureCycle::August, "The Book of Wisdom", Some("scripture/initia/august-3"), true),
    monthly_sunday(8, 4, ScriptureCycle::August, "The Book of Ecclesiasticus", Some("scripture/initia/august-4"), true),
    monthly_sunday(8, 5, ScriptureCycle::August, "The Book of Ecclesiasticus", Some("scripture/sundays/august-5"), false),
    monthly_sunday(9, 1, ScriptureCycle::September, "The Book of Job", Some("scripture/initia/september-1"), true),
    monthly_sunday(9, 2, ScriptureCycle::September, "The Book of Job", Some("scripture/sundays/september-2"), false),
    monthly_sunday(9, 3, ScriptureCycle::September, "The Book of Tobit", Some("scripture/initia/september-3"), true),
    monthly_sunday(9, 4, ScriptureCycle::September, "The Book of Judith", Some("scripture/initia/september-4"), true),
    monthly_sunday(9, 5, ScriptureCycle::September, "The Book of Esther", Some("scripture/initia/september-5"), true),
    monthly_sunday(10, 1, ScriptureCycle::October, "The First Book of the Maccabees", Some("scripture/initia/october-1"), true),
    monthly_sunday(10, 2, ScriptureCycle::October, "The First Book of the Maccabees", Some("scripture/sundays/october-2"), false),
    monthly_sunday(10, 3, ScriptureCycle::October, "The First Book of the Maccabees", Some("scripture/sundays/october-3"), false),
    monthly_sunday(10, 4, ScriptureCycle::October, "The Second Book of the Maccabees", Some("scripture/initia/october-4"), true),
    // Always the last Sunday of October, Christ the King.
    monthly_sunday(10, 5, ScriptureCycle::October, "The Second Book of the Maccabees", None, false),
    monthly_sunday(11, 1, ScriptureCycle::November, "The Book of the Prophet Ezekiel", Some("scripture/initia/november-1"), true),
    monthly_sunday(11, 2, ScriptureCycle::November, "The Book of the Prophet Ezekiel", Some("scripture/sundays/november-2"), false),
    monthly_sunday(11, 3, ScriptureCycle::November, "The Book of the Prophet Daniel", Some("scripture/initia/november-3"), true),
    monthly_sunday(11, 4, ScriptureCycle::November, "The Minor Prophets", Some("scripture/initia/november-4"), true),
    monthly_sunday(11, 5, ScriptureCycle::November, "The Minor Prophets", Some("scripture/sundays/november-5"), false),
];

const EPIPHANY_SUNDAYS: &[(&[&str], &str, &str)] = &[
    (
        &["epiphany-sunday-1", "epiphany-sunday-within-octave"],
        "The First Epistle of St. Paul to the Corinthians",
        "scripture/initia/epiphany-1",
    ),
    (&["epiphany-sunday-2"], "The Second Epistle of St. Paul to the Corinthians", "scripture/initia/epiphany-2"),
    (&["epiphany-sunday-3"], "The Epistle of St. Paul to the Galatians", "scripture/initia/epiphany-3"),
    (&["epiphany-sunday-4"], "The Epistle of St. Paul to the Philippians", "scripture/initia/epiphany-4"),
    (&["epiphany-sunday-5"], "The First Epistle of St. Paul to Timothy", "scripture/initia/epiphany-5"),
    (
        &["epiphany-sunday-6", "pentecost-sunday-22", "pentecost-sunday-23"],
        "The Epistle of St. Paul to the Hebrews",
        "scripture/initia/epiphany-6",
    ),
];

const ADVENT_SUNDAYS: [&str; 4] =
    ["scripture/initia/advent-1", "scripture/sundays/advent-2", "scripture/sundays/advent-3", "scripture/sundays/advent-4"];

const SEPTUAGESIMA_SUNDAYS: [&str; 3] =
    ["scripture/initia/septuagesima", "scripture/sundays/sexagesima", "scripture/sundays/quinquagesima"];

const LENT_SUNDAYS: [&str; 4] =
    ["scripture/initia/lent-1", "scripture/sundays/lent-2", "scripture/sundays/lent-3", "scripture/initia/laetare-sunday"];

const PASSIONTIDE_SUNDAYS: [&str; 2] = ["scripture/initia/passion-sunday", "scripture/sundays/palm-sunday"];

const EASTER_SUNDAYS: &[(&str, &str, Option<&str>, bool)] = &[
    ("low-sunday", "The Acts of the Apostles", None, false),
    ("easter-sunday-2", "The Acts of the Apostles", Some("scripture/sundays/easter-2"), false),
    ("easter-sunday-3", "The Revelation of St. John", Some("scripture/initia/easter-3"), true),
    ("easter-sunday-4", "The General Epistle of St. James", Some("scripture/initia/easter-4"), true),
    ("easter-sunday-5", "The Epistles of St. Peter", Some("scripture/initia/easter-5"), true),
    ("ascension-sunday-within-octave", "The Epistles of St. Peter and St. John", Some("scripture/sundays/ascension-sunday"), false),
];

fn resumed_paschal_prefix(week: &str) -> Option<&'static str> {
    match week {
        "easter-sunday-3" => Some("scripture/initia/easter-3-resumed"),
        "easter-sunday-4" => Some("scripture/initia/easter-4-resumed"),
        _ => None,
    }
}

// Pages 534–568, which head these Sundays "after Trinity", one lower. The first Sunday of August
// ends the course wherever it falls (p. 564). Pentecost IX comes before it only when Pascha is
// on April 4, as in 2010.
const PENTECOST_SUNDAYS: &[(&str, &str, &str, bool)] = &[
    ("pentecost-sunday-2", "The First Book of Samuel", "scripture/initia/pentecost-2", true),
    ("pentecost-sunday-3", "The First Book of Samuel", "scripture/sundays/pentecost-3", false),
    ("pentecost-sunday-4", "The First Book of Samuel", "scripture/sundays/pentecost-4", false),
    ("pentecost-sunday-5", "The Second Book of Samuel", "scripture/initia/pentecost-5", true),
    ("pentecost-sunday-6", "The Second Book of Samuel", "scripture/sundays/pentecost-6", false),
    ("pentecost-sunday-7", "The First Book of the Kings", "scripture/initia/pentecost-7", true),
    ("pentecost-sunday-8", "The First Book of the Kings", "scripture/sundays/pentecost-8", false),
    ("pentecost-sunday-9", "The Second Book of the Kings", "scripture/initia/pentecost-9", true),
];

const PROPER_GOSPELS: &[(&[&str], &str, &str)] = &[
    (&["advent-sunday-1"], "scripture/gospels/advent-1", "St. Luke"),
    (&["advent-sunday-2"], "scripture/gospels/advent-2", "St. Matthew"),
    (&["advent-sunday-3"], "scripture/gospels/advent-3", "St. John"),
    (&["advent-sunday-4"], "scripture/gospels/advent-4", "St. Luke"),
    (&["vigil-nativity"], "scripture/gospels/vigil-nativity", "St. Matthew"),
    (&["nativity-sunday-within-octave"], "scripture/gospels/nativity-sunday-within-octave", "St. Luke"),
    (&["christmas"], "scripture/gospels/nativity", "St. Luke"),
    (&["circumcision", "holy-name-jesus"], "scripture/gospels/circumcision", "St. Luke"),
    (&["epiphany"], "scripture/gospels/epiphany", "St. Matthew"),
    (&["epiphany-octave-day"], "scripture/gospels/epiphany-octave-day", "St. John"),
    (&["purification-bvm"], "scripture/gospels/purification-bvm", "St. Luke"),
    (&["st-joseph", "solemnity-st-joseph"], "scripture/gospels/st-joseph", "St. Matthew"),
    (&["annunciation"], "scripture/gospels/annunciation", "St. Luke"),
    (&["epiphany-sunday-1"], "scripture/gospels/epiphany-1", "St. Luke"),
    (&["epiphany-sunday-2"], "scripture/gospels/epiphany-2", "St. John"),
    (&["epiphany-sunday-3"], "scripture/gospels/epiphany-3", "St. Matthew"),
    (&["epiphany-sunday-4"], "scripture/gospels/epiphany-4", "St. Matthew"),
    (&["epiphany-sunday-5"], "scripture/gospels/epiphany-5", "St. Matthew"),
    (&["epiphany-sunday-6"], "scripture/gospels/epiphany-6", "St. Matthew"),
    (&["septuagesima"], "scripture/gospels/septuagesima", "St. Matthew"),
    (&["sexagesima"], "scripture/gospels/sexagesima", "St. Luke"),
    (&["quinquagesima"], "scripture/gospels/quinquagesima", "St. Luke"),
    (&["lent-sunday-1"], "scripture/gospels/lent-1", "St. Matthew"),
    (&["lent-sunday-2"], "scripture/gospels/lent-2", "St. Matthew"),
    (&["lent-sunday-3"], "scripture/gospels/lent-3", "St. Luke"),
    (&["laetare-sunday"], "scripture/gospels/laetare-sunday", "St. John"),
    (&["passion-sunday"], "scripture/gospels/passion-sunday", "St. John"),
    (&["palm-sunday"], "scripture/gospels/palm-sunday", "St. Matthew"),
    (&["easter-sunday"], "scripture/gospels/easter-sunday", "St. Mark"),
    (&["easter-monday"], "scripture/gospels/easter-monday", "St. Luke"),
    (&["easter-tuesday"], "scripture/gospels/easter-tuesday", "St. Luke"),
    (&["low-sunday"], "scripture/gospels/low-sunday", "St. John"),
    (&["easter-sunday-2"], "scripture/gospels/easter-2", "St. John"),
    (&["easter-sunday-3"], "scripture/gospels/easter-3", "St. John"),
    (&["easter-sunday-4"], "scripture/gospels/easter-4", "St. John"),
    (&["easter-sunday-5"], "scripture/gospels/easter-5", "St. John"),
    (&["ascension", "ascension-octave-day"], "scripture/gospels/ascension", "St. Mark"),
    (&["ascension-sunday-within-octave"], "scripture/gospels/ascension-sunday", "St. John"),
    (&["pentecost"], "scripture/gospels/pentecost-sunday", "St. John"),
    (&["pentecost-octave-day-2"], "scripture/gospels/pentecost-monday", "St. John"),
    (&["pentecost-octave-day-3"], "scripture/gospels/pentecost-tuesday", "St. John"),
    (&["trinity-sunday"], "scripture/gospels/trinity-sunday", "St. John"),
    (&["corpus-christi", "corpus-christi-octave-day"], "scripture/gospels/corpus-christi", "St. John"),
    (&["nativity-john-baptist", "nativity-john-baptist-octave-day"], "scripture/gospels/nativity-st-john-baptist", "St. Luke"),
    (&["visitation-bvm"], "scripture/gospels/visitation-bvm", "St. Luke"),
    (&["transfiguration"], "scripture/gospels/transfiguration", "St. Matthew"),
    (&["exaltation-holy-cross", "finding-holy-cross"], "scripture/gospels/exaltation-holy-cross", "St. John"),
    (&["christ-the-king"], "scripture/gospels/christ-the-king", "St. John"),
    (&["all-saints", "all-saints-octave-day"], "scripture/gospels/all-saints", "St. Matthew"),
    (&["pentecost-sunday-2"], "scripture/gospels/pentecost-2", "St. Luke"),
    (&["pentecost-sunday-3"], "scripture/gospels/pentecost-3", "St. Luke"),
    (&["pentecost-sunday-4"], "scripture/gospels/pentecost-4", "St. Luke"),
    (&["pentecost-sunday-5"], "scripture/gospels/pentecost-5", "St. Matthew"),
    (&["pentecost-sunday-6"], "scripture/gospels/pentecost-6", "St. Mark"),
    (&["pentecost-sunday-7"], "scripture/gospels/pentecost-7", "St. Matthew"),
    (&["pentecost-sunday-8"], "scripture/gospels/pentecost-8", "St. Luke"),
    (&["pentecost-sunday-9"], "scripture/gospels/pentecost-9", "St. Luke"),
    (&["pentecost-sunday-10"], "scripture/gospels/pentecost-10", "St. Luke"),
    (&["pentecost-sunday-11"], "scripture/gospels/pentecost-11", "St. Mark"),
    (&["pentecost-sunday-12"], "scripture/gospels/pentecost-12", "St. Luke"),
    (&["pentecost-sunday-13"], "scripture/gospels/pentecost-13", "St. Luke"),
    (&["pentecost-sunday-14"], "scripture/gospels/pentecost-14", "St. Matthew"),
    (&["pentecost-sunday-15"], "scripture/gospels/pentecost-15", "St. Luke"),
    (&["pentecost-sunday-16"], "scripture/gospels/pentecost-16", "St. Luke"),
    (&["pentecost-sunday-17"], "scripture/gospels/pentecost-17", "St. Matthew"),
    (&["pentecost-sunday-18"], "scripture/gospels/pentecost-18", "St. Matthew"),
    (&["pentecost-sunday-19"], "scripture/gospels/pentecost-19", "St. Matthew"),
    (&["pentecost-sunday-20"], "scripture/gospels/pentecost-20", "St. John"),
    (&["pentecost-sunday-21"], "scripture/gospels/pentecost-21", "St. Matthew"),
    (&["pentecost-sunday-22"], "scripture/gospels/pentecost-22", "St. Matthew"),
    (&["pentecost-sunday-23"], "scripture/gospels/pentecost-23", "St. Matthew"),
];

const COMMON_GOSPELS: &[(&[Category], &str, &str)] = &[
    (&[Category::Apostle], "scripture/gospels/common-apostle", "St. John"),
    (&[Category::Evangelist], "scripture/gospels/common-evangelist", "St. Luke"),
    (&[Category::Martyr, Category::BishopMartyr], "scripture/gospels/common-martyr", "St. Matthew"),
    (&[Category::Martyrs], "scripture/gospels/common-martyrs", "St. Luke"),
    (&[Category::ConfessorBishop], "scripture/gospels/common-confessor-bishop", "St. Matthew"),
    (&[Category::ConfessorDoctor], "scripture/gospels/common-confessor-doctor", "St. Matthew"),
    (&[Category::Confessor], "scripture/gospels/common-confessor", "St. Luke"),
    (&[Category::Virgin, Category::VirginMartyr], "scripture/gospels/common-virgin", "St. Matthew"),
    (&[Category::HolyWoman], "scripture/gospels/common-holy-woman", "St. Matthew"),
    (&[Category::BlessedVirgin], "scripture/gospels/common-bvm", "St. Luke"),
    (&[Category::Angel], "scripture/gospels/common-angel", "St. Matthew"),
    (&[Category::Dedication], "scripture/gospels/common-dedication", "St. Luke"),
];

fn ferial_lookup(table: &[[Option<&'static str>; 6]], week_1_based: usize, wd: Weekday) -> Option<&'static str> {
    let day_idx = usize::try_from(wd.number().checked_sub(1)?).ok()?;
    table.get(week_1_based.checked_sub(1)?)?.get(day_idx).copied().flatten()
}

/// Sunday within the Nativity octave has a separate III-lesson office when
/// kept on a weekday (St. Benedict Breviary p. 182, 2026 ordo December 29).
pub(crate) fn is_weekday_nativity_sunday(day: &Day) -> bool {
    day.date.weekday() != Weekday::Sunday && day.celebration.as_deref().is_some_and(|c| c.id == "nativity-sunday-within-octave")
}

/// The Sunday within the Epiphany octave, said on Saturday 12 January when the Octave Day is a
/// Sunday (St. Benedict Breviary p. 234). Its beginning of 1 Corinthians is read that Sunday.
pub(crate) fn is_saturday_epiphany_sunday(day: &Day) -> bool {
    day.date.weekday() == Weekday::Saturday && day.celebration.as_deref().is_some_and(|c| c.id == "epiphany-sunday-1")
}

/// When the Sunday office was kept on a weekday, its omitted Romans initium
/// moves to S. Sylvester (Breviary pp. 182–183, 192–193). S. Thomas of
/// Canterbury is not observed as a Lesser Double in this calendar.
pub(crate) fn sylvester_resumes_romans(day: &Day) -> bool {
    day.celebration.as_deref().is_some_and(|c| c.id == "st-sylvester")
        && matches!(day.date.weekday(), Weekday::Wednesday | Weekday::Thursday | Weekday::Friday | Weekday::Saturday)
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
        if is_weekday_nativity_sunday(day) {
            return ScriptureAppointment {
                cycle: ScriptureCycle::Christmas,
                book: "The Holy Gospel according to St. Matthew",
                corpus_prefix: None,
                is_initium: false,
                resumed_initium: false,
            };
        }
        if sylvester_resumes_romans(day) {
            // Only I and II move. III remains the saint's life.
            return ScriptureAppointment {
                cycle: ScriptureCycle::Christmas,
                book: "The Epistle of St. Paul to the Romans",
                corpus_prefix: None,
                is_initium: true,
                resumed_initium: true,
            };
        }
        if let Some(&(_, cycle, book, prefix)) = PROPER_NOCTURN_1_SCRIPTURE.iter().find(|&&(ids, ..)| ids.contains(&c.id.as_str())) {
            return ScriptureAppointment {
                cycle: cycle.unwrap_or_else(|| seasonal_cycle_for(day, m)),
                book,
                corpus_prefix: Some(prefix),
                is_initium: c.id == "nativity-sunday-within-octave",
                resumed_initium: false,
            };
        }
        if is_saturday_epiphany_sunday(day) {
            return ScriptureAppointment {
                cycle: ScriptureCycle::Epiphany,
                book: "The Holy Gospel according to St. Luke",
                corpus_prefix: None,
                is_initium: false,
                resumed_initium: false,
            };
        }
        if let Some((_, prefix)) = advent_festal_feria(day) {
            return ScriptureAppointment {
                cycle: ScriptureCycle::Advent,
                book: "The Book of the Prophet Isaiah",
                corpus_prefix: Some(prefix),
                is_initium: false,
                resumed_initium: false,
            };
        }
        if let Some(prefix) = epiphany_festal_day(day) {
            return ScriptureAppointment {
                cycle: ScriptureCycle::Epiphany,
                book: "The First Epistle of St. Paul to the Corinthians",
                corpus_prefix: Some(prefix),
                is_initium: is_sunday,
                resumed_initium: false,
            };
        }
        if let Some(prefix) = november_festal_feria(day, m) {
            return ScriptureAppointment {
                cycle: ScriptureCycle::November,
                book: if prefix.contains("november-3") { "The Book of the Prophet Daniel" } else { "The Book of the Prophet Ezekiel" },
                corpus_prefix: Some(prefix),
                is_initium: false,
                resumed_initium: false,
            };
        }
        // 1b. Twelve-lesson feasts of Saints and Dedication take Common Nocturn I Scripture.
        if matches!(c.rank, Rank::Double1stClass | Rank::Double2ndClass | Rank::GreaterDouble)
            && !c.is_category(Category::Feria)
            && !c.is_category(Category::Sunday)
            && !calendar::traits::is_vigil(c)
            && let Some(cat) = if c.id == "holy-innocents" { Some(Category::Martyrs) } else { c.category }
            && let Some((book, prefix)) = common_nocturn_1_scripture(cat, day.is_paschaltide("matins"))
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
        let clamped = week.min(5);
        let entry = MONTHLY_SUNDAYS.iter().find(|e| e.month == month && e.week == clamped).expect("monthly cycle covers 8..=11 x 1..=5");
        let (cycle, book, prefix, is_init) = (entry.cycle, entry.book, entry.prefix, entry.is_init);
        let sunday_prefix = if is_sunday_office { prefix } else { None };
        let resumed = !is_sunday && is_init && weekday_resumes_impeded_sunday_initium(day);
        let is_vigil = day.celebration.as_deref().is_some_and(calendar::traits::is_vigil);
        let is_major_or_dead = day
            .celebration
            .as_deref()
            .is_some_and(|c| matches!(c.rank, Rank::Double1stClass | Rank::Double2ndClass | Rank::GreaterDouble) || c.id == "all-souls");
        let nov_ferial_prefix = if month == 11 && !is_sunday && !resumed && !is_vigil && !is_major_or_dead {
            ferial_lookup(&NOV_FERIAL_PREFIXES, week as usize, wd)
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
            let days_since = day.date.ordinal() - m.advent1.ordinal();
            let week = (days_since / 7) + 1;
            let prefix = if days_since.is_multiple_of(7) {
                ADVENT_SUNDAYS.get((week - 1) as usize).copied()
            } else if !is_sunday && !is_ember_or_vigil {
                ferial_lookup(&ADVENT_FERIAL_PREFIXES, week as usize, wd)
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
            let epiph_entry = epiph_id.and_then(|id| EPIPHANY_SUNDAYS.iter().enumerate().find(|&(_, &(ids, ..))| ids.contains(&id)));
            let (book, sunday_prefix) = epiph_entry.map_or(("The Epistle of St. Paul to the Romans", None), |(_, &(_, b, p))| (b, Some(p)));
            let is_epiph_sunday = is_sunday_office
                || day.celebration.as_deref().is_some_and(|c| c.id == "epiphany-sunday-1" || c.id.ends_with("-anticipated"));
            let resumed = !is_epiph_sunday && sunday_prefix.is_some() && weekday_resumes_impeded_sunday_initium(day);
            let is_vigil_or_octave = day.celebration.as_deref().is_some_and(|c| {
                calendar::traits::is_vigil(c) || c.id == "epiphany-octave-day" || c.octave_of.as_deref() == Some("epiphany")
            });
            let ferial_prefix = if !is_epiph_sunday && !resumed && !is_vigil_or_octave {
                epiph_entry.and_then(|(idx, _)| ferial_lookup(&EPIPHANY_FERIAL_PREFIXES, idx + 1, wd))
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
            let days_since = day.date.ordinal() - m.septuagesima.ordinal();
            let week = (days_since / 7) + 1;
            let prefix = if days_since.is_multiple_of(7) {
                SEPTUAGESIMA_SUNDAYS.get((week - 1) as usize).copied()
            } else if !is_sunday && !is_vigil {
                ferial_lookup(&SEPTUAGESIMA_FERIAL_PREFIXES, week as usize, wd)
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
                Some("laetare-sunday") => "The Book of Exodus",
                _ => "The Book of Genesis",
            };
            let prefix = day
                .date
                .ordinal()
                .checked_sub(m.lent1.ordinal())
                .filter(|d| d.is_multiple_of(7))
                .and_then(|d| LENT_SUNDAYS.get((d / 7) as usize).copied());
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
            let prefix = day
                .date
                .ordinal()
                .checked_sub(m.passion_sunday.ordinal())
                .filter(|d| d.is_multiple_of(7))
                .and_then(|d| PASSIONTIDE_SUNDAYS.get((d / 7) as usize).copied());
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
            let (book, sunday_prefix, may_resume) = day
                .temporal_week_id
                .as_deref()
                .and_then(|id| EASTER_SUNDAYS.iter().find(|&&(k, ..)| k == id))
                .map_or(("The Acts of the Apostles", None, false), |&(_, b, p, init)| (b, p, init));
            let resumed = !is_sunday && may_resume && weekday_resumes_impeded_sunday_initium(day);
            // The printed Sunday divisions are for four lessons. Keep the existing
            // weekday set separate pending a ruling on the three-lesson form (#1038).
            let prefix = if is_low {
                Some("scripture/initia/low-sunday")
            } else if resumed {
                day.temporal_week_id.as_deref().and_then(resumed_paschal_prefix).or(sunday_prefix)
            } else if is_sunday_office {
                sunday_prefix
            } else {
                None
            };
            ScriptureAppointment {
                cycle: ScriptureCycle::Paschaltide,
                book: if is_low { "The Epistle of St. Paul to the Colossians" } else { book },
                corpus_prefix: prefix,
                // Acts begins on Easter II (p. 429). Its weekday placement is unchanged.
                is_initium: (is_sunday_office && (may_resume || day.celebration_is("easter-sunday-2"))) || resumed,
                resumed_initium: resumed,
            }
        }
        Season::Pentecost => {
            let (book, sunday_prefix, is_init) = day
                .temporal_week_id
                .as_deref()
                .and_then(|id| PENTECOST_SUNDAYS.iter().find(|&&(k, ..)| k == id))
                .map_or(("The Second Book of the Kings", None, false), |&(_, b, p, init)| (b, Some(p), init));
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
        if let Some(&(_, key, evangelist)) = PROPER_GOSPELS.iter().find(|&&(ids, ..)| ids.contains(&lookup_id)) {
            return Some(GospelAppointment { key, evangelist, is_beginning: false });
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

// Common of One or Many Martyrs in Paschaltide, pp. 62*–63*.
const PASCHAL_MARTYRS: (&str, &str) = ("The Book of Wisdom", "scripture/commons/martyrs-pt");

fn common_nocturn_1_scripture(category: Category, paschal: bool) -> Option<(&'static str, &'static str)> {
    if paschal && matches!(category, Category::Martyr | Category::BishopMartyr | Category::Martyrs) {
        return Some(PASCHAL_MARTYRS);
    }
    COMMON_NOCTURN_1_SCRIPTURE.iter().find(|&&(cats, ..)| cats.contains(&category)).map(|&(_, book, prefix)| (book, prefix))
}

fn common_gospel(category: Category) -> Option<GospelAppointment> {
    COMMON_GOSPELS.iter().find(|&&(cats, ..)| cats.contains(&category)).map(|&(_, key, evangelist)| GospelAppointment {
        key,
        evangelist,
        is_beginning: false,
    })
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
/// ix, whose `!` line cites its pericope) begins. The Conception (Breviary Supplemental,
/// December 8) and Christmas (Breviary p. 164) both begin Matthew 1:1–16.
/// St. Stephen reads Matt. 23:34-39 (p. 170). The day's own entry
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

/// Every corpus key named by the lectionary engine, derived from its tables for `office validate`.
pub fn required_keys() -> Vec<String> {
    let mut keys = Vec::new();
    let mut push_lessons = |prefix: &str, romans: &[&str]| {
        for r in romans {
            keys.push(format!("{prefix}-{r}"));
        }
    };
    const FOUR: &[&str] = &["i", "ii", "iii", "iv"];
    const THREE: &[&str] = &["i", "ii", "iii"];

    for &(_, _, _, prefix) in PROPER_NOCTURN_1_SCRIPTURE {
        push_lessons(prefix, FOUR);
    }
    for &(_, _, prefix) in ADVENT_FESTAL_FERIAS {
        push_lessons(prefix, FOUR);
    }
    for &(_, prefix) in EPIPHANY_FESTAL_DAYS {
        push_lessons(prefix, FOUR);
    }
    for &(.., prefix) in NOVEMBER_FESTAL_FERIAS {
        push_lessons(prefix, FOUR);
    }
    push_lessons(PASCHAL_MARTYRS.1, FOUR);
    for &(_, _, prefix) in COMMON_NOCTURN_1_SCRIPTURE {
        push_lessons(prefix, FOUR);
    }
    for entry in MONTHLY_SUNDAYS {
        if let Some(p) = entry.prefix {
            push_lessons(p, FOUR);
        }
    }
    for prefix in ADVENT_SUNDAYS
        .into_iter()
        .chain(EPIPHANY_SUNDAYS.iter().map(|&(_, _, p)| p))
        .chain(SEPTUAGESIMA_SUNDAYS)
        .chain(LENT_SUNDAYS)
        .chain(PASSIONTIDE_SUNDAYS)
        .chain(std::iter::once("scripture/initia/low-sunday"))
        .chain(EASTER_SUNDAYS.iter().filter_map(|&(_, _, p, _)| p))
        .chain(PENTECOST_SUNDAYS.iter().map(|&(_, _, p, _)| p))
    {
        push_lessons(prefix, FOUR);
    }
    for prefix in EASTER_SUNDAYS.iter().filter_map(|&(id, ..)| resumed_paschal_prefix(id)) {
        push_lessons(prefix, THREE);
    }
    for table in [
        NOV_FERIAL_PREFIXES.as_slice(),
        ADVENT_FERIAL_PREFIXES.as_slice(),
        EPIPHANY_FERIAL_PREFIXES.as_slice(),
        SEPTUAGESIMA_FERIAL_PREFIXES.as_slice(),
    ] {
        for week in table {
            for prefix in week.iter().flatten() {
                push_lessons(prefix, THREE);
            }
        }
    }
    keys.push("scripture/gospels/pentecost-last".to_string());
    for &(_, key, _) in PROPER_GOSPELS {
        keys.push(key.to_string());
    }
    for &(_, key, _) in COMMON_GOSPELS {
        keys.push(key.to_string());
    }
    keys
}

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

        // Low Sunday continues Colossians. The following Sunday opens Acts.
        let low = day(m.low_sunday);
        let low_reading = resolve_scripture(low, Some(&m));
        assert_eq!(low_reading.corpus_prefix, Some("scripture/initia/low-sunday"));
        assert!(low_reading.book.contains("Colossians") && !low_reading.is_initium);
        assert!(resolve_scripture(day(m.low_sunday.add_days(7)), Some(&m)).is_initium);
        assert_eq!(resolve_gospel(low, Some(&m)).map(|g| g.key), Some("scripture/gospels/low-sunday"));

        // Laetare Sunday week (id = "laetare-sunday"): Exodus.
        let laetare = day(m.lent1.add_days(21));
        assert_eq!(resolve_scripture(laetare, Some(&m)).book, "The Book of Exodus");

        // Epiphany I said on Saturday 12 January reads its Gospel homily (2030; Breviary p. 234).
        let (days30, m30) = load_year(2030);
        let sat12 = &days30[Date::new(2030, 1, 12).ordinal() as usize - 1];
        assert_eq!(resolve_scripture(sat12, Some(&m30)).corpus_prefix, None);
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
        // so St. Jerome must NOT get 1 Maccabees (he takes Common of Doctors); Tuesday Oct 1 resumes 1 Maccabees.
        let (days30, m30) = load_year(2030);
        let sep30 = resolve_scripture(&days30[Date::new(2030, 9, 30).ordinal() as usize - 1], Some(&m30));
        assert!(!sep30.resumed_initium);
        assert_eq!(sep30.corpus_prefix, Some("scripture/commons/confessor-doctor"));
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
    fn calendar_cycle_and_local_bishop_martyr_exercise_every_required_key() {
        use std::collections::BTreeSet;
        let engine = Engine::load(&TestData("../../data".into())).unwrap();
        let data = CalendarData::load(&TestData("../../data".into())).unwrap();
        let texts = &engine.texts;
        let required: BTreeSet<String> = required_keys().into_iter().collect();
        let mut seen = BTreeSet::new();
        // 2010 alone reaches the ninth Sunday after Pentecost before August.
        for year in std::iter::once(2010).chain(2026..=2053) {
            let cal = build_calendar(year, &data).unwrap();
            let offices = resolve_office_days(&cal);
            let m = MoveableDates::compute(year);
            for (c, o) in cal.days.into_iter().zip(offices) {
                let day = Day::new(c, o);
                let s = resolve_scripture(&day, Some(&m));
                if let Some(prefix) = s.corpus_prefix {
                    let romans: &[&str] = if prefix.starts_with("scripture/ferias/") || prefix.ends_with("-resumed") {
                        &["i", "ii", "iii"]
                    } else {
                        &["i", "ii", "iii", "iv"]
                    };
                    for roman in romans {
                        let key = format!("{prefix}-{roman}");
                        assert!(required.contains(&key), "{key} missing from required_keys()");
                        assert!(!texts.get(&key).is_empty(), "{year} {}: missing {key}", day.date);
                        seen.insert(key);
                    }
                }
                if let Some(g) = resolve_gospel(&day, Some(&m)) {
                    assert!(required.contains(g.key), "{} missing from required_keys()", g.key);
                    assert!(!texts.get(g.key).is_empty(), "{year} {}: missing {}", day.date, g.key);
                    seen.insert(g.key.to_string());
                }
            }
        }
        // The universal calendar has no XII-lesson Bishop Martyr. A local feast of
        // that rank must still provide all four readings of Acts (pp. 44*–45*).
        let (_, prefix) = common_nocturn_1_scripture(Category::BishopMartyr, false).unwrap();
        for roman in ["i", "ii", "iii", "iv"] {
            let key = format!("{prefix}-{roman}");
            assert!(required.contains(&key));
            assert!(texts.get(&key).starts_with("!Acts 20:"), "unexpected reading for {key}");
            seen.insert(key);
        }
        for key in &required {
            assert!(seen.contains(key), "dead lectionary key never reached in 2026–2053 or local feast: {key}");
        }
    }
}
