//! Text-corpus lints: mechanical findings fail `make check`; advisory ones are heuristics for a
//! human eye.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::LazyLock;

use calendar::DataSource;
use data_format::quote;
use regex::Regex;

use super::trim_index_suffix;

/// One lint hit: a corpus key (or a file path for non-corpus findings).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFinding {
    pub key: String,
    pub class: &'static str,
    pub detail: String,
}

#[derive(Default)]
pub struct LintReport {
    pub mechanical: Vec<LintFinding>,
    pub advisory: Vec<LintFinding>,
}

/// Distinctly Latin tokens; an entry is flagged only for two or more.
const LATIN_WORDS: [&str; 21] = [
    "saecula",
    "saeculorum",
    "saeculi",
    "domine",
    "dominus",
    "dominum",
    "domini",
    "deus",
    "deum",
    "nobis",
    "omnia",
    "semper",
    "sancto",
    "sancti",
    "spiritui",
    "misericordia",
    "peccata",
    "caeli",
    "terrae",
    "eleison",
    "oremus",
];

static WORD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z]+").expect("valid regex"));
/// A word, a space, then punctuation that closes a clause: a transcription slip
/// ("vex my soul ; for"). An ellipsis ("thee ... liveth") is not one.
static SPACED_PUNCTUATION_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\w’”)] [,;:.?!](\s|$)").expect("valid regex"));
/// A scripture reference in the Diurnal's style: "Ecclus. 50:6, 7", "Rom. 13:12",
/// "Gal. 4:31-5:1", "Rev. 5:11, 12; 7:10". The verses follow a chapter after a
/// colon; a list takes a space after each comma; chapters are parted by "; ".
/// At Matins the Breviary sometimes divides one verse between two lessons
/// (e.g. Isa. 11:4a and 4b) or starts midway through it (Isa. 13:22b).
static SCRIPTURE_REF_RE: LazyLock<Regex> = LazyLock::new(|| {
    let verse = r"[0-9]+[ab]?";
    let range = format!(r"{verse}(?:-{verse})?");
    let list = format!(r"(?:, {range})*");
    let first = format!(r"[0-9]+:{verse}(?:-(?:[0-9]+:)?{verse})?{list}");
    Regex::new(&format!(r"^(?<book>(?:[1-4] )?[A-Z][a-z]+\.?) (?<cites>{first}(?:; [0-9]+:{range}{list})*)$")).expect("valid regex")
});
static VERSE_RANGE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[:, ])([0-9]+)[ab]?-([0-9]+)[ab]?(?:$|[,;])").expect("valid regex"));
/// Each book as the Monastic Diurnal names it over a chapter or canticle: a
/// point after an abbreviation, and the short books written out. Ecclesiasticus
/// is "Ecclus." pending the ruling asked in #694 ("Ecclus." or "Sir.").
const SCRIPTURE_BOOKS: [&str; 74] = [
    "Gen.", "Exod.", "Lev.", "Num.", "Deut.", "Josh.", "Judg.", "Ruth", "1 Sam.", "2 Sam.", "1 Kings", "2 Kings", "1 Chron.", "2 Chron.",
    "1 Chr.", "2 Chr.", "Ezra", "Neh.", "Tobit", "Judith", "Esther", "Job", "Prov.", "Eccles.", "Cant.", "Wisdom", "Ecclus.", "Isa.",
    "Jer.", "Lam.", "Bar.", "Ezek.", "Dan.", "Hosea", "Joel", "Amos", "Obad.", "Jonah", "Mic.", "Nah.", "Hab.", "Zeph.", "Hag.", "Zech.",
    "Mal.", "1 Macc.", "2 Macc.", "Matt.", "Mark", "Luke", "John", "Acts", "Rom.", "1 Cor.", "2 Cor.", "Gal.", "Ephes.", "Phil.", "Col.",
    "1 Thess.", "2 Thess.", "1 Tim.", "2 Tim.", "Titus", "Philem.", "Heb.", "James", "1 Pet.", "2 Pet.", "1 John", "2 John", "3 John",
    "Jude", "Rev.",
];
static INDEXED_ANTIPHON_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/psalm-antiphon(-[0-9]+)?$").expect("valid regex"));

/// Scans the corpus (and the chant scores) for formatting and content
/// anomalies.
pub fn lint(src: &dyn DataSource) -> Result<LintReport, String> {
    let texts = office::texts::load_texts(src).map_err(|e| format!("loading texts: {e}"))?;
    let entries = texts.entries();
    let mut r = LintReport::default();
    for (key, text) in &entries {
        lint_mechanical(&mut r, key, text);
        lint_latin(&mut r, key, text);
        lint_truncation(&mut r, key, text);
        lint_unpointed_antiphon(&mut r, key, text);
    }
    lint_duplicate_candidates(&mut r, &entries);
    lint_near_duplicates(&mut r, &entries);
    lint_missing_lesson_attributions(&mut r, src)?;
    // Every advisory finding, ordered totally (one key can carry several
    // findings of a class).
    r.advisory.sort_by(|a, b| a.class.cmp(b.class).then_with(|| a.key.cmp(&b.key)).then_with(|| a.detail.cmp(&b.detail)));
    lint_chant_orphans(&mut r, src);
    Ok(r)
}

fn lint_duplicate_candidates(r: &mut LintReport, entries: &BTreeMap<&str, &str>) {
    let mut by_text: HashMap<&str, Vec<&str>> = HashMap::new();
    for (key, text) in entries {
        if text.len() >= 20 {
            by_text.entry(text).or_default().push(key);
        }
    }
    for duplicates in by_text.values().filter(|d| d.len() >= 2) {
        r.advisory.push(LintFinding {
            key: duplicates[0].to_string(),
            class: "duplicate-candidate",
            detail: format!("identical concrete entries: {}", duplicates[1..].join(", ")),
        });
    }
}

fn lint_mechanical(r: &mut LintReport, key: &str, text: &str) {
    let mut add = |class: &'static str, detail: String| r.mechanical.push(LintFinding { key: key.to_string(), class, detail });
    for c in text.chars() {
        let detail = match c {
            '\u{FFFD}' => "contains U+FFFD replacement character".to_string(),
            '\u{A0}' => "contains non-breaking space".to_string(),
            c if c < '\u{20}' && c != '\n' => format!("contains control character U+{:04X}", c as u32),
            _ => continue,
        };
        add("control-char", detail);
        break; // one finding per entry is enough
    }
    if let Some(i) = text.split('\n').position(|l| l.contains("  ")) {
        add("double-space", format!("line {} has doubled spaces", i + 1));
    }
    if let Some(i) = text.split('\n').position(|l| l != l.trim_end_matches([' ', '\t'])) {
        add("trailing-space", format!("line {} has trailing whitespace", i + 1));
    }
    if let Some(m) = SPACED_PUNCTUATION_RE.find(text) {
        add("space-before-punctuation", format!("space before punctuation in {}", quote(m.as_str().trim_end())));
    }
    if text.contains("**") {
        add("asterisk", "contains doubled asterisk".into());
    }
    if text.contains("\\n") {
        add("escape-sequence", "contains literal \\n escape".into());
    }
    if text.contains('`') {
        add("backtick", "contains backtick (use apostrophe)".into());
    }
    for line in text.split('\n') {
        let trimmed = line.trim();
        if let Some(cite) = trimmed.strip_prefix('!')
            && let Some(problem) = scripture_ref_problem(cite)
        {
            add("scripture-ref", format!("{} {problem}", quote(cite)));
        }
        if let Some(attr) = trimmed.strip_prefix('~') {
            let attr = attr.trim();
            if attr.is_empty() {
                add("lesson-attribution", "empty lesson attribution after ~".into());
            } else if attr.starts_with("SOURCE:") {
                add("lesson-attribution", "lesson attribution must not start with SOURCE:".into());
            }
        }
    }
}

/// Why a scripture reference departs from the Diurnal's style (#694), if it does.
fn scripture_ref_problem(r: &str) -> Option<&'static str> {
    let Some(m) = SCRIPTURE_REF_RE.captures(r) else {
        return Some("is not written as Book chapter:verse, with \", \" between verses and \"; \" between chapters");
    };
    if !SCRIPTURE_BOOKS.contains(&&m["book"]) {
        return Some("names its book otherwise than the Diurnal");
    }
    // The Diurnal lists two verses ("6, 7") and ranges only three or more ("1-3").
    let pair = VERSE_RANGE_RE.captures_iter(&m["cites"]).any(|c| c[1].parse::<u32>().ok().map(|a| a + 1) == c[2].parse().ok());
    pair.then_some("joins two verses with a hyphen; the Diurnal lists them (\"6, 7\")")
}

/// Indexed psalm antiphons normally carry a pointing asterisk.
fn lint_unpointed_antiphon(r: &mut LintReport, key: &str, text: &str) {
    if INDEXED_ANTIPHON_RE.is_match(key) && !text.contains('*') {
        r.advisory.push(LintFinding { key: key.to_string(), class: "unpointed-antiphon", detail: "no pointing asterisk".into() });
    }
}

/// Two or more distinct Latin words, skipping a hymn's title line and
/// canticle section markup.
fn lint_latin(r: &mut LintReport, key: &str, text: &str) {
    let mut seen = BTreeSet::new();
    for (i, line) in text.split('\n').enumerate() {
        if line.trim().starts_with("[section:") || (i == 0 && key.contains("hymn")) {
            continue;
        }
        for w in WORD_RE.find_iter(line) {
            let lw = w.as_str().to_lowercase();
            if LATIN_WORDS.contains(&lw.as_str()) {
                seen.insert(lw);
            }
        }
    }
    if seen.len() >= 2 {
        let words: Vec<String> = seen.into_iter().collect();
        r.advisory.push(LintFinding { key: key.to_string(), class: "latin", detail: format!("Latin words: {}", words.join(", ")) });
    }
}

/// An entry ending in a letter was probably cut off.
fn lint_truncation(r: &mut LintReport, key: &str, text: &str) {
    let chars: Vec<char> = text.trim().chars().collect();
    // The final character is tested with the Unicode Alphabetic property.
    if !chars.last().is_some_and(|c| c.is_alphabetic()) {
        return;
    }
    let tail =
        if chars.len() > 40 { format!("…{}", chars[chars.len() - 40..].iter().collect::<String>()) } else { chars.iter().collect() };
    r.advisory.push(LintFinding { key: key.to_string(), class: "truncated", detail: format!("no terminal punctuation: {}", quote(&tail)) });
}

/// Pairs sharing a slot name whose word sets nearly coincide without being
/// identical: usually one text seeded twice with a transcription slip.
fn lint_near_duplicates(r: &mut LintReport, entries: &BTreeMap<&str, &str>) {
    let mut by_slot: HashMap<&str, Vec<(&str, HashSet<String>)>> = HashMap::new();
    for (key, text) in entries {
        if text.len() < 60 {
            continue;
        }
        let slot = trim_index_suffix(key.rsplit('/').next().unwrap_or(key));
        let words = WORD_RE.find_iter(&text.to_lowercase()).map(|m| m.as_str().to_string()).collect();
        by_slot.entry(slot).or_default().push((key, words));
    }
    for docs in by_slot.values() {
        for (i, (a_key, a)) in docs.iter().enumerate() {
            for (b_key, b) in &docs[i + 1..] {
                if entries[a_key] == entries[b_key] {
                    continue; // identical is intentional reuse
                }
                let inter = a.iter().filter(|w| b.contains(*w)).count();
                let union = a.len() + b.len() - inter;
                let s = if union == 0 { 0.0 } else { inter as f64 / union as f64 };
                if s >= 0.85 {
                    r.advisory.push(LintFinding {
                        key: a_key.to_string(),
                        class: "near-duplicate",
                        detail: format!("differs slightly from {b_key} (similarity {s:.2})"),
                    });
                }
            }
        }
    }
}

/// Psalm and canticle scores with no matching text. Hymn scores are keyed
/// by title slug and not checked.
fn lint_chant_orphans(r: &mut LintReport, src: &dyn DataSource) {
    for category in ["psalms", "canticles"] {
        let Ok(files) = src.walk(&format!("texts/chant/{category}")) else { continue };
        for (rel, _) in files {
            let Some(base) = rel.strip_suffix(".gabc").filter(|b| !b.contains('/')) else { continue };
            if !matches!(src.read(&format!("texts/{category}/{base}.txt")), Ok(Some(_))) {
                r.mechanical.push(LintFinding {
                    key: format!("chant/{category}/{base}.gabc"),
                    class: "gabc-orphan",
                    detail: format!("no matching {category}/{base}.txt"),
                });
            }
        }
    }
}

/// Warns when an opening patristic lesson (`lesson-v`, `lesson-ix`, or
/// `lesson-i` with a `!` Scripture pericope) appears to carry a patristic
/// heading in a `#` comment or prose without a `~` attribution line.
fn lint_missing_lesson_attributions(r: &mut LintReport, src: &dyn DataSource) -> Result<(), String> {
    for (rel, bytes) in src.walk("texts")? {
        let Some(prefix) = rel.strip_prefix("texts/").and_then(|s| s.strip_suffix(".txt")) else { continue };
        if !prefix.starts_with("commons/") && !prefix.starts_with("proper/") {
            continue;
        }
        let Ok(content) = std::str::from_utf8(&bytes) else { continue };
        let mut current: Option<&str> = None;
        let mut has_tilde = false;
        let mut has_scripture = false;
        let mut has_patristic_hint = false;
        let flush = |r: &mut LintReport, slot: Option<&str>, has_tilde: bool, has_scripture: bool, has_patristic_hint: bool| {
            let Some(slot) = slot else { return };
            let opening_patristic =
                slot == "lesson-v" || slot == "lesson-ix" || ((slot == "lesson-i" || slot.starts_with("lesson-i-")) && has_scripture);
            if opening_patristic && !has_tilde && has_patristic_hint {
                r.advisory.push(LintFinding {
                    key: format!("{prefix}/{slot}"),
                    class: "missing-lesson-attribution",
                    detail: "opening patristic lesson lacks a ~ attribution line".into(),
                });
            }
        };
        for raw in content.lines() {
            let line = raw.trim();
            if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                flush(r, current, has_tilde, has_scripture, has_patristic_hint);
                current = Some(sec);
                has_tilde = false;
                has_scripture = false;
                has_patristic_hint = false;
                continue;
            }
            if current.is_none() || line.is_empty() {
                continue;
            }
            if line.starts_with('~') {
                has_tilde = true;
            } else if line.starts_with('!') {
                has_scripture = true;
            } else {
                let check = line.strip_prefix('#').map_or(line, str::trim);
                if line.starts_with('#') && check.starts_with("SOURCE:") {
                    continue;
                }
                let low = check.to_ascii_lowercase();
                if low.contains("sermon by")
                    || low.contains("homily by")
                    || low.contains("from a sermon")
                    || low.contains("from the treatise")
                    || low.contains("treatise of")
                {
                    has_patristic_hint = true;
                }
            }
        }
        flush(r, current, has_tilde, has_scripture, has_patristic_hint);
    }
    Ok(())
}

/// The report, and whether any mechanical finding was present.
pub fn format_lint(r: &LintReport) -> (String, bool) {
    let mut w = String::new();
    let _ = writeln!(w, "=== Mechanical lint: {} finding(s) ===", r.mechanical.len());
    for f in &r.mechanical {
        let _ = writeln!(w, "  [{}] {}: {}", f.class, f.key, f.detail);
    }
    w.push('\n');
    let _ = writeln!(w, "=== Advisory lint: {} finding(s) ===", r.advisory.len());
    if !r.advisory.is_empty() {
        let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
        for f in &r.advisory {
            *classes.entry(f.class).or_default() += 1;
        }
        for (class, n) in classes {
            let _ = writeln!(w, "  {class}: {n}");
        }
        w.push('\n');
        for f in &r.advisory {
            let _ = writeln!(w, "  [{}] {}: {}", f.class, f.key, f.detail);
        }
    }
    w.push('\n');
    (w, !r.mechanical.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mechanical(text: &str) -> Vec<&'static str> {
        let mut r = LintReport::default();
        lint_mechanical(&mut r, "k", text);
        r.mechanical.iter().map(|f| f.class).collect()
    }

    #[test]
    fn space_before_punctuation_is_mechanical() {
        assert_eq!(mechanical("vex my soul ; for I am thy servant."), ["space-before-punctuation"]);
        assert_eq!(mechanical("and we are delivered ."), ["space-before-punctuation"]);
        assert!(mechanical("vex my soul; for I am thy servant.").is_empty());
        assert!(mechanical("Who with thee ... liveth").is_empty());
        assert!(mechanical("bless ye the Lord: * praise him").is_empty());
    }

    #[test]
    fn scripture_refs_take_the_diurnals_style() {
        for good in [
            "Isa. 11:1-4a",
            "Isa. 11:4b-7",
            "Isa. 13:22b-14:1",
            "Isa. 16:3, 4a",
            "Ecclus. 50:6, 7",
            "Rom. 13:12",
            "1 Cor. 6:20",
            "Gal. 4:31-5:1",
            "Rev. 5:11, 12; 7:10",
            "Wisdom 3:1-3",
            "Acts 5:12",
        ] {
            assert_eq!(scripture_ref_problem(good), None, "{good}");
        }
        for bad in [
            "Isa. 11:1-4ab",
            "Isa. 16:3-4a",
            "Isa. 11a:1-4",
            "Rev 7:12",
            "Sir. 24:9",
            "1 Peter 5:8",
            "Col. 3:1,2",
            "Rom. 6:9-10",
            "Isa. 13:22–14:1",
            "Zach. 8:19",
            "Joel 2:12, 13 ",
        ] {
            assert!(scripture_ref_problem(bad).is_some(), "{bad}");
        }
        assert_eq!(mechanical("!Sir 24:9-10\nFrom the beginning."), ["scripture-ref"]);
        assert!(mechanical("!2 John 1:1-5\nThe elder.").is_empty());
        assert!(mechanical("!3 John 1:1-4\nThe elder.").is_empty());
        assert!(mechanical("!Jude 1:1-4\nJude, the servant.").is_empty());
        assert!(mechanical("!Lev. 12:1-8\nAnd the Lord spake.").is_empty());
        assert!(mechanical("!Num. 6:22-27\nAnd the Lord spake.").is_empty());
    }

    #[test]
    fn lesson_attribution_lint_checks() {
        assert_eq!(mechanical("~\nBody."), ["lesson-attribution"]);
        assert_eq!(mechanical("~SOURCE: St. Benedict Breviary\nBody."), ["lesson-attribution"]);
        assert!(mechanical("~Sermon by S. Leo the Great\nBody.").is_empty());
    }
}
