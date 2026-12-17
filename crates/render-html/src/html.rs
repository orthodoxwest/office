//! Text-to-HTML conversion of composed office elements: psalm verses, liturgical blocks, hymns, and
//! the typography every run of display text passes through.

use corpus::lines::{
    BlockKind, BlockLine, PsalmItem, hymn_rubric_stanza, hymn_rubric_text, marian_antiphon_part, parse_block, parse_hymn, parse_psalm,
};
use liturgy::{
    ChantScore, ElementType, INVITATORY_ANTIPHON, OfficeElement, PostureAnchor, PostureCue, RubricSpan, ScoreSpan, VoiceSpan,
    posture_cues_at, split_words,
};

pub(crate) use corpus::typography::soften_drop_cap_opening;
pub use corpus::typography::typeset;

use crate::escape::html_escape_string;
use presentation::gloss::{
    ANTIPHON_GLOSS, CHAPTER_GLOSS, Gloss, GlossRun, INVITATORY_GLOSS, ORDO_COMMEMORATION_GLOSS, POSTURE_GLOSS, PSALM_NUMBER_GLOSS,
    gloss_runs, great_antiphon_gloss, heading_gloss,
};

fn quiet_gloss_attrs(gloss: &Gloss) -> String {
    format!(" class=\"gloss-quiet\" data-gloss-title=\"{}\" data-gloss=\"{}\"", esc_text(gloss.title), esc_text(gloss.note))
}

fn great_o_initial_attrs(gloss: &Gloss) -> String {
    let mut s =
        format!(" class=\"o-initial gloss-quiet\" data-gloss-title=\"{}\" data-gloss=\"{}\"", esc_text(gloss.title), esc_text(gloss.note),);
    if let Some(acrostic) = gloss.acrostic {
        s.push_str(&format!(
            " data-gloss-acrostic=\"{}\" data-gloss-phrase=\"{}\" data-gloss-translation=\"{}\" data-gloss-spoken=\"{}\"",
            esc_text(&acrostic.titles.join("|")),
            esc_text(acrostic.phrase),
            esc_text(acrostic.translation),
            esc_text(acrostic.spoken),
        ));
    }
    s
}

// Sigil column classes: a single mark (℣. / ℟.) takes the narrow gutter; "All:"
// takes its own class so its extra width hangs into the margin.
const SIGIL_CLASS: &str = "sigil";
const SIGIL_ALL_CLASS: &str = "sigil sigil-all";

/// One preserved source line of a multi-line prayer (the Gloria Patri's two
/// verses): its own block, so a wrapped remainder can hang beneath it.
const SOURCE_LINE_OPEN: &str = "<span class=\"source-line\">";

/// The pointing asterisk between half-verses. A no-break space binds it to
/// the half it ends, so a wrap can never open a line with the mark. Hidden
/// from screen readers so it is not read aloud as "asterisk" in every verse.
const MEDIANT: &str = "\u{a0}<span class=\"mediant\" aria-hidden=\"true\">*</span> ";

/// The escape for every run of display text in an hour.
pub fn esc_text(s: &str) -> String {
    html_escape_string(&typeset(s))
}

/// Escaped text with the ✠ cross styled and named for screen readers,
/// and the psalm flex † silenced from speech (matching the native apps' `spoken`).
fn esc_cross(s: &str) -> String {
    let escaped = esc_text(s);
    let mut out = String::with_capacity(escaped.len());
    let mut rest = escaped.as_str();
    while let Some(i) = rest.find('✠') {
        let before = &rest[..i];
        out.push_str(before);
        let after = &rest[i + '✠'.len_utf8()..];
        let preceded_by_pause = before.trim_end().ends_with([',', ';', ':']);
        let followed_by_punct = after.trim_start().starts_with([',', '.', ';', ':', '!', '?']);
        let spoken = match (preceded_by_pause, followed_by_punct) {
            (true, true) => "sign of the cross",
            (true, false) => "sign of the cross,",
            (false, true) => ", sign of the cross",
            (false, false) => ", sign of the cross,",
        };
        out.push_str("<span class=\"cross\"><span aria-hidden=\"true\">✠</span><span class=\"sr-only\">");
        out.push_str(spoken);
        out.push_str("</span></span>");
        rest = after;
    }
    out.push_str(rest);
    out.replace('†', "<span class=\"flex\" aria-hidden=\"true\">†</span>")
}

/// A blessing's line: "Blessing." run in before its words in the rubrics' small red, as the
/// Monastic Diurnal prints it (p. 147), the words on the edge the ℣/℟ lines' words share.
const BLESSING_OPEN: &str = "<p class=\"blessing-line\"><span class=\"blessing-label\">Blessing.</span> ";

/// A versicle/response/speaker sigil, naming ℣. and ℟. for screen readers and
/// separating the sigil from the text that follows so words never concatenate.
fn sigil_html(mark_class: &str, sigil: &str) -> String {
    match sigil {
        "℣." => {
            format!("<span class=\"{mark_class}\"><span aria-hidden=\"true\">℣.</span><span class=\"sr-only\">Versicle.</span></span> ")
        }
        "℟." => {
            format!("<span class=\"{mark_class}\"><span aria-hidden=\"true\">℟.</span><span class=\"sr-only\">Response.</span></span> ")
        }
        _ => format!("<span class=\"{mark_class}\">{sigil}</span> "),
    }
}

/// A section's elements, a psalm or canticle absorbing the doxology after it.
pub fn render_section_elements(elems: &[OfficeElement]) -> String {
    let mut sb = String::new();
    let mut i = 0;
    while i < elems.len() {
        let elem = &elems[i];
        let mut doxology = None;
        if i + 1 < elems.len()
            && matches!(elem.kind, ElementType::Psalm | ElementType::Canticle)
            && elems[i + 1].kind == ElementType::PsalmDoxology
        {
            doxology = Some(&elems[i + 1]);
            i += 1;
        }
        sb.push_str(&render_office_element(elem, doxology));
        i += 1;
    }
    sb
}

/// A section heading, separating a commemoration's rubric from its feast.
pub fn render_section_heading(label: &str) -> String {
    render_section_heading_with_id(label, false, None)
}

/// A section heading with an optional anchor `id` (for jump navigation).
pub fn render_section_heading_with_id(label: &str, bare: bool, id: Option<&str>) -> String {
    let bare = if bare { " section-bare" } else { "" };
    let id_attr = match id.filter(|s| !s.is_empty()) {
        Some(id) => format!(" id=\"{}\" tabindex=\"-1\"", esc_text(id)),
        None => String::new(),
    };
    if let Some(name) = label.strip_prefix("Commemoration of ").filter(|n| !n.is_empty()) {
        // The Cross keeps its own note; any other is a commemorated feast or season.
        let kicker = heading_gloss(label).unwrap_or(&ORDO_COMMEMORATION_GLOSS);
        return format!(
            "<h2 class=\"section-heading commemoration-heading{bare}\"{id_attr}><span class=\"commemoration-kicker gloss-quiet\" data-gloss-title=\"{}\" data-gloss=\"{}\">Commemoration of</span> <span class=\"commemoration-name\">{}</span></h2>",
            esc_text(kicker.title),
            esc_text(kicker.note),
            esc_text(name)
        );
    }
    if let Some(gloss) = heading_gloss(label) {
        return format!("<h2 class=\"section-heading{bare}\"{id_attr}><span{}>{}</span></h2>", quiet_gloss_attrs(gloss), esc_text(label));
    }
    format!("<h2 class=\"section-heading{bare}\"{id_attr}>{}</h2>", esc_text(label))
}

fn render_office_element(elem: &OfficeElement, doxology: Option<&OfficeElement>) -> String {
    let mut sb = String::new();
    match elem.kind {
        ElementType::Heading => sb.push_str(&render_section_heading(&elem.text)),
        ElementType::Rubric => sb.push_str(&render_rubric(elem)),
        ElementType::OpeningAcclamation => {
            sb.push_str("<p class=\"opening-acclamation\">");
            sb.push_str(&chant_line_html(&elem.text));
            sb.push_str("</p>");
        }
        ElementType::Antiphon => {
            if elem.label.is_empty() {
                let class = if elem.announce { "antiphon antiphon-announce" } else { "antiphon" };
                sb.push_str(&format!(
                    "<p class=\"{class}\"><em{}><span aria-hidden=\"true\">Ant.</span><span class=\"sr-only\">Antiphon.</span></em> ",
                    quiet_gloss_attrs(&ANTIPHON_GLOSS)
                ));
                let text = elem.display_text();
                if let Some(gloss) = great_antiphon_gloss(&elem.source_ref)
                    && let Some(rest) = text.strip_prefix('O')
                {
                    sb.push_str(&format!("<span{}>O</span>{}", great_o_initial_attrs(gloss), chant_line_html(rest)));
                } else {
                    sb.push_str(&chant_line_html(&text));
                }
                sb.push_str("</p>");
            } else {
                sb.push_str("<div class=\"marian-antiphon\"><h3 class=\"item-label\" lang=\"la\">");
                if let Some(g) = presentation::gloss::marian_antiphon_gloss(&elem.label) {
                    sb.push_str(&format!("<span{}>{}</span>", quiet_gloss_attrs(g), esc_text(&elem.label)));
                } else {
                    sb.push_str(&esc_text(&elem.label));
                }
                sb.push_str("</h3>");
                sb.push_str(&render_marian_antiphon_scored(&elem.text, elem.score.as_ref()));
                sb.push_str("</div>");
            }
        }
        ElementType::Psalm | ElementType::Canticle => {
            let unrepeated = elem.unrepeated_rubric();
            if !unrepeated.is_empty() {
                sb.push_str(&render_rubric_spans(&unrepeated, "rubric unrepeated-note"));
            }
            sb.push_str(&format!("<div class=\"{}\">", elem.kind.as_str()));
            sb.push_str(&psalm_label_html(elem));
            sb.push_str(&render_psalm_verses(&elem.text, &elem.postures, elem.unrepeated.as_ref().map_or(0, |u| u.words)));
            if let Some(doxology) = doxology.filter(|d| !d.text.is_empty()) {
                sb.push_str(&render_gloria_patri(&doxology.text, &doxology.postures));
            }
            sb.push_str("</div>");
        }
        ElementType::Hymn => {
            sb.push_str("<div class=\"hymn\"><h2 class=\"section-heading\">Hymn</h2>");
            if !elem.label.is_empty() {
                sb.push_str(&format!(
                    "<p class=\"hymn-title\" lang=\"la\"><span{}>{}</span></p>",
                    quiet_gloss_attrs(&presentation::gloss::HYMN_TITLE_GLOSS),
                    esc_text(&elem.label),
                ));
            }
            sb.push_str(&render_hymn_stanzas_scored(&elem.text, elem.score.as_ref()));
            sb.push_str("</div>");
        }
        ElementType::Versicle | ElementType::Response | ElementType::Blessing | ElementType::Doxology | ElementType::Dialogue => {
            sb.push_str(&render_cued_block(&elem.text, Mode::PreserveLines, &elem.postures));
        }
        ElementType::ShortResponsory | ElementType::Responsory => {
            // Other hours announce their short responsory in a section heading.
            // At Matins it follows the lesson directly, including in summer.
            let announce = elem.kind == ElementType::Responsory || elem.source_ref.starts_with("ordinary/matins/short-responsory-");
            sb.push_str(&render_block(&elem.text, Mode::Responsory { announce }));
        }
        ElementType::Invitatory => {
            sb.push_str("<div class=\"psalm invitatory\">");
            sb.push_str(&psalm_label_html(elem));
            // The psalm's strophes are set as a psalm's verses, the first on the
            // initial. The antiphon is marked "Ant." on its first saying only; its
            // repeats stand unmarked, as the Diurnal prints them (pp. 82*–83*).
            let mut verses_open = false;
            let mut first_antiphon = true;
            for line in elem.text.split('\n').filter(|l| !l.trim().is_empty()) {
                match line.strip_prefix(INVITATORY_ANTIPHON) {
                    Some(antiphon) if first_antiphon => {
                        first_antiphon = false;
                        sb.push_str(&format!(
                            "<p class=\"antiphon\"><em{}><span aria-hidden=\"true\">Ant.</span><span class=\"sr-only\">Antiphon.</span></em> {}</p>",
                            quiet_gloss_attrs(&INVITATORY_GLOSS),
                            chant_line_html(antiphon)
                        ))
                    }
                    Some(antiphon) => sb.push_str(&format!(
                        "<p class=\"antiphon antiphon-repeat\"><span class=\"sr-only\">Antiphon. </span>{}</p>",
                        chant_line_html(antiphon)
                    )),
                    None => {
                        // Like the mediant, a flex stays with the words it closes.
                        let mut verse = line.replace(" †", "\u{a0}†");
                        if !verses_open {
                            verses_open = true;
                            sb.push_str("<div class=\"psalm-verses\">");
                            verse = soften_drop_cap_opening(&verse);
                        }
                        sb.push_str(&format!("<p class=\"verse\">{}</p>", esc_cross(&verse)));
                    }
                }
            }
            if verses_open {
                sb.push_str("</div>");
            }
            sb.push_str("</div>");
        }
        ElementType::Lesson => {
            if elem.slot_ref == "matins-gospel" {
                sb.push_str("<div class=\"lesson lesson-gospel\">");
            } else {
                sb.push_str("<div class=\"lesson\">");
            }
            if !elem.label.is_empty() {
                if let Some(gloss) = heading_gloss(&elem.label) {
                    sb.push_str(&format!(
                        "<h3 class=\"lesson-heading\"><span{}>{}</span></h3>",
                        quiet_gloss_attrs(gloss),
                        esc_text(&elem.label)
                    ));
                } else {
                    sb.push_str(&format!("<h3 class=\"lesson-heading\">{}</h3>", esc_text(&elem.label)));
                }
            }
            if !elem.incipit.is_empty() {
                sb.push_str(&format!("<p class=\"chapter-ref\">{}</p>", esc_text(&elem.incipit)));
            }
            sb.push_str(&render_flowing_block(&elem.text));
            sb.push_str("</div>");
        }
        ElementType::CorporateLordPrayer => sb.push_str(&render_corporate_lord_prayer(elem)),
        ElementType::Collect => {
            sb.push_str("<div class=\"collect\">");
            if elem.voice.is_empty() {
                sb.push_str(&render_flowing_block(&elem.text));
            } else {
                sb.push_str(&render_voice_block(&elem.voice, Mode::Flow));
            }
            sb.push_str("</div>");
        }
        ElementType::Prayer | ElementType::Reading => {
            if let Some(turns) = elem.speaker_turns().filter(|t| !t.is_empty()) {
                for turn in turns {
                    let role = turn.role.expect("speaker turns carry roles");
                    sb.push_str(&format!("<div class=\"prayer-turn\" data-speaker=\"{}\"><p class=\"prayer-speaker\">", role.as_str()));
                    sb.push_str(role.label());
                    sb.push_str("</p>");
                    sb.push_str(&render_flowing_block(&turn.text));
                    sb.push_str("</div>");
                }
            } else if !elem.voice.is_empty() && elem.voice.iter().all(|s| s.role.is_none()) {
                sb.push_str(&render_voice_block(&elem.voice, Mode::Flow));
            } else if elem.source_ref.starts_with("ordinary/matins/absolution-") {
                let rendered = render_flowing_block(&elem.text);
                sb.push_str(&rendered.replacen(
                    "<p class=\"plain-line\">",
                    "<p class=\"blessing-line\"><span class=\"blessing-label\">Absolution.</span> ",
                    1,
                ));
            } else {
                sb.push_str(&render_flowing_block(&elem.text));
            }
        }
        ElementType::Chapter => {
            sb.push_str(&format!(
                "<div class=\"chapter\"><h2 class=\"section-heading\"><span{}>Chapter</span></h2>",
                quiet_gloss_attrs(&CHAPTER_GLOSS)
            ));
            if !elem.label.is_empty() {
                sb.push_str("<p class=\"chapter-ref\">");
                sb.push_str(&esc_text(&elem.label));
                sb.push_str("</p>");
            }
            sb.push_str(&render_flowing_block(&elem.text));
            sb.push_str("</div>");
        }
        ElementType::Preces => {
            sb.push_str("<div class=\"preces\">");
            sb.push_str(&render_liturgical_block(&elem.text));
            sb.push_str("</div>");
        }
        ElementType::PsalmDoxology => sb.push_str(&render_gloria_patri(&elem.text, &elem.postures)),
    }
    sb
}

/// A psalm's, canticle's or invitatory's label with its numbering and Latin
/// incipit; nothing when it has no label.
fn psalm_label_html(elem: &OfficeElement) -> String {
    let mut sb = String::new();
    if elem.label.is_empty() {
        return sb;
    }
    sb.push_str("<h3 class=\"item-label\">");
    match elem.psalm_label_parts() {
        Some((word, greek, hebrew)) => {
            sb.push_str(&esc_text(word));
            sb.push_str("<span class=\"psalm-num\">");
            sb.push_str(&esc_text(greek));
            if !hebrew.is_empty() {
                sb.push_str(&format!(
                    "\u{a0}<span class=\"psalm-heb gloss-quiet\" data-gloss-title=\"{}\" data-gloss=\"{}\">",
                    esc_text(PSALM_NUMBER_GLOSS.title),
                    esc_text(PSALM_NUMBER_GLOSS.note)
                ));
                sb.push_str(&esc_text(hebrew));
                sb.push_str("</span>");
            }
            sb.push_str("</span>");
        }
        None => sb.push_str(&esc_text(&elem.label)),
    }
    if !elem.incipit.is_empty() {
        // The dot stays with the label; the space outside aria-hidden keeps the
        // spoken label and Latin title separated for screen readers.
        sb.push_str("<span class=\"label-sep\" aria-hidden=\"true\">\u{a0}·</span> ");
        sb.push_str(&format!(
            "<span class=\"psalm-incipit gloss-quiet\" lang=\"la\" data-gloss-title=\"{}\" data-gloss=\"{}\">",
            esc_text(presentation::gloss::PSALM_INCIPIT_GLOSS.title),
            esc_text(presentation::gloss::PSALM_INCIPIT_GLOSS.note),
        ));
        sb.push_str(&esc_text(&elem.incipit));
        sb.push_str("</span>");
    }
    sb.push_str("</h3>");
    sb
}

/// How every posture cue's run opens, so a page for several prayer forms can
/// tag the cues only some of them take (see `leader::leader_sections`).
pub(crate) const POSTURE_OPEN: &str = "<span class=\"posture gloss-quiet\"";

/// Posture cues at one anchor, each a red rubric run with a quiet gloss.
fn posture_html(cues: &[PostureCue], at: PostureAnchor) -> String {
    posture_cues_at(cues, at)
        .map(|cue| {
            format!(
                "{POSTURE_OPEN} data-gloss-title=\"{}\" data-gloss=\"{}\">{cue}</span> ",
                esc_text(POSTURE_GLOSS.title),
                esc_text(POSTURE_GLOSS.note)
            )
        })
        .collect()
}

/// Display text with its first `words` words muted as not said; returns the
/// words still to mute.
fn unrepeated_html(s: &str, words: usize) -> (String, usize) {
    let (unsaid, rest, taken) = split_words(s, words);
    if unsaid.is_empty() {
        return (esc_cross(s), words);
    }
    (format!("<span class=\"unrepeated\">{}</span>{}", esc_cross(unsaid), esc_cross(rest)), words - taken)
}

/// A psalm or canticle. A scripture reference precedes the verses so the
/// first verse is the first child of `.psalm-verses` and takes the drop cap.
/// The first `unrepeated` words, which the antiphon has just said, are muted.
pub fn render_psalm_verses(text: &str, postures: &[PostureCue], unrepeated: usize) -> String {
    let mut unrepeated = unrepeated;
    let psalm = parse_psalm(text);
    let mut sb = String::new();
    if !psalm.scripture_ref.is_empty() {
        sb.push_str(&format!("<p class=\"scripture-ref\">{}</p>", esc_text(&psalm.scripture_ref)));
    }
    sb.push_str("<div class=\"psalm-verses\">");
    let mut drop_cap_next = true;
    let mut verse = 0;
    for item in &psalm.items {
        match item {
            PsalmItem::Section { heading } => {
                sb.push_str("</div>");
                sb.push_str(&format!("<h4 class=\"canticle-section\">{}</h4>", esc_text(heading)));
                sb.push_str("<div class=\"psalm-verses\">");
                drop_cap_next = true;
            }
            PsalmItem::Gloria { first, second } => {
                sb.push_str("<p class=\"verse\">");
                sb.push_str(&esc_text(first));
                if !second.is_empty() {
                    sb.push_str(MEDIANT);
                    sb.push_str(&esc_text(second));
                }
                sb.push_str("</p>");
                drop_cap_next = false;
            }
            PsalmItem::Verse { number, first, second } => {
                let first = if drop_cap_next {
                    drop_cap_next = false;
                    soften_drop_cap_opening(first)
                } else {
                    first.clone()
                };
                if number.is_empty() {
                    sb.push_str("<p class=\"verse\">");
                } else {
                    sb.push_str(&format!(
                        "<p class=\"verse numbered\"><span class=\"verse-num\" aria-hidden=\"true\">{}</span> <span class=\"verse-body\">",
                        esc_text(number)
                    ));
                }
                sb.push_str(&posture_html(postures, PostureAnchor::BeforeVerse(verse)));
                let (first, left) = unrepeated_html(&first, unrepeated);
                let (second, left) = unrepeated_html(second, left);
                unrepeated = left;
                sb.push_str(&first);
                let after_mediant = posture_html(postures, PostureAnchor::AfterMediant(verse));
                if !second.is_empty() {
                    sb.push_str(MEDIANT);
                    sb.push_str(&after_mediant);
                    sb.push_str(&second);
                } else if !after_mediant.is_empty() {
                    sb.push(' ');
                    sb.push_str(after_mediant.trim_end());
                }
                verse += 1;
                if !number.is_empty() {
                    sb.push_str("</span>");
                }
                sb.push_str("</p>");
            }
        }
    }
    sb.push_str("</div>");
    sb
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    PreserveLines,
    Flow,
    PreserveFirstBlock,
    Responsory { announce: bool },
}

/// Blessings, doxologies, and preces keep their prose line breaks.
pub fn render_liturgical_block(text: &str) -> String {
    render_block(text, Mode::PreserveLines)
}

pub fn render_flowing_block(text: &str) -> String {
    render_block(text, Mode::Flow)
}

fn render_rubric(elem: &OfficeElement) -> String {
    if elem.rubric_spans.is_empty() {
        return format!("<p class=\"rubric\">{}</p>", rubric_text(&elem.text));
    }
    render_rubric_spans(&elem.rubric_spans, "rubric")
}

fn render_rubric_spans(spans: &[RubricSpan], class: &str) -> String {
    let mut sb = format!("<p class=\"{class}\">");
    for span in spans {
        if span.prayed {
            sb.push_str(&format!("<span class=\"rubric-prayed\">{}</span>", esc_cross(&span.text)));
        } else {
            sb.push_str(&rubric_text(&span.text));
        }
    }
    sb.push_str("</p>");
    sb
}

/// A rubric's instruction text, its glossed terms marked with their notes. The note rides in
/// attributes, so the page's words are the rubric's own; app.js makes each term a control that
/// opens it. Typeset whole before it is split, so a quote beside a term takes the right curl.
fn rubric_text(text: &str) -> String {
    let typeset = typeset(text);
    let mut sb = String::new();
    for run in gloss_runs(&typeset) {
        match run {
            GlossRun::Text(t) => sb.push_str(&html_escape_string(t)),
            GlossRun::Term(t, gloss) => sb.push_str(&format!(
                "<span class=\"gloss-term\" data-gloss-title=\"{}\" data-gloss=\"{}\">{}</span>",
                esc_text(gloss.title),
                esc_text(gloss.note),
                html_escape_string(t)
            )),
        }
    }
    sb
}

/// The corporate Lord's Prayer, split between officiant and people; any
/// incomplete partition falls back to an ordinary prayer. Said in secret up
/// to a versicle, it is a voiced block with no initial.
fn render_corporate_lord_prayer(elem: &OfficeElement) -> String {
    let Some(parts) = elem.lord_prayer_parts() else { return render_flowing_block(&elem.text) };
    if parts.versicle.is_some() {
        return render_voice_block(&parts.voiced(), Mode::Flow);
    }
    let officiant: String = parts.officiant.iter().map(|s| s.text.as_str()).collect();
    let response = parts.response;
    let flow = |s: &str| s.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    format!(
        "<div class=\"liturgical-block corporate-lord-prayer\"><p class=\"plain-line corporate-lord-prayer-officiant\">{}</p><p class=\"response-line corporate-lord-prayer-response\">{}<span class=\"sigil-text\">{}</span></p></div>",
        chant_line_html(&flow(&officiant)),
        sigil_html(SIGIL_CLASS, "℟."),
        chant_line_html(&flow(&response))
    )
}

/// A prayer partitioned into spoken and silent spans.
fn render_voice_block(spans: &[VoiceSpan], mode: Mode) -> String {
    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
    let mut spoken_at = Vec::with_capacity(text.len());
    for span in spans {
        spoken_at.extend(std::iter::repeat_n(span.spoken, span.text.len()));
    }
    render_voiced_block(&text, &spoken_at, mode)
}

/// `text` as runs of spoken and secret spans, by byte.
fn emit_voiced(sb: &mut String, text: &str, offset: usize, spoken_at: &[bool]) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let spoken = spoken_at[offset + i];
        let mut j = i + 1;
        while j < bytes.len() && spoken_at[offset + j] == spoken {
            j += 1;
        }
        let class = if spoken { "spoken-text" } else { "secret-text" };
        // Span boundaries fall between whole characters of the composed text.
        sb.push_str(&format!("<span class=\"{class}\">{}</span>", esc_cross(&text[i..j])));
        i = j;
    }
}

fn render_voiced_block(text: &str, spoken_at: &[bool], mode: Mode) -> String {
    let mut sb = String::from("<div class=\"liturgical-block\">");
    let mut prose: Vec<BlockLine> = Vec::new();
    let mut prose_blocks = 0;
    let mut pending_gap = false;
    let emit_gap = |sb: &mut String, pending: &mut bool| {
        if *pending {
            sb.push_str("<div class=\"liturgical-gap\"></div>");
            *pending = false;
        }
    };
    let flush = |sb: &mut String, prose: &mut Vec<BlockLine>, blocks: &mut usize, pending: &mut bool| {
        if prose.is_empty() {
            return;
        }
        emit_gap(sb, pending);
        sb.push_str("<p class=\"plain-line\">");
        let preserve = prose.len() > 1 && (mode == Mode::PreserveLines || (mode == Mode::PreserveFirstBlock && *blocks == 0));
        for (i, l) in prose.iter().enumerate() {
            if preserve {
                sb.push_str(SOURCE_LINE_OPEN);
            } else if i > 0 {
                sb.push(' ');
            }
            emit_voiced(sb, &l.text, l.offset, spoken_at);
            if preserve {
                sb.push_str("</span>");
            }
        }
        sb.push_str("</p>");
        prose.clear();
        *blocks += 1;
    };
    for line in parse_block(text) {
        let (line_class, mark_class, sigil) = match line.kind {
            BlockKind::Gap => {
                flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
                pending_gap = true;
                continue;
            }
            BlockKind::ScriptureRef => {
                flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
                emit_gap(&mut sb, &mut pending_gap);
                sb.push_str(&format!("<p class=\"scripture-ref\">{}</p>", esc_text(&line.text)));
                continue;
            }
            BlockKind::LessonAttribution => {
                flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
                emit_gap(&mut sb, &mut pending_gap);
                sb.push_str(&format!("<p class=\"chapter-ref lesson-attribution\">{}</p>", esc_text(&line.text)));
                continue;
            }
            BlockKind::Versicle => ("versicle-line", SIGIL_CLASS, "℣."),
            BlockKind::Response => ("response-line", SIGIL_CLASS, "℟."),
            BlockKind::Blessing => {
                flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
                emit_gap(&mut sb, &mut pending_gap);
                sb.push_str(BLESSING_OPEN);
                emit_voiced(&mut sb, &line.text, line.offset, spoken_at);
                sb.push_str("</p>");
                continue;
            }
            // An `All:` line is rendered as prose here.
            BlockKind::All | BlockKind::Prose => {
                prose.push(line);
                continue;
            }
        };
        flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
        emit_gap(&mut sb, &mut pending_gap);
        sb.push_str(&format!("<p class=\"{line_class}\">{}<span class=\"sigil-text\">", sigil_html(mark_class, sigil)));
        emit_voiced(&mut sb, &line.text, line.offset, spoken_at);
        sb.push_str("</span></p>");
    }
    flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
    sb.push_str("</div>");
    sb
}

/// A Marian antiphon: its sung lines preserved, its collect flowing.
#[cfg(test)]
fn render_marian_antiphon(text: &str) -> String {
    render_marian_antiphon_scored(text, None)
}

/// A Marian antiphon with its score, if it has one, offered beside the antiphon's words (up to
/// the ℣); the ℣, ℟ and collect after it are the same either way.
fn render_marian_antiphon_scored(text: &str, score: Option<&ChantScore>) -> String {
    const INVITATION: &str = "\n\nLet us pray.\n\n";
    let sung = |chant: &str| match score {
        None => render_block(chant, Mode::PreserveFirstBlock),
        Some(score) => {
            let antiphon = marian_antiphon_part(chant);
            let rest = chant.trim_start()[antiphon.len()..].trim();
            let words = ChantScore::spoken(antiphon);
            let mut sb = crate::chant::score_html(score, &words, true);
            sb.push_str("<div data-chant-variant=\"off\">");
            sb.push_str(&render_block(antiphon, Mode::PreserveFirstBlock));
            sb.push_str("</div>");
            if !rest.is_empty() {
                sb.push_str("<div class=\"liturgical-gap\"></div>");
                sb.push_str(&render_block(rest, Mode::PreserveFirstBlock));
            }
            sb
        }
    };
    match text.split_once(INVITATION) {
        Some((chant, collect)) if !collect.trim().is_empty() => format!(
            "{}<div class=\"liturgical-gap\"></div><p class=\"plain-line\">Let us pray.</p><div class=\"liturgical-gap\"></div><div class=\"collect\">{}</div>",
            sung(chant),
            render_flowing_block(collect)
        ),
        _ => sung(text),
    }
}

/// Style every division, including both repeats in the Libera me.
pub fn chant_line_html(mut line: &str) -> String {
    let mut html = String::new();
    while let Some((before, after)) = line.split_once(" * ") {
        html.push_str(&esc_cross(before));
        html.push_str(MEDIANT);
        line = after;
    }
    if let Some(before) = line.strip_suffix(" *") {
        html.push_str(&esc_cross(before));
        html.push_str(MEDIANT.trim_end());
    } else {
        html.push_str(&esc_cross(line));
    }
    html
}

fn render_block(text: &str, mode: Mode) -> String {
    render_cued_block(text, mode, &[])
}

fn render_cued_block(text: &str, mode: Mode, postures: &[PostureCue]) -> String {
    let short_responsory = matches!(mode, Mode::Responsory { .. });
    let mut sb = String::from(if short_responsory {
        "<div class=\"liturgical-block short-responsory\">"
    } else {
        "<div class=\"liturgical-block\">"
    });
    let mut prose: Vec<String> = Vec::new();
    let mut prose_blocks = 0;
    let mut pending_gap = false;
    let emit_gap = |sb: &mut String, pending: &mut bool| {
        if *pending {
            sb.push_str("<div class=\"liturgical-gap\"></div>");
            *pending = false;
        }
    };
    let flush = |sb: &mut String, prose: &mut Vec<String>, blocks: &mut usize, pending: &mut bool| {
        if prose.is_empty() {
            return;
        }
        emit_gap(sb, pending);
        if mode == Mode::PreserveFirstBlock && *blocks == 0 {
            // The sung Marian antiphon's opening pair shares one block so a
            // two-line drop cap can sit beside both lines.
            let open_n = prose.len().min(2);
            if open_n > 0 {
                sb.push_str("<p class=\"chant-line chant-line-opening\">");
                // The second line is a block of its own (styled), so its
                // turnover can hang under it rather than under the initial.
                for (i, l) in prose[..open_n].iter().enumerate() {
                    if i > 0 {
                        sb.push_str(&format!("<br><span class=\"chant-line-second\">{}</span>", chant_line_html(l)));
                    } else {
                        sb.push_str(&chant_line_html(l));
                    }
                }
                sb.push_str("</p>");
            }
            for l in &prose[open_n..] {
                sb.push_str(&format!("<p class=\"chant-line\">{}</p>", chant_line_html(l)));
            }
            prose.clear();
            *blocks += 1;
            return;
        }
        sb.push_str("<p class=\"plain-line\">");
        if (mode == Mode::PreserveLines || short_responsory) && prose.len() > 1 {
            for l in prose.iter() {
                sb.push_str(&format!("{SOURCE_LINE_OPEN}{}</span>", chant_line_html(l)));
            }
        } else {
            sb.push_str(&prose.iter().map(|l| chant_line_html(l)).collect::<Vec<_>>().join(" "));
        }
        sb.push_str("</p>");
        prose.clear();
        *blocks += 1;
    };
    // A responsory opens with its response (℟. br.). One that opens with a
    // versicle, such as Compline's Keep us / Hide us, is an ordinary pair.
    let mut opening = short_responsory;
    for (n, line) in parse_block(text).into_iter().enumerate() {
        let at_opening = opening && !matches!(line.kind, BlockKind::Gap | BlockKind::ScriptureRef | BlockKind::LessonAttribution);
        if at_opening {
            opening = false;
        }
        let (line_class, mark_class, sigil) = match line.kind {
            BlockKind::Gap => {
                flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
                pending_gap = true;
                continue;
            }
            BlockKind::ScriptureRef => {
                flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
                emit_gap(&mut sb, &mut pending_gap);
                sb.push_str(&format!("<p class=\"scripture-ref\">{}</p>", esc_text(&line.text)));
                continue;
            }
            BlockKind::LessonAttribution => {
                flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
                emit_gap(&mut sb, &mut pending_gap);
                sb.push_str(&format!("<p class=\"chapter-ref lesson-attribution\">{}</p>", esc_text(&line.text)));
                continue;
            }
            BlockKind::Versicle => ("versicle-line", SIGIL_CLASS, "℣."),
            BlockKind::Response if at_opening => {
                flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
                emit_gap(&mut sb, &mut pending_gap);
                // The raised initial marks the turn from the lesson for sighted readers.
                sb.push_str("<p class=\"response-line short-responsory-opening\">");
                if matches!(mode, Mode::Responsory { announce: true }) {
                    sb.push_str("<span class=\"sr-only\">Responsory. </span>");
                }
                sb.push_str(&format!("<span class=\"sigil-text\">{}</span></p>", chant_line_html(&line.text)));
                continue;
            }
            BlockKind::Response => ("response-line", SIGIL_CLASS, "℟."),
            BlockKind::Blessing => {
                flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
                emit_gap(&mut sb, &mut pending_gap);
                sb.push_str(&format!("{BLESSING_OPEN}{}</p>", chant_line_html(&line.text)));
                continue;
            }
            BlockKind::All => ("all-line", SIGIL_ALL_CLASS, "All:"),
            BlockKind::Prose => {
                prose.push(line.text);
                continue;
            }
        };
        flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
        emit_gap(&mut sb, &mut pending_gap);
        let before = posture_html(postures, PostureAnchor::BeforeVerse(n));
        let after = posture_html(postures, PostureAnchor::AfterMediant(n));
        sb.push_str(&format!(
            "<p class=\"{line_class}\">{}<span class=\"sigil-text\">{before}{}",
            sigil_html(mark_class, sigil),
            chant_line_html(&line.text)
        ));
        if !after.is_empty() {
            sb.push(' ');
            sb.push_str(after.trim_end());
        }
        sb.push_str("</span></p>");
    }
    flush(&mut sb, &mut prose, &mut prose_blocks, &mut pending_gap);
    sb.push_str("</div>");
    sb
}

/// A hymn: one paragraph per stanza, one span per metrical line, a
/// standalone Amen folded into the verse before it.
pub fn render_hymn_stanzas(text: &str) -> String {
    render_hymn_stanzas_scored(text, None)
}

/// A hymn whose tune, if it has a score, is offered over one or all stanzas: the score stands
/// beside the stanza's words, and the reader's Chant setting shows one.
pub fn render_hymn_stanzas_scored(text: &str, score: Option<&ChantScore>) -> String {
    hymn_stanzas_html(text, score, true)
}

/// A feast page's hymn, its stanzas under the fold whose summary names it. The page opens only its
/// collect on a dropped initial, so the hymn's first stanza has none (as
/// `render_blocks::feast_hymn_blocks`).
pub fn render_feast_hymn(text: &str, score: Option<&ChantScore>) -> String {
    hymn_stanzas_html(text, score, false)
}

/// A hymn's stanzas, the first on the hours' dropped initial when `initial`.
fn hymn_stanzas_html(text: &str, score: Option<&ChantScore>, initial: bool) -> String {
    if let Some(score) = score.filter(|s| s.sets == ScoreSpan::WholeHymn) {
        let sung = crate::chant::whole_hymn_html(score, text, initial);
        let plain = hymn_stanzas_html(text, None, initial);
        return format!("{sung}<div data-chant-variant=\"off\">{plain}</div>");
    }
    let hymn = parse_hymn(text);
    let mut sb = String::from("<div class=\"hymn-verses\">");
    if !hymn.title.is_empty() {
        match hymn_rubric_text(&hymn.title) {
            Some(rubric) => write_hymn_rubric(&mut sb, rubric),
            None => sb.push_str(&format!("<p class=\"hymn-latin\" lang=\"la\">{}</p>", esc_text(&hymn.title))),
        }
    }
    let mut opening = true;
    for (i, stanza) in hymn.stanzas.iter().enumerate() {
        if is_hymn_amen(stanza) && i > 0 {
            continue;
        }
        if let Some(rubrics) = hymn_rubric_stanza(stanza) {
            for rubric in rubrics {
                write_hymn_rubric(&mut sb, rubric);
            }
            continue;
        }
        let class = if opening && initial { "hymn-stanza hymn-stanza-opening" } else { "hymn-stanza" };
        let variant = match score.filter(|_| opening) {
            Some(score) => {
                sb.push_str(&crate::chant::score_html(score, &stanza.join(" "), initial));
                " data-chant-variant=\"off\""
            }
            None => "",
        };
        opening = false;
        sb.push_str(&format!("<p class=\"{class}\"{variant}>"));
        let join_amen = hymn.stanzas.get(i + 1).is_some_and(|s| is_hymn_amen(s));
        for (j, line) in stanza.iter().enumerate() {
            sb.push_str("<span class=\"hymn-line\">");
            sb.push_str(&esc_cross(line));
            if join_amen && j == stanza.len() - 1 {
                sb.push_str(&format!(
                    "<span class=\"sr-only\"> </span><span class=\"hymn-amen\">{}</span>",
                    esc_cross(&hymn.stanzas[i + 1][0])
                ));
            }
            sb.push_str("</span>");
        }
        sb.push_str("</p>");
    }
    sb.push_str("</div>");
    sb
}

pub(crate) fn write_hymn_rubric(sb: &mut String, rubric: &str) {
    sb.push_str(&format!("<p class=\"rubric hymn-rubric\">{}</p>", esc_text(rubric)));
}

fn is_hymn_amen(stanza: &[String]) -> bool {
    stanza.len() == 1 && stanza[0].trim().trim_end_matches(['.', '!', ' ']).eq_ignore_ascii_case("amen")
}

/// The Gloria Patri as two pointed lines.
pub fn render_gloria_patri(text: &str, postures: &[PostureCue]) -> String {
    let trimmed = text.trim();
    let lines: Vec<&str> = trimmed.split('\n').collect();
    let (line1, line2) = if lines.len() >= 2 { (lines[0].trim(), lines[1].trim()) } else { (text.trim(), "") };
    let mut sb = String::from("<p class=\"gloria-patri\">");
    if line2.is_empty() {
        sb.push_str(&posture_html(postures, PostureAnchor::BeforeVerse(0)));
        sb.push_str(&chant_line_html(line1));
    } else {
        for (n, line) in [line1, line2].into_iter().enumerate() {
            let cue = posture_html(postures, PostureAnchor::BeforeVerse(n));
            sb.push_str(&format!("{SOURCE_LINE_OPEN}{cue}{}</span>", chant_line_html(line)));
        }
    }
    sb.push_str("</p>");
    sb
}

#[cfg(test)]
#[path = "html_tests.rs"]
mod html_tests;
