//! Rubric terms a newcomer stumbles on, each with a short note a front can open beside the word.
//! The note describes what every front already shows: a secret prayer's voiced incipit at full
//! contrast and its silent body in the unsaid grey.

/// The reverse-order acrostic revealed in O Emmanuel’s note (23 December): the seven Latin
/// titles whose opening initials spell *Ero cras*, its Latin phrase and English translation, and
/// a spoken form spelling out the initials so assistive technology works without colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Acrostic {
    /// The seven Latin titles in reverse order ("Emmanuel", "Rex Gentium", …). Each front picks
    /// out the opening letter of each title in gold and parts them with " · ".
    pub titles: &'static [&'static str],
    /// The Latin answer ("Ero cras"), set in italic.
    pub phrase: &'static str,
    /// The English response to the antiphons’ “Come.”
    pub translation: &'static str,
    /// Spoken form for screen readers, spelling out the acrostic without relying on colour.
    pub spoken: &'static str,
}

pub const ERO_CRAS: Acrostic = Acrostic {
    titles: &["Emmanuel", "Rex Gentium", "Oriens", "Clavis David", "Radix Jesse", "Adonai", "Sapientia"],
    phrase: "Ero cras",
    translation: "“Tomorrow I shall come.”",
    spoken: "Emmanuel, Rex Gentium, Oriens, Clavis David, Radix Jesse, Adonai, Sapientia. E, R, O. C, R, A, S. Ero cras — “Tomorrow I shall come.”",
};

/// A rubric term and the note that explains it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gloss {
    /// The words as the rubric prints them.
    pub term: &'static str,
    /// The note's heading.
    pub title: &'static str,
    /// The note itself.
    pub note: &'static str,
    /// Optional structured acrostic shown beneath `note` (O Emmanuel, 23 December).
    pub acrostic: Option<&'static Acrostic>,
}

impl Gloss {
    const fn plain(term: &'static str, title: &'static str, note: &'static str) -> Gloss {
        Gloss { term, title, note, acrostic: None }
    }
}

/// Longest first, so "entirely in secret" and "out of Choir" are never read as shorter terms inside them.
const GLOSSES: &[Gloss] = &[
    Gloss::plain("entirely in secret", "Entirely in secret", "The whole prayer, shown in gray, is said silently."),
    Gloss::plain("secretly throughout", "Secretly throughout", "The whole prayer, shown in gray, is said silently."),
    Gloss::plain(
        "under the rite of a double",
        "Rite of a Double",
        "A fuller liturgical form where each antiphon is said in full before and after its psalm.",
    ),
    Gloss::plain("out of choir", "Out of Choir", "Prayed privately or outside a church choir."),
    Gloss::plain(
        "martyrology",
        "Martyrology",
        "The daily reading of the saints and martyrs commemorated on the coming day. You can turn it on in Settings.",
    ),
    Gloss::plain("in choir", "In Choir", "Prayed together in church or community, rather than privately."),
    Gloss::plain("secretly", "Secretly", "Only the first words are said aloud. The rest of the prayer, shown in gray, is said silently."),
];

/// Quiet structural glosses inside an hour: tappable without an underline at rest, so repeating
/// readers see uncluttered typography while a newcomer can tap an unfamiliar mark or heading.
pub const ANTIPHON_GLOSS: Gloss = Gloss::plain(
    "Ant.",
    "Antiphon",
    "A short verse sung or read before and after a psalm, giving it the theme of the day or season. You do not read “Ant.” aloud.",
);

/// The invitatory's antiphon, on its first saying: the repeats after it carry no "Ant.".
pub const INVITATORY_GLOSS: Gloss = Gloss::plain(
    "Ant.",
    "Invitatory",
    "The antiphon of the invitatory is said twice, then again after each verse of the psalm, whole and from the * by turns. You do not read “Ant.” aloud.",
);

pub const PSALM_NUMBER_GLOSS: Gloss = Gloss::plain(
    "Psalm numbering",
    "Psalm numbering",
    "The first number follows the traditional Septuagint and Vulgate psalter; the number in parentheses follows the Hebrew and King James numbering.",
);

pub const CHAPTER_GLOSS: Gloss =
    Gloss::plain("Chapter", "Chapter", "A brief Scripture reading (capitulum) appointed for this hour, usually a single verse.");

pub const SHORT_LESSON_GLOSS: Gloss = Gloss::plain(
    "Short Lesson",
    "Short Lesson",
    "A brief Scripture reading near the start of Compline, calling to watchfulness before the night.",
);

pub const PRECES_GLOSS: Gloss =
    Gloss::plain("Preces", "Preces", "Ferial prayers: extra versicles and responses said kneeling on penitential weekdays.");

pub const SUFFRAGE_GLOSS: Gloss =
    Gloss::plain("Suffrage", "Suffrage", "A short prayer asking the intercession of the Blessed Virgin and all the Saints.");

pub const COLLECT_GLOSS: Gloss = Gloss::plain(
    "Collect",
    "Collect",
    "Pronounced KAH-lekt: the brief concluding prayer appointed for the day or hour, gathering the intentions of the office into one petition.",
);

pub const SHORT_RESPONSORY_GLOSS: Gloss = Gloss::plain(
    "The Short Responsory",
    "Short Responsory",
    "A brief call-and-response verse following the Chapter, repeated in parts with half of the Glory be.",
);

pub const GOSPEL_CANTICLE_GLOSS: Gloss = Gloss::plain(
    "The Gospel Canticle",
    "Gospel Canticle",
    "A song from the Gospel of St Luke: the Benedictus at Lauds, and the Magnificat at Vespers.",
);

pub const MARIAN_ANTIPHON_GLOSS: Gloss = Gloss::plain(
    "Final Antiphon of the Blessed Virgin Mary",
    "Final Marian Antiphon",
    "One of the four seasonal antiphons of the Mother of God—Alma Redemptoris Mater, Ave Regina Caelorum, Regina Caeli, or Salve Regina—closing the office.",
);

pub const CANTICLE_ANTIPHON_GLOSS: Gloss = Gloss::plain(
    "Gospel canticle antiphon",
    "Gospel canticle antiphon",
    "The antiphon framing the Benedictus at Lauds and the Magnificat at Vespers, said at each hour named.",
);

pub const VERSICLE_GLOSS: Gloss =
    Gloss::plain("Versicle", "Versicle", "A short verse (℣.) paired with a response (℟.). When praying privately, say both.");

pub const COMMEMORATION_OF_CROSS_GLOSS: Gloss = Gloss::plain(
    "Commemoration of the Cross",
    "Commemoration of the Cross",
    "A short prayer honoring the Holy Cross, said from the Monday after Low Sunday to the Vigil of the Ascension, on days below a Double and outside octaves, in place of the Suffrage of All Saints.",
);

pub const POSTURE_GLOSS: Gloss = Gloss::plain(
    "Posture cue",
    "Posture cue",
    "Choir directions (Sit., Stand., Bow., Kneel.) for praying in community; optional when praying privately.",
);

pub const INVITATORY_HEADING_GLOSS: Gloss = Gloss::plain(
    "Invitatory",
    "Invitatory",
    "Psalm 94 (95) sung with a seasonal refrain calling the faithful to worship at the opening of Matins.",
);

pub const NOCTURN_GLOSS: Gloss = Gloss::plain(
    "Nocturn",
    "Nocturn",
    "A night watch of Matins. Each watch begins with psalms or canticles and their antiphons, followed by one or more readings.",
);

pub const TE_DEUM_GLOSS: Gloss = Gloss::plain(
    "Te Deum",
    "Te Deum",
    "An ancient hymn of praise sung near the end of Matins. Its opening words mean “We praise thee, O God.”",
);

pub const HOLY_GOSPEL_GLOSS: Gloss = Gloss::plain(
    "The Holy Gospel",
    "The Holy Gospel",
    "The Gospel appointed for the day, proclaimed at the close of festive and Sunday Matins.",
);

/// Returns a quiet gloss for an hour's section heading when the term is specialized liturgical vocabulary.
pub fn heading_gloss(label: &str) -> Option<&'static Gloss> {
    match label.trim() {
        "Chapter" => Some(&CHAPTER_GLOSS),
        "Preces" => Some(&PRECES_GLOSS),
        "Suffrage" | "Suffrage of All Saints" => Some(&SUFFRAGE_GLOSS),
        "Collect" => Some(&COLLECT_GLOSS),
        "The Short Responsory" => Some(&SHORT_RESPONSORY_GLOSS),
        "The Gospel Canticle" => Some(&GOSPEL_CANTICLE_GLOSS),
        "Final Antiphon of the Blessed Virgin Mary" => Some(&MARIAN_ANTIPHON_GLOSS),
        "Opening Versicles" | "The Versicle" => Some(&VERSICLE_GLOSS),
        "Commemoration of the Cross" => Some(&COMMEMORATION_OF_CROSS_GLOSS),
        "Invitatory" => Some(&INVITATORY_HEADING_GLOSS),
        "First Nocturn" | "Second Nocturn" | "Third Nocturn" | "Nocturn I" | "Nocturn II" | "Nocturn III" => Some(&NOCTURN_GLOSS),
        "Te Deum" => Some(&TE_DEUM_GLOSS),
        "Gospel" | "The Holy Gospel" => Some(&HOLY_GOSPEL_GLOSS),
        _ => None,
    }
}

/// Returns the quiet gloss for a Chapter element's heading: Compline's opening Short Lesson
/// carries [`SHORT_LESSON_GLOSS`], and every other chapter carries [`CHAPTER_GLOSS`].
/// Kept separate from [`heading_gloss`] because summer Matins also labels its single lesson
/// "Short Lesson" (`ElementType::Lesson`), which is not Compline's opening reading.
pub fn chapter_heading_gloss(heading: &str) -> &'static Gloss {
    if heading == "Short Lesson" { &SHORT_LESSON_GLOSS } else { &CHAPTER_GLOSS }
}

/// Tabula Temporaria & Ordo detail glosses, shared across Web, Android, and iOS.
pub const ORDO_GLOSS: Gloss = Gloss::plain(
    "Ordo",
    "Ordo",
    "The Church’s daily directory of feasts, ranks, liturgical colors, fasts, and office variations for the year.",
);

pub const TABULA_TEMPORARIA_GLOSS: Gloss = Gloss::plain(
    "Tabula Temporaria",
    "Tabula Temporaria",
    "Latin for “table of the times”: the year’s computus figures, moveable feasts, and Ember days.",
);

pub const GOLDEN_NUMBER_GLOSS: Gloss = Gloss::plain(
    "Golden Number",
    "Golden Number",
    "The year’s place (1–19) in the lunar cycle, used to reckon the date of Pascha (Easter).",
);

pub const DOMINICAL_LETTER_GLOSS: Gloss = Gloss::plain(
    "Dominical Letter",
    "Dominical Letter",
    "Marks which day of January is the first Sunday of the year (A–G; two letters in a leap year).",
);

pub const EMBER_DAYS_GLOSS: Gloss = Gloss::plain(
    "Ember days",
    "Ember days",
    "Four quarterly weeks of Wednesday, Friday, and Saturday fasting and prayer at the turning of the seasons.",
);

pub const ORDO_BENEDICTUS_GLOSS: Gloss =
    Gloss::plain("Ben.", "Benedictus antiphon", "The short verse framing the Song of Zechariah (Benedictus) near the end of Lauds.");

pub const ORDO_MAGNIFICAT_GLOSS: Gloss =
    Gloss::plain("Mag.", "Magnificat antiphon", "The short verse framing the Song of Mary (Magnificat) near the end of Vespers.");

pub const ORDO_COMMEMORATION_GLOSS: Gloss = Gloss::plain(
    "Com.",
    "Commemoration",
    "An additional antiphon, versicle, and collect for a lesser feast or season kept on the same day.",
);

pub const FIRST_VESPERS_GLOSS: Gloss = Gloss::plain(
    "I Vespers",
    "First Vespers",
    "Sundays and feasts begin at Vespers the evening before, so this evening’s Vespers already belongs to tomorrow (from the Chapter on a Simple feast).",
);

pub const COMPLINE_EVE_GLOSS: Gloss = Gloss::plain(
    "Eve",
    "Eve",
    "Sundays and feasts begin at Vespers the evening before, so this evening’s Compline follows First Vespers of tomorrow.",
);

pub const SECOND_VESPERS_GLOSS: Gloss =
    Gloss::plain("II Vespers", "Second Vespers", "Vespers of the day itself, as distinct from First Vespers said the evening before.");

pub const MONASTIC_OBSERVANCE_GLOSS: Gloss = Gloss::plain(
    "Monastics & Oblates",
    "Monastics & Oblates only",
    "An observance kept only by Benedictine monastics and oblates. The parish says the ordinary office of the day.",
);

/// Feast page quiet glosses.
pub const PROPER_GLOSS: Gloss = Gloss::plain(
    "Proper of the feast",
    "Proper of the feast",
    "The texts said on this feast—its collect, antiphons, versicles, and hymns. Those it borrows from the texts shared by its class of saints are marked “Common”.",
);

pub const COMMON_GLOSS: Gloss = Gloss::plain(
    "Common",
    "From the Common",
    "Texts shared across a class of saints (such as Apostles, Martyrs, or Confessors) when a feast does not have its own proper text.",
);

pub const RANK_1CL_GLOSS: Gloss = Gloss::plain(
    "Double of the 1st Class",
    "Double of the 1st Class",
    "The highest rank of feast (such as Christmas, Easter, and Pentecost), giving way to almost no other observance.",
);

pub const RANK_2CL_GLOSS: Gloss = Gloss::plain(
    "Double of the 2nd Class",
    "Double of the 2nd Class",
    "A principal feast, such as those of the Apostles and the greater feasts of the Lord and the Blessed Virgin, ranking below only the 1st Class.",
);

pub const RANK_GD_GLOSS: Gloss =
    Gloss::plain("Greater Double", "Greater Double", "A solemn Double, ranking above ordinary Doubles and below Doubles of the 2nd Class.");

pub const RANK_D_GLOSS: Gloss =
    Gloss::plain("Double", "Double", "A feast whose antiphons at Lauds and Vespers are said in full both before and after each psalm.");

pub const RANK_SD_GLOSS: Gloss = Gloss::plain(
    "Semi-double",
    "Semi-double",
    "A lesser office whose antiphons are only begun before each psalm and said in full after it.",
);

pub const RANK_F2_GLOSS: Gloss = Gloss::plain(
    "Privileged Feria",
    "Privileged Feria",
    "A weekday of the season with an office of its own, such as an Ember day or Rogation Monday, ranking with a Semi-double.",
);

pub const RANK_S_GLOSS: Gloss = Gloss::plain("Simple", "Simple", "A minor feast kept with a brief office and no Second Vespers.");

/// Home and hour-header quiet glosses.
pub const OCTAVE_GLOSS: Gloss = Gloss::plain(
    "Octave",
    "Octave",
    "An eight-day celebration extending a major feast—from the feast day through the eighth day (the octave day).",
);

pub const FERIA_GLOSS: Gloss = Gloss::plain(
    "Feria",
    "Feria",
    "An ordinary weekday of the liturgical season with no saint’s feast, keeping the weekday psalter and seasonal prayers.",
);

pub const VIGIL_GLOSS: Gloss = Gloss::plain("Vigil", "Vigil", "A day of watchfulness and preparation before a major feast.");

pub const PSALM_INCIPIT_GLOSS: Gloss = Gloss::plain(
    "Latin incipit",
    "Latin incipit",
    "The traditional Latin opening words by which this psalm or canticle is known in the Western Office.",
);

pub const HYMN_TITLE_GLOSS: Gloss =
    Gloss::plain("Latin hymn title", "Latin hymn title", "The traditional Latin opening line (incipit) of this office hymn.");

pub const MARIAN_ALMA_GLOSS: Gloss = Gloss::plain(
    "Alma Redemptoris Mater",
    "Alma Redemptoris Mater",
    "“Loving Mother of the Redeemer”—the seasonal Marian antiphon sung from First Vespers of Advent Sunday through February 2.",
);

pub const MARIAN_AVE_GLOSS: Gloss = Gloss::plain(
    "Ave Regina Caelorum",
    "Ave Regina Caelorum",
    "“Hail, Queen of Heaven”—the seasonal Marian antiphon sung from Compline of February 2 through Wednesday of Holy Week.",
);

pub const MARIAN_REGINA_GLOSS: Gloss = Gloss::plain(
    "Regina Caeli",
    "Regina Caeli",
    "“Queen of Heaven”—the seasonal Marian antiphon sung throughout Paschaltide, from Compline of Holy Saturday through the Saturday after Pentecost.",
);

pub const MARIAN_SALVE_GLOSS: Gloss = Gloss::plain(
    "Salve Regina",
    "Salve Regina",
    "“Hail, Holy Queen”—the seasonal Marian antiphon sung from First Vespers of Trinity Sunday until Advent.",
);

/// The seven Great “O” Antiphons of Advent, sung at Vespers from 17 to 23 December.
/// Each reveals the Latin invocation behind the English opening; at O Emmanuel (23 December),
/// the note sets the seven titles in reverse order to reveal the *Ero cras* acrostic.
pub const GREAT_O_SAPIENTIA_GLOSS: Gloss = Gloss::plain("O", "O Sapientia", "“O Wisdom”—the first of Advent’s seven Great Antiphons.");

pub const GREAT_O_ADONAI_GLOSS: Gloss = Gloss::plain("O", "O Adonai", "“O Lord”—the second of Advent’s seven Great Antiphons.");

pub const GREAT_O_RADIX_GLOSS: Gloss = Gloss::plain("O", "O Radix Jesse", "“O Root of Jesse”—the third of Advent’s seven Great Antiphons.");

pub const GREAT_O_CLAVIS_GLOSS: Gloss =
    Gloss::plain("O", "O Clavis David", "“O Key of David”—the fourth of Advent’s seven Great Antiphons.");

pub const GREAT_O_ORIENS_GLOSS: Gloss = Gloss::plain("O", "O Oriens", "“O Day-spring”—the fifth of Advent’s seven Great Antiphons.");

pub const GREAT_O_REX_GLOSS: Gloss = Gloss::plain("O", "O Rex Gentium", "“O King of Nations”—the sixth of Advent’s seven Great Antiphons.");

pub const GREAT_O_EMMANUEL_GLOSS: Gloss = Gloss {
    term: "O",
    title: "O Emmanuel",
    note: "For seven evenings we pray, “Come.” From last to first, the initials of Christ’s Latin titles spell his answer.",
    acrostic: Some(&ERO_CRAS),
};

/// Returns the quiet gloss for a Great “O” Antiphon of Advent, keyed on its canonical corpus
/// `source_ref` (`seasonal/advent/magnificat-antiphon-december-17..23`), so ordinary antiphons
/// beginning with “O” (such as *O holy Mary* on 17 December) remain untouched.
pub fn great_antiphon_gloss(source_ref: &str) -> Option<&'static Gloss> {
    use liturgy::GreatAntiphon;
    Some(match GreatAntiphon::from_source_ref(source_ref)? {
        GreatAntiphon::Sapientia => &GREAT_O_SAPIENTIA_GLOSS,
        GreatAntiphon::Adonai => &GREAT_O_ADONAI_GLOSS,
        GreatAntiphon::RadixJesse => &GREAT_O_RADIX_GLOSS,
        GreatAntiphon::ClavisDavid => &GREAT_O_CLAVIS_GLOSS,
        GreatAntiphon::Oriens => &GREAT_O_ORIENS_GLOSS,
        GreatAntiphon::RexGentium => &GREAT_O_REX_GLOSS,
        GreatAntiphon::Emmanuel => &GREAT_O_EMMANUEL_GLOSS,
    })
}

pub const ADVENT_GLOSS: Gloss = Gloss::plain(
    "Advent",
    "Advent",
    "The season of the four Sundays before Christmas, a time of quiet preparation and expectation for the Nativity of our Lord.",
);

pub const CHRISTMASTIDE_GLOSS: Gloss = Gloss::plain(
    "Christmastide",
    "Christmastide",
    "The joyful season celebrating the Nativity of our Lord, from Christmas Day through the Vigil of the Epiphany.",
);

pub const EPIPHANYTIDE_GLOSS: Gloss = Gloss::plain(
    "Epiphanytide",
    "Epiphanytide",
    "The season following the Epiphany (January 6), manifesting Christ to the nations, until Septuagesima.",
);

pub const SEPTUAGESIMA_GLOSS: Gloss = Gloss::plain(
    "Septuagesima",
    "Septuagesima",
    "The pre-Lenten season of three Sundays preparing for Lent, beginning about seventy days before Easter.",
);

pub const LENT_GLOSS: Gloss = Gloss::plain(
    "Lent",
    "Lent",
    "The forty-day season of fasting, repentance, and prayer preparing for Easter, from Ash Wednesday to Easter Eve.",
);

pub const PASSIONTIDE_GLOSS: Gloss = Gloss::plain(
    "Passiontide",
    "Passiontide",
    "The final two weeks of Lent, from Passion Sunday through Holy Week, focused on Christ’s suffering and Cross.",
);

pub const EASTERTIDE_GLOSS: Gloss = Gloss::plain("Eastertide", "Eastertide", "The fifty days of Paschal joy from Easter Day to Pentecost.");

pub const FASTING_GLOSS: Gloss = Gloss::plain(
    "Fasting",
    "Day of Fasting",
    "A traditional fast day of the Church. Consult your parish priest for your personal fasting rule.",
);

pub const ABSTINENCE_GLOSS: Gloss = Gloss::plain(
    "Abstinence",
    "Day of Abstinence",
    "A day of abstaining from meat (and, in stricter seasons, other foods) according to the Church’s discipline.",
);

/// Returns the gloss for a Tabula Temporaria figure label, if any.
pub fn tabula_figure_gloss(label: &str) -> Option<&'static Gloss> {
    match label {
        "Golden Number" => Some(&GOLDEN_NUMBER_GLOSS),
        "Dominical Letter" => Some(&DOMINICAL_LETTER_GLOSS),
        _ => None,
    }
}

/// Returns the gloss for an Ordo Vespers note ("I Vespers of …" / "II Vespers of …").
pub fn vespers_note_gloss(note: &str) -> Option<&'static Gloss> {
    if note.starts_with("II Vespers") {
        Some(&SECOND_VESPERS_GLOSS)
    } else if note.starts_with("I Vespers") {
        Some(&FIRST_VESPERS_GLOSS)
    } else {
        None
    }
}

/// Returns a quiet gloss for a liturgical season label, as `season_label` names it, or for the
/// "First Vespers" / "Eve" an hour's header sets where the season stands (`crate::hour_heading`).
pub fn season_gloss(label: &str) -> Option<&'static Gloss> {
    match label.trim() {
        crate::FIRST_VESPERS => Some(&FIRST_VESPERS_GLOSS),
        crate::COMPLINE_EVE => Some(&COMPLINE_EVE_GLOSS),
        "Advent" => Some(&ADVENT_GLOSS),
        "Christmastide" => Some(&CHRISTMASTIDE_GLOSS),
        "Epiphanytide" => Some(&EPIPHANYTIDE_GLOSS),
        "Septuagesima" => Some(&SEPTUAGESIMA_GLOSS),
        "Lent" => Some(&LENT_GLOSS),
        "Passiontide" => Some(&PASSIONTIDE_GLOSS),
        "Eastertide" => Some(&EASTERTIDE_GLOSS),
        _ => None,
    }
}

/// Returns a quiet gloss for a plain day name without a feast page ("Feria", "Advent feria", "Vigil of …").
pub fn day_name_gloss(name: &str) -> Option<&'static Gloss> {
    // A name as the fronts set it keeps its short words with no-break spaces.
    let name = name.trim().replace('\u{a0}', " ");
    let name = name.as_str();
    if name == "Feria" || name.ends_with(" feria") {
        Some(&FERIA_GLOSS)
    } else if name.starts_with("Vigil of ") {
        Some(&VIGIL_GLOSS)
    } else {
        None
    }
}

/// Returns a quiet gloss for one of the four seasonal Marian antiphon Latin titles.
pub fn marian_antiphon_gloss(title: &str) -> Option<&'static Gloss> {
    match title.trim() {
        "Alma Redemptoris Mater" => Some(&MARIAN_ALMA_GLOSS),
        "Ave Regina Caelorum" | "Ave Regina Coelorum" => Some(&MARIAN_AVE_GLOSS),
        "Regina Caeli" | "Regina Coeli" => Some(&MARIAN_REGINA_GLOSS),
        "Salve Regina" => Some(&MARIAN_SALVE_GLOSS),
        _ => None,
    }
}

/// Returns a quiet gloss for Home's penitential badges ("Fasting", "Abstinence").
pub fn penitential_gloss(label: &str) -> Option<&'static Gloss> {
    match label.trim() {
        "Fasting" => Some(&FASTING_GLOSS),
        "Abstinence" => Some(&ABSTINENCE_GLOSS),
        _ => None,
    }
}

/// Returns a quiet gloss for a feast rank display name on the Feast page.
pub fn rank_gloss(label: &str) -> Option<&'static Gloss> {
    match label.trim() {
        "Double of the 1st Class" => Some(&RANK_1CL_GLOSS),
        "Double of the 2nd Class" => Some(&RANK_2CL_GLOSS),
        "Greater Double" => Some(&RANK_GD_GLOSS),
        "Double" => Some(&RANK_D_GLOSS),
        "Semi-double" => Some(&RANK_SD_GLOSS),
        "Privileged Feria" => Some(&RANK_F2_GLOSS),
        "Simple" => Some(&RANK_S_GLOSS),
        "Commemoration" => Some(&ORDO_COMMEMORATION_GLOSS),
        _ => None,
    }
}

/// Returns a quiet gloss for a non-collapsible text heading on the Feast page.
pub fn feast_text_gloss(label: &str) -> Option<&'static Gloss> {
    let label = label.trim();
    if label == "Collect" {
        Some(&COLLECT_GLOSS)
    } else if label.starts_with("Versicle") {
        Some(&VERSICLE_GLOSS)
    } else if label.ends_with("· Benedictus") {
        Some(&ORDO_BENEDICTUS_GLOSS)
    } else if label.ends_with("· Magnificat") {
        Some(&ORDO_MAGNIFICAT_GLOSS)
    } else if label.ends_with("· Antiphon") {
        // The antiphon of the feast's commemoration in another day's office (`office::feast`).
        Some(&ORDO_COMMEMORATION_GLOSS)
    } else if label.starts_with("At ") {
        // A canticle antiphon said at more than one hour ("At Lauds and II Vespers").
        Some(&CANTICLE_ANTIPHON_GLOSS)
    } else {
        None
    }
}

/// The ink style of a mark in the in-hour "How to read" key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadingKeyStyle {
    Rubric,
    Titulus,
    Unsaid,
    Psalm,
}

impl ReadingKeyStyle {
    pub fn name(self) -> &'static str {
        match self {
            ReadingKeyStyle::Rubric => "rubric",
            ReadingKeyStyle::Titulus => "titulus",
            ReadingKeyStyle::Unsaid => "unsaid",
            ReadingKeyStyle::Psalm => "psalm",
        }
    }
}

/// One row of the in-hour "How to read" disclosure, shared across every front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadingKeyItem {
    pub mark: &'static str,
    /// What a screen reader says for `mark`: its name where the mark is glyphs (℣. ℟., ✠), on
    /// every front.
    pub spoken: &'static str,
    pub style: ReadingKeyStyle,
    pub text: &'static str,
}

pub const READING_KEY_LABEL: &str = "How to read";
pub const READING_KEY_TITLE: &str = "Marks on this page";
pub const READING_KEY_FOOT_BEFORE: &str = "Posture cues (Sit., Stand., Bow.) are for choir and optional alone. More in ";
pub const READING_KEY_FOOT_LINK: &str = "About the Office";
pub const READING_KEY_FOOT_AFTER: &str = ".";

const VERSICLE_RESPONSE: ReadingKeyItem = ReadingKeyItem {
    mark: "℣.  ℟.",
    spoken: "Versicle and response",
    style: ReadingKeyStyle::Rubric,
    text: "Versicle and response. When praying privately, say both.",
};

pub const MATINS_LESSONS_KEY: &[ReadingKeyItem] = &[
    ReadingKeyItem {
        mark: "Lesson",
        spoken: "Lesson",
        style: ReadingKeyStyle::Titulus,
        text: "Read the lesson, then pray its responsory. A raised initial marks the start of the responsory.",
    },
    VERSICLE_RESPONSE,
    ReadingKeyItem {
        mark: "*",
        spoken: "Asterisk",
        style: ReadingKeyStyle::Rubric,
        text: "The asterisk marks where the response is taken up again. The repeated words are written out.",
    },
];

pub const READING_KEY_ITEMS: &[ReadingKeyItem] = &[
    ReadingKeyItem {
        mark: "Red words",
        spoken: "Red words",
        style: ReadingKeyStyle::Rubric,
        text: "Directions, not read aloud. Underlined words open a note when tapped.",
    },
    VERSICLE_RESPONSE,
    ReadingKeyItem {
        mark: "*  †",
        spoken: "Asterisk and dagger",
        style: ReadingKeyStyle::Rubric,
        text: "Pause briefly at * in each psalm verse, and take a breath at †.",
    },
    ReadingKeyItem { mark: "✠", spoken: "Cross", style: ReadingKeyStyle::Rubric, text: "Make the sign of the cross." },
    ReadingKeyItem {
        mark: "Ant.",
        spoken: "Antiphon",
        style: ReadingKeyStyle::Titulus,
        text: "Antiphon: a short verse framing a psalm or canticle. Tap it, a psalm’s number in parentheses or a heading like Chapter for a note.",
    },
    ReadingKeyItem {
        mark: "Gray type",
        spoken: "Gray type",
        style: ReadingKeyStyle::Unsaid,
        text: "Said silently, or opening words already spoken in the antiphon.",
    },
    ReadingKeyItem {
        mark: "62 (63)",
        spoken: "62 (63)",
        style: ReadingKeyStyle::Psalm,
        text: "Traditional Septuagint psalm number first; Hebrew number in parentheses.",
    },
];

/// A run of rubric text: plain instruction, or a glossed term.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlossRun<'a> {
    Text(&'a str),
    Term(&'a str, &'static Gloss),
}

/// Splits rubric instruction text at its glossed terms, matched as whole words. Text with no
/// term comes back as one run.
pub fn gloss_runs(text: &str) -> Vec<GlossRun<'_>> {
    let mut runs = Vec::new();
    let mut pos = 0;
    while let Some((i, gloss)) = next_term(text, pos) {
        if i > pos {
            runs.push(GlossRun::Text(&text[pos..i]));
        }
        let end = i + gloss.term.len();
        runs.push(GlossRun::Term(&text[i..end], gloss));
        pos = end;
    }
    if pos < text.len() || runs.is_empty() {
        runs.push(GlossRun::Text(&text[pos..]));
    }
    runs
}

/// The earliest whole-word term at or after `from`; at one position the longest term wins.
fn next_term(text: &str, from: usize) -> Option<(usize, &'static Gloss)> {
    // ASCII lowercasing keeps every byte where it was, so indices carry back to `text`.
    let lower = text.to_ascii_lowercase();
    let mut best: Option<(usize, &'static Gloss)> = None;
    for gloss in GLOSSES {
        let mut at = from;
        while let Some(found) = lower.get(at..).and_then(|rest| rest.find(gloss.term)) {
            let i = at + found;
            let end = i + gloss.term.len();
            let whole = !lower[..i].chars().next_back().is_some_and(word_char) && !lower[end..].chars().next().is_some_and(word_char);
            if whole {
                if best.is_none_or(|(j, _)| i < j) {
                    best = Some((i, gloss));
                }
                break;
            }
            at = i + 1;
        }
    }
    best
}

/// Letters of any script and both apostrophes belong to a word.
fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '’'
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen reader names every mark in words; no front reads a glyph aloud.
    #[test]
    fn every_reading_key_mark_is_named_in_words() {
        for item in READING_KEY_ITEMS {
            assert!(!item.spoken.is_empty(), "{}", item.mark);
            assert!(!item.spoken.contains(['℣', '℟', '✠', '*', '†']), "{} is said {}", item.mark, item.spoken);
        }
    }

    fn terms(text: &str) -> Vec<&str> {
        gloss_runs(text)
            .into_iter()
            .filter_map(|r| match r {
                GlossRun::Term(t, _) => Some(t),
                GlossRun::Text(_) => None,
            })
            .collect()
    }

    fn joined(text: &str) -> String {
        gloss_runs(text)
            .into_iter()
            .map(|r| match r {
                GlossRun::Text(t) | GlossRun::Term(t, _) => t,
            })
            .collect()
    }

    #[test]
    fn secret_prayer_rubrics_gloss_their_term() {
        for rubric in [
            "The Our Father and Hail Mary are said secretly.",
            "Before the Office are said secretly Our Father and Hail Mary.",
            "Then secretly, Our Father, Hail Mary, and I believe.",
            "Secretly, the Our Father.",
        ] {
            assert_eq!(terms(rubric).len(), 1, "{rubric}");
            assert_eq!(joined(rubric), rubric);
        }
        assert_eq!(terms("Then secretly, Our Father")[0], "secretly");
        assert_eq!(terms("Secretly, the Our Father.")[0], "Secretly");
    }

    /// Nothing of a prayer said entirely in secret is voiced, so it takes its own note rather
    /// than the incipit's.
    #[test]
    fn entirely_in_secret_is_one_term_with_its_own_note() {
        let runs = gloss_runs("Our Father entirely in secret. Then confession is made:");
        let [GlossRun::Text("Our Father "), GlossRun::Term("entirely in secret", gloss), GlossRun::Text(". Then confession is made:")] =
            runs[..]
        else {
            panic!("{runs:?}");
        };
        assert_eq!(gloss.title, "Entirely in secret");
        assert!(!gloss.note.contains("aloud"));
    }

    #[test]
    fn prime_and_vespers_rubrics_gloss_liturgical_terms() {
        let prime = "Then the Martyrology is read in Choir, and this may laudably be done also in the private recitation of the Office out of Choir.";
        assert_eq!(terms(prime), ["Martyrology", "in Choir", "out of Choir"]);
        assert_eq!(joined(prime), prime);

        let dead = "After Let us bless the Lord, Vespers of the Dead are begun immediately under the rite of a Double, with the Antiphon I will walk.";
        assert_eq!(terms(dead), ["under the rite of a Double"]);
        assert_eq!(joined(dead), dead);
    }

    #[test]
    fn the_hours_section_labels_take_their_heading_gloss() {
        // The labels as data/office writes them, so a renamed section is caught here.
        for (file, label) in [
            ("lauds.txt", "Chapter"),
            ("prime.txt", "Preces"),
            ("compline.txt", "Preces"),
            ("prime.txt", "Collect"),
            ("compline.txt", "Collect"),
            ("lauds.txt", "Suffrage of All Saints"),
            ("vespers.txt", "Suffrage of All Saints"),
            ("lauds.txt", "Commemoration of the Cross"),
            ("vespers.txt", "Commemoration of the Cross"),
            ("lauds.txt", "The Short Responsory"),
            ("lauds.txt", "The Gospel Canticle"),
            ("lauds.txt", "The Versicle"),
            ("lauds.txt", "Opening Versicles"),
            ("lauds.txt", "Final Antiphon of the Blessed Virgin Mary"),
            ("vespers.txt", "Final Antiphon of the Blessed Virgin Mary"),
            ("compline.txt", "Final Antiphon of the Blessed Virgin Mary"),
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/office").join(file);
            let text = std::fs::read_to_string(&path).unwrap();
            // A chapter's heading comes from its element, not a section label.
            if label != "Chapter" {
                assert!(text.lines().any(|l| l.trim() == format!("Label = {label}")), "{file} has no {label}");
            }
            assert!(heading_gloss(label).is_some(), "{label}");
        }
        // Matins also labels its summer lesson "Short Lesson", so Compline's gloss attaches only
        // through chapter_heading_gloss(), not the general heading_gloss() lookup.
        assert!(heading_gloss("Short Lesson").is_none());
        assert_eq!(chapter_heading_gloss("Short Lesson").title, SHORT_LESSON_GLOSS.title);
        assert_eq!(chapter_heading_gloss("Chapter").title, CHAPTER_GLOSS.title);
    }

    #[test]
    fn screen_gloss_lookups_cover_expected_terms() {
        assert_eq!(vespers_note_gloss("I Vespers of All Saints").map(|g| g.title), Some("First Vespers"));
        assert_eq!(vespers_note_gloss("II Vespers of preceding").map(|g| g.title), Some("Second Vespers"));
        assert!(vespers_note_gloss("").is_none());

        assert_eq!(season_gloss("First Vespers").map(|g| g.title), Some("First Vespers"));
        assert_eq!(season_gloss("Eve").map(|g| g.title), Some("Eve"));
        assert_eq!(season_gloss("Septuagesima").map(|g| g.title), Some("Septuagesima"));
        assert_eq!(season_gloss("Passiontide").map(|g| g.title), Some("Passiontide"));
        assert_eq!(season_gloss("Advent").map(|g| g.title), Some("Advent"));
        assert!(season_gloss("Unknown").is_none());
        // The glosses key on every named season label the headers actually show.
        for season in ["advent", "christmas", "epiphany", "septuagesima", "lent", "passiontide", "easter"] {
            assert!(season_gloss(&crate::season_label(season)).is_some(), "{season}");
        }

        assert_eq!(day_name_gloss("Feria").map(|g| g.title), Some("Feria"));
        assert_eq!(day_name_gloss("Advent feria").map(|g| g.title), Some("Feria"));
        assert_eq!(day_name_gloss("Vigil of Pentecost").map(|g| g.title), Some("Vigil"));
        assert!(day_name_gloss("St Mark, Evangelist").is_none());

        assert_eq!(marian_antiphon_gloss("Alma Redemptoris Mater").map(|g| g.title), Some("Alma Redemptoris Mater"));
        assert_eq!(marian_antiphon_gloss("Ave Regina Caelorum").map(|g| g.title), Some("Ave Regina Caelorum"));
        assert_eq!(marian_antiphon_gloss("Regina Caeli").map(|g| g.title), Some("Regina Caeli"));
        assert_eq!(marian_antiphon_gloss("Salve Regina").map(|g| g.title), Some("Salve Regina"));
        assert!(marian_antiphon_gloss("Te Deum").is_none());

        assert_eq!(penitential_gloss("Fasting").map(|g| g.title), Some("Day of Fasting"));
        assert_eq!(penitential_gloss("Abstinence").map(|g| g.title), Some("Day of Abstinence"));
        assert!(penitential_gloss("Other").is_none());
        // Keyed on the badges the calendar actually writes.
        for label in (calendar::model::Penitential { fast: true, abstinence: true }).labels() {
            assert!(penitential_gloss(label).is_some(), "{label}");
        }

        for rank in calendar::Rank::ALL {
            assert!(rank_gloss(rank.display_name()).is_some(), "missing rank gloss for {rank:?}");
        }

        assert_eq!(feast_text_gloss("Collect").map(|g| g.title), Some("Collect"));
        assert_eq!(feast_text_gloss("At Lauds · Benedictus").map(|g| g.title), Some("Benedictus antiphon"));
        assert_eq!(feast_text_gloss("At II Vespers · Magnificat").map(|g| g.title), Some("Magnificat antiphon"));
        assert_eq!(feast_text_gloss("At I Vespers · Antiphon").map(|g| g.title), Some(ORDO_COMMEMORATION_GLOSS.title));
        assert_eq!(feast_text_gloss("Versicle at Lauds").map(|g| g.title), Some("Versicle"));
        // A canticle antiphon said at several hours is an antiphon, not a note on Vespers.
        assert_eq!(feast_text_gloss("At Lauds and II Vespers").map(|g| g.title), Some("Gospel canticle antiphon"));
        assert_eq!(feast_text_gloss("At I Vespers, Lauds and II Vespers").map(|g| g.title), Some("Gospel canticle antiphon"));
    }

    #[test]
    fn only_whole_words_are_glossed() {
        assert!(terms("The secretlyness of it.").is_empty());
        assert!(terms("désecretly").is_empty());
        assert!(terms("secretly’s").is_empty());
        assert_eq!(terms("«secretly»"), ["secretly"]);
        assert!(terms("Then the Officiant makes Confession:").is_empty());
        assert_eq!(gloss_runs(""), [GlossRun::Text("")]);
    }

    #[test]
    fn great_o_antiphons_match_advent_corpus_and_spell_ero_cras() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/texts/seasonal/advent.txt");
        let advent = std::fs::read_to_string(&path).unwrap();
        let expected = [
            (17, "O Sapientia", "O Wisdom,"),
            (18, "O Adonai", "O Adonai,"),
            (19, "O Radix Jesse", "O Root of Jesse,"),
            (20, "O Clavis David", "O Key of David,"),
            (21, "O Oriens", "O Day-spring,"),
            (22, "O Rex Gentium", "O King of Nations,"),
            (23, "O Emmanuel", "O Emmanuel,"),
        ];
        for (day, latin, english) in expected {
            let section = format!("[magnificat-antiphon-december-{day}]");
            let (_, after) = advent.split_once(&section).unwrap_or_else(|| panic!("missing {section}"));
            let section_lines: Vec<&str> = after.lines().skip(1).take_while(|l| !l.trim_start().starts_with('[')).collect();
            let source_line = section_lines.iter().find(|l| l.trim_start().starts_with("# SOURCE:")).expect("source comment");
            assert!(source_line.to_lowercase().contains(&latin.to_lowercase()), "{section}: {source_line}");
            let body = section_lines.iter().find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).expect("antiphon body");
            assert!(body.starts_with(english), "{section}: {body}");

            let key = format!("seasonal/advent/magnificat-antiphon-december-{day}");
            let g = great_antiphon_gloss(&key).expect("great antiphon gloss");
            assert_eq!(g.term, "O");
            assert_eq!(g.title, latin);
            if day == 23 {
                let acrostic = g.acrostic.expect("O Emmanuel reveals ERO CRAS");
                let initials: String = acrostic.titles.iter().map(|t| t.chars().next().unwrap()).collect();
                assert_eq!(initials, "EROCRAS");
                assert_eq!(acrostic.phrase.replace(' ', "").to_uppercase(), initials);
                let reverse_titles: Vec<&str> = expected.iter().rev().map(|(_, l, _)| l.strip_prefix("O ").unwrap()).collect();
                assert_eq!(acrostic.titles, reverse_titles.as_slice());
                assert!(acrostic.spoken.contains("E, R, O. C, R, A, S"));
                assert!(acrostic.spoken.contains(acrostic.phrase));
                assert!(acrostic.spoken.contains(acrostic.translation));
            } else {
                assert!(g.acrostic.is_none(), "only O Emmanuel carries the acrostic");
            }
        }
        // Ordinary O-opening antiphons and other Advent slots are untouched.
        assert!(great_antiphon_gloss("proper/expectation-bvm/magnificat-antiphon-first").is_none());
        assert!(great_antiphon_gloss("seasonal/advent/benedictus-antiphon-december-21").is_none());
        assert!(great_antiphon_gloss("").is_none());
    }
}
