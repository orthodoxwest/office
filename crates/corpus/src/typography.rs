//! Display typography shared by the web and print renderers: curly quotes for the corpus's
//! typewriter punctuation, en dashes in verse ranges, and the softened ALL-CAPS opening a
//! drop cap takes. Display text only; the corpus itself keeps its plain punctuation.

/// Words that begin with an eliding apostrophe rather than an opening quote.
const ELIDED_WORDS: [&str; 9] = ["mid", "midst", "tis", "twas", "twere", "gainst", "neath", "tween", "twixt"];

// Typography uses Unicode Alphabetic, Uppercase, White_Space, and numeric properties.
fn is_letter(c: char) -> bool {
    c.is_alphabetic()
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || (!c.is_ascii() && c.is_numeric())
}

/// Curly quotes and apostrophes for the corpus's typewriter punctuation, and
/// an en dash between two digits (a verse range).
pub fn typeset(s: &str) -> String {
    if !s.contains(['\'', '"', '-']) {
        return s.to_string();
    }
    let mut b = String::with_capacity(s.len() + 8);
    let mut prev: Option<char> = None;
    for (i, r) in s.char_indices() {
        // The sentinel U+FFFD is neither a letter nor a digit.
        let next = s[i + r.len_utf8()..].chars().next().unwrap_or('\u{FFFD}');
        match r {
            '\'' => {
                let after_word = prev.is_some_and(|p| is_letter(p) || is_digit(p) || is_closing_punct(p));
                if after_word || (is_letter(next) && starts_elision(&s[i + 1..])) {
                    b.push('’');
                } else {
                    b.push('‘');
                }
            }
            '"' => {
                if prev.is_none_or(|p| p.is_whitespace() || is_opening_punct(p)) {
                    b.push('“');
                } else {
                    b.push('”');
                }
            }
            '-' if prev.is_some_and(is_digit) && is_digit(next) => b.push('–'),
            _ => b.push(r),
        }
        prev = Some(r);
    }
    b
}

/// Articles that read with the word after them, so a heading or a name never leaves one at a
/// line's end ("Final Antiphon of / the Blessed Virgin Mary"). Standalone uppercase "A" in a
/// mixed-case title ("St A & St B") is not an article, so "a" binds only in lower case (or in
/// an all-caps heading).
const ARTICLES: [&str; 2] = ["the", "an"];

/// Saint title abbreviations that may carry a period ("St", "St.", "Ss", "Ss.").
const SAINT_ABBREVS: [&str; 2] = ["st", "ss"];

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// A heading's or a name's breaks, for display: the space after each article, saint title
/// abbreviation, or month before its day becomes a no-break space, so a balanced wrap breaks
/// before the short word rather than after it, except a name's first word. Only two words are
/// ever held together: a bound word that another bound word leads into ("the St Raphael") lets
/// go of the one before it, so no chain of three grows too wide for a narrow column at a large
/// text size. "Of" is never bound: a lone "of" at a line's end reads well enough. Every front
/// sets names and headings through it; prayer text, which keeps its own breaks, never does.
pub fn keep_together(s: &str) -> String {
    if !s.contains(' ') {
        return s.to_string();
    }
    let words: Vec<&str> = s.split(' ').collect();
    let is = |w: &str, set: &[&str]| set.iter().any(|b| w.eq_ignore_ascii_case(b));
    let all_caps = s.chars().any(is_letter) && s.chars().filter(|&c| is_letter(c)).all(char::is_uppercase);
    let mut bound: Vec<bool> = words
        .windows(2)
        .enumerate()
        .map(|(i, pair)| {
            let (word, next) = (pair[0], pair[1]);
            let lead = word.trim_start_matches(['(', '“', '‘', '"', '\'']);
            let abbrev = lead.trim_end_matches('.');
            let binds_word = is(lead, &ARTICLES) || lead == "a" || (all_caps && lead == "A") || is(abbrev, &SAINT_ABBREVS);
            // A name's first word ("The", "St") ends a line alone only where the next word
            // cannot share its line: there, binding the two would only push them past a narrow
            // column ("St Benedict, Abbot" at a phone's largest text).
            !next.is_empty() && ((i > 0 && binds_word) || (MONTHS.contains(&lead) && next.starts_with(|c: char| c.is_ascii_digit())))
        })
        .collect();
    for i in 1..bound.len() {
        if bound[i] && bound[i - 1] {
            bound[i - 1] = false;
        }
    }
    let mut out = String::with_capacity(s.len() + 8);
    for (i, word) in words.iter().enumerate() {
        out.push_str(word);
        if let Some(&b) = bound.get(i) {
            out.push(if b { '\u{a0}' } else { ' ' });
        }
    }
    out
}

fn starts_elision(rest: &str) -> bool {
    let end = rest.find(|c: char| !is_letter(c)).unwrap_or(rest.len());
    ELIDED_WORDS.contains(&rest[..end].to_lowercase().as_str())
}

fn is_opening_punct(c: char) -> bool {
    "([{‘“—–-/".contains(c)
}

fn is_closing_punct(c: char) -> bool {
    ".,;:!?)]}’”".contains(c)
}

/// Names that keep their capital when an opening's ALL-CAPS run is softened:
/// "MY GOD, my God" → "My God, my God", "IN JEWRY is God known" → "In Jewry".
const PROPER_IN_OPENINGS: &[&str] = &["LORD", "GOD", "JEWRY", "ISRAEL", "JACOB", "SION", "JERUSALEM", "DAVID", "CHRIST", "JESUS"];

/// Sentence-cases a leading run of ALL-CAPS words so a drop cap takes only the
/// initial: "GOD be merciful" → "God be merciful", "MY SOUL cleaveth" →
/// "My soul cleaveth". The Psalter sets its first two words in capitals; only
/// the first keeps one, since a title-cased second word ("My Soul", "It Is")
/// reads as a misprint beside the ornamented initial. A single capital ("O",
/// "I") is a whole word and stays as it is, and names keep their capital.
pub fn soften_drop_cap_opening(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut changed = false;
    let mut rest = s;
    let mut first_word = true;
    loop {
        let ws = rest.len() - rest.trim_start().len();
        out.push_str(&rest[..ws]);
        rest = &rest[ws..];
        if rest.is_empty() {
            break;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let word = &rest[..end];
        let letter_end = word.char_indices().rev().find(|(_, c)| is_letter(*c)).map_or(0, |(i, c)| i + c.len_utf8());
        if letter_end == 0 {
            out.push_str(rest);
            return out;
        }
        let (letters, trail) = word.split_at(letter_end);
        if !letters.chars().all(|c| is_letter(c) && c.is_uppercase()) {
            out.push_str(rest);
            return out;
        }
        if letters.chars().count() >= 2 {
            let mut chars = letters.chars();
            let keep_initial = first_word || PROPER_IN_OPENINGS.contains(&letters);
            let initial = chars.next().expect("non-empty");
            if keep_initial {
                out.push(initial);
            } else {
                out.extend(initial.to_lowercase());
            }
            for c in chars {
                // Use Unicode simple lowercase, mapping one character to one character.
                let mut lower = c.to_lowercase();
                match (lower.next(), lower.next()) {
                    (Some(l), None) => out.push(l),
                    _ => out.push(c),
                }
            }
            out.push_str(trail);
            changed = true;
        } else {
            out.push_str(word);
        }
        first_word = false;
        rest = &rest[end..];
    }
    if changed { out } else { s.to_string() }
}

#[cfg(test)]
mod keep_together_tests {
    use super::*;

    #[test]
    fn names_and_headings_keep_their_short_words_with_what_follows() {
        let nb = |s: &str| s.replace('_', "\u{a0}");
        assert_eq!(keep_together("Final Antiphon of the Blessed Virgin Mary"), nb("Final Antiphon of the_Blessed Virgin Mary"));
        assert_eq!(keep_together("Translation of St Raphael of Brooklyn"), nb("Translation of St_Raphael of Brooklyn"));
        // Never three words in one piece: a chain lets go of its first link.
        assert_eq!(keep_together("Friday of the Preparation"), nb("Friday of the_Preparation"));
        assert_eq!(keep_together("Feast of the St Raphael Icon"), nb("Feast of the St_Raphael Icon"));
        assert_eq!(keep_together("Sunday within the Octave of Corpus Christi"), nb("Sunday within the_Octave of Corpus Christi"));
        assert_eq!(keep_together("Everyone keeps it on March 21."), nb("Everyone keeps it on March_21."));
        assert_eq!(keep_together("THE SONG OF THE BLESSED VIRGIN MARY"), nb("THE SONG OF THE_BLESSED VIRGIN MARY"));
        // A name's first word is left free, where binding it buys nothing.
        assert_eq!(keep_together("The Transfiguration of Our Lord"), "The Transfiguration of Our Lord");
        assert_eq!(keep_together("St Benedict, Abbot"), "St Benedict, Abbot");
        assert_eq!(keep_together("December 25, 2026"), nb("December_25, 2026"));
        // A word that only begins like one is left alone, and so is the last word.
        assert_eq!(keep_together("Theophany Stephen of"), "Theophany Stephen of");
        assert_eq!(keep_together("Lauds"), "Lauds");
        assert_eq!(keep_together("Commemoration of All the Faithful Departed"), nb("Commemoration of All the_Faithful Departed"));
        // Standalone uppercase "A" in mixed-case titles is not an indefinite article; lowercase "a"
        // and all-caps headings bind. Periods attach only to saint abbreviations, never articles or months.
        assert_eq!(keep_together("St A & St B"), nb("St A & St_B"));
        assert_eq!(keep_together("Office of a Confessor"), nb("Office of a_Confessor"));
        assert_eq!(keep_together("THE FEAST OF A MARTYR"), nb("THE FEAST OF A_MARTYR"));
        assert_eq!(keep_together("Translation of St. Raphael"), nb("Translation of St._Raphael"));
        assert_eq!(keep_together("Translation of Ss. Peter & Paul"), nb("Translation of Ss._Peter & Paul"));
        assert_eq!(keep_together("End of the. Next"), "End of the. Next");
        assert_eq!(keep_together("End of a. Next"), "End of a. Next");
        assert_eq!(keep_together("Kept in May. 21 days later"), "Kept in May. 21 days later");
    }
}
