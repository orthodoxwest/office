//! The document model: a composed hour of sections and elements, with speaker roles and rubric
//! spans. Every composer produces it and every renderer consumes it. Empty text fields represent
//! absence; the dump serializes them as null.

use calendar::{Color, Date, Decision, Rank, Season};

/// The kind of a liturgical element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ElementType {
    Rubric,
    Versicle,
    Prayer,
    Psalm,
    Canticle,
    Antiphon,
    Hymn,
    Chapter,
    Collect,
    Response,
    Blessing,
    Heading,
    Doxology,
    PsalmDoxology,
    Preces,
    /// Non-scriptural prose, such as the daily Martyrology.
    Reading,
    /// The seasonal Alleluia after the opening versicle; never an antiphon.
    OpeningAcclamation,
    /// The Responsory Breve after a chapter.
    ShortResponsory,
    /// A short exchange with named speakers, such as the Kyrie.
    Dialogue,
    /// The office's corporate form of the Lord's Prayer.
    CorporateLordPrayer,
    /// Matins' invitatory: Psalm 95 with its antiphon woven through it, whole
    /// and half. Lines beginning [`INVITATORY_ANTIPHON`] are the antiphon's
    /// repeats; the rest are the psalm's strophes and its doxology.
    Invitatory,
    /// A Matins lesson. Its `label` is the heading ("Lesson I") and its
    /// `incipit` the reference ("Job 7:16-21").
    Lesson,
    /// A Matins responsory after a lesson, written out as it is said: the ℟
    /// with its repetend after `*`, each ℣ followed by the ℟'s repeated words.
    Responsory,
}

/// How an [`ElementType::Invitatory`] marks a line of its antiphon.
pub const INVITATORY_ANTIPHON: &str = "Ant. ";

impl ElementType {
    pub fn as_str(self) -> &'static str {
        match self {
            ElementType::Rubric => "rubric",
            ElementType::Versicle => "versicle",
            ElementType::Prayer => "prayer",
            ElementType::Psalm => "psalm",
            ElementType::Canticle => "canticle",
            ElementType::Antiphon => "antiphon",
            ElementType::Hymn => "hymn",
            ElementType::Chapter => "chapter",
            ElementType::Collect => "collect",
            ElementType::Response => "response",
            ElementType::Blessing => "blessing",
            ElementType::Heading => "heading",
            ElementType::Doxology => "doxology",
            ElementType::PsalmDoxology => "psalm-doxology",
            ElementType::Preces => "preces",
            ElementType::Reading => "reading",
            ElementType::OpeningAcclamation => "opening-acclamation",
            ElementType::ShortResponsory => "short-responsory",
            ElementType::Dialogue => "dialogue",
            ElementType::CorporateLordPrayer => "corporate-lord-prayer",
            ElementType::Invitatory => "invitatory",
            ElementType::Lesson => "lesson",
            ElementType::Responsory => "responsory",
        }
    }

    pub fn is_psalmody(self) -> bool {
        matches!(self, ElementType::Psalm | ElementType::Canticle)
    }
}

/// A participant in a structured corporate prayer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoiceRole {
    Officiant,
    Response,
    Priest,
    All,
}

impl VoiceRole {
    pub fn as_str(self) -> &'static str {
        match self {
            VoiceRole::Officiant => "officiant",
            VoiceRole::Response => "response",
            VoiceRole::Priest => "priest",
            VoiceRole::All => "all",
        }
    }

    /// The speaker's name for readers unfamiliar with liturgical sigils.
    pub fn label(self) -> &'static str {
        match self {
            VoiceRole::Officiant => "Leader",
            VoiceRole::Response => "People",
            VoiceRole::Priest => "Priest",
            VoiceRole::All => "All",
        }
    }
}

/// A stretch of prayer text with spoken or silent delivery and, for shared
/// prayers, a speaker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceSpan {
    pub text: String,
    pub spoken: bool,
    pub role: Option<VoiceRole>,
}

impl VoiceSpan {
    pub fn new(text: impl Into<String>, spoken: bool, role: Option<VoiceRole>) -> VoiceSpan {
        VoiceSpan { text: text.into(), spoken, role }
    }
}

/// The corporate Lord's Prayer divided between its voices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LordPrayerParts {
    /// The officiant's words before his versicle or the people's answer.
    pub officiant: Vec<VoiceSpan>,
    /// After a secret stretch, the words he says aloud as a ℣.
    pub versicle: Option<String>,
    /// The people's ℟.
    pub response: String,
}

impl LordPrayerParts {
    /// The prayer as a voiced block: the officiant's prose, then its `V. `
    /// and `R. ` lines.
    pub fn voiced(&self) -> Vec<VoiceSpan> {
        let mut spans: Vec<VoiceSpan> = self.officiant.iter().map(|s| VoiceSpan::new(s.text.as_str(), s.spoken, None)).collect();
        let lines = self.versicle.iter().map(|v| format!("V. {}", v.trim())).chain([format!("R. {}", self.response.trim())]);
        for line in lines {
            if spans.last().is_some_and(|s| !s.text.ends_with('\n')) {
                spans.push(VoiceSpan::new("\n", true, None));
            }
            spans.push(VoiceSpan::new(line, true, None));
        }
        spans
    }
}

/// A run of a rubric; `prayed` marks words quoted for recitation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RubricSpan {
    pub text: String,
    pub prayed: bool,
}

/// A congregational posture, as the parish booklets cue it in red.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Posture {
    Sit,
    Stand,
    Bow,
    StandUpright,
    Kneel,
}

impl Posture {
    pub fn as_str(self) -> &'static str {
        match self {
            Posture::Sit => "sit",
            Posture::Stand => "stand",
            Posture::Bow => "bow",
            Posture::StandUpright => "stand-upright",
            Posture::Kneel => "kneel",
        }
    }

    /// The printed cue.
    pub fn cue(self) -> &'static str {
        match self {
            Posture::Sit => "Sit.",
            Posture::Stand => "Stand.",
            Posture::Bow => "Bow.",
            Posture::StandUpright => "Stand upright.",
            Posture::Kneel => "Kneel.",
        }
    }
}

/// Where a posture cue falls, counted in the verses `corpus::parse_psalm`
/// yields for a psalm or canticle, or in the lines of a doxology,
/// dialogue or versicle and response.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PostureAnchor {
    /// After the verse's " * " mediant, or at its end when it has none.
    AfterMediant(usize),
    /// Before the verse begins.
    BeforeVerse(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PostureCue {
    pub posture: Posture,
    pub at: PostureAnchor,
}

impl PostureCue {
    pub fn new(posture: Posture, at: PostureAnchor) -> PostureCue {
        PostureCue { posture, at }
    }
}

/// The cues at one anchor, in order.
pub fn posture_cues_at(cues: &[PostureCue], at: PostureAnchor) -> impl Iterator<Item = &'static str> + '_ {
    cues.iter().filter(move |c| c.at == at).map(|c| c.posture.cue())
}

/// One element of a composed hour, with presentation and source metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfficeElement {
    pub leader_slot: String,
    pub kind: ElementType,
    pub text: String,
    pub label: String,
    /// A psalm or canticle's Latin incipit, or a lesson's reference, set beside the label.
    pub incipit: String,
    pub rubric: String,
    pub voice: Vec<VoiceSpan>,
    pub rubric_spans: Vec<RubricSpan>,
    /// Congregational posture cues within a psalm, canticle or psalm doxology.
    pub postures: Vec<PostureCue>,
    pub slot_ref: String,
    pub source_ref: String,
    pub source_refs: Vec<String>,
    pub commemoration_owner_id: String,
    pub is_commemoration: bool,
    pub announce: bool,
    /// The opening words of a psalm or canticle that the antiphon before it
    /// has just said, and so are not repeated.
    pub unrepeated: Option<Unrepeated>,
    /// The chant score that sets this element's sung words: a hymn's first
    /// stanza or every stanza, or a Marian antiphon's antiphon. Renderers offer
    /// it in place of those words when the reader sings; the text stays beside it.
    pub score: Option<ChantScore>,
}

/// A chant score attached to an element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChantScore {
    /// The score's GABC.
    pub gabc: std::sync::Arc<str>,
    /// What of the element it sets.
    pub sets: ScoreSpan,
}

impl ChantScore {
    /// The words a score sets, as a screen reader should hear them: on one line, the pointing
    /// asterisk left out wherever it falls (mid-line or ending one).
    pub fn spoken(words: &str) -> String {
        words.split_whitespace().filter(|w| *w != "*").collect::<Vec<_>>().join(" ")
    }

    /// The mode the score's `mode:` header names, as a roman figure ("I", "VIII"). None when it
    /// names none, or none a reader would recognize.
    pub fn mode_figure(&self) -> Option<&'static str> {
        let header = self.gabc.split_once("%%").map_or("", |(h, _)| h);
        let value = header.lines().find_map(|l| l.trim().strip_prefix("mode:"))?.trim().trim_end_matches(';').trim();
        const ROMAN: [&str; 8] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII"];
        match value.parse::<usize>() {
            Ok(n @ 1..=8) => Some(ROMAN[n - 1]),
            _ => ROMAN.iter().find(|r| r.eq_ignore_ascii_case(value)).copied(),
        }
    }

    /// `part` of this score (itself, or one of its [`stanza_parts`](Self::stanza_parts)) as the
    /// opening score is engraved: its mode's figure written over the initial, as the chant books
    /// head a piece, the engine's `annotation` header in capitals (the engine would print the
    /// mode in small roman figures). Every front engraves it with the annotation shown.
    pub fn with_mode_figure(&self, part: &str) -> String {
        match (self.mode_figure(), part.split_once("%%")) {
            (Some(figure), Some((header, body))) if !header.lines().any(|l| l.trim().starts_with("annotation:")) => {
                let header = header.trim_end();
                let sep = if header.is_empty() { "" } else { "\n" };
                format!("{header}{sep}annotation: {figure};\n%%{body}")
            }
            _ => part.to_string(),
        }
    }

    /// A whole hymn's score parted stanza by stanza at its double bars `(::)`, each part with the
    /// header and the opening clef; a part that is only an Amen stays with the one before it. A
    /// score of one stanza or an antiphon is one part.
    pub fn stanza_parts(&self) -> Vec<String> {
        let gabc: &str = &self.gabc;
        let Some((header, body)) = gabc.split_once("%%") else { return vec![gabc.to_string()] };
        if self.sets != ScoreSpan::WholeHymn {
            return vec![gabc.to_string()];
        }
        let body = body.trim();
        let clef = body.split_whitespace().next().filter(|c| c.starts_with("(c") || c.starts_with("(f")).unwrap_or("");
        let mut parts: Vec<String> = Vec::new();
        for chunk in body.split_inclusive("(::)").map(str::trim).filter(|c| !c.is_empty()) {
            let words = chunk.trim_start_matches(clef).trim_start().to_lowercase();
            let amen = words.starts_with("a(") && words.contains("men") && chunk.len() < 40;
            match parts.last_mut() {
                Some(last) if amen => {
                    last.push(' ');
                    last.push_str(chunk);
                }
                _ => parts.push(chunk.to_string()),
            }
        }
        parts
            .into_iter()
            .map(|p| if p.starts_with(clef) { format!("{header}%%\n{p}") } else { format!("{header}%%\n{clef} {p}") })
            .collect()
    }
}

/// The words a score sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreSpan {
    /// A hymn's first stanza, the rest sung to its tune from the text.
    FirstStanza,
    /// Every stanza of a hymn, its Amen too.
    WholeHymn,
    /// A Marian antiphon's antiphon, up to its ℣.
    Antiphon,
}

/// Words that open a psalm or canticle exactly as its antiphon does: once the
/// antiphon has said them, the psalm continues where the antiphon's words end
/// (General Rubrics XXIV.8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unrepeated {
    /// How many words of the first verse are not said.
    pub words: usize,
    /// Those words as the antiphon has them, when the antiphon said more than
    /// them; empty when they are all it said.
    pub named: String,
}

impl OfficeElement {
    /// A psalm's label as its word, its Septuagint number and its Hebrew number
    /// ("Psalm ", "66", "(67)"), which renderers set apart: in a small-caps label a
    /// small-cap "1" reads as the section numeral "i", and the Hebrew number in
    /// parentheses is muted beside the number that leads. The Hebrew part is empty
    /// where the two numberings agree; a renderer joins a present one with a
    /// no-break space. An invitatory's label is its psalm's. `None` for any other label.
    pub fn psalm_label_parts(&self) -> Option<(&str, &str, &str)> {
        if !matches!(self.kind, ElementType::Psalm | ElementType::Invitatory) {
            return None;
        }
        let numbers = self.label.strip_prefix("Psalm ")?;
        if !numbers.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let word = &self.label[..self.label.len() - numbers.len()];
        Some(match numbers.split_once("\u{a0}(") {
            Some((greek, _)) => (word, greek, &numbers[greek.len() + '\u{a0}'.len_utf8()..]),
            None => (word, numbers, ""),
        })
    }

    pub fn new(kind: ElementType, text: impl Into<String>) -> OfficeElement {
        OfficeElement {
            leader_slot: String::new(),
            kind,
            text: text.into(),
            label: String::new(),
            incipit: String::new(),
            rubric: String::new(),
            voice: Vec::new(),
            rubric_spans: Vec::new(),
            postures: Vec::new(),
            slot_ref: String::new(),
            source_ref: String::new(),
            source_refs: Vec::new(),
            commemoration_owner_id: String::new(),
            is_commemoration: false,
            announce: false,
            unrepeated: None,
            score: None,
        }
    }

    /// What a renderer prints: an announced antiphon's opening words, or the
    /// whole text.
    pub fn display_text(&self) -> String {
        if self.kind == ElementType::Antiphon && self.announce {
            return antiphon_announcement(&self.text);
        }
        self.text.clone()
    }

    /// The rubric before a psalm or canticle whose opening words are not
    /// repeated, worded after the Diurnal. "These words", not its "This",
    /// since the antiphon itself is repeated after the psalm.
    pub fn unrepeated_rubric(&self) -> Vec<RubricSpan> {
        let Some(u) = &self.unrepeated else { return Vec::new() };
        let item = if self.kind == ElementType::Canticle { "Canticle" } else { "Psalm" };
        if u.named.is_empty() {
            return vec![RubricSpan { text: format!("These words are not repeated in the {item}."), prayed: false }];
        }
        vec![
            RubricSpan { text: "The words ".to_string(), prayed: false },
            RubricSpan { text: u.named.clone(), prayed: true },
            RubricSpan { text: format!(" are not repeated in the {item}."), prayed: false },
        ]
    }

    /// The speaker turns, when every span is spoken by a named role and the
    /// spans reassemble the text exactly.
    pub fn speaker_turns(&self) -> Option<&[VoiceSpan]> {
        let mut text = String::new();
        for span in &self.voice {
            if !span.spoken || span.role.is_none() {
                return None;
            }
            text.push_str(&span.text);
        }
        (text == self.text).then_some(&self.voice[..])
    }

    /// The corporate Lord's Prayer's officiant, versicle and response; `None`
    /// unless the spans give both officiant and response, when renderers fall
    /// back to a plain prayer.
    pub fn lord_prayer_parts(&self) -> Option<LordPrayerParts> {
        let mut officiant: Vec<VoiceSpan> = Vec::new();
        let mut response = String::new();
        for span in &self.voice {
            match span.role {
                Some(VoiceRole::Officiant) => officiant.push(span.clone()),
                Some(VoiceRole::Response) => response.push_str(&span.text),
                Some(VoiceRole::Priest | VoiceRole::All) | None => {}
            }
        }
        if officiant.is_empty() || response.is_empty() {
            return None;
        }
        // Said aloud after a secret stretch, his last words are a versicle,
        // closed with a period as the Diurnal prints it (pp. 10, 86, 151).
        let versicle = match officiant.as_slice() {
            [.., before, last] if !before.spoken && last.spoken => {
                officiant.pop().map(|s| format!("{}.", s.text.trim_end().trim_end_matches([',', ';', ':', '.'])))
            }
            _ => None,
        };
        Some(LordPrayerParts { officiant, versicle, response })
    }
}

/// The seven Great O Antiphons of Advent, in order from December 17 to 23.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GreatAntiphon {
    Sapientia,
    Adonai,
    RadixJesse,
    ClavisDavid,
    Oriens,
    RexGentium,
    Emmanuel,
}

impl GreatAntiphon {
    /// Identify the antiphon by its canonical corpus key, including in commemorations.
    pub fn from_source_ref(source_ref: &str) -> Option<Self> {
        match source_ref.strip_prefix("seasonal/advent/magnificat-antiphon-december-")? {
            "17" => Some(Self::Sapientia),
            "18" => Some(Self::Adonai),
            "19" => Some(Self::RadixJesse),
            "20" => Some(Self::ClavisDavid),
            "21" => Some(Self::Oriens),
            "22" => Some(Self::RexGentium),
            "23" => Some(Self::Emmanuel),
            _ => None,
        }
    }
}

/// The words said when an antiphon is only announced before a psalm: those
/// before the first mediant mark (`*`, `†`, `‡`), closed with a period. Text
/// with no such mark is returned whole.
pub fn antiphon_announcement(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    if let Some(i) = text.find(['*', '†', '‡'])
        && i > 0
    {
        let incipit = text[..i].trim().trim_end_matches([',', ';', ':']);
        // Only terminal ASCII punctuation is recognized; a closing ’ counts as unpunctuated.
        if incipit.as_bytes().last().is_some_and(|b| b".?!".contains(b)) {
            return incipit.to_string();
        }
        return format!("{incipit}.");
    }
    text.to_string()
}

/// Splits `s` after its first `n` words, each word keeping its trailing
/// punctuation: the head, the rest, and how many words the head holds (fewer
/// than `n` when `s` runs out). A mark with no letter or digit, such as a
/// mediant, is not a word.
pub fn split_words(s: &str, n: usize) -> (&str, &str, usize) {
    let mut taken = 0;
    let mut end = 0;
    let mut rest = s;
    while taken < n {
        let ws = rest.len() - rest.trim_start().len();
        let token = rest[ws..].split(char::is_whitespace).next().unwrap_or("");
        if token.is_empty() {
            break;
        }
        if token.chars().any(char::is_alphanumeric) {
            taken += 1;
        }
        end += ws + token.len();
        rest = &s[end..];
    }
    (&s[..end], &s[end..], taken)
}

/// A group of elements; `collapsible` renders as a closed disclosure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfficeSection {
    pub label: String,
    pub collapsible: bool,
    /// A bare section inside an hour that is not: Vespers of the Dead said straight after
    /// Vespers of the day on the eve of All Souls (Diurnal pp. 641–642). Its initials take
    /// the muted ink, as a bare hour's do; the page's frame and headpiece stay the day's.
    pub bare: bool,
    pub elements: Vec<OfficeElement>,
}

/// The seven hours, in canonical order: the hours the fronts publish.
pub const HOUR_NAMES: [&str; 7] = ["lauds", "prime", "terce", "sext", "none", "vespers", "compline"];

/// The hours the engine composes, in canonical order: the published
/// [`HOUR_NAMES`] and Matins, which the CLI and the web's unlisted
/// `/preview/matins` offer until the fronts publish it.
pub const COMPOSABLE_HOURS: [&str; 8] = ["matins", "lauds", "prime", "terce", "sext", "none", "vespers", "compline"];

/// How the office is prayed: privately or led by clergy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrayerForm {
    Private,
    Deacon,
    Priest,
}

impl PrayerForm {
    pub const ALL: [PrayerForm; 3] = [PrayerForm::Private, PrayerForm::Deacon, PrayerForm::Priest];

    /// The forms' values, in [`PrayerForm::ALL`]'s order.
    pub const NAMES: [&'static str; 3] = [PrayerForm::Private.as_str(), PrayerForm::Deacon.as_str(), PrayerForm::Priest.as_str()];

    pub const fn as_str(self) -> &'static str {
        match self {
            PrayerForm::Private => "private",
            PrayerForm::Deacon => "deacon",
            PrayerForm::Priest => "priest",
        }
    }

    /// An empty value selects private prayer.
    pub fn parse(value: &str) -> Result<PrayerForm, String> {
        if value.is_empty() {
            return Ok(PrayerForm::Private);
        }
        PrayerForm::ALL
            .into_iter()
            .find(|f| f.as_str() == value)
            .ok_or_else(|| format!("invalid prayer form {}: choose private, deacon, or priest", data_format::quote(value)))
    }

    pub const fn label(self) -> &'static str {
        match self {
            PrayerForm::Private => "Private",
            PrayerForm::Deacon => "Deacon",
            PrayerForm::Priest => "Priest",
        }
    }

    /// The hour's chooser offers the form in these words.
    pub fn phrase(self) -> &'static str {
        match self {
            PrayerForm::Private => "Praying privately",
            PrayerForm::Deacon => "With others, led by a deacon",
            PrayerForm::Priest => "With others, led by a priest",
        }
    }
}

/// A composed hour ready for rendering.
#[derive(Clone, Debug)]
pub struct OfficeHour {
    pub form: PrayerForm,
    pub date: Date,
    pub hour: String,
    pub title: String,
    pub season: Option<Season>,
    pub feast: String,
    /// The rank of the celebration the hour belongs to (a following feast's
    /// at its I Vespers), or none on a feria.
    pub rank: Option<Rank>,
    pub color: Option<Color>,
    /// Paschaltide at this hour: Eastertide, and the Octave of Pentecost through None of its
    /// Saturday, while Regina caeli and the paschal alleluias are sung. The gilding keeps its
    /// warm paschal leaf exactly as long (`presentation::gilding_class`).
    pub paschaltide: bool,
    /// An hour stripped of its furniture: the Triduum's form (Maundy Thursday's Lauds through
    /// Holy Saturday's None), and the Office of the Dead. No opening, hymn, chapter or Gloria
    /// Patri, so the page takes off its leaf too: no gilt initials, no sun or moon in the
    /// headpiece, no festal frame (`presentation::rank_class`).
    pub bare: bool,
    pub sections: Vec<OfficeSection>,
    pub decisions: Vec<Decision>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_score_names_its_mode_in_roman_numerals() {
        let score = |header: &str| ChantScore { gabc: format!("name: t;\n{header}%%\n(c4) A(g) (::)").into(), sets: ScoreSpan::Antiphon };
        assert_eq!(score("mode: 1;\n").mode_figure(), Some("I"));
        assert_eq!(score("mode: 8;\n").mode_figure(), Some("VIII"));
        assert_eq!(score("mode: vi;\n").mode_figure(), Some("VI"));
        assert_eq!(score("mode: 9;\n").mode_figure(), None);
        assert_eq!(score("").mode_figure(), None);
        // The opening score carries it as the engine's annotation, over the initial.
        let s = score("mode: 8;\n");
        assert_eq!(s.with_mode_figure(&s.gabc), "name: t;\nmode: 8;\nannotation: VIII;\n%%\n(c4) A(g) (::)");
        // A score without a mode, or one that writes its own annotation, stands as written.
        let none = score("");
        assert_eq!(none.with_mode_figure(&none.gabc), &*none.gabc);
        let own = score("mode: 1;\nannotation: Hymn;\n");
        assert_eq!(own.with_mode_figure(&own.gabc), &*own.gabc);
    }

    #[test]
    fn a_psalm_label_parts_its_word_from_its_numbers() {
        let label = |kind, l: &str| {
            let mut e = OfficeElement::new(kind, "");
            e.label = l.into();
            e.psalm_label_parts().map(|(w, g, h)| [w.to_string(), g.to_string(), h.to_string()])
        };
        let parts = |w: &str, g: &str, h: &str| Some([w.to_string(), g.to_string(), h.to_string()]);
        assert_eq!(label(ElementType::Psalm, "Psalm 66\u{a0}(67)"), parts("Psalm ", "66", "(67)"));
        assert_eq!(label(ElementType::Psalm, "Psalm 118\u{a0}i\u{a0}(119\u{a0}i)"), parts("Psalm ", "118\u{a0}i", "(119\u{a0}i)"));
        assert_eq!(label(ElementType::Psalm, "Psalm 1"), parts("Psalm ", "1", ""));
        assert_eq!(label(ElementType::Canticle, "Magnificat"), None);
        assert_eq!(label(ElementType::Psalm, "Psalm"), None);
    }

    #[test]
    fn announcements() {
        for (text, want) in [
            ("O Lord, * make haste.", "O Lord."),
            ("Who is this? * Alleluia.", "Who is this?"),
            ("Alleluia, alleluia, alleluia.", "Alleluia, alleluia, alleluia."),
            ("* leading mark", "* leading mark"),
            ("Thy servant’ † more", "Thy servant’."),
            ("", ""),
        ] {
            assert_eq!(antiphon_announcement(text), want, "{text}");
        }
    }
}
