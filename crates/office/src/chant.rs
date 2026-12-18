//! Chant scores for sung texts: GABC files under `data/texts/chant/`, in a directory named by the
//! corpus key of the text they set and a file named by the tune
//! (`chant/ordinary/vespers/hymn-saturday/summer.gabc` sets `ordinary/vespers/hymn-saturday` to
//! its summer tune; one text takes several tunes by season and rank). A hymn's score sets its first stanza or
//! every stanza; a Marian antiphon's sets the antiphon, up to its ℣. The composed hour carries a
//! score only on an element whose sung words are the score's own, so a corpus edit or a composed
//! change of wording (a doxology swapped by season) falls back to the text rather than
//! underlaying the wrong words. A score of every stanza falls back to its first stanza where only
//! the later stanzas changed (Christmastide's or Paschaltide's doxology), so the tune still heads
//! the hymn on those days. Better still, where the later stanza is a seasonal or proper ending
//! the engine put in place of the hymn's own (engine.rs), and the ending's syllables are in the
//! doxology table, `data/chant-doxologies.txt`, the score sings that ending to the notes of its own
//! last stanza, and so sets every stanza on those days too.
//!
//! An entry with several tunes is sung by the tune table, `data/chant-tunes.txt`, which says
//! which tune is sung when, as the books' hymn indexes label them ("the summer tune", "tune for a
//! Doctor"). Validation refuses an entry with several tunes and no rows in the table, since
//! guessing one would sound a ferial melody on a feast.
//!
//! The booklet's slug-named scores one level under `psalms/`, `canticles/` and `hymns/`
//! (`chant/psalms/067.gabc`) are the booklet's own and are not loaded here.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use calendar::DataSource;
use calendar::Date;
use corpus::lines::{hymn_rubric_stanza, hymn_sung_stanzas, marian_antiphon_part, parse_hymn};
use liturgy::{ChantScore, ElementType, OfficeElement, OfficeHour, ScoreSpan};

use crate::texts::OfficeTexts;

/// The directory under `data/texts/` that holds scores.
pub const CHANT_DIR: &str = "chant/";

/// The tune table's path under `data/`.
pub const TUNES_FILE: &str = "chant-tunes.txt";

/// The doxology table's path under `data/`.
pub const DOXOLOGIES_FILE: &str = "chant-doxologies.txt";

/// The one entry whose tunes change at Saturday Vespers' summer.
const SATURDAY_VESPERS_HYMN: &str = "ordinary/vespers/hymn-saturday";

/// The key prefix of the Marian antiphons.
const MARIAN_PREFIX: &str = "ordinary/marian/";

/// One score: its GABC, the words it sets, and what neuma could not read.
///
/// Reading the scores with neuma is most of the time loading the corpus takes (all of them
/// together take longer than the texts), so each is read when it is first asked about: a front
/// that starts up reads only the scores of the hours it composes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    /// The GABC as written in the file.
    source: Arc<str>,
    /// The GABC with its lyrics' apostrophes curled, as the fronts set it.
    pub gabc: Arc<str>,
    read: OnceLock<ReadScore>,
}

/// What neuma reads from a score.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ReadScore {
    words: Vec<String>,
    errors: Vec<String>,
    first_stanza: Option<(Arc<str>, Vec<String>)>,
}

impl Score {
    pub fn new(gabc: &str) -> Score {
        Score { source: Arc::from(gabc), gabc: Arc::from(curl_apostrophes(gabc)), read: OnceLock::new() }
    }

    fn read(&self) -> &ReadScore {
        self.read.get_or_init(|| {
            let chant = neuma::Chant::new(&self.source);
            let errors = chant
                .diagnostics()
                .iter()
                .filter(|d| d.severity == neuma::Severity::Error)
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect();
            let parts = ChantScore { gabc: self.gabc.clone(), sets: ScoreSpan::WholeHymn }.stanza_parts();
            let first_stanza = (parts.len() > 1).then(|| {
                let first = parts[0].clone();
                let sung = words(&neuma::Chant::new(&first).summary().text);
                (Arc::from(first), sung)
            });
            ReadScore { words: words(&chant.summary().text), errors, first_stanza }
        })
    }

    /// The sung words, normalized by [`words`].
    pub fn words(&self) -> &[String] {
        &self.read().words
    }

    /// neuma's error diagnostics; a score with any fails validation.
    pub fn errors(&self) -> &[String] {
        &self.read().errors
    }

    /// A score of several stanzas cut at its first double bar, with the words that stanza sets:
    /// what the hymn takes where a seasonal doxology parts the later stanzas from the score's.
    pub fn first_stanza(&self) -> Option<&(Arc<str>, Vec<String>)> {
        self.read().first_stanza.as_ref()
    }
}

/// The GABC with its lyrics' apostrophes curled (`heaven's` to `heaven’s`), as the page typesets
/// its text: the header, the notes in parentheses, the tags in angle brackets and the special
/// characters and verbatim text inside `<sp>` and `<v>` (where `'ae` is ǽ) are left as written.
pub fn curl_apostrophes(gabc: &str) -> String {
    let Some(body_at) = gabc.find("%%").map(|i| i + 2) else { return gabc.to_string() };
    let (header, body) = gabc.split_at(body_at);
    let mut out = String::with_capacity(gabc.len() + 8);
    out.push_str(header);
    let mut rest = body;
    while let Some(c) = rest.chars().next() {
        let literal = ["<sp>", "<v>"].into_iter().find(|tag| rest.starts_with(tag));
        let end = match (literal, c) {
            (Some(tag), _) => rest.find(&format!("</{}", &tag[1..])).map_or(rest.len(), |i| i + tag.len() + 1),
            (None, '(') => rest.find(')').map_or(rest.len(), |i| i + 1),
            (None, '<') => rest.find('>').map_or(rest.len(), |i| i + 1),
            (None, _) => {
                out.push(if c == '\'' { '\u{2019}' } else { c });
                rest = &rest[c.len_utf8()..];
                continue;
            }
        };
        out.push_str(&rest[..end]);
        rest = &rest[end..];
    }
    out
}

/// What kind of sung text a corpus key names, if it is one the apps offer as chant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SungKind {
    Hymn,
    MarianAntiphon,
}

impl SungKind {
    /// A hymn is a `hymn…` section; a Marian antiphon is one of `ordinary/marian/`.
    pub fn of_key(key: &str) -> Option<SungKind> {
        if key.starts_with(MARIAN_PREFIX) {
            return Some(SungKind::MarianAntiphon);
        }
        key.rsplit('/').next().is_some_and(|last| last.starts_with("hymn")).then_some(SungKind::Hymn)
    }

    /// What of `text` a score with these words sets, if it sets exactly a span of it: a hymn's
    /// first stanza or every stanza (rubric stanzas aside), or a Marian antiphon's antiphon.
    pub fn span(self, text: &str, words_set: &[String]) -> Option<ScoreSpan> {
        let spans: Vec<(ScoreSpan, Vec<String>)> = match self {
            SungKind::Hymn => {
                let hymn = parse_hymn(text);
                let stanzas: Vec<&Vec<String>> = hymn.stanzas.iter().filter(|s| hymn_rubric_stanza(s).is_none()).collect();
                let first = stanzas.first().map_or_else(Vec::new, |s| words(&s.join(" ")));
                let whole = stanzas.iter().flat_map(|s| words(&s.join(" "))).collect();
                vec![(ScoreSpan::FirstStanza, first), (ScoreSpan::WholeHymn, whole)]
            }
            SungKind::MarianAntiphon => vec![(ScoreSpan::Antiphon, words(marian_antiphon_part(text)))],
        };
        spans.into_iter().find(|(_, w)| !w.is_empty() && w == words_set).map(|(span, _)| span)
    }

    /// The words a score of this kind is compared with first, for a validation message.
    fn first_span_words(self, text: &str) -> Vec<String> {
        match self {
            SungKind::Hymn => {
                let hymn = parse_hymn(text);
                hymn.stanzas.iter().find(|s| hymn_rubric_stanza(s).is_none()).map_or_else(Vec::new, |s| words(&s.join(" ")))
            }
            SungKind::MarianAntiphon => words(marian_antiphon_part(text)),
        }
    }
}

/// Words for comparing a score with its text: lower case, each word's letters and digits only, so
/// punctuation, the pointing asterisk, quotes and hyphens never count.
pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>())
        .filter(|w| !w.is_empty())
        .collect()
}

/// The corpus key and tune a path under `data/texts/` names, if it is an app score (not the
/// booklet's).
pub fn score_key(rel: &str) -> Option<(&str, &str)> {
    let path = rel.strip_prefix(CHANT_DIR)?.strip_suffix(".gabc")?;
    let (key, tune) = path.rsplit_once('/')?;
    let booklet = ["psalms", "canticles", "hymns"].contains(&key);
    (!booklet && !key.is_empty() && !tune.is_empty()).then_some((key, tune))
}

/// Every app score under `data/texts/chant/`, by key and then tune.
pub fn load_scores(src: &dyn DataSource) -> Result<BTreeMap<String, BTreeMap<String, Score>>, String> {
    let mut scores: BTreeMap<String, BTreeMap<String, Score>> = BTreeMap::new();
    for (rel, bytes) in src.walk("texts").map_err(|e| format!("loading chant: {e}"))? {
        let Some((key, tune)) = score_key(&rel) else { continue };
        let gabc =
            String::from_utf8(bytes).map_err(|_| format!("loading chant: {}: invalid UTF-8", src.display_path(&format!("texts/{rel}"))))?;
        scores.entry(key.to_string()).or_default().insert(tune.to_string(), Score::new(&gabc));
    }
    Ok(scores)
}

/// One sung syllable of a doxology, as the doxology table cuts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Syllable {
    pub text: String,
    /// The last syllable of its word.
    pub word_end: bool,
}

/// The doxology table: each seasonal or proper hymn ending, by corpus key, cut into syllables.
pub type DoxologyTable = BTreeMap<String, Vec<Syllable>>;

/// The syllables of a line of the endings, which are all Long Metre (8.8.8.8).
const LONG_METRE_LINE: usize = 8;

/// Reads the doxology table: `[corpus key]` sections whose lines are the ending's words, `|`
/// between the syllables of a word; `#` comments.
pub fn parse_doxologies(path: &str, raw: &str) -> Result<DoxologyTable, String> {
    let mut table = DoxologyTable::new();
    let mut key: Option<String> = None;
    for (n, line) in raw.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(k) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if table.insert(k.to_string(), Vec::new()).is_some() {
                return Err(format!("{path}:{}: [{k}] appears twice", n + 1));
            }
            key = Some(k.to_string());
            continue;
        }
        let Some(k) = &key else { return Err(format!("{path}:{}: a line before any [key]", n + 1)) };
        let syllables = table.get_mut(k).expect("inserted");
        let cut: usize = line.split_whitespace().map(|w| w.split('|').count()).sum();
        if cut != LONG_METRE_LINE {
            return Err(format!("{path}:{}: {cut} syllables; an ending's line has {LONG_METRE_LINE}", n + 1));
        }
        for word in line.split_whitespace() {
            let parts: Vec<&str> = word.split('|').collect();
            if parts.iter().any(|p| p.is_empty()) {
                return Err(format!("{path}:{}: an empty syllable in {word:?}", n + 1));
            }
            let last = parts.len() - 1;
            syllables.extend(parts.iter().enumerate().map(|(i, p)| Syllable { text: p.to_string(), word_end: i == last }));
        }
    }
    Ok(table)
}

/// A doxology's words, as [`words`] gives them.
fn syllable_words(syllables: &[Syllable]) -> Vec<String> {
    let text: String = syllables.iter().map(|s| if s.word_end { format!("{} ", s.text) } else { s.text.clone() }).collect();
    words(&text)
}

/// One `text(notes)` of a GABC body: the space before it, its text and its notes.
struct Token {
    lead: String,
    text: String,
    notes: String,
}

fn tokens(body: &str) -> Option<(Vec<Token>, String)> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find('(') {
        let close = open + rest[open..].find(')')?;
        let before = &rest[..open];
        let text = before.trim_start();
        out.push(Token {
            lead: before[..before.len() - text.len()].to_string(),
            text: text.to_string(),
            notes: rest[open + 1..close].to_string(),
        });
        rest = &rest[close + 1..];
    }
    Some((out, rest.to_string()))
}

/// A whole hymn's score with the day's ending sung to the notes of its own last stanza: when the
/// hymn's earlier stanzas are the score's, its last is an ending in the doxology table (and an Amen
/// where the score has one), and the ending has as many syllables as the score's last stanza.
fn with_doxology(text: &str, score: &Score, t: &OfficeTexts) -> Option<String> {
    let stanzas = hymn_sung_stanzas(text);
    let n = stanzas.len();
    if n < 2 {
        return None;
    }
    let earlier = words(&stanzas[..n - 1].join(" "));
    if !score.words().starts_with(&earlier) {
        return None;
    }
    let last = words(&stanzas[n - 1]);
    let amen = last.last().is_some_and(|w| w == "amen");
    let sung = if amen { &last[..last.len() - 1] } else { &last[..] };
    let doxology = t.doxologies.values().find(|d| syllable_words(d) == sung)?;
    if score.words().last().is_some_and(|w| w == "amen") != amen {
        return None;
    }
    // The score's last stanza follows its (n - 1)th double bar.
    let gabc: &str = &score.gabc;
    let body_at = gabc.find("%%")? + 2;
    let mut cut = body_at;
    for _ in 0..n - 1 {
        cut += gabc[cut..].find("(::)")? + 4;
    }
    let (mut toks, trailing) = tokens(&gabc[cut..])?;
    let sung_at: Vec<usize> = (0..toks.len()).filter(|&i| !toks[i].text.is_empty()).collect();
    let amen_syllables = if amen {
        let mut letters = String::new();
        let k = sung_at.iter().rev().position(|&i| {
            letters.insert_str(0, &toks[i].text.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase());
            letters.len() >= 4
        })?;
        (letters == "amen").then_some(k + 1)?
    } else {
        0
    };
    if sung_at.len() - amen_syllables != doxology.len() {
        return None;
    }
    for (j, (&i, syl)) in sung_at.iter().zip(doxology).enumerate() {
        toks[i].text = syl.text.clone();
        if j > 0 {
            // A bar may fall only between words: one inside a word of the ending would part it.
            if !doxology[j - 1].word_end && (sung_at[j - 1] + 1..i).any(|b| toks[b].notes.chars().any(|c| ",;:".contains(c))) {
                return None;
            }
            toks[i].lead = if doxology[j - 1].word_end { " ".into() } else { String::new() };
        }
    }
    let mut out = gabc[..cut].to_string();
    for tok in &toks {
        out.push_str(&format!("{}{}({})", tok.lead, tok.text, tok.notes));
    }
    out.push_str(&trailing);
    Some(curl_apostrophes(&out))
}

/// When the tune table sings a tune.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Saturday Vespers' summer ([`crate::hymn::saturday_vespers_hymn_is_summer`]), which is not
    /// Sunday Lauds' summer: so only [`SATURDAY_VESPERS_HYMN`] may name it.
    Summer,
    /// An office of a Doctor: its feast's name calls the saint one, as the ordo prints it.
    Doctor,
    /// Any other time: the table's last row for an entry.
    Otherwise,
}

impl When {
    fn parse(s: &str) -> Option<When> {
        match s {
            "summer" => Some(When::Summer),
            "doctor" => Some(When::Doctor),
            "otherwise" => Some(When::Otherwise),
            _ => None,
        }
    }

    /// Whether the tune is sung at an hour on `date` of the feast named `feast`.
    pub fn holds(self, date: Date, feast: &str) -> bool {
        match self {
            When::Summer => crate::hymn::saturday_vespers_hymn_is_summer(date),
            When::Doctor => feast.contains("Doctor"),
            When::Otherwise => true,
        }
    }
}

/// The tune table: for each entry with several tunes, its tunes in order, each with when it is
/// sung; the first that holds is sung.
pub type TuneTable = BTreeMap<String, Vec<(String, When)>>;

/// Reads the tune table: `[corpus key]` sections of `tune = when` rows, `#` comments.
pub fn parse_tunes(path: &str, raw: &str) -> Result<TuneTable, String> {
    let mut table = TuneTable::new();
    let mut key: Option<String> = None;
    for (n, line) in raw.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = || format!("{path}:{}", n + 1);
        if let Some(k) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if table.contains_key(k) {
                return Err(format!("{}: [{k}] appears twice", at()));
            }
            table.insert(k.to_string(), Vec::new());
            key = Some(k.to_string());
            continue;
        }
        let Some(k) = &key else { return Err(format!("{}: a row before any [key]", at())) };
        let (tune, when) = line.split_once('=').ok_or_else(|| format!("{}: expected `tune = when`", at()))?;
        let (tune, when) = (tune.trim(), when.trim());
        let when = When::parse(when).ok_or_else(|| format!("{}: when is summer, doctor or otherwise, not {when:?}", at()))?;
        let rows = table.get_mut(k).expect("inserted");
        if rows.iter().any(|(t, _)| t == tune) {
            return Err(format!("{}: [{k}] names {tune} twice", at()));
        }
        if rows.iter().any(|(_, w)| *w == when) {
            return Err(format!("{}: [{k}] has a second {when:?} row, which would never be sung", at()));
        }
        rows.push((tune.to_string(), when));
    }
    Ok(table)
}

/// The tune an entry is sung to at an hour on `date` of the feast named `feast`: its only one,
/// or the first of several whose row in the tune table holds.
fn sung_tune<'a>(key: &str, tunes: &'a BTreeMap<String, Score>, t: &OfficeTexts, date: Date, feast: &str) -> Option<&'a Score> {
    if tunes.len() == 1 {
        return tunes.values().next();
    }
    let rows = t.tunes.get(key)?;
    rows.iter().find(|(_, when)| when.holds(date, feast)).and_then(|(tune, _)| tunes.get(tune))
}

/// Whether an entry can be sung: one tune, or several with rows in the tune table.
fn singable(key: &str, tunes: &BTreeMap<String, Score>, t: &OfficeTexts) -> bool {
    (tunes.len() == 1 || t.tunes.contains_key(key)) && tunes.values().all(|s| s.errors().is_empty())
}

/// Whether any hymn or Marian antiphon has a score to offer: until one does, the fronts keep the
/// Chant setting out of sight.
pub fn offers_chant(t: &OfficeTexts) -> bool {
    t.scores.iter().any(|(key, tunes)| SungKind::of_key(key).is_some() && singable(key, tunes, t))
}

/// Gives each hymn and Marian antiphon its score, where one sets exactly its words.
pub fn attach_scores(hour: &mut OfficeHour, t: &OfficeTexts) {
    if t.scores.is_empty() {
        return;
    }
    let (date, feast) = (hour.date, hour.feast.clone());
    for elem in hour.sections.iter_mut().flat_map(|s| s.elements.iter_mut()) {
        elem.score = score_for(elem, t, date, &feast);
    }
}

/// The score that sets an element's sung words, if any.
fn score_for(elem: &OfficeElement, t: &OfficeTexts, date: Date, feast: &str) -> Option<ChantScore> {
    let wanted = if elem.kind == ElementType::Hymn {
        SungKind::Hymn
    } else if elem.kind == ElementType::Antiphon && elem.slot_ref == "marian-antiphon" {
        SungKind::MarianAntiphon
    } else {
        return None;
    };
    let key = t.canonical_ref(&elem.source_ref)?;
    let tunes = t.scores.get(key).filter(|tunes| singable(key, tunes, t))?;
    let score = sung_tune(key, tunes, t, date, feast)?;
    if SungKind::of_key(key) != Some(wanted) {
        return None;
    }
    if let Some(sets) = wanted.span(&elem.text, score.words()) {
        return Some(ChantScore { gabc: score.gabc.clone(), sets });
    }
    // Every stanza's score on a day that takes another ending: the ending to the score's notes for
    // its own, or else the first stanza alone.
    if wanted == SungKind::Hymn
        && let Some(gabc) = with_doxology(&elem.text, score, t)
    {
        return Some(ChantScore { gabc: Arc::from(gabc), sets: ScoreSpan::WholeHymn });
    }
    let (first, sung) = score.first_stanza()?;
    (wanted.span(&elem.text, sung)? == ScoreSpan::FirstStanza).then(|| ChantScore { gabc: first.clone(), sets: ScoreSpan::FirstStanza })
}

/// Problems with the scores: a key that names no text or an alias, a text that is not a hymn or
/// Marian antiphon, several tunes the tune table does not choose among (or a table row naming no
/// score), GABC neuma cannot
/// read, words that differ from the text's, or a whole hymn whose double bars `(::)` do not part
/// it stanza by stanza (the fronts would then show one long score, unnumbered).
pub fn validate_scores(t: &OfficeTexts) -> Vec<String> {
    let mut errs = Vec::new();
    for (key, rows) in &t.tunes {
        let tunes = t.scores.get(key).map_or(0, BTreeMap::len);
        if tunes < 2 {
            errs.push(format!("{TUNES_FILE}: [{key}] has {tunes} tune(s); the table is for an entry with several"));
        }
        for (tune, _) in rows {
            if !t.scores.get(key).is_some_and(|s| s.contains_key(tune)) {
                errs.push(format!("{TUNES_FILE}: [{key}] names {tune}, but there is no texts/{CHANT_DIR}{key}/{tune}.gabc"));
            }
        }
        if rows.iter().filter(|(_, w)| *w == When::Otherwise).count() != 1 || rows.last().is_none_or(|(_, w)| *w != When::Otherwise) {
            errs.push(format!("{TUNES_FILE}: [{key}] must end with one `otherwise` row"));
        }
        if key != SATURDAY_VESPERS_HYMN && rows.iter().any(|(_, w)| *w == When::Summer) {
            errs.push(format!(
                "{TUNES_FILE}: [{key}] sings at `summer`, which is Saturday Vespers' summer and only for [{SATURDAY_VESPERS_HYMN}]"
            ));
        }
    }
    let doxology_errs = validate_doxologies(t);
    errs.extend(doxology_errs);
    for (key, tunes) in &t.scores {
        if tunes.len() > 1 {
            if !t.tunes.contains_key(key) {
                errs.push(format!("texts/{CHANT_DIR}{key}/: several tunes, and no rows in {TUNES_FILE} say which is sung when"));
            }
            for tune in tunes.keys().filter(|tune| !t.tunes.get(key).is_some_and(|rows| rows.iter().any(|(r, _)| r == *tune))) {
                errs.push(format!("texts/{CHANT_DIR}{key}/{tune}.gabc: {TUNES_FILE} never sings it"));
            }
        }
        for (tune, score) in tunes {
            let path = format!("texts/{CHANT_DIR}{key}/{tune}.gabc");
            for e in score.errors() {
                errs.push(format!("{path}: {e}"));
            }
            let Some(kind) = SungKind::of_key(key) else {
                errs.push(format!("{path}: scores are offered only for hymns and Marian antiphons, not {key}"));
                continue;
            };
            match t.canonical_ref(key) {
                None => errs.push(format!("{path}: no corpus text {key}")),
                Some(canonical) if canonical != key => errs.push(format!("{path}: {key} is an alias; name the score {canonical}")),
                Some(_) => match kind.span(t.get(key), score.words()) {
                    None => {
                        let want = kind.first_span_words(t.get(key));
                        errs.push(format!("{path}: its words differ from the text's: {}", first_difference(score.words(), &want)));
                    }
                    Some(ScoreSpan::WholeHymn) => {
                        let parts = ChantScore { gabc: score.gabc.clone(), sets: ScoreSpan::WholeHymn }.stanza_parts().len();
                        let stanzas = hymn_sung_stanzas(t.get(key)).len();
                        if parts != stanzas {
                            errs.push(format!("{path}: its double bars part it into {parts} stanzas, but the text has {stanzas}"));
                        }
                    }
                    Some(_) => {}
                },
            }
        }
    }
    errs
}

/// Problems with the doxology table: a key that names no corpus ending, words that differ from
/// the ending's, or a seasonal or proper ending the engine can put in a hymn with no row.
fn validate_doxologies(t: &OfficeTexts) -> Vec<String> {
    let mut errs = Vec::new();
    let is_ending = |key: &str| key.rsplit('/').next().is_some_and(|last| last.starts_with("hymn-doxology"));
    for (key, syllables) in &t.doxologies {
        if t.canonical_ref(key) != Some(key.as_str()) || !is_ending(key) {
            errs.push(format!("{DOXOLOGIES_FILE}: [{key}] names no hymn ending in the corpus"));
            continue;
        }
        let mut want = words(t.get(key));
        if want.last().is_some_and(|w| w == "amen") {
            want.pop();
        }
        let got = syllable_words(syllables);
        if got != want {
            errs.push(format!("{DOXOLOGIES_FILE}: [{key}] {}", first_difference(&got, &want)));
        }
    }
    let mut keys: Vec<(&str, &str)> = t.concrete().collect();
    keys.sort_unstable();
    for (key, text) in keys {
        if is_ending(key) && !corpus::is_omitted(text) && !text.trim().is_empty() && !t.doxologies.contains_key(key) {
            errs.push(format!("{DOXOLOGIES_FILE}: no row for {key}, so a hymn's score cannot sing it"));
        }
    }
    errs
}

/// Where two word lists part, for a validation message.
fn first_difference(got: &[String], want: &[String]) -> String {
    let at = got.iter().zip(want).take_while(|(g, w)| g == w).count();
    let show = |ws: &[String]| if at < ws.len() { format!("\"{}\"", ws[at]) } else { "the end".to_string() };
    format!("word {} is {} in the score but {} in the text", at + 1, show(got), show(want))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_ignore_case_punctuation_and_pointing() {
        assert_eq!(words("To thee, * before the close of day,"), ["to", "thee", "before", "the", "close", "of", "day"]);
        assert_eq!(words("Heaven’s gate-way; O!"), ["heavens", "gateway", "o"]);
    }

    #[test]
    fn keys_name_corpus_entries() {
        assert_eq!(score_key("chant/ordinary/compline/hymn/ferial.gabc"), Some(("ordinary/compline/hymn", "ferial")));
        assert_eq!(score_key("ordinary/compline.txt"), None);
        assert_eq!(score_key("chant/psalms/134.gabc"), None, "the booklet's own");
        assert_eq!(score_key("chant/hymns/te-lucis.gabc"), None, "the booklet's own");
        assert_eq!(SungKind::of_key("ordinary/compline/hymn"), Some(SungKind::Hymn));
        assert_eq!(SungKind::of_key("shared/blessed-virgin/hymn-vespers"), Some(SungKind::Hymn));
        assert_eq!(SungKind::of_key("ordinary/marian/salve-regina"), Some(SungKind::MarianAntiphon));
        assert_eq!(SungKind::of_key("psalms/134"), None);
    }

    #[test]
    fn a_score_sets_the_first_stanza_every_stanza_or_the_antiphon() {
        let hymn = "Te lucis ante terminum\n\n/:Kneel.:/\n\nTo thee, before\nthe close of day,\n\nFrom all ill dreams.\n\nAmen.";
        let span = |w: &str| SungKind::Hymn.span(hymn, &words(w));
        assert_eq!(span("To thee before the close of day"), Some(ScoreSpan::FirstStanza));
        assert_eq!(span("To thee before the close of day from all ill dreams amen"), Some(ScoreSpan::WholeHymn));
        assert_eq!(span("To thee before the close"), None);
        let marian = "Mary we hail thee * Mother\nand Queen.\n\nV. Pray for us.\nR. That we.";
        assert_eq!(SungKind::MarianAntiphon.span(marian, &words("Mary we hail thee Mother and Queen")), Some(ScoreSpan::Antiphon));
    }

    #[test]
    fn a_score_reads_its_words_and_errors() {
        let score = Score::new("name: t;\n%%\n(c4) To(g) thee,(h) be(j)fore(h) the(g) close(h) of(g) day.(g.) (::)");
        assert!(score.errors().is_empty(), "{:?}", score.errors());
        assert_eq!(score.words(), words("To thee, before the close of day."));
    }
}

#[cfg(test)]
mod engine_tests {
    use calendar::{CalendarData, MoveableDates, build_calendar};
    use corpus::lines::{hymn_rubric_stanza, parse_hymn};
    use liturgy::{ElementType, PrayerForm, ScoreSpan};

    #[test]
    fn lyrics_take_curly_apostrophes_and_the_rest_stays_as_written() {
        let gabc = "name: Heaven's King;\n%%\n(c4) Heav(g)en's(h) A(g)pos(h)tles'(g) <i>don't</i>(h) (::)";
        assert_eq!(
            super::curl_apostrophes(gabc),
            "name: Heaven's King;\n%%\n(c4) Heav(g)en\u{2019}s(h) A(g)pos(h)tles\u{2019}(g) <i>don\u{2019}t</i>(h) (::)"
        );
        assert_eq!(super::Score::new(gabc).words(), super::Score::new(&super::curl_apostrophes(gabc)).words());
        let special = "%%\n(c4) <sp>'ae</sp>ter(g)na's(h) <v>it's</v>(g) (::)";
        assert_eq!(super::curl_apostrophes(special), "%%\n(c4) <sp>'ae</sp>ter(g)na\u{2019}s(h) <v>it's</v>(g) (::)");
    }

    use super::{Score, words};
    use crate::{Day, Engine, resolve_office_days, testutil::TestData};
    use corpus::lines::hymn_sung_stanzas;

    const KEY: &str = "ordinary/compline/hymn";

    /// A placeholder melody on one note for `words`, one syllable to a word.
    fn gabc(words: &str) -> String {
        let notes: Vec<String> = words.split_whitespace().map(|w| format!("{w}(g)")).collect();
        format!("name: test;\n%%\n(c4) {} (::)", notes.join(" "))
    }

    fn compline_hymn(engine: &Engine) -> liturgy::OfficeElement {
        let data = CalendarData::load(&TestData("../../data".into())).unwrap();
        let cal = build_calendar(2026, &data).unwrap();
        let offices = resolve_office_days(&cal);
        let day = Day::new(cal.days[279].clone(), offices[279].clone());
        let hour = engine.compose_hour("compline", &day, &MoveableDates::compute(2026), PrayerForm::Private).unwrap();
        let hymn = hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap();
        assert_eq!(engine.texts.canonical_ref(&hymn.source_ref), Some(KEY), "{}", hymn.source_ref);
        hymn
    }

    #[test]
    fn a_score_rides_on_the_hymn_whose_words_it_sets() {
        let mut engine = Engine::load(&TestData("../../data".into())).unwrap();
        let text = engine.texts.get(KEY).to_string();
        let hymn = parse_hymn(&text);
        let first = hymn.stanzas.iter().find(|s| hymn_rubric_stanza(s).is_none()).unwrap().join(" ");
        let set = |engine: &mut Engine, words: &str| {
            engine.texts.scores.insert(KEY.into(), [("ferial".to_string(), Score::new(&gabc(words)))].into());
        };

        set(&mut engine, &first);
        assert!(super::offers_chant(&engine.texts));
        assert!(super::validate_scores(&engine.texts).is_empty(), "{:?}", super::validate_scores(&engine.texts));
        let score = compline_hymn(&engine).score.expect("scored");
        assert_eq!(score.sets, ScoreSpan::FirstStanza);

        // A word changed in the text, or a second tune with no table to choose it, and the hymn
        // goes back to its words.
        set(&mut engine, &first.replacen("close", "end", 1));
        assert!(compline_hymn(&engine).score.is_none());
        assert!(super::validate_scores(&engine.texts)[0].contains("word 5 is \"end\" in the score but \"close\" in the text"));
        set(&mut engine, &first);
        engine.texts.scores.get_mut(KEY).unwrap().insert("festal".into(), Score::new(&gabc(&first)));
        assert!(compline_hymn(&engine).score.is_none());
        assert!(super::validate_scores(&engine.texts)[0].contains("several tunes"));
    }

    #[test]
    fn a_whole_hymns_score_parts_at_each_stanza() {
        let mut engine = Engine::load(&TestData("../../data".into())).unwrap();
        let stanzas = corpus::lines::hymn_sung_stanzas(engine.texts.get(KEY));
        assert!(stanzas.len() > 1);
        let set = |engine: &mut Engine, gabc: String| {
            engine.texts.scores.insert(KEY.into(), [("ferial".to_string(), Score::new(&gabc))].into());
        };

        set(&mut engine, gabc(&stanzas.join(" ")));
        let errs = super::validate_scores(&engine.texts);
        assert!(errs.len() == 1 && errs[0].contains(&format!("into 1 stanzas, but the text has {}", stanzas.len())), "{errs:?}");

        let parted: Vec<String> = stanzas.iter().map(|s| gabc(s).split_once("(c4) ").unwrap().1.to_string()).collect();
        set(&mut engine, format!("name: test;\n%%\n(c4) {}", parted.join(" ")));
        assert!(super::validate_scores(&engine.texts).is_empty(), "{:?}", super::validate_scores(&engine.texts));
    }

    /// A score of every stanza on a day whose later stanzas are not its own (Christmastide's
    /// doxology, say) still sets the first stanza, cut at its first double bar.
    #[test]
    fn a_whole_hymns_score_sets_the_first_stanza_where_a_later_one_differs() {
        let mut engine = Engine::load(&TestData("../../data".into())).unwrap();
        let stanzas = corpus::lines::hymn_sung_stanzas(engine.texts.get(KEY));
        let mut parted: Vec<String> = stanzas.iter().map(|s| gabc(s).split_once("(c4) ").unwrap().1.to_string()).collect();
        let last = parted.len() - 1;
        parted[last] = parted[last].replacen("(g)", "(g) Jesu(g)", 1);
        let whole = format!("name: test;\n%%\n(c4) {}", parted.join(" "));
        engine.texts.scores.insert(KEY.into(), [("ferial".to_string(), Score::new(&whole))].into());

        let score = compline_hymn(&engine).score.expect("the first stanza is still scored");
        assert_eq!(score.sets, ScoreSpan::FirstStanza);
        assert_eq!(&*score.gabc, format!("name: test;\n%%\n(c4) {}", parted[0]));

        // The first stanza changed too: plain words.
        parted[0] = parted[0].replacen("(g)", "(g) Jesu(g)", 1);
        let whole = format!("name: test;\n%%\n(c4) {}", parted.join(" "));
        engine.texts.scores.insert(KEY.into(), [("ferial".to_string(), Score::new(&whole))].into());
        assert!(compline_hymn(&engine).score.is_none());
    }

    fn hymn_on(engine: &Engine, hour: &str, index: usize) -> liturgy::OfficeElement {
        let data = CalendarData::load(&TestData("../../data".into())).unwrap();
        let cal = build_calendar(2026, &data).unwrap();
        let offices = resolve_office_days(&cal);
        let day = Day::new(cal.days[index].clone(), offices[index].clone());
        let hour = engine.compose_hour(hour, &day, &MoveableDates::compute(2026), PrayerForm::Private).unwrap();
        hour.sections.into_iter().flat_map(|s| s.elements).find(|e| e.kind == ElementType::Hymn).unwrap()
    }

    /// In Christmastide Terce ends with the Nativity's doxology, which the score sings to the notes
    /// of its own last stanza; an ending whose syllables do not fit falls back to the first stanza.
    #[test]
    fn a_whole_hymns_score_sings_the_seasons_doxology_to_its_last_stanza() {
        let mut engine = Engine::load(&TestData("../../data".into())).unwrap();
        const ST_STEPHEN: usize = 359; // 26 December 2026
        let hymn = hymn_on(&engine, "terce", ST_STEPHEN);
        assert!(hymn.text.contains("O Jesu, Virgin-born, to thee"), "{}", hymn.text);
        let score = hymn.score.expect("scored");
        assert_eq!(score.sets, ScoreSpan::WholeHymn);
        assert!(
            score.gabc.contains("(::) All(h) hon(h)our,(h) laud,(h) and(h) glo(h)ry(h) be,(g.) (,) O(h) Je(h)su,(h) Vir(h)gin-(g)born,(h)"),
            "{}",
            score.gabc
        );
        assert!(score.gabc.ends_with("Pa(h)ra(g)clete.(g.) (::) A(ghg)men.(f.g.) (::)\n"), "{}", score.gabc);
        assert_eq!(Score::new(&score.gabc).words(), words(&hymn_sung_stanzas(&hymn.text).join(" ")));

        // A bar the score prints inside a word of the ending would part it: the first stanza instead.
        let key = "ordinary/terce/hymn";
        let barred = engine.texts.scores[key]["archdiocesan"].gabc.replacen("(::) O(h) Fa(h)ther,", "(::) O(h) Fa(h) (,) ther,", 2);
        let saved = engine.texts.scores.insert(key.into(), [("archdiocesan".to_string(), Score::new(&barred))].into()).unwrap();
        assert_eq!(hymn_on(&engine, "terce", ST_STEPHEN).score.expect("scored").sets, ScoreSpan::FirstStanza);
        engine.texts.scores.insert(key.into(), saved);

        // "honour" sung as one syllable: the same words, one syllable short of the stanza's notes.
        let nativity = engine.texts.doxologies.get_mut("seasonal/christmas/hymn-doxology").unwrap();
        let laud = nativity.iter().position(|s| s.text == "laud,").unwrap();
        nativity[laud - 2] = super::Syllable { text: "honour,".into(), word_end: true };
        nativity.remove(laud - 1);
        assert!(super::validate_scores(&engine.texts).is_empty());
        assert_eq!(hymn_on(&engine, "terce", ST_STEPHEN).score.expect("scored").sets, ScoreSpan::FirstStanza);
    }

    #[test]
    fn the_doxology_table_reads_syllables_and_is_checked_against_the_corpus() {
        let table = super::parse_doxologies("t", "# note\n[a/hymn-doxology]\nAll glo|ry, Vir|gin-|born to thee\n").unwrap();
        let cut: Vec<(&str, bool)> = table["a/hymn-doxology"].iter().map(|s| (s.text.as_str(), s.word_end)).collect();
        assert_eq!(
            cut,
            [("All", true), ("glo", false), ("ry,", true), ("Vir", false), ("gin-", false), ("born", true), ("to", true), ("thee", true)]
        );
        assert!(super::parse_doxologies("t", "[a]\n[a]\n").unwrap_err().contains("twice"));
        assert!(super::parse_doxologies("t", "a b c d e f glo|ry\n").unwrap_err().contains("before any"));
        assert!(super::parse_doxologies("t", "[a]\nglo||ry a b c d e\n").unwrap_err().contains("empty syllable"));
        assert!(super::parse_doxologies("t", "[a]\nTo Fa|ther and to Paraclete.\n").unwrap_err().contains("6 syllables"));

        let mut engine = Engine::load(&TestData("../../data".into())).unwrap();
        assert!(super::validate_scores(&engine.texts).is_empty(), "{:?}", super::validate_scores(&engine.texts));
        let easter = engine.texts.doxologies.remove("seasonal/easter/hymn-doxology-easter").unwrap();
        let mut wrong = easter.clone();
        wrong[0].text = "Unto".into();
        engine.texts.doxologies.insert("seasonal/easter/hymn-doxology-easter".into(), wrong);
        engine.texts.doxologies.insert("ordinary/terce/hymn".into(), easter);
        let errs = super::validate_scores(&engine.texts);
        assert!(errs.iter().any(|e| e.contains("[seasonal/easter/hymn-doxology-easter] word 1 is \"unto\"")), "{errs:?}");
        assert!(errs.iter().any(|e| e.contains("[ordinary/terce/hymn] names no hymn ending")), "{errs:?}");
        engine.texts.doxologies.remove("seasonal/easter/hymn-doxology-easter");
        assert!(super::validate_scores(&engine.texts).iter().any(|e| e.contains("no row for seasonal/easter/hymn-doxology-easter")));
    }

    /// The tune table sings O lux beata's summer tune from the Saturday before the III Sunday
    /// after Pentecost until the Saturday nearest 1 October, and the Doctor's tunes on a
    /// Doctor's feast: every scored hymn of 2026 whose entry has several tunes is checked.
    #[test]
    fn the_tune_table_sings_each_tune_when_the_books_say() {
        use std::collections::BTreeSet;
        // Named here rather than found by the word, so a test of the word that misfires fails.
        const DOCTORS: [&str; 18] = [
            "St Ambrose of Milan",
            "St Athanasius",
            "St Augustine of Hippo",
            "St Basil the Great",
            "St Bede the Venerable",
            "St Cyril of Alexandria",
            "St Cyril of Jerusalem",
            "St Ephrem the Syrian",
            "St Gregory Nazianzen",
            "St Gregory of Nyssa",
            "St Gregory the Great",
            "St Hilary",
            "St Isidore of Seville",
            "St Jerome",
            "St John Chrysostom",
            "St John Damascene",
            "St Leo the Great",
            "St Peter Chrysologus",
        ];
        let engine = Engine::load(&TestData("../../data".into())).unwrap();
        let data = CalendarData::load(&TestData("../../data".into())).unwrap();
        let summer = |d: calendar::Date| d >= calendar::Date::new(2026, 6, 20) && d <= calendar::Date::new(2026, 9, 26);
        let mut sung = BTreeSet::new();
        // The m.t.v. hymn of a Confessor not a Bishop is first sung in 2028 (St Romuald).
        for year in [2026, 2028] {
            let cal = build_calendar(year, &data).unwrap();
            let offices = resolve_office_days(&cal);
            let moveable = MoveableDates::compute(year);
            for (cal_day, office) in cal.days.iter().zip(&offices) {
                let day = Day::new(cal_day.clone(), office.clone());
                for hour_name in ["lauds", "vespers"] {
                    let hour = engine.compose_hour(hour_name, &day, &moveable, PrayerForm::Private).unwrap();
                    let Some(hymn) = hour.sections.iter().flat_map(|s| &s.elements).find(|e| e.kind == ElementType::Hymn) else { continue };
                    let Some(key) = engine.texts.canonical_ref(&hymn.source_ref) else { continue };
                    if year != 2026 && !key.ends_with("-mtv") {
                        continue;
                    }
                    let Some(tunes) = engine.texts.scores.get(key).filter(|t| t.len() > 1) else { continue };
                    let score = hymn.score.as_ref().unwrap_or_else(|| panic!("{hour_name} {}: {key} unscored", day.date));
                    // A score singing the day's ending (XXIII.10) keeps its tune's header.
                    let header = |gabc: &str| gabc.split("%%").next().unwrap_or("").to_string();
                    let tune = tunes.iter().find(|(_, s)| header(&s.gabc) == header(&score.gabc)).map(|(t, _)| t.as_str()).unwrap();
                    let want = match key {
                        "ordinary/vespers/hymn-saturday" if summer(day.date) => "summer",
                        "ordinary/vespers/hymn-saturday" => "winter",
                        _ if DOCTORS.iter().any(|d| hour.feast.starts_with(d)) => "doctor",
                        "commons/confessor-bishop/hymn-vespers" => "bishop",
                        _ => "confessor",
                    };
                    assert_eq!(tune, want, "{hour_name} {} ({}): {key}", day.date, hour.feast);
                    sung.insert(format!("{key}/{tune}"));
                }
            }
        }
        let every: BTreeSet<String> =
            engine.texts.tunes.iter().flat_map(|(key, rows)| rows.iter().map(move |(tune, _)| format!("{key}/{tune}"))).collect();
        assert_eq!(sung, every, "each tune sung somewhere in 2026 (or 2028 for an m.t.v. hymn)");
    }

    #[test]
    fn the_tune_table_reads_rows_and_refuses_what_it_cannot() {
        use super::{When, parse_tunes};
        let table = parse_tunes("t", "# note\n[a/hymn]\nsummer = summer\nwinter = otherwise\n").unwrap();
        assert_eq!(table["a/hymn"], [("summer".to_string(), When::Summer), ("winter".to_string(), When::Otherwise)]);
        assert!(parse_tunes("t", "summer = summer").unwrap_err().contains("before any [key]"));
        assert!(parse_tunes("t", "[a]\nx = lent").unwrap_err().contains("not \"lent\""));
        assert!(parse_tunes("t", "[a]\n[a]").unwrap_err().contains("twice"));
        assert!(parse_tunes("t", "[a]\nx = doctor\nx = otherwise").unwrap_err().contains("names x twice"));
        assert!(parse_tunes("t", "[a]\nx = doctor\ny = doctor").unwrap_err().contains("never be sung"));
    }

    /// Validation refuses a table that cannot choose: a row for an entry with one tune, a tune
    /// with no score, no closing `otherwise`, a score the table never sings, and Saturday's
    /// summer anywhere but Saturday Vespers.
    #[test]
    fn validation_refuses_a_tune_table_that_cannot_choose() {
        use super::{TUNES_FILE, When};
        const SAT: &str = "ordinary/vespers/hymn-saturday";
        let base = Engine::load(&TestData("../../data".into())).unwrap();
        let errs = |edit: &dyn Fn(&mut Engine)| {
            let mut engine = Engine::load(&TestData("../../data".into())).unwrap();
            edit(&mut engine);
            super::validate_scores(&engine.texts).into_iter().filter(|e| e.contains(TUNES_FILE)).collect::<Vec<_>>().join("\n")
        };
        assert_eq!(super::validate_scores(&base.texts), Vec::<String>::new());

        let one_tune = base.texts.scores.iter().find(|(_, t)| t.len() == 1).map(|(k, _)| k.clone()).unwrap();
        let e = errs(&|en| {
            en.texts.tunes.insert(one_tune.clone(), vec![("archdiocesan".into(), When::Doctor), ("x".into(), When::Otherwise)]);
        });
        assert!(e.contains("has 1 tune(s)") && e.contains("names x, but there is no"), "{e}");

        let e = errs(&|en| en.texts.tunes.get_mut(SAT).unwrap().reverse());
        assert!(e.contains("must end with one `otherwise` row"), "{e}");

        let e = errs(&|en| en.texts.tunes.get_mut(SAT).unwrap().truncate(1));
        assert!(e.contains("winter.gabc: chant-tunes.txt never sings it"), "{e}");

        let e = errs(&|en| {
            let rows = en.texts.tunes.get_mut("commons/confessor/hymn-lauds").unwrap();
            rows[0].1 = When::Summer;
        });
        assert!(e.contains("Saturday Vespers' summer"), "{e}");
    }

    #[test]
    fn every_hymn_score_sets_every_stanza() {
        let engine = Engine::load(&TestData("../../data".into())).unwrap();
        let partial: Vec<String> = engine
            .texts
            .scores
            .iter()
            .filter(|(key, _)| super::SungKind::of_key(key) == Some(super::SungKind::Hymn))
            .flat_map(|(key, tunes)| {
                let text = engine.texts.get(key);
                tunes
                    .iter()
                    .filter(|(_, score)| super::SungKind::Hymn.span(text, score.words()) != Some(ScoreSpan::WholeHymn))
                    .map(move |(tune, _)| format!("{key}/{tune}"))
            })
            .collect();
        assert!(partial.is_empty(), "hymn scores setting only part of the hymn: {partial:?}");
    }
}
