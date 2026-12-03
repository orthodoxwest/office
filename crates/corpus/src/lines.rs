//! The corpus line grammar every renderer understands:
//!
//! ```text
//! !Isaiah 55:1          a scripture reference
//! [section: Part II]    a canticle section break
//! V. O God, make speed  a versicle, response, or blessing sigil
//! 1. Be merciful * unto us
//!                       a psalm verse: optional number, " * " mediant
//! Glory be to the Father, …
//! as it was in the beginning, …
//!                       the two-line Gloria Patri
//! /:Said kneeling.:/    a hymn-embedded rubric; delimiters are markup
//! [Ad Laudes]           a bracketed title artifact, dropped
//! ```

/// One item of a parsed psalm or canticle body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PsalmItem {
    /// A (possibly numbered) verse, split at its " * " mediant; `second` is
    /// empty when the line has no mediant.
    Verse { number: String, first: String, second: String },
    /// A canticle section break.
    Section { heading: String },
    /// The two-line Gloria Patri, left unsplit; `second` is empty when the
    /// closing "as it was…" line is missing.
    Gloria { first: String, second: String },
}

/// A parsed psalm or canticle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PsalmText {
    /// The title block's name line ("Psalm 67", "The Song of Moses").
    pub title: String,
    pub scripture_ref: String,
    pub items: Vec<PsalmItem>,
}

/// Parses a psalm or canticle body. The title block — everything above the
/// first blank line or numbered verse — is dropped except for its name and a
/// "!" scripture reference. A "Glory be…" line opens a Gloria that the next "as it was…"
/// line closes; anything else intervening leaves it open where it stands.
pub fn parse_psalm(text: &str) -> PsalmText {
    parse_psalm_lines(text).0
}

/// The source line (split on '\n') of each verse `parse_psalm` yields, in order.
pub fn psalm_verse_lines(text: &str) -> Vec<usize> {
    let (parsed, lines) = parse_psalm_lines(text);
    parsed.items.iter().zip(lines).filter(|(item, _)| matches!(item, PsalmItem::Verse { .. })).map(|(_, line)| line).collect()
}

/// The parse, with the source line on which each item begins.
fn parse_psalm_lines(text: &str) -> (PsalmText, Vec<usize>) {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut parsed = PsalmText::default();
    let mut item_lines = Vec::new();
    let mut content_start = lines.len();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if split_leading_verse_number(trimmed).2 {
            content_start = i;
            break;
        }
        if trimmed.is_empty() {
            content_start = i + 1;
            break;
        }
        if let Some(r) = trimmed.strip_prefix('!') {
            parsed.scripture_ref = r.to_string();
        } else if parsed.title.is_empty() {
            parsed.title = trimmed.to_string();
        }
    }

    let mut gloria: Option<usize> = None;
    for (n, line) in lines.iter().enumerate().skip(content_start) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(heading) = section_heading(line) {
            gloria = None;
            parsed.items.push(PsalmItem::Section { heading: heading.to_string() });
            item_lines.push(n);
            continue;
        }
        if let Some(i) = gloria.take()
            && line.to_lowercase().starts_with("as it was")
        {
            if let PsalmItem::Gloria { second, .. } = &mut parsed.items[i] {
                *second = line.to_string();
            }
            continue;
        }
        if line.starts_with("Glory be") {
            parsed.items.push(PsalmItem::Gloria { first: line.to_string(), second: String::new() });
            item_lines.push(n);
            gloria = Some(parsed.items.len() - 1);
            continue;
        }
        let (number, body, _) = split_leading_verse_number(line);
        let (first, second) = body.split_once(" * ").unwrap_or((body, ""));
        parsed.items.push(PsalmItem::Verse { number: number.to_string(), first: first.to_string(), second: second.to_string() });
        item_lines.push(n);
    }
    (parsed, item_lines)
}

/// A "[section: Heading]" canticle break.
pub fn section_heading(line: &str) -> Option<&str> {
    let inner = line.strip_prefix("[section:")?.strip_suffix(']')?;
    Some(inner.trim())
}

/// Peels a leading verse number ("2. Text" or Benedicite-style "2 Text"),
/// at most three digits.
pub fn split_leading_verse_number(line: &str) -> (&str, &str, bool) {
    let b = line.as_bytes();
    let i = b.iter().take_while(|c| c.is_ascii_digit()).count();
    if i == 0 || i > 3 {
        return ("", line, false);
    }
    if i + 1 < b.len() && b[i] == b'.' && b[i + 1] == b' ' {
        return (&line[..i], line[i + 2..].trim(), true);
    }
    if i < b.len() && b[i] == b' ' {
        return (&line[..i], line[i + 1..].trim(), true);
    }
    ("", line, false)
}

/// The kind of one line of a liturgical block (collects, chapters, prayers,
/// blessings, preces, Marian antiphons).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// An ordinary line; the corpus hard-wraps prose at sense lines.
    Prose,
    /// A blank separator line.
    Gap,
    /// A "!" reference line.
    ScriptureRef,
    /// A "~" patristic lesson attribution line.
    LessonAttribution,
    Versicle,
    Response,
    Blessing,
    /// An "All: " line, spoken by everyone together.
    All,
}

/// One parsed line of a block. `offset` is the byte offset of `text` in the
/// parsed string, so spoken and silent spans can be mapped back onto it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockLine {
    pub kind: BlockKind,
    pub text: String,
    pub offset: usize,
}

const BLOCK_SIGILS: [(&str, BlockKind); 4] =
    [("V. ", BlockKind::Versicle), ("R. ", BlockKind::Response), ("Blessing. ", BlockKind::Blessing), ("All: ", BlockKind::All)];

/// Parses a liturgical block into classified lines. Bracketed title artifacts
/// ("[Ad Laudes]") are dropped.
pub fn parse_block(text: &str) -> Vec<BlockLine> {
    let mut parsed = Vec::new();
    let mut offset = 0;
    for raw in text.split('\n') {
        let line_start = offset;
        offset += raw.len() + 1;
        let line = raw.trim();
        if line.is_empty() {
            parsed.push(BlockLine { kind: BlockKind::Gap, text: String::new(), offset: line_start });
            continue;
        }
        let start = line_start + raw.find(line).unwrap_or(0);
        if line.starts_with('[') && line.ends_with(']') && line.len() >= 2 && line[1..line.len() - 1].contains(' ') {
            continue;
        }
        if let Some(r) = line.strip_prefix('!') {
            parsed.push(BlockLine { kind: BlockKind::ScriptureRef, text: r.to_string(), offset: start + 1 });
            continue;
        }
        if let Some(a) = line.strip_prefix('~') {
            let trimmed = a.trim_start();
            let lead = a.len() - trimmed.len();
            parsed.push(BlockLine { kind: BlockKind::LessonAttribution, text: trimmed.to_string(), offset: start + 1 + lead });
            continue;
        }
        if let Some((prefix, kind)) = BLOCK_SIGILS.iter().find(|(p, _)| line.starts_with(p)) {
            parsed.push(BlockLine { kind: *kind, text: line[prefix.len()..].to_string(), offset: start + prefix.len() });
            continue;
        }
        parsed.push(BlockLine { kind: BlockKind::Prose, text: line.to_string(), offset: start });
    }
    parsed
}

/// A parsed hymn: its Latin incipit, when the source carries one, and its
/// stanzas.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hymn {
    pub title: String,
    pub stanzas: Vec<Vec<String>>,
}

/// Peels a hymn's Latin incipit: a single line standing alone above a blank
/// line. A multi-line first block, or a /:rubric:/, is left in the body.
pub fn split_hymn_title(text: &str) -> (&str, &str) {
    let Some((first, rest)) = text.split_once("\n\n") else { return ("", text) };
    let first = first.trim();
    if first.contains('\n') || hymn_rubric_text(first).is_some() {
        return ("", text);
    }
    (first, rest.trim())
}

/// Parses a hymn into its title and blank-line-separated stanzas.
pub fn parse_hymn(text: &str) -> Hymn {
    let (title, body) = split_hymn_title(text.trim());
    let mut parsed = Hymn { title: title.to_string(), stanzas: Vec::new() };
    let mut stanza: Vec<String> = Vec::new();
    for line in body.split('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !stanza.is_empty() {
                parsed.stanzas.push(std::mem::take(&mut stanza));
            }
        } else {
            stanza.push(trimmed.to_string());
        }
    }
    if !stanza.is_empty() {
        parsed.stanzas.push(stanza);
    }
    parsed
}

/// A hymn's stanzas as sung, each one line of words: rubric stanzas left out, a closing Amen
/// joined to the stanza before it.
pub fn hymn_sung_stanzas(text: &str) -> Vec<String> {
    let mut stanzas: Vec<String> =
        parse_hymn(text).stanzas.iter().filter(|s| hymn_rubric_stanza(s).is_none()).map(|s| s.join(" ")).collect();
    let is_amen = |s: &str| s.trim().trim_end_matches(['.', '!', ' ']).eq_ignore_ascii_case("amen");
    if stanzas.len() > 1 && stanzas.last().is_some_and(|s| is_amen(s)) {
        let amen = stanzas.pop().unwrap_or_default();
        if let Some(last) = stanzas.last_mut() {
            last.push(' ');
            last.push_str(&amen);
        }
    }
    stanzas
}

/// The rubrics said before each of a hymn's sung stanzas ([`hymn_sung_stanzas`], one entry to a
/// stanza): a rubric stanza's instructions go with the stanza after it, and a rubric standing
/// for the title with the first.
pub fn hymn_sung_stanza_rubrics(text: &str) -> Vec<Vec<String>> {
    let hymn = parse_hymn(text);
    let mut pending: Vec<String> = hymn_rubric_text(&hymn.title).map(str::to_string).into_iter().collect();
    let mut rubrics = Vec::new();
    for stanza in &hymn.stanzas {
        match hymn_rubric_stanza(stanza) {
            Some(lines) => pending.extend(lines.into_iter().map(str::to_string)),
            None => rubrics.push(std::mem::take(&mut pending)),
        }
    }
    rubrics.truncate(hymn_sung_stanzas(text).len());
    rubrics
}

/// A Marian antiphon's sung part: its text up to the first blank line, before its ℣.
pub fn marian_antiphon_part(text: &str) -> &str {
    let text = text.trim_start();
    text.split_once("\n\n").map_or(text, |(antiphon, _)| antiphon).trim_end()
}

/// The instruction inside a /:...:/ hymn rubric, delimiters stripped.
pub fn hymn_rubric_text(line: &str) -> Option<&str> {
    let s = line.trim();
    if s.len() < 4 {
        return None;
    }
    let inner = s.strip_prefix("/:")?.strip_suffix(":/")?.trim();
    (!inner.is_empty()).then_some(inner)
}

/// The instructions of a stanza whose every line is a /:...:/ rubric.
pub fn hymn_rubric_stanza(stanza: &[String]) -> Option<Vec<&str>> {
    if stanza.is_empty() {
        return None;
    }
    stanza.iter().map(|l| hymn_rubric_text(l)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verse(number: &str, first: &str, second: &str) -> PsalmItem {
        PsalmItem::Verse { number: number.into(), first: first.into(), second: second.into() }
    }

    #[test]
    fn psalms_and_canticles() {
        let psalm = parse_psalm(
            "Psalm 67\n!Deus misereatur\n\n1. God be merciful unto us * and bless us.\n2 O ye Angels of the Lord, bless ye the Lord.\n\
             An unnumbered line * with a mediant.\nGlory be to the Father, and to the Son,\n\
             as it was in the beginning, is now, and ever shall be.\n",
        );
        assert_eq!(psalm.scripture_ref, "Deus misereatur");
        assert_eq!(
            psalm.items,
            vec![
                verse("1", "God be merciful unto us", "and bless us."),
                verse("2", "O ye Angels of the Lord, bless ye the Lord.", ""),
                verse("", "An unnumbered line", "with a mediant."),
                PsalmItem::Gloria {
                    first: "Glory be to the Father, and to the Son,".into(),
                    second: "as it was in the beginning, is now, and ever shall be.".into()
                },
            ]
        );
        let psalm = parse_psalm(
            "Song of the Three Children\n\n1. O all ye Works of the Lord.\n[section: The Second Part]\n2. O ye Angels of the Lord.\n",
        );
        assert_eq!(psalm.scripture_ref, "");
        assert_eq!(psalm.items.len(), 3);
        assert_eq!(psalm.items[1], PsalmItem::Section { heading: "The Second Part".into() });
        // A dangling Gloria stays in place.
        let psalm = parse_psalm("Psalm 1\n\nGlory be to the Father,\n1. Blessed is the man.\n");
        assert_eq!(
            psalm.items,
            vec![
                PsalmItem::Gloria { first: "Glory be to the Father,".into(), second: String::new() },
                verse("1", "Blessed is the man.", "")
            ]
        );
    }

    #[test]
    fn block_lines_and_offsets() {
        let block = parse_block(
            "[Ad Laudes]\n!Romans 13\nProse one,\nprose two.\n\nV. O Lord, hear my prayer.\nR. And let my cry come unto thee.\n\
             All: Kyrie, eleison.\nBlessing. May the Lord bless us.\n",
        );
        use BlockKind::*;
        let kinds: Vec<BlockKind> = block.iter().map(|l| l.kind).collect();
        assert_eq!(kinds, vec![ScriptureRef, Prose, Prose, Gap, Versicle, Response, All, Blessing, Gap]);
        assert_eq!(block[0].text, "Romans 13");
        assert_eq!(block[4].text, "O Lord, hear my prayer.");
        assert_eq!(block[6].text, "Kyrie, eleison.");
        assert_eq!(block[7].text, "May the Lord bless us.");
        // Offsets point at their text in the source (voice spans depend on it).
        let source = "  Let us pray.\n\n\tV. O Lord, hear my prayer.\n!Psalm 102\n~Sermon by S. Leo\n";
        for line in parse_block(source).iter().filter(|l| l.kind != BlockKind::Gap) {
            assert_eq!(&source[line.offset..line.offset + line.text.len()], line.text);
        }
        let attr = parse_block("~Sermon by S. Leo\nBody.");
        assert_eq!(attr[0].kind, LessonAttribution);
        assert_eq!(attr[0].text, "Sermon by S. Leo");
    }

    #[test]
    fn a_hymns_rubrics_go_with_the_stanza_they_precede() {
        let text = "Ave, maris stella\n\n/:Kneel.:/\n\nStar of ocean.\n\nMother of God.\n\n/:Stand and bow.:/\n\nGlory be.\n\nAmen.";
        assert_eq!(hymn_sung_stanzas(text), ["Star of ocean.", "Mother of God.", "Glory be. Amen."]);
        assert_eq!(hymn_sung_stanza_rubrics(text), [vec!["Kneel."], vec![], vec!["Stand and bow."]]);
    }

    #[test]
    fn hymn_titles_and_rubrics() {
        let titled = parse_hymn(
            "Te lucis ante terminum\n\nTo thee, before the close of day,\nCreator of the world, we pray.\n\nFrom all ill dreams defend our eyes.\n",
        );
        assert_eq!(titled.title, "Te lucis ante terminum");
        assert_eq!(titled.stanzas.len(), 2);
        assert_eq!(titled.stanzas[0], ["To thee, before the close of day,", "Creator of the world, we pray."]);
        let peeled =
            parse_hymn("To thee, before the close of day,\nCreator of the world, we pray.\n\nFrom all ill dreams defend our eyes.\n");
        assert_eq!(peeled.title, "");
        assert_eq!(peeled.stanzas.len(), 2);
        assert_eq!(peeled.stanzas[0][0], "To thee, before the close of day,");
        let single = parse_hymn("O Trinity of blessed light.\n");
        assert_eq!((single.title.as_str(), single.stanzas.len(), single.stanzas[0].len()), ("", 1, 1));
        for (line, want) in [
            (
                "/:The first stanza of the following hymn is said kneeling.:/",
                Some("The first stanza of the following hymn is said kneeling."),
            ),
            ("  /:Stand and bow.:/  ", Some("Stand and bow.")),
            ("/:  Said kneeling.  :/", Some("Said kneeling.")),
            ("/::/", None),
            ("/:   :/", None),
            (":/not a rubric/:", None),
            ("The first stanza is said kneeling.", None),
            ("/:unterminated", None),
        ] {
            assert_eq!(hymn_rubric_text(line), want, "{line}");
        }
        let rubric = "/:The first stanza of the following hymn is said kneeling.:/";
        let peeled = parse_hymn(&format!("{rubric}\n\nStar of ocean fairest,\nMother, God who barest.\n"));
        assert_eq!(peeled.title, "");
        assert_eq!(peeled.stanzas[0][0], rubric);
        let titled = parse_hymn(&format!("Ave, maris stella\n\n{rubric}\n\nStar of ocean fairest,\nMother, God who barest.\n"));
        assert_eq!(titled.title, "Ave, maris stella");
        assert_eq!(titled.stanzas[0][0], rubric);
        assert_eq!(hymn_rubric_stanza(&peeled.stanzas[0]), Some(vec!["The first stanza of the following hymn is said kneeling."]));
        assert_eq!(hymn_rubric_stanza(&peeled.stanzas[1]), None);
    }
}
