//! Plain-text rendering of a composed hour, for the CLI and the text goldens.

use corpus::lines::{hymn_rubric_stanza, psalm_verse_lines, section_heading, split_leading_verse_number};
use liturgy::{ElementType, OfficeElement, OfficeHour, PostureAnchor, posture_cues_at, split_words};

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// Formats a composed hour. Announced antiphons print only through the
/// mediant; a psalm's opening words that its antiphon has just said are
/// parenthesized under the rubric that explains them.
pub fn format_office_hour(hour: &OfficeHour) -> String {
    let mut b = String::new();
    b.push_str(&hour.hour.to_uppercase());
    b.push('\n');
    let d = hour.date;
    b.push_str(&format!("{}, {} {}, {:04}\n", d.weekday().name(), MONTHS[d.month() as usize - 1], d.day(), d.year()));
    if !hour.feast.is_empty() {
        b.push_str(&hour.feast);
        b.push('\n');
    }
    b.push_str(&format!("Season: {} | Color: {}\n", hour.season.map_or("", |s| s.as_str()), hour.color.map_or("", |c| c.as_str())));
    b.push_str(&"=".repeat(60));
    b.push_str("\n\n");
    for section in &hour.sections {
        for elem in &section.elements {
            let rubric = elem.unrepeated_rubric();
            if !rubric.is_empty() {
                b.push_str(&rubric.iter().map(|r| r.text.as_str()).collect::<String>());
                b.push_str("\n\n");
            }
            if !elem.label.is_empty() {
                // The Latin incipit rides on the label line.
                let mut label = elem.label.clone();
                if !elem.incipit.is_empty() {
                    label.push_str(" · ");
                    label.push_str(&elem.incipit);
                }
                b.push_str(&format!("--- {label} ---\n"));
            }
            let text = if elem.kind == ElementType::CorporateLordPrayer {
                corporate_lord_prayer_text(elem)
            } else if !elem.postures.is_empty() {
                posture_text(elem, &unrepeated_text(elem))
            } else if elem.unrepeated.is_some() {
                unrepeated_text(elem)
            } else {
                elem.display_text()
            };
            let text = if elem.kind.is_psalmody() {
                section_headings(&text)
            } else if elem.kind == ElementType::Lesson {
                lesson_attributions(&text)
            } else if elem.kind == ElementType::Hymn {
                hymn_rubrics(&text)
            } else {
                text
            };
            if !text.is_empty() {
                b.push_str(&text);
                b.push_str("\n\n");
            }
        }
    }
    b
}

/// Formats embedded `/:...:/` hymn rubric stanzas as bracketed instructions in
/// plain text, matching inline posture cues like `[Bow.]`.
fn hymn_rubrics(text: &str) -> String {
    if !text.contains("/:") {
        return text.to_string();
    }
    text.split("\n\n")
        .map(|block| {
            let lines: Vec<String> = block.split('\n').map(str::to_string).collect();
            match hymn_rubric_stanza(&lines) {
                Some(rubrics) => rubrics.into_iter().map(|r| format!("[{r}]")).collect::<Vec<_>>().join("\n"),
                None => block.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Strips the leading `~` sigil from patristic attribution lines so plain text
/// prints them cleanly on their own line.
fn lesson_attributions(text: &str) -> String {
    if !text.contains('~') {
        return text.to_string();
    }
    text.split('\n')
        .map(|line| line.trim_start().strip_prefix('~').map_or_else(|| line.to_string(), |rest| rest.trim_start().to_string()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Print canticle headings and scripture references without the corpus markers.
fn section_headings(text: &str) -> String {
    if !text.contains("[section:") && !text.contains('!') {
        return text.to_string();
    }
    text.split('\n')
        .map(|line| section_heading(line.trim()).or_else(|| line.strip_prefix('!')).unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A psalm's text with the opening words its antiphon has just said in
/// parentheses.
fn unrepeated_text(elem: &OfficeElement) -> String {
    let Some(u) = &elem.unrepeated else { return elem.text.clone() };
    let mut lines: Vec<String> = elem.text.split('\n').map(str::to_string).collect();
    if let Some(&i) = psalm_verse_lines(&elem.text).first() {
        let line = &lines[i];
        let start = line.find(split_leading_verse_number(line.trim()).1).unwrap_or(0);
        let (unsaid, rest, _) = split_words(&line[start..], u.words);
        lines[i] = format!("{}({unsaid}){rest}", &line[..start]);
    }
    lines.join("\n")
}

/// A psalm, canticle or doxology with its posture cues bracketed: after the
/// " * " mediant, or before the verse's words, past its number.
fn posture_text(elem: &OfficeElement, text: &str) -> String {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let verses: Vec<usize> =
        if elem.kind.is_psalmody() { psalm_verse_lines(text) } else { (0..lines.len()).filter(|&i| !lines[i].trim().is_empty()).collect() };
    let bracketed = |cues: Vec<&str>| cues.iter().map(|c| format!("[{c}]")).collect::<Vec<_>>().join(" ");
    for (n, &i) in verses.iter().enumerate() {
        let after = bracketed(posture_cues_at(&elem.postures, PostureAnchor::AfterMediant(n)).collect());
        if !after.is_empty() {
            lines[i] = match lines[i].split_once(" * ") {
                Some((first, second)) => format!("{first} * {after} {second}"),
                None => format!("{} {after}", lines[i].trim_end()),
            };
        }
        let before = bracketed(posture_cues_at(&elem.postures, PostureAnchor::BeforeVerse(n)).collect());
        if !before.is_empty() {
            let line = &lines[i];
            let words = line.find(split_leading_verse_number(line.trim()).1).unwrap_or(0);
            lines[i] = format!("{}{before} {}", &line[..words], &line[words..]);
        }
    }
    lines.join("\n")
}

/// Adds only the response sigil the corporate form requires.
fn corporate_lord_prayer_text(elem: &OfficeElement) -> String {
    match elem.lord_prayer_parts() {
        Some(parts) => parts.voiced().iter().map(|s| s.text.as_str()).collect(),
        None => elem.text.clone(),
    }
}

#[cfg(test)]
mod tests {
    use liturgy::{Posture, PostureCue};

    use super::*;

    #[test]
    fn canticle_section_breaks_print_as_headings() {
        assert_eq!(section_headings("Song\n!Isa. 40:10-17\n\nBEHOLD!"), "Song\nIsa. 40:10-17\n\nBEHOLD!");
        assert_eq!(section_headings("1. A * b.\n[section: Ignis succensus est]\n2. C * d."), "1. A * b.\nIgnis succensus est\n2. C * d.");
    }

    #[test]
    fn lesson_attribution_sigil_is_stripped_in_plain_text() {
        assert_eq!(lesson_attributions("~Sermon by S. Leo\nDearly beloved."), "Sermon by S. Leo\nDearly beloved.");
    }

    #[test]
    fn hymn_rubric_stanzas_are_bracketed_without_delimiters() {
        let hymn = "/:The first stanza of the following hymn is said kneeling.:/\n\nStar of ocean fairest,\nMother, God who barest.\n\n/:Stand and bow.:/\n\nTo thee, eternal Three in One.";
        assert_eq!(
            hymn_rubrics(hymn),
            "[The first stanza of the following hymn is said kneeling.]\n\nStar of ocean fairest,\nMother, God who barest.\n\n[Stand and bow.]\n\nTo thee, eternal Three in One."
        );
    }

    #[test]
    fn posture_cues_are_bracketed_in_place() {
        let mut psalm = OfficeElement::new(
            ElementType::Canticle,
            "Title\n\nO ALL ye Works * bless ye.\n2 Ananias * praise him.\n3 Let us bless the Father * praise him.\n4 No mediant",
        );
        psalm.postures = vec![
            PostureCue::new(Posture::Sit, PostureAnchor::AfterMediant(0)),
            PostureCue::new(Posture::Stand, PostureAnchor::AfterMediant(1)),
            PostureCue::new(Posture::Bow, PostureAnchor::BeforeVerse(2)),
            PostureCue::new(Posture::StandUpright, PostureAnchor::BeforeVerse(3)),
            PostureCue::new(Posture::Sit, PostureAnchor::AfterMediant(3)),
        ];
        assert_eq!(
            posture_text(&psalm, &psalm.text),
            "Title\n\nO ALL ye Works * [Sit.] bless ye.\n2 Ananias * [Stand.] praise him.\n3 [Bow.] Let us bless the Father * praise him.\n4 [Stand upright.] No mediant [Sit.]"
        );
        let mut gloria = OfficeElement::new(ElementType::PsalmDoxology, "Glory be * Ghost;\nAs it was * Amen.");
        gloria.postures = vec![
            PostureCue::new(Posture::Bow, PostureAnchor::BeforeVerse(0)),
            PostureCue::new(Posture::StandUpright, PostureAnchor::BeforeVerse(1)),
        ];
        assert_eq!(posture_text(&gloria, &gloria.text), "[Bow.] Glory be * Ghost;\n[Stand upright.] As it was * Amen.");
    }
}
