use std::path::Path;

use calendar::{CalendarData, Date, MoveableDates};
use liturgy::{
    ChantScore, ElementType, OfficeElement, OfficeHour, OfficeSection, Posture, PostureAnchor, PostureCue, PrayerForm, RubricSpan,
    ScoreSpan, Unrepeated, VoiceSpan,
};
use office::{COMPOSABLE_HOURS, Engine, HOUR_NAMES};
use tools::fs::FsData;

use super::*;

fn elem(kind: ElementType, text: &str) -> OfficeElement {
    OfficeElement::new(kind, text)
}

fn blocks(e: &OfficeElement) -> Vec<Block> {
    element_blocks(std::slice::from_ref(e))
}

fn styles(b: &Block) -> Vec<RunStyle> {
    b.runs.iter().map(|r| r.style).collect()
}

#[test]
fn pointed_verses_mark_the_mediant_and_number_the_gutter() {
    let out = blocks(&elem(
        ElementType::Canticle,
        "Song of the Three Children\n\n\
         O ALL ye Works of the Lord, bless ye the Lord: * praise him, and magnify him forever.\n\
         2 O ye Angels of the Lord, bless ye the Lord: * O ye Heavens, bless ye the Lord.\n",
    ));
    let verses: Vec<&Block> = out.iter().filter(|b| b.kind == BlockKind::Verse).collect();
    assert_eq!(verses.len(), 2, "{out:#?}");
    assert!(verses[0].drop_cap && !verses[1].drop_cap);
    assert_eq!(verses[1].marker, "2");
    // The drop-cap opening is softened, as on the web.
    assert!(verses[0].plain_text().starts_with("O all ye Works"), "{}", verses[0].plain_text());
    assert_eq!(styles(verses[1]), [RunStyle::Plain, RunStyle::Mediant, RunStyle::Plain, RunStyle::Plain]);
    assert_eq!(verses[1].runs[1].text, "\u{a0}*");
}

#[test]
fn posture_cues_fall_at_their_anchors() {
    let mut psalm = elem(ElementType::Psalm, "Psalm 95\n\nO COME, let us sing * unto the Lord.\n2 Let us come * before his presence.\n");
    psalm.postures = vec![
        PostureCue::new(Posture::Sit, PostureAnchor::AfterMediant(0)),
        PostureCue::new(Posture::Stand, PostureAnchor::AfterMediant(1)),
    ];
    let mut gloria =
        elem(ElementType::PsalmDoxology, "Glory be to the Father, * and to the Son;\nAs it was in the beginning, * world without end.");
    gloria.postures = vec![
        PostureCue::new(Posture::Bow, PostureAnchor::BeforeVerse(0)),
        PostureCue::new(Posture::StandUpright, PostureAnchor::BeforeVerse(1)),
    ];
    let out = element_blocks(&[psalm, gloria]);
    let verses: Vec<&Block> = out.iter().filter(|b| b.kind == BlockKind::Verse).collect();
    let cues = |b: &Block| b.runs.iter().filter(|r| r.style == RunStyle::Posture).map(|r| r.text.clone()).collect::<Vec<_>>();
    assert_eq!(verses.len(), 2, "{out:#?}");
    assert!(verses[0].plain_text().ends_with("\u{a0}* Sit. unto the Lord."), "{}", verses[0].plain_text());
    assert_eq!(cues(verses[1]), ["Stand."]);
    let gloria = out.last().unwrap();
    assert_eq!(gloria.kind, BlockKind::GloriaPatri);
    assert_eq!(styles(gloria).iter().filter(|s| **s == RunStyle::Break).count(), 1, "{gloria:#?}");
    assert_eq!(cues(gloria), ["Bow.", "Stand upright."]);
    assert!(gloria.plain_text().starts_with("Bow. Glory be"), "{}", gloria.plain_text());
}

#[test]
fn an_announced_antiphon_is_its_own_kind() {
    let mut announced = elem(ElementType::Antiphon, "Let my prayer * O Lord, enter into thy presence.");
    announced.announce = true;
    let full = elem(ElementType::Antiphon, "Let my prayer * O Lord, enter into thy presence.");
    let out = element_blocks(&[announced, full]);
    assert_eq!(out.iter().map(|b| b.kind).collect::<Vec<_>>(), [BlockKind::AnnouncedAntiphon, BlockKind::Antiphon]);
    assert_eq!(out[0].plain_text(), "Ant. Let my prayer.");
    // The unrepeated-words note follows its antiphon's setting.
    let psalm = || {
        let mut p = elem(ElementType::Psalm, "Psalm 144\n\nBLESSED be the Lord my strength * who teacheth my hands to war.\n");
        p.unrepeated = Some(Unrepeated { words: 2, named: String::new() });
        p
    };
    let note = |announce: bool| {
        let mut antiphon = elem(ElementType::Antiphon, "Blessed be * the Lord my strength and my fortress.");
        antiphon.announce = announce;
        element_blocks(&[antiphon, psalm()])[1].kind
    };
    assert_eq!(note(true), BlockKind::AnnouncementNote);
    assert_eq!(note(false), BlockKind::AntiphonNote);
}

#[test]
fn secret_words_and_the_cross_are_their_own_runs() {
    let mut e = elem(ElementType::Prayer, "Our Father. And lead us not ✠ into temptation.");
    e.voice = vec![VoiceSpan::new("Our Father. ", true, None), VoiceSpan::new("And lead us not ✠ into temptation.", false, None)];
    let out = blocks(&e);
    assert_eq!(out.len(), 1);
    assert_eq!(styles(&out[0]), [RunStyle::Plain, RunStyle::Secret, RunStyle::Cross, RunStyle::Secret]);
    // Prayed words quoted in a rubric are their own runs too.
    let mut e = elem(ElementType::Rubric, "Then is said Glory be.");
    e.rubric_spans =
        vec![RubricSpan { text: "Then is said ".into(), prayed: false }, RubricSpan { text: "Glory be.".into(), prayed: true }];
    assert_eq!(styles(&blocks(&e)[0]), [RunStyle::Plain, RunStyle::Prayed]);
}

/// A rubric's glossed term is a run of its own carrying its note, as the web's `.gloss-term`;
/// quoted prayer words are never glossed.
#[test]
fn a_rubric_s_glossed_term_carries_its_note() {
    let mut e = elem(ElementType::Rubric, "Our Father is said secretly.");
    e.rubric_spans =
        vec![RubricSpan { text: "Our Father".into(), prayed: true }, RubricSpan { text: " is said secretly.".into(), prayed: false }];
    let out = blocks(&e);
    let texts: Vec<&str> = out[0].runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["Our Father", " is said ", "secretly", "."]);
    let glossed: Vec<&str> = out[0].runs.iter().filter_map(|r| r.gloss.map(|g| g.title)).collect();
    assert_eq!(glossed, ["Secretly"]);
    assert_eq!(out[0].runs[2].style, RunStyle::Plain);

    let whole = blocks(&elem(ElementType::Rubric, "Our Father entirely in secret. Then confession is made:"));
    let gloss = whole[0].runs.iter().find_map(|r| r.gloss).expect("glossed");
    assert_eq!(gloss.title, "Entirely in secret");
    assert!(blocks(&elem(ElementType::Rubric, "All kneel."))[0].runs.iter().all(|r| r.gloss.is_none()));
}

#[test]
fn a_hymn_s_rubrics_stand_in_its_column_and_its_amen_folds_in() {
    let out = blocks(&elem(
        ElementType::Hymn,
        "/:The first stanza of the following hymn is said kneeling.:/\n\nStar of ocean fairest,\n\n/:Stand.:/\n\nVirgin thou immortal,\n",
    ));
    let kinds: Vec<BlockKind> = out.iter().map(|b| b.kind).collect();
    assert_eq!(kinds, [BlockKind::Heading, BlockKind::HymnRubric, BlockKind::Stanza, BlockKind::HymnRubric, BlockKind::Stanza]);
    // A closing Amen folds into the last stanza.
    let out = blocks(&elem(ElementType::Hymn, "Now that the daylight fills the sky,\nWe lift our hearts to God on high,\n\nAmen."));
    assert_eq!(out[0].kind, BlockKind::Heading);
    let stanzas: Vec<&Block> = out.iter().filter(|b| b.kind == BlockKind::Stanza).collect();
    assert_eq!(stanzas.len(), 1, "{out:#?}");
    assert!(stanzas[0].drop_cap);
    assert!(stanzas[0].runs.iter().any(|r| r.style == RunStyle::Break));
    assert!(stanzas[0].plain_text().ends_with("Amen."));
}

#[test]
fn compline_opens_with_a_heading_and_collapsible_sections_do_not() {
    let hour = OfficeHour {
        form: PrayerForm::Private,
        date: Date::new(2026, 1, 5),
        hour: "Compline".into(),
        title: "Compline".into(),
        season: None,
        feast: String::new(),
        rank: None,
        color: None,
        paschaltide: false,
        bare: false,
        sections: vec![
            OfficeSection {
                label: String::new(),
                collapsible: false,
                bare: false,
                elements: vec![elem(ElementType::Prayer, "Pray, Father.")],
            },
            OfficeSection {
                label: "Before the Office".into(),
                collapsible: true,
                bare: false,
                elements: vec![elem(ElementType::Prayer, "Open.")],
            },
        ],
        decisions: Vec::new(),
    };
    let sections = hour_sections(&hour);
    assert_eq!(sections[0].blocks[0].plain_text(), "Opening");
    assert_eq!(sections[1].blocks[0].kind, BlockKind::Paragraph);
}

/// The text of rendered HTML, entities decoded.
fn html_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&#34;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn squeeze(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Every word the web shows, the blocks show, in the same order: the two
/// renderers share one grammar, so a native app cannot silently drop text.
#[test]
fn blocks_carry_the_same_text_as_the_web() {
    let src = FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let engine = Engine::load(&src).expect("engine");
    let data = CalendarData::load(&src).expect("calendar data");
    let year = 2026;
    let days = tools::year::office_days(&data, year).expect("office days");
    let moveable = MoveableDates::compute(year);
    let mut checked = 0;
    for (i, day) in days.iter().enumerate() {
        // Every day in private prayer; the led forms on a weekly sample.
        let forms: &[PrayerForm] = if i % 7 == 0 { &PrayerForm::ALL } else { &[PrayerForm::Private] };
        for &form in forms {
            for hour_name in HOUR_NAMES {
                let hour = engine.compose_hour(hour_name, day, &moveable, form).expect("compose");
                for section in &hour.sections {
                    let html = render_html::html::render_section_elements(&section.elements);
                    let section_blocks = element_blocks(&section.elements);
                    // A score's words (the Marian antiphon's, say) are read either way,
                    // both visibly and by a screen reader.
                    for on in [false, true] {
                        let (native, web) = (shown(&section_blocks, on), web_words(&html, on));
                        assert_eq!(native, web, "{hour_name} {} {} section {:?} chant {on}", day.date, form.as_str(), section.label);
                        let (native_said, web_said) =
                            (spoken_tokens(&native_spoken(&section_blocks, on)), spoken_tokens(&web_spoken(&html, on)));
                        assert_eq!(
                            native_said,
                            web_said,
                            "spoken mismatch: {hour_name} {} {} section {:?} chant {on}",
                            day.date,
                            form.as_str(),
                            section.label
                        );
                    }
                    // Headings exposed to screen readers match across web and native blocks
                    // (excluding the Marian antiphon's Latin title, which uses BlockKind::LatinTitle).
                    let block_h2 =
                        section_blocks.iter().filter(|b| matches!(b.kind, BlockKind::Heading | BlockKind::CommemorationHeading)).count();
                    let block_h3 = section_blocks.iter().filter(|b| b.kind == BlockKind::ItemLabel).count();
                    let block_h4 = section_blocks.iter().filter(|b| b.kind == BlockKind::CanticleSection).count();
                    assert_eq!(block_h2, html.matches("<h2").count(), "{hour_name} {} section {:?} h2", day.date, section.label);
                    assert_eq!(
                        block_h3,
                        html.matches("<h3").count() - html.matches("<div class=\"marian-antiphon\"><h3").count(),
                        "{hour_name} {} section {:?} h3",
                        day.date,
                        section.label
                    );
                    assert_eq!(
                        block_h4,
                        html.matches("<h4 class=\"canticle-section\">").count(),
                        "{hour_name} {} section {:?} h4",
                        day.date,
                        section.label
                    );
                    // Every rubric term and quiet structural mark the web glosses, the apps gloss too.
                    let underlined = section_blocks.iter().flat_map(|b| &b.runs).filter(|r| r.gloss.is_some() && !r.quiet_gloss).count();
                    assert_eq!(underlined, html.matches("class=\"gloss-term\"").count(), "{hour_name} {} rubric glosses", day.date);
                    let quiet = section_blocks.iter().filter(|b| b.marker_gloss.is_some()).count()
                        + section_blocks.iter().flat_map(|b| &b.runs).filter(|r| r.gloss.is_some() && r.quiet_gloss).count();
                    assert_eq!(quiet, html.matches("gloss-quiet").count(), "{hour_name} {} quiet glosses", day.date);
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 10_000, "only {checked} sections checked");
}

/// Matins of the Dead, which only the CLI composes so far, holds the apps to the web's words
/// too: its invitatory, lessons and responsories are drawn from the same grammar.
#[test]
fn matins_of_the_dead_carries_the_same_text_as_the_web() {
    let src = FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let engine = Engine::load(&src).expect("engine");
    let data = CalendarData::load(&src).expect("calendar data");
    let days = tools::year::office_days(&data, 2026).expect("office days");
    let all_souls = &days[calendar::Date::new(2026, 11, 2).ordinal() as usize - 1];
    for form in PrayerForm::ALL {
        let hour = engine.compose_hour("matins", all_souls, &MoveableDates::compute(2026), form).expect("compose");
        for section in &hour.sections {
            let html = render_html::html::render_section_elements(&section.elements);
            let section_blocks = element_blocks(&section.elements);
            assert_eq!(shown(&section_blocks, false), web_words(&html, false), "{} section {:?}", form.as_str(), section.label);
            let quiet = section_blocks.iter().filter(|b| b.marker_gloss.is_some()).count()
                + section_blocks.iter().flat_map(|b| &b.runs).filter(|r| r.gloss.is_some() && r.quiet_gloss).count();
            assert_eq!(quiet, html.matches("gloss-quiet").count(), "{} section {:?} quiet glosses", form.as_str(), section.label);
        }
        let kinds: Vec<BlockKind> =
            element_blocks(&hour.sections.iter().flat_map(|s| s.elements.clone()).collect::<Vec<_>>()).iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds.iter().filter(|k| **k == BlockKind::ChapterRef).count(),
            7,
            "a reference under each lesson of Scripture and a title over the sermon"
        );
    }
}

/// Every day of Matins (all five forms, chant off and on, weekly deacon/priest) matches the web's
/// visible text, canticle headings, and glosses. Spoken markers (repeated invitatory antiphons and
/// Matins responsories) and Lesson heading level (`BlockKind::Heading` vs `<h3>`) stay tracked for
/// the native Matins release, after which Matins folds directly into `blocks_carry_the_same_text_as_the_web`.
#[test]
fn ordinary_matins_forms_carry_the_same_text_as_the_web() {
    let src = FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let engine = Engine::load(&src).expect("engine");
    let data = CalendarData::load(&src).expect("calendar data");
    let days = tools::year::office_days(&data, 2026).expect("office days");
    let moveable = MoveableDates::compute(2026);
    let mut checked = 0;
    for (i, day) in days.iter().enumerate() {
        let forms: &[PrayerForm] = if i % 7 == 0 { &PrayerForm::ALL } else { &[PrayerForm::Private] };
        for &form in forms {
            let hour = engine.compose_hour("matins", day, &moveable, form).expect("compose");
            for section in &hour.sections {
                let html = render_html::html::render_section_elements(&section.elements);
                let section_blocks = element_blocks(&section.elements);
                for on in [false, true] {
                    assert_eq!(
                        shown(&section_blocks, on),
                        web_words(&html, on),
                        "matins {} {} section {:?} chant {on}",
                        day.date,
                        form.as_str(),
                        section.label
                    );
                }
                let block_h4 = section_blocks.iter().filter(|b| b.kind == BlockKind::CanticleSection).count();
                assert_eq!(
                    block_h4,
                    html.matches("<h4 class=\"canticle-section\">").count(),
                    "matins {} section {:?} h4",
                    day.date,
                    section.label
                );
                let underlined = section_blocks.iter().flat_map(|b| &b.runs).filter(|r| r.gloss.is_some() && !r.quiet_gloss).count();
                assert_eq!(underlined, html.matches("class=\"gloss-term\"").count(), "matins {} rubric glosses", day.date);
                let quiet = section_blocks.iter().filter(|b| b.marker_gloss.is_some()).count()
                    + section_blocks.iter().flat_map(|b| &b.runs).filter(|r| r.gloss.is_some() && r.quiet_gloss).count();
                assert_eq!(quiet, html.matches("gloss-quiet").count(), "matins {} quiet glosses", day.date);
                checked += 1;
            }
        }
    }
    assert!(checked > 4_000, "only {checked} Matins sections checked");
}

const HYMN: &str = "To thee before the close of day,\nCreator of the world, we pray\n\nFrom all ill dreams defend our eyes,\nFrom nightly fears and fantasies;\n\nAmen.";
/// A hymn with a rubric before a stanza, which the stanza's score does not carry.
const HYMN_KNEELING: &str = "To thee before the close of day,\nCreator of the world, we pray\n\n/:The following stanza is said kneeling.:/\n\nFrom all ill dreams defend our eyes,\nFrom nightly fears and fantasies;\n\nAmen.";
const MARIAN: &str = "Hail, holy Queen, * Mother of mercy,\nour life, our sweetness and our hope.\n\nV. Pray for us, O holy Mother of God.\nR. That we may be made worthy.\n\nLet us pray.\n\nAlmighty, everlasting God, who didst prepare.";

fn scored(kind: ElementType, text: &str, gabc: &str, sets: ScoreSpan) -> OfficeElement {
    let mut e = elem(kind, text);
    if kind == ElementType::Antiphon {
        e.label = "Salve Regina".into();
        e.slot_ref = "marian-antiphon".into();
    }
    e.score = Some(ChantScore { gabc: gabc.into(), sets });
    e
}

/// The words a front shows with Chant off, or (`on`) the words its scores set and the text around them.
fn shown(out: &[Block], on: bool) -> String {
    let hidden = if on { ChantVariant::Off } else { ChantVariant::On };
    out.iter().filter(|b| b.chant != hidden).map(|b| squeeze(&b.plain_text())).collect()
}

/// The apps' `spoken()` over `out` (mirroring `Blocks.kt` and `Blocks.swift`).
fn native_spoken(out: &[Block], on: bool) -> String {
    let hidden = if on { ChantVariant::Off } else { ChantVariant::On };
    let mut parts = Vec::new();
    for b in out.iter().filter(|b| b.chant != hidden) {
        let mut words = String::new();
        for run in &b.runs {
            match run.style {
                RunStyle::Mediant => words.push_str(": "),
                RunStyle::Cross => words.push_str(" sign of the cross "),
                RunStyle::Break => words.push(' '),
                RunStyle::Posture => {
                    words.push(' ');
                    words.push_str(run.text.trim());
                    words.push(' ');
                }
                RunStyle::Plain
                | RunStyle::Flex
                | RunStyle::Prayed
                | RunStyle::Secret
                | RunStyle::Latin
                | RunStyle::Kicker
                | RunStyle::Numeral
                | RunStyle::HebrewNumeral
                | RunStyle::IlluminatedInitial => words.push_str(&run.text),
            }
        }
        let words = words
            .replace('✠', " sign of the cross ")
            .replace('†', ", ")
            .replace('·', ".")
            .replace("℣.", "Versicle.")
            .replace("℟.", "Response.")
            .replace('℣', "Versicle")
            .replace('℟', "Response");
        let marker = match b.kind {
            BlockKind::Antiphon | BlockKind::AnnouncedAntiphon if b.marker.is_empty() => String::new(),
            BlockKind::Antiphon | BlockKind::AnnouncedAntiphon => "Antiphon.".to_string(),
            BlockKind::Versicle | BlockKind::Response => {
                b.marker.replace("℣.", "Versicle.").replace("℟.", "Response.").replace('℣', "Versicle").replace('℟', "Response")
            }
            BlockKind::Verse => String::new(),
            BlockKind::Score => {
                let num = b.marker.trim_matches(['.', ' ']);
                if num.is_empty() { String::new() } else { format!("Stanza {num}.") }
            }
            BlockKind::Heading
            | BlockKind::CommemorationHeading
            | BlockKind::ItemLabel
            | BlockKind::LatinTitle
            | BlockKind::ChapterRef
            | BlockKind::ScriptureRef
            | BlockKind::CanticleSection
            | BlockKind::Rubric
            | BlockKind::AntiphonNote
            | BlockKind::AnnouncementNote
            | BlockKind::GloriaPatri
            | BlockKind::Paragraph
            | BlockKind::ChantLine
            | BlockKind::Blessing
            | BlockKind::All
            | BlockKind::Speaker
            | BlockKind::Stanza
            | BlockKind::HymnRubric
            | BlockKind::Gap => b.marker.clone(),
        };
        if !marker.is_empty() {
            parts.push(marker);
        }
        if !words.trim().is_empty() {
            parts.push(words);
        }
    }
    parts.join(" ")
}

/// The web's words as a screen reader hears them: skips `aria-hidden="true"` and the inactive
/// `data-chant-variant`, and reads `.sr-only` text (including score lyrics and stanza numbers).
fn web_spoken(html: &str, on: bool) -> String {
    let hidden = if on { "data-chant-variant=\"off\"" } else { "data-chant-variant=\"on\"" };
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&html_text(&rest[..i]));
        rest = &rest[i..];
        let tag = &rest[..rest.find('>').unwrap() + 1];
        let name: String = tag[1..].chars().take_while(char::is_ascii_alphanumeric).collect();
        if tag.contains("aria-hidden=\"true\"") || tag.contains(hidden) {
            let end = element_end(rest, &name);
            rest = &rest[end..];
        } else {
            if !tag.starts_with("</")
                && (matches!(name.as_str(), "p" | "div" | "h2" | "h3" | "h4" | "br")
                    || tag.contains("class=\"hymn-line\"")
                    || tag.contains("class=\"source-line\""))
            {
                out.push(' ');
            }
            rest = &rest[tag.len()..];
        }
    }
    out.push_str(&html_text(rest));
    out
}

/// Spoken words normalized to lowercase alphanumeric tokens so pause punctuation differences
/// (such as `:` vs silence at a mediant) do not hide missing or mismatched spoken words.
fn spoken_tokens(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        if c.is_alphanumeric() {
            for lc in c.to_lowercase() {
                cur.push(lc);
            }
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

/// The web's words as a reader sees them with Chant `on` or off: with it on, each score by its
/// stanza number and spoken words, the words it replaces left out. Screen-reader-only expansions
/// (`class="sr-only"`) outside scores are skipped so visible text stays word-for-word with blocks.
fn web_words(html: &str, on: bool) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&squeeze(&html_text(&rest[..i])));
        rest = &rest[i..];
        let tag = &rest[..rest.find('>').unwrap() + 1];
        let name: String = tag[1..].chars().take_while(char::is_ascii_alphanumeric).collect();
        let score = on && tag.contains("class=\"chant-score");
        let hidden = if on { "data-chant-variant=\"off\"" } else { "data-chant-variant=\"on\"" };
        let sr_only = tag.contains("class=\"sr-only\"");
        if score || tag.contains(hidden) || sr_only {
            let end = element_end(rest, &name);
            if score {
                let element = &rest[..end];
                let stanza =
                    element.split("class=\"chant-stanza-number\" aria-hidden=\"true\">").nth(1).map(|n| n.split('<').next().unwrap());
                if let Some(n) = stanza {
                    out.push_str(n);
                }
                let raw_sr = html_text(element.split("class=\"sr-only\">").nth(1).unwrap().split('<').next().unwrap());
                let lyrics = match stanza {
                    Some(n) => raw_sr.strip_prefix(&format!("Stanza {n} ")).unwrap_or(&raw_sr),
                    None => &raw_sr,
                };
                out.push_str(&squeeze(lyrics));
            }
            rest = &rest[end..];
        } else {
            rest = &rest[tag.len()..];
        }
    }
    out.push_str(&squeeze(&html_text(rest)));
    out
}

/// Where the `name` element that `html` opens with closes.
fn element_end(html: &str, name: &str) -> usize {
    let (open, close) = (format!("<{name}"), format!("</{name}>"));
    let mut depth = 0;
    let mut i = 0;
    while let Some(rel) = html[i..].find('<') {
        i += rel;
        if html[i..].starts_with(&open)
            && html[i + open.len()..].chars().next().is_some_and(|c| c == '>' || c.is_ascii_whitespace() || c == '/')
        {
            depth += 1;
            i += open.len();
        } else if html[i..].starts_with(&close) {
            depth -= 1;
            i += close.len();
            if depth == 0 {
                return i;
            }
        } else {
            i += 1;
        }
    }
    html.len()
}

#[test]
fn a_hymn_s_tune_stands_before_the_stanza_it_sets() {
    let gabc = "name: t;\n%%\n(c4) To(g) thee(h) be(j)fore(h) the(g) close(h) of(g) day,(g.) (;) Cre(g)a(h)tor(j) of(h) the(g) world,(h) we(g) pray(g.) (::)";
    let e = scored(ElementType::Hymn, HYMN, gabc, ScoreSpan::FirstStanza);
    let out = blocks(&e);
    let kinds: Vec<(BlockKind, ChantVariant)> = out.iter().map(|b| (b.kind, b.chant)).collect();
    assert_eq!(
        kinds,
        [
            (BlockKind::Heading, ChantVariant::Always),
            (BlockKind::Score, ChantVariant::On),
            (BlockKind::Stanza, ChantVariant::Off),
            (BlockKind::Stanza, ChantVariant::Always)
        ]
    );
    assert!(out[1].drop_cap && out[1].score == gabc);
    assert_eq!(out[1].plain_text(), "To thee before the close of day, Creator of the world, we pray");
}

#[test]
fn a_whole_hymn_is_a_score_per_stanza_numbered_after_the_first() {
    let gabc = "name: t;\n%%\n(c4) To(g) thee(h) be(j)fore(h) the(g) close(h) of(g) day,(g.) (::) From(g) all(h) ill(j) dreams(h) de(g)fend(h) our(g) eyes,(g.) (::) A(gh)men.(g) (::)";
    let out = blocks(&scored(ElementType::Hymn, HYMN, gabc, ScoreSpan::WholeHymn));
    let scores: Vec<&Block> = out.iter().filter(|b| b.kind == BlockKind::Score).collect();
    assert_eq!(scores.len(), 2);
    assert!(scores[0].drop_cap && scores[0].marker.is_empty());
    assert!(!scores[1].drop_cap && scores[1].marker == "2.");
    assert!(scores[1].score.ends_with("A(gh)men.(g) (::)"), "{}", scores[1].score);
    assert!(scores.iter().all(|b| b.phrases));
    assert!(out.iter().filter(|b| b.kind == BlockKind::Stanza).all(|b| b.chant == ChantVariant::Off));
}

/// With Chant off a scored piece reads as it did unscored; with it on, the blocks name what the
/// web's scores set, around the same unscored text.
#[test]
fn scored_blocks_carry_the_web_s_words_either_way() {
    let hymn_gabc = "name: t;\n%%\n(c4) To(g) thee(h) (::) From(g) all(h) A(g)men.(g) (::)";
    let marian_gabc = "name: t;\n%%\n(c4) Hail,(g) ho(h)ly(g) Queen.(g) (::)";
    for e in [
        scored(ElementType::Hymn, HYMN, hymn_gabc, ScoreSpan::FirstStanza),
        scored(ElementType::Hymn, HYMN, hymn_gabc, ScoreSpan::WholeHymn),
        scored(ElementType::Hymn, HYMN_KNEELING, hymn_gabc, ScoreSpan::WholeHymn),
        scored(ElementType::Antiphon, MARIAN, marian_gabc, ScoreSpan::Antiphon),
    ] {
        let unscored = OfficeElement { score: None, ..e.clone() };
        let out = blocks(&e);
        assert_eq!(shown(&out, false), shown(&blocks(&unscored), false), "{:?}", e.score);
        let html = render_html::html::render_section_elements(std::slice::from_ref(&e));
        assert_eq!(shown(&out, false), web_words(&render_html::html::render_section_elements(&[unscored]), false));
        assert_eq!(shown(&out, true), web_words(&html, true), "{:?}", e.score);
        assert_eq!(e.text.contains("kneeling"), shown(&out, true).contains("kneeling"), "a rubric shows with Chant on too");
    }
}

/// A score is announced by the words it sets without the pointing asterisk, wherever it falls:
/// Ave Regina caelorum's ends a line.
#[test]
fn a_score_s_label_leaves_out_the_pointing() {
    let text = "Queen of the heavens, we hail thee *\nHail thee, Lady of all the Angels.\n\nV. Vouchsafe.\nR. Give me strength.";
    let e = scored(ElementType::Antiphon, text, "name: t;\n%%\n(c4) Queen(f) (::)", ScoreSpan::Antiphon);
    let label = "Queen of the heavens, we hail thee Hail thee, Lady of all the Angels.";
    let score = blocks(&e).into_iter().find(|b| b.kind == BlockKind::Score).unwrap();
    assert_eq!(score.plain_text(), label);
    let html = render_html::html::render_section_elements(&[e]);
    assert!(html.contains(&format!("<span class=\"sr-only\">{label}</span>")), "{html}");
}

/// A feast page's texts read the same on every front: each feast kept or commemorated in a year,
/// as said that day.
#[test]
fn a_feasts_texts_carry_the_same_text_as_the_web() {
    use office::feast::{DayOf, feast_texts};

    let src = FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let engine = Engine::load(&src).expect("engine");
    let data = CalendarData::load(&src).expect("calendar data");
    let cal = calendar::build_calendar(2027, &data).expect("calendar");
    let offices = office::resolve_office_days(&cal);
    let days: Vec<office::Day> = cal.days.into_iter().zip(offices).map(|(c, o)| office::Day::new(c, o)).collect();
    let moveable = MoveableDates::compute(2027);
    let (mut checked, mut hymns, mut scored) = (0, 0, 0);
    for (i, day) in days.iter().enumerate() {
        let feasts: Vec<(String, String)> =
            day.celebration.iter().chain(&day.commemorations).map(|f| (f.id.clone(), f.name.clone())).collect();
        for (id, name) in feasts {
            // By id in a commemoration's heading, by name in an hour's title, as the feast page has it.
            let is_it = |i: &str, n: &str| i == id || (i.is_empty() && n == name);
            let eve = i.checked_sub(1).map(|e| DayOf { day: &days[e], moveable: &moveable });
            for t in feast_texts(&engine, &is_it, eve, DayOf { day, moveable: &moveable }).texts {
                let (html, native) = match &t.hymn {
                    Some(_) => {
                        hymns += 1;
                        scored += usize::from(t.score.is_some());
                        let html = render_html::html::render_feast_hymn(&t.text, t.score.as_ref());
                        let blocks = crate::feast_hymn_blocks(&t.text, t.score.as_ref());
                        assert_eq!(blocks.iter().any(|b| b.kind == BlockKind::Score), t.score.is_some(), "{id} {}", t.label);
                        assert!(blocks.iter().all(|b| !b.drop_cap), "{id} {}", t.label);
                        assert_eq!(shown(&blocks, true), web_words(&html, true), "{id} {} {} sung", day.date, t.label);
                        (html, blocks)
                    }
                    None if t.prayer => (render_html::html::render_flowing_block(&t.text), text_blocks(&t.text, true)),
                    None => (render_html::html::render_liturgical_block(&t.text), text_blocks(&t.text, false)),
                };
                assert_eq!(shown(&native, false), web_words(&html, false), "{id} {} {}", day.date, t.label);
                checked += 1;
            }
        }
    }
    assert!(checked > 1_000, "only {checked} texts checked");
    assert!(hymns > 200, "only {hymns} hymns checked");
    assert!(scored > 0 && scored < hymns, "expected hymns with and without a score, got {scored} scored of {hymns}");
}

/// Each block of `hour` on `date` in private prayer, as shown with Chant off: kind, opening an
/// element, and its space.
fn spaced(hour_name: &str, date: &str) -> Vec<(BlockKind, Space, String)> {
    let src = FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let engine = Engine::load(&src).expect("engine");
    let data = CalendarData::load(&src).expect("calendar data");
    let date = Date::parse(date).expect("date");
    let day = tools::year::office_days(&data, date.year()).expect("office days").into_iter().find(|d| d.date == date).expect("day");
    let hour = engine.compose_hour(hour_name, &day, &MoveableDates::compute(date.year()), PrayerForm::Private).expect("compose");
    let mut sections = hour_sections(&hour);
    for s in &mut sections {
        s.blocks.retain(|b| b.chant != ChantVariant::On);
    }
    space_blocks(sections.iter_mut().flat_map(|s| &mut s.blocks));
    sections.into_iter().flat_map(|s| s.blocks).map(|b| (b.kind, b.space, b.plain_text().chars().take(24).collect())).collect()
}

/// The Gospel canticles are signed with the cross, set after their drop-capped first word as the
/// Vicariate's booklets set it ("Open ✠ my mouth"), so the initial stays a letter on every front.
#[test]
fn gospel_canticles_sign_the_cross_after_their_first_word() {
    let src = FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let engine = Engine::load(&src).expect("engine");
    let data = CalendarData::load(&src).expect("calendar data");
    let date = Date::parse("2026-11-23").expect("date");
    let day = tools::year::office_days(&data, date.year()).expect("office days").into_iter().find(|d| d.date == date).expect("day");
    for (hour_name, opening) in [("lauds", "Blessed "), ("vespers", "My ")] {
        let hour = engine.compose_hour(hour_name, &day, &MoveableDates::compute(date.year()), PrayerForm::Private).expect("compose");
        let sections = hour_sections(&hour);
        let verse = sections
            .iter()
            .flat_map(|s| &s.blocks)
            .find(|b| b.kind == BlockKind::Verse && b.drop_cap && b.runs.first().is_some_and(|r| r.text == opening))
            .unwrap_or_else(|| panic!("{hour_name}: no verse opening {opening:?}"));
        assert_eq!(verse.runs[1].style, RunStyle::Cross, "{hour_name}: {:#?}", verse.runs);
    }
}

/// The steps rise in order, each a fraction of the body line no larger than a line.
#[test]
fn the_rhythm_steps_rise_within_a_line() {
    for pair in Space::ALL.windows(2) {
        assert!(pair[0] < pair[1] && pair[0].lines() < pair[1].lines(), "{pair:?}");
    }
    assert_eq!(Space::None.lines(), 0.0);
    assert_eq!(Space::Section.lines(), 1.0);
}

/// Sext's run from the opening into the psalmody, the page that showed the rhythm uneven: the
/// part's heading takes the only large space, the hymn's title sits close under it, and the
/// hymn gives way to the psalmody by a group's threshold, the antiphon bound to its psalm.
#[test]
fn sext_moves_from_hymn_to_psalm_by_steps() {
    let blocks = spaced("sext", "2026-10-29");
    let at = |kind: BlockKind| blocks.iter().position(|b| b.0 == kind).unwrap_or_else(|| panic!("{kind:?} in {blocks:#?}"));
    let hymn = blocks.iter().position(|b| b.0 == BlockKind::Heading && b.2 == "Hymn").expect("hymn heading");
    let antiphon = at(BlockKind::AnnouncedAntiphon);
    let steps: Vec<(BlockKind, Space)> = blocks[hymn - 1..antiphon + 4].iter().map(|b| (b.0, b.1)).collect();
    use BlockKind as K;
    assert_eq!(
        steps,
        [
            (K::Paragraph, Space::Stanza),
            (K::Heading, Space::Section),
            (K::LatinTitle, Space::Line),
            (K::Stanza, Space::Bind),
            (K::Stanza, Space::Stanza),
            (K::Stanza, Space::Stanza),
            (K::AnnouncedAntiphon, Space::Group),
            (K::ItemLabel, Space::Bind),
            (K::Verse, Space::Bind),
            (K::Verse, Space::Line),
        ],
        "{blocks:#?}"
    );
}

/// Over a year's hours: a heading always opens with a part's space and nothing else does; the
/// lines within an element never stand further apart than stanzas; and a group's threshold
/// falls only where psalmody begins or ends.
#[test]
fn the_rhythm_holds_across_a_year() {
    let src = FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let engine = Engine::load(&src).expect("engine");
    let data = CalendarData::load(&src).expect("calendar data");
    let year = 2026;
    let moveable = MoveableDates::compute(year);
    let mut checked = 0;
    for day in tools::year::office_days(&data, year).expect("office days") {
        for hour_name in COMPOSABLE_HOURS {
            let hour = engine.compose_hour(hour_name, &day, &moveable, PrayerForm::Private).expect("compose");
            let blocks: Vec<Block> = hour_sections(&hour).into_iter().flat_map(|s| s.blocks).collect();
            for (i, b) in blocks.iter().enumerate() {
                let at =
                    || format!("{hour_name} {} block {i} {:?} after {:?}", day.date, b.kind, blocks.get(i.wrapping_sub(1)).map(|p| p.kind));
                let heading = matches!(b.kind, BlockKind::Heading | BlockKind::CommemorationHeading);
                assert_eq!(heading && i > 0, b.space == Space::Section, "{}", at());
                if !b.starts_element && !heading && b.kind != BlockKind::Score {
                    assert!(b.space <= Space::Stanza, "{}", at());
                }
                if b.space == Space::Group {
                    let prev = blocks[i - 1].kind;
                    let psalmody = |k: BlockKind| {
                        matches!(k, BlockKind::Antiphon | BlockKind::AnnouncedAntiphon | BlockKind::ItemLabel | BlockKind::Score)
                    };
                    assert!(psalmody(b.kind) || psalmody(prev) || prev == BlockKind::Stanza, "{}", at());
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 100_000, "only {checked} blocks checked");
}

/// The web sets the same steps: each `--space-*` property in style.css is the step's fraction of
/// the prayer's line, so the web and the apps keep one rhythm.
#[test]
fn the_web_sets_the_same_steps() {
    let css =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/office-web/static/style.css")).expect("style.css");
    for step in Space::ALL.into_iter().filter(|s| *s != Space::None) {
        let property = format!("--space-{}:", step.name());
        let at = css.find(&property).unwrap_or_else(|| panic!("{property} in style.css"));
        let value = css[at + property.len()..].split(';').next().unwrap().trim();
        let lines = if value == "var(--line)" {
            1.0
        } else {
            let factor =
                value.strip_prefix("calc(var(--line) * ").and_then(|v| v.strip_suffix(')')).unwrap_or_else(|| panic!("{property} {value}"));
            factor.parse::<f32>().expect("factor")
        };
        assert_eq!(lines, step.lines(), "{property} {value}");
    }
}

/// The Cross's commemoration heading keeps the kicker but carries the Cross's own note, as the web's.
#[test]
fn the_cross_commemoration_kicker_carries_the_cross_note() {
    let kicker = |label: &str| section_heading(label).runs[0].gloss.map(|g| g.title);
    assert_eq!(kicker("Commemoration of the Cross"), Some(presentation::gloss::COMMEMORATION_OF_CROSS_GLOSS.title));
    assert_eq!(kicker("Commemoration of St Mark"), Some(presentation::gloss::ORDO_COMMEMORATION_GLOSS.title));
}

/// A blessing runs "Blessing." in before its words (`BlockKind::Blessing`), close under the ℣
/// that asks it: in one text, as Compline's opening, or as Matins' two elements.
#[test]
fn a_blessing_runs_its_label_in_close_under_its_ask() {
    let one = blocks(&elem(
        ElementType::Versicle,
        "V. Lord, grant a blessing.\nBlessing. The Lord Almighty grant us a quiet night and a perfect end.\nR. Amen.",
    ));
    let kinds: Vec<BlockKind> = one.iter().map(|b| b.kind).collect();
    assert_eq!(kinds, [BlockKind::Versicle, BlockKind::Blessing, BlockKind::Response]);
    assert_eq!(one[1].marker, "Blessing.");
    assert!(one[1].runs[0].text.starts_with("The Lord Almighty"), "{:?}", one[1].runs);
    assert_eq!(one[1].space, Space::Line);

    let two = element_blocks(&[
        elem(ElementType::Versicle, "V. Lord, grant a blessing."),
        elem(ElementType::Blessing, "Blessing. May the Only-begotten Son of God mercifully bless us and help us.\nR. Amen."),
    ]);
    assert_eq!(two[1].kind, BlockKind::Blessing);
    assert!(two[1].starts_element);
    assert_eq!(two[1].space, Space::Line, "the blessing's element keeps close under the ask's");
}

#[test]
fn an_invitatory_marks_its_first_saying_and_sets_its_strophes_as_verses() {
    let out = blocks(&elem(
        ElementType::Invitatory,
        "Ant. The King unto whom all live, * O come, let us worship.\nO come, let us sing unto the Lord: † let us heartily rejoice.\nAnt. O come, let us worship.\nFor the Lord is a great God.",
    ));
    let kinds: Vec<BlockKind> = out.iter().map(|b| b.kind).collect();
    assert_eq!(kinds, [BlockKind::Antiphon, BlockKind::Verse, BlockKind::Antiphon, BlockKind::Verse], "{out:#?}");
    // The first strophe opens on the initial, as render-html's; the rest are unnumbered verses.
    assert!(out[1].drop_cap && !out[3].drop_cap && out[3].marker.is_empty());
    // "Ant." marks the first saying only; the repeats stand unmarked, as the web's.
    assert_eq!((out[0].marker.as_str(), out[0].marker_gloss.map(|g| g.title)), ("Ant.", Some("Invitatory")));
    assert!(out[2].marker.is_empty() && out[2].marker_gloss.is_none());
    // The † is its own quiet run, as the web's `.flex`.
    assert_eq!(styles(&out[1]), [RunStyle::Plain, RunStyle::Flex, RunStyle::Plain]);
    assert_eq!(out[1].runs[1].text, "†");
}

#[test]
fn lesson_attribution_emits_chapter_ref_block() {
    let mut lesson = OfficeElement::new(ElementType::Lesson, "~Homily by S. Bede\nLet us consider.");
    lesson.label = "Lesson IX".into();
    lesson.incipit = "Luke 11:27, 28".into();
    let out = blocks(&lesson);
    assert_eq!(out[1].kind, BlockKind::ChapterRef);
    assert_eq!(out[1].runs[0].text, "Luke 11:27, 28");
    assert_eq!(out[2].kind, BlockKind::ChapterRef);
    assert_eq!(out[2].runs[0].text, "Homily by S. Bede");
}

#[test]
fn great_o_antiphons_illuminate_across_dec_17_to_23_and_commemorations() {
    let src = FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let engine = Engine::load(&src).expect("engine");
    let data = CalendarData::load(&src).expect("calendar data");
    let expected = [
        (17, "O Sapientia"),
        (18, "O Adonai"),
        (19, "O Radix Jesse"),
        (20, "O Clavis David"),
        (21, "O Oriens"),
        (22, "O Rex Gentium"),
        (23, "O Emmanuel"),
    ];
    // 2026 covers ferias (17, 18, 22, 23), Expectation of the BVM commemoration with "O holy Mary" (17),
    // doubled I Vespers of Advent IV (19), and St Thomas Apostle commemorations (20, 21).
    let days = tools::year::office_days(&data, 2026).expect("office days");
    let moveable = MoveableDates::compute(2026);
    for (day_num, latin) in expected {
        let day = &days[Date::new(2026, 12, day_num).ordinal() as usize - 1];
        let hour = engine.compose_hour("vespers", day, &moveable, PrayerForm::Private).expect("compose");
        let all: Vec<Block> = hour_sections(&hour).into_iter().flat_map(|s| s.blocks).collect();
        let illuminated: Vec<&Block> =
            all.iter().filter(|b| b.runs.first().is_some_and(|r| r.style == RunStyle::IlluminatedInitial)).collect();
        assert!(!illuminated.is_empty(), "2026-12-{day_num}: expected illuminated Great O Antiphon");
        for b in &illuminated {
            let lead = &b.runs[0];
            assert_eq!(lead.text, "O");
            assert!(lead.quiet_gloss);
            let gloss = lead.gloss.expect("great O gloss");
            assert_eq!(gloss.title, latin, "2026-12-{day_num}");
            assert_eq!(gloss.acrostic.is_some(), day_num == 23, "2026-12-{day_num}");
        }
        // On 17 December 2026, Expectation of the BVM's "O holy Mary" must stay untouched.
        if day_num == 17 {
            let virgin = all.iter().find(|b| b.plain_text().contains("O holy Mary")).expect("Expectation BVM commemoration antiphon");
            assert_ne!(virgin.runs[0].style, RunStyle::IlluminatedInitial);
            assert!(virgin.runs[0].gloss.is_none());
        }
    }
}

#[test]
fn responsory_marks_both_repeats() {
    let runs = chant_runs("Deliver me * When heaven * When thou");
    assert_eq!(runs.iter().filter(|r| r.style == RunStyle::Mediant).count(), 2);
    assert!(runs.iter().all(|r| !r.text.contains(" * ")));
}
