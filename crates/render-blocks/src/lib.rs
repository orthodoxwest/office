//! Platform-neutral layout of a composed hour for the native apps: each section a list of blocks,
//! each block a paragraph of styled runs. It follows the HTML renderer's line grammar (pointed
//! verses, ℣/℟ lines, hymn stanzas, spoken and secret spans), so Kotlin and Swift only map kinds
//! and styles onto their own text systems and never parse liturgical text themselves.
//!
//! Every run of display text passes through the same typography as the web and the booklet.

pub mod hour_light;
pub mod initials;
pub mod tempo;
pub mod wall;

pub use hour_light::{HourLight, LightFrame, light_at};
pub use initials::{InitialFit, initial_fit, initial_size};
pub use tempo::{Beat, Curve, Tempo};
pub use wall::Wall;

use corpus::lines::{
    BlockKind as LineKind, BlockLine, PsalmItem, hymn_rubric_stanza, hymn_rubric_text, hymn_sung_stanza_rubrics, hymn_sung_stanzas,
    marian_antiphon_part, parse_block, parse_hymn, parse_psalm,
};
use corpus::typography::{soften_drop_cap_opening, typeset};
use liturgy::{
    ChantScore, ElementType, INVITATORY_ANTIPHON, OfficeElement, OfficeHour, PostureAnchor, PostureCue, RubricSpan, ScoreSpan, VoiceSpan,
    posture_cues_at, split_words,
};
use presentation::gloss::{
    ANTIPHON_GLOSS, Gloss, GlossRun, INVITATORY_GLOSS, ORDO_COMMEMORATION_GLOSS, POSTURE_GLOSS, PSALM_NUMBER_GLOSS, gloss_runs,
    heading_gloss,
};

/// What a block is, which decides its paragraph style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    /// A section or item heading ("Hymn", "Chapter", a section's label).
    Heading,
    /// A commemoration heading: a `Kicker` run, a `Break`, then the feast's name on its own line
    /// (the web's block-level `.commemoration-kicker`).
    CommemorationHeading,
    /// A psalm or canticle label, its Latin incipit as a `Latin` run.
    ItemLabel,
    /// A hymn's or Marian antiphon's Latin title.
    LatinTitle,
    /// A chapter's citation.
    ChapterRef,
    /// A scripture reference before verses or inside a block.
    ScriptureRef,
    /// A heading inside a long canticle.
    CanticleSection,
    /// Rubric text, red except for `Prayed` runs.
    Rubric,
    /// A rubric that annotates the antiphon above it (a psalm's opening words
    /// that the antiphon has just said are not repeated): set as a rubric,
    /// close under the antiphon's words, past its marker.
    AntiphonNote,
    /// The same note under an announced antiphon: centred beneath its words,
    /// as the web's `.antiphon-announce + .unrepeated-note`.
    AnnouncementNote,
    /// An antiphon; the marker is "Ant.".
    Antiphon,
    /// An antiphon only announced before its psalm (its opening words): set
    /// centred over the psalm's label, as the web's `.antiphon-announce`.
    AnnouncedAntiphon,
    /// A pointed psalm or canticle verse; the marker is its printed number, if any.
    Verse,
    /// The Gloria Patri after a psalm: two pointed lines separated by a `Break`
    /// run, set on the verses' edge, each line's wrap hanging beneath its start.
    GloriaPatri,
    /// Prose, or preserved lines separated by `Break` runs.
    Paragraph,
    /// A sung line of a Marian antiphon.
    ChantLine,
    /// A versicle; the marker is ℣.
    Versicle,
    /// A blessing; the marker is "Blessing.", run in before its words in the rubrics' small red
    /// as the Monastic Diurnal prints it (p. 147), the words on the edge the ℣/℟ lines' words
    /// share, as the web's `.blessing-line`.
    Blessing,
    /// A response; the marker is ℟., or empty for a short responsory's opening.
    Response,
    /// A line said by all; the marker is "All:".
    All,
    /// The speaker of the turn that follows ("Leader", "People").
    Speaker,
    /// A hymn stanza, its lines separated by `Break` runs.
    Stanza,
    /// A rubric among a hymn's stanzas ("The following stanza is said
    /// kneeling."), centred in the hymn's column, as the web's `.hymn-rubric`.
    HymnRubric,
    /// A chant score (`Block::score`, GABC) in place of words the reader sings: a hymn's tune,
    /// a stanza of a whole engraved hymn (its number the marker), or a Marian antiphon. Its runs
    /// are the words it sets, for screen readers; `drop_cap` marks the score that takes the
    /// initial.
    Score,
    /// Vertical space between groups of lines; it has no runs.
    Gap,
}

/// Which of the reader's Chant settings shows a block: a scored piece carries its score and
/// its words side by side, as the web's `data-chant-variant`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChantVariant {
    /// Shown either way.
    Always,
    /// Words a score sets: shown with Chant off.
    Off,
    /// The score: shown with Chant on.
    On,
}

/// How a run of text is set within its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RunStyle {
    Plain,
    /// The pointing asterisk between half-verses, bound to the half it ends.
    Mediant,
    /// The flex †, and the invitatory's divisions: muted as the mediant is, but on the line.
    Flex,
    /// The ✠ sign of the cross.
    Cross,
    /// Words quoted in a rubric for recitation, set as prayer, not rubric.
    Prayed,
    /// Words not said aloud: a secret prayer's silent part, or a psalm's
    /// opening words that its antiphon has just said. Set in the `unsaid` tone.
    Secret,
    /// A Latin title or incipit.
    Latin,
    /// The small lead-in of a commemoration heading.
    Kicker,
    /// A congregational posture cue in the psalmody ("Sit.", "Bow."), set as a small red rubric.
    Posture,
    /// A preserved line break; its text is "\n".
    Break,
    /// A psalm's numbers in its small-caps label ("66 (67)"), set in lining
    /// figures out of small caps, as the web's `.psalm-num`.
    Numeral,
    /// The Hebrew number beside it ("(67)"), muted and a little smaller, as the
    /// web's `.psalm-heb`.
    HebrewNumeral,
    /// The small illuminated opening O of a Great Antiphon of Advent (17–23 December),
    /// seated on the baseline in warm gold (the web's `.o-initial`).
    IlluminatedInitial,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub style: RunStyle,
    /// A rubric term or structural label a newcomer can tap for a short note
    /// (`presentation::gloss`).
    pub gloss: Option<&'static Gloss>,
    /// True for structural marks (Ant., psalm Hebrew number, Chapter, Preces, Suffrage):
    /// tappable for the note with no underline at rest.
    pub quiet_gloss: bool,
}

impl Run {
    fn new(text: impl Into<String>, style: RunStyle) -> Run {
        Run { text: text.into(), style, gloss: None, quiet_gloss: false }
    }

    fn with_quiet_gloss(text: impl Into<String>, style: RunStyle, gloss: Option<&'static Gloss>) -> Run {
        Run { text: text.into(), style, gloss, quiet_gloss: gloss.is_some() }
    }
}

/// One paragraph of an hour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    /// A sigil, verse number, or "Ant." set in the gutter before the text.
    pub marker: String,
    /// A quiet note a tap on `marker` opens (e.g. "Ant."), with no underline at rest.
    pub marker_gloss: Option<&'static Gloss>,
    /// An opening that takes an initial, as the web marks them: a psalm's or
    /// canticle's first verse, a hymn's first stanza, a Marian antiphon's sung
    /// opening, and the first line of a chapter, a spoken collect, the corporate
    /// Lord's Prayer, or a short responsory (whose initial is raised, not dropped).
    pub drop_cap: bool,
    /// The first block of a liturgical element: layout keeps more air between
    /// elements than between the lines of one.
    pub starts_element: bool,
    pub runs: Vec<Run>,
    /// Which Chant setting shows the block.
    pub chant: ChantVariant,
    /// A `Score` block's GABC; empty for every other kind.
    pub score: String,
    /// A hymn's score set phrase by phrase, each line of a verse on a staff of its own.
    pub phrases: bool,
    /// The space above the block, after the block shown before it ([`space_blocks`]).
    pub space: Space,
}

impl Block {
    fn new(kind: BlockKind, runs: Vec<Run>) -> Block {
        Block {
            kind,
            marker: String::new(),
            marker_gloss: None,
            drop_cap: false,
            starts_element: false,
            runs,
            chant: ChantVariant::Always,
            score: String::new(),
            phrases: false,
            space: Space::None,
        }
    }

    fn marked(kind: BlockKind, marker: &str, runs: Vec<Run>) -> Block {
        Block { marker: marker.to_string(), ..Block::new(kind, runs) }
    }

    /// A score in place of `words`.
    fn score(score: &ChantScore, gabc: &str, words: &str, initial: bool) -> Block {
        Block {
            drop_cap: initial,
            chant: ChantVariant::On,
            // The opening score carries its mode's figure, which the engine sets over the initial.
            score: if initial { score.with_mode_figure(gabc) } else { gabc.to_string() },
            phrases: score.sets != ScoreSpan::Antiphon,
            ..Block::new(BlockKind::Score, vec![Run::new(typeset(words.trim()), RunStyle::Plain)])
        }
    }

    /// The block's words as read: marker, then runs.
    pub fn plain_text(&self) -> String {
        let mut s = self.marker.clone();
        if !s.is_empty() && !self.runs.is_empty() {
            s.push(' ');
        }
        s.extend(self.runs.iter().map(|r| r.text.as_str()));
        s
    }
}

/// The steps of the hour's vertical rhythm (its motion is [`Tempo`]'s), each a fraction of the prayer's body line, so the
/// space grows with the text on every front. The web's `--space-*` properties (style.css) and the
/// apps' gaps are these fractions of the line; a step's name says what it separates. The
/// printed Monastic Diurnal steps the same way: lines of one unit set solid, a head close to
/// what it introduces, stanzas and psalms half a line apart, a full line before a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Space {
    /// Nothing between: the first block, or lines sung as one piece.
    None,
    /// The lines of one element: verse to verse, ℣ to ℟, a speaker to their words.
    Line,
    /// A head and what it introduces: a heading to its title, a psalm's label to its first
    /// verse, an antiphon to its psalm, a psalm to its closing antiphon.
    Bind,
    /// Stanza to stanza, the Gloria Patri after its psalm, and one element to the next within
    /// a part of the office.
    Stanza,
    /// Between groups within a part: the hymn to the psalmody, one psalm's group to the next.
    Group,
    /// Before a part of the office (its heading, under a small cross).
    Section,
}

impl Space {
    pub const ALL: [Space; 6] = [Space::None, Space::Line, Space::Bind, Space::Stanza, Space::Group, Space::Section];

    /// The step as a fraction of the body line.
    pub fn lines(self) -> f32 {
        match self {
            Space::None => 0.0,
            Space::Line => 0.15,
            Space::Bind => 0.3,
            Space::Stanza => 0.45,
            Space::Group => 0.75,
            Space::Section => 1.0,
        }
    }

    /// The step's name, as the web's `--space-*` property names it.
    pub fn name(self) -> &'static str {
        match self {
            Space::None => "none",
            Space::Line => "line",
            Space::Bind => "bind",
            Space::Stanza => "stanza",
            Space::Group => "group",
            Space::Section => "section",
        }
    }
}

fn space_between(prev: BlockKind, prev_starts: bool, cur: &Block) -> Space {
    use BlockKind as K;
    let heading = |k: BlockKind| matches!(k, K::Heading | K::CommemorationHeading);
    let antiphon = |k: BlockKind| matches!(k, K::Antiphon | K::AnnouncedAntiphon);
    let note = |k: BlockKind| matches!(k, K::AntiphonNote | K::AnnouncementNote);
    // A psalm's last line, before its closing antiphon: a verse, or the Gloria it absorbed.
    let psalm_end = prev == K::Verse || (prev == K::GloriaPatri && !prev_starts);
    match (prev, cur.kind) {
        _ if heading(cur.kind) => Space::Section,
        (_, K::LatinTitle | K::ChapterRef) if heading(prev) => Space::Line,
        _ if heading(prev) => Space::Bind,
        // A source's blank line: one stanza's space, all of it above the gap.
        (_, K::Gap) => Space::Stanza,
        (K::Gap, _) => Space::None,
        (K::ItemLabel | K::LatinTitle | K::ChapterRef | K::ScriptureRef | K::CanticleSection, _) => Space::Bind,
        _ if note(cur.kind) => Space::Line,
        (_, K::ItemLabel) if antiphon(prev) || note(prev) => Space::Bind,
        // A psalm after another under one antiphon, or a canticle after the opening versicles.
        (_, K::ItemLabel) => Space::Group,
        (K::Speaker, _) => Space::Line,
        // A blessing close under the ℣ that asks it, though Matins sets the two as elements of
        // their own (the ask is the leader's).
        (K::Versicle, K::Blessing) => Space::Line,
        // A closing antiphon sits close under its psalm.
        (_, K::Antiphon) if cur.starts_element && psalm_end => Space::Bind,
        // An antiphon opens a group of psalmody: the threshold from what came before, the
        // last group's closing antiphon or the hymn.
        _ if antiphon(cur.kind) && cur.starts_element => Space::Group,
        // What follows a closing antiphon or a hymn opens a group of its own.
        _ if cur.starts_element && (antiphon(prev) || matches!(prev, K::Stanza | K::Score)) => Space::Group,
        (K::Verse, K::GloriaPatri | K::CanticleSection) => Space::Stanza,
        (K::Stanza | K::HymnRubric | K::Score, K::Stanza | K::HymnRubric) | (K::Stanza | K::HymnRubric, K::Score) => Space::Stanza,
        // A new speaker's turn.
        (_, K::Speaker) => Space::Stanza,
        // A whole hymn engraved, stanza by stanza: room above each for its number, to which
        // each front adds a band of the number's own (style.css's `.chant-stanza` margin).
        (K::Score, K::Score) => Space::Group,
        (K::ChantLine, K::ChantLine) => Space::None,
        _ if cur.starts_element => Space::Stanza,
        _ => Space::Line,
    }
}

/// Sets each block's space after the block before it, across sections: the blocks as shown.
pub fn space_blocks<'a>(blocks: impl IntoIterator<Item = &'a mut Block>) {
    let mut prev = None;
    for b in blocks {
        b.space = prev.map_or(Space::None, |(kind, starts)| space_between(kind, starts, b));
        prev = Some((b.kind, b.starts_element));
    }
}

/// A section of an hour; a collapsible section opens closed under its label. A bare section
/// (`OfficeSection::bare`, Vespers of the Dead after the day's Vespers) sets its initials in the
/// muted ink, as the web's `section-bare` does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionBlocks {
    pub label: String,
    pub collapsible: bool,
    pub bare: bool,
    pub blocks: Vec<Block>,
}

/// The hour's sections as blocks. An uncollapsible labelled section opens with
/// its heading, and Compline's unlabelled first section is the Opening, as on
/// the web.
pub fn hour_sections(hour: &OfficeHour) -> Vec<SectionBlocks> {
    let compline = hour.hour.eq_ignore_ascii_case("compline");
    let mut sections: Vec<SectionBlocks> = hour
        .sections
        .iter()
        .enumerate()
        .map(|(i, section)| {
            let mut blocks = Vec::new();
            if !section.collapsible {
                if !section.label.is_empty() {
                    blocks.push(section_heading(&section.label));
                } else if compline && i == 0 {
                    blocks.push(section_heading("Opening"));
                }
            }
            blocks.extend(element_blocks(&section.elements));
            SectionBlocks { label: section.label.clone(), collapsible: section.collapsible, bare: section.bare, blocks }
        })
        .collect();
    space_blocks(sections.iter_mut().flat_map(|s| &mut s.blocks));
    sections
}

/// A section's elements, a psalm or canticle absorbing the doxology after it.
pub fn element_blocks(elems: &[OfficeElement]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < elems.len() {
        let elem = &elems[i];
        let mut doxology = None;
        if elem.kind.is_psalmody() && elems.get(i + 1).is_some_and(|next| next.kind == ElementType::PsalmDoxology) {
            doxology = Some(&elems[i + 1]);
            i += 1;
        }
        let start = out.len();
        push_element(&mut out, elem, doxology);
        if let Some(first) = out.get_mut(start) {
            first.starts_element = true;
        }
        i += 1;
    }
    for block in &mut out {
        quiet_flexes(&mut block.runs);
    }
    space_blocks(&mut out);
    out
}

/// A text standing alone, as a feast's page sets its antiphons, versicles and collect: a prayer
/// flows, anything else keeps its lines (`render_html` sets the same text the same way).
pub fn text_blocks(text: &str, prayer: bool) -> Vec<Block> {
    let mut out = Vec::new();
    liturgical_block(&mut out, text, if prayer { Mode::Flow } else { Mode::PreserveLines }, false);
    out
}

/// A feast page's hymn: choose the chant variant before spacing the stanzas under the fold that names it
/// (its label and Latin title). The page opens only its collect on a dropped initial, so the
/// hymn's first stanza has none (as render-html's `render_feast_hymn`).
pub fn feast_hymn_blocks(text: &str, score: Option<&ChantScore>) -> Vec<Block> {
    let mut out = Vec::new();
    scored_hymn(&mut out, text, score, false);
    out
}

/// A section heading, separating a commemoration's lead-in from its feast.
pub fn section_heading(label: &str) -> Block {
    if let Some(name) = label.strip_prefix("Commemoration of ").filter(|n| !n.is_empty()) {
        return Block::new(
            BlockKind::CommemorationHeading,
            vec![
                // The Cross keeps its own note; any other is a commemorated feast or season.
                Run::with_quiet_gloss(
                    "Commemoration of",
                    RunStyle::Kicker,
                    Some(heading_gloss(label).unwrap_or(&ORDO_COMMEMORATION_GLOSS)),
                ),
                Run::new("\n", RunStyle::Break),
                Run::new(typeset(name), RunStyle::Plain),
            ],
        );
    }
    let runs = match heading_gloss(label) {
        Some(g) => vec![Run::with_quiet_gloss(typeset(label), RunStyle::Plain, Some(g))],
        None => text_runs(label),
    };
    Block::new(BlockKind::Heading, runs)
}

/// A psalm's, canticle's or invitatory's label with its numbering and Latin
/// incipit; none when it has no label.
fn psalm_label(elem: &OfficeElement) -> Option<Block> {
    if elem.label.is_empty() {
        return None;
    }
    let mut runs = match elem.psalm_label_parts() {
        Some((word, greek, "")) => vec![Run::new(word, RunStyle::Plain), Run::new(typeset(greek), RunStyle::Numeral)],
        Some((word, greek, hebrew)) => vec![
            Run::new(word, RunStyle::Plain),
            Run::new(format!("{}\u{a0}", typeset(greek)), RunStyle::Numeral),
            Run::with_quiet_gloss(typeset(hebrew), RunStyle::HebrewNumeral, Some(&PSALM_NUMBER_GLOSS)),
        ],
        None => text_runs(&elem.label),
    };
    if !elem.incipit.is_empty() {
        runs.push(Run::new("\u{a0}· ", RunStyle::Plain));
        runs.push(Run::with_quiet_gloss(typeset(&elem.incipit), RunStyle::Latin, Some(&presentation::gloss::PSALM_INCIPIT_GLOSS)));
    }
    Some(Block::new(BlockKind::ItemLabel, runs))
}

fn push_element(out: &mut Vec<Block>, elem: &OfficeElement, doxology: Option<&OfficeElement>) {
    match elem.kind {
        ElementType::Heading => out.push(section_heading(&elem.text)),
        ElementType::Rubric => out.push(rubric(elem)),
        ElementType::OpeningAcclamation => out.push(Block::new(BlockKind::Paragraph, chant_runs(&elem.text))),
        ElementType::Antiphon => {
            if elem.label.is_empty() {
                let kind = if elem.announce { BlockKind::AnnouncedAntiphon } else { BlockKind::Antiphon };
                let text = elem.display_text();
                let runs = if let (Some(gloss), Some(rest)) =
                    (presentation::gloss::great_antiphon_gloss(&elem.source_ref), text.strip_prefix('O'))
                {
                    let mut runs = vec![Run::with_quiet_gloss("O", RunStyle::IlluminatedInitial, Some(gloss))];
                    runs.extend(chant_runs(rest));
                    runs
                } else {
                    chant_runs(&text)
                };
                let mut block = Block::marked(kind, "Ant.", runs);
                block.marker_gloss = Some(&ANTIPHON_GLOSS);
                out.push(block);
            } else {
                let gloss = presentation::gloss::marian_antiphon_gloss(&elem.label);
                let runs = match gloss {
                    Some(g) => vec![Run::with_quiet_gloss(typeset(&elem.label), RunStyle::Latin, Some(g))],
                    None => text_runs_styled(&elem.label, RunStyle::Latin),
                };
                out.push(Block::new(BlockKind::LatinTitle, runs));
                marian_antiphon(out, &elem.text, elem.score.as_ref());
            }
        }
        ElementType::Psalm | ElementType::Canticle => {
            let unrepeated = elem.unrepeated_rubric();
            if !unrepeated.is_empty() {
                let announced = out.last().is_some_and(|b| b.kind == BlockKind::AnnouncedAntiphon);
                let kind = if announced { BlockKind::AnnouncementNote } else { BlockKind::AntiphonNote };
                out.push(Block { kind, ..rubric_block(&unrepeated) });
            }
            if let Some(label) = psalm_label(elem) {
                out.push(label);
            }
            psalm_verses(out, &elem.text, &elem.postures, elem.unrepeated.as_ref().map_or(0, |u| u.words));
            if let Some(doxology) = doxology.filter(|d| !d.text.is_empty()) {
                out.push(gloria_patri(&doxology.text, &doxology.postures));
            }
        }
        ElementType::Hymn => {
            out.push(section_heading("Hymn"));
            if !elem.label.is_empty() {
                out.push(Block::new(
                    BlockKind::LatinTitle,
                    vec![Run::with_quiet_gloss(typeset(&elem.label), RunStyle::Latin, Some(&presentation::gloss::HYMN_TITLE_GLOSS))],
                ));
            }
            scored_hymn(out, &elem.text, elem.score.as_ref(), true);
        }
        ElementType::Versicle | ElementType::Response | ElementType::Blessing | ElementType::Doxology | ElementType::Dialogue => {
            cued_block(out, &elem.text, Mode::PreserveLines, false, &elem.postures);
        }
        ElementType::Invitatory => {
            if let Some(label) = psalm_label(elem) {
                out.push(label);
            }
            // The psalm's strophes are set as a psalm's verses, the first on the initial
            // (as render-html's). The antiphon is marked "Ant." on its first saying only;
            // its repeats are antiphons with no marker, opening where "Ant." stands.
            let mut first_strophe = true;
            let mut first_antiphon = true;
            for line in elem.text.split('\n').filter(|l| !l.trim().is_empty()) {
                match line.strip_prefix(INVITATORY_ANTIPHON) {
                    Some(antiphon) if first_antiphon => {
                        first_antiphon = false;
                        let mut block = Block::marked(BlockKind::Antiphon, "Ant.", chant_runs(antiphon));
                        block.marker_gloss = Some(&INVITATORY_GLOSS);
                        out.push(block);
                    }
                    Some(antiphon) => out.push(Block::new(BlockKind::Antiphon, chant_runs(antiphon))),
                    None if first_strophe => {
                        first_strophe = false;
                        let mut block = Block::new(BlockKind::Verse, cross_runs(&soften_drop_cap_opening(line), RunStyle::Plain));
                        block.drop_cap = true;
                        out.push(block);
                    }
                    None => out.push(Block::new(BlockKind::Verse, cross_runs(line, RunStyle::Plain))),
                }
            }
        }
        ElementType::Lesson => {
            if !elem.label.is_empty() {
                out.push(section_heading(&elem.label));
            }
            if !elem.incipit.is_empty() {
                out.push(Block::new(BlockKind::ChapterRef, text_runs(&elem.incipit)));
            }
            let start = out.len();
            liturgical_block(out, &elem.text, Mode::Flow, false);
            mark_opening(out, start, |b| b.kind == BlockKind::Paragraph);
        }
        ElementType::ShortResponsory | ElementType::Responsory => {
            let start = out.len();
            liturgical_block(out, &elem.text, Mode::PreserveLines, true);
            mark_opening(out, start, |b| b.kind == BlockKind::Response && b.marker.is_empty());
        }
        ElementType::CorporateLordPrayer => corporate_lord_prayer(out, elem),
        ElementType::Collect => {
            if elem.voice.is_empty() {
                let start = out.len();
                liturgical_block(out, &elem.text, Mode::Flow, false);
                mark_opening(out, start, |b| b.kind == BlockKind::Paragraph);
            } else {
                voice_block(out, &elem.voice, Mode::Flow);
            }
        }
        ElementType::Prayer | ElementType::Reading => {
            if let Some(turns) = elem.speaker_turns().filter(|t| !t.is_empty()) {
                for turn in turns {
                    let role = turn.role.expect("speaker turns carry roles");
                    out.push(Block::new(BlockKind::Speaker, vec![Run::new(role.label(), RunStyle::Plain)]));
                    liturgical_block(out, &turn.text, Mode::Flow, false);
                }
            } else if !elem.voice.is_empty() && elem.voice.iter().all(|s| s.role.is_none()) {
                voice_block(out, &elem.voice, Mode::Flow);
            } else if elem.source_ref.starts_with("ordinary/matins/absolution-") {
                let start = out.len();
                liturgical_block(out, &elem.text, Mode::Flow, false);
                if let Some(first) = out[start..].iter_mut().find(|b| b.kind == BlockKind::Paragraph) {
                    first.kind = BlockKind::Blessing;
                    first.marker = "Absolution.".into();
                }
            } else {
                liturgical_block(out, &elem.text, Mode::Flow, false);
            }
        }
        ElementType::Chapter => {
            out.push(section_heading("Chapter"));
            if !elem.label.is_empty() {
                out.push(Block::new(BlockKind::ChapterRef, text_runs(&elem.label)));
            }
            let start = out.len();
            liturgical_block(out, &elem.text, Mode::Flow, false);
            mark_opening(out, start, |b| matches!(b.kind, BlockKind::Paragraph | BlockKind::Versicle));
        }
        ElementType::Preces => liturgical_block(out, &elem.text, Mode::PreserveLines, false),
        ElementType::PsalmDoxology => out.push(gloria_patri(&elem.text, &elem.postures)),
    }
}

/// Marks the first block from `start` as an opening when it is the kind that
/// takes one; a reference or gap first means the opening is not a text line.
fn mark_opening(out: &mut [Block], start: usize, takes_initial: impl Fn(&Block) -> bool) {
    if let Some(first) = out.get_mut(start).filter(|b| takes_initial(b)) {
        first.drop_cap = true;
    }
}

/// Typeset display text as one plain run.
fn text_runs(s: &str) -> Vec<Run> {
    text_runs_styled(s, RunStyle::Plain)
}

fn text_runs_styled(s: &str, style: RunStyle) -> Vec<Run> {
    vec![Run::new(typeset(s), style)]
}

/// Typeset text in `style`, each ✠ its own run.
fn cross_runs(s: &str, style: RunStyle) -> Vec<Run> {
    let text = typeset(s);
    let mut runs = Vec::new();
    for (i, part) in text.split('✠').enumerate() {
        if i > 0 {
            runs.push(Run::new("✠", RunStyle::Cross));
        }
        if !part.is_empty() {
            runs.push(Run::new(part, style));
        }
    }
    runs
}

/// Each † in plain text its own `Flex` run, muted as the web's `.flex`.
fn quiet_flexes(runs: &mut Vec<Run>) {
    if !runs.iter().any(|r| r.style == RunStyle::Plain && r.text.contains('†')) {
        return;
    }
    let mut out = Vec::with_capacity(runs.len() + 4);
    for run in runs.drain(..) {
        if run.style != RunStyle::Plain || !run.text.contains('†') {
            out.push(run);
            continue;
        }
        for (i, part) in run.text.split('†').enumerate() {
            if i > 0 {
                out.push(Run::new("†", RunStyle::Flex));
            }
            if !part.is_empty() {
                out.push(Run { text: part.to_string(), ..run.clone() });
            }
        }
    }
    *runs = out;
}

/// The pointing asterisk, a no-break space binding it to the half it ends.
fn push_mediant(runs: &mut Vec<Run>, trailing_space: bool) {
    runs.push(Run::new("\u{a0}*", RunStyle::Mediant));
    if trailing_space {
        runs.push(Run::new(" ", RunStyle::Plain));
    }
}

/// A line of liturgical text with its " * " mediant marked.
fn chant_runs(mut line: &str) -> Vec<Run> {
    let mut runs = Vec::new();
    while let Some((before, after)) = line.split_once(" * ") {
        runs.extend(cross_runs(before, RunStyle::Plain));
        push_mediant(&mut runs, true);
        line = after;
    }
    if let Some(before) = line.strip_suffix(" *") {
        runs.extend(cross_runs(before, RunStyle::Plain));
        push_mediant(&mut runs, false);
    } else {
        runs.extend(cross_runs(line, RunStyle::Plain));
    }
    runs
}

fn rubric(elem: &OfficeElement) -> Block {
    if elem.rubric_spans.is_empty() {
        return Block::new(BlockKind::Rubric, rubric_text_runs(&elem.text));
    }
    rubric_block(&elem.rubric_spans)
}

fn rubric_block(spans: &[RubricSpan]) -> Block {
    let mut runs = Vec::new();
    for span in spans {
        if span.prayed {
            runs.extend(cross_runs(&span.text, RunStyle::Prayed));
        } else {
            runs.extend(rubric_text_runs(&span.text));
        }
    }
    Block::new(BlockKind::Rubric, runs)
}

/// A rubric's instruction text, each glossed term a run of its own carrying its note, as the
/// web's `rubric_text`. Typeset whole before it is split, so a quote beside a term takes the
/// right curl.
fn rubric_text_runs(s: &str) -> Vec<Run> {
    let text = typeset(s);
    gloss_runs(&text)
        .into_iter()
        .map(|run| match run {
            GlossRun::Text(t) => Run::new(t, RunStyle::Plain),
            GlossRun::Term(t, gloss) => Run { gloss: Some(gloss), ..Run::new(t, RunStyle::Plain) },
        })
        .collect()
}

/// Posture cues at one anchor, each a run carrying a quiet gloss, followed by a space.
fn push_postures(runs: &mut Vec<Run>, cues: &[PostureCue], at: PostureAnchor) {
    for cue in posture_cues_at(cues, at) {
        runs.push(Run::with_quiet_gloss(cue, RunStyle::Posture, Some(&POSTURE_GLOSS)));
        runs.push(Run::new(" ", RunStyle::Plain));
    }
}

/// Runs of a half-verse, its first `words` words muted as not said; returns
/// the words still to mute.
fn push_unrepeated(runs: &mut Vec<Run>, s: &str, words: usize) -> usize {
    let (unsaid, rest, taken) = split_words(s, words);
    if !unsaid.is_empty() {
        runs.extend(cross_runs(unsaid, RunStyle::Secret));
    }
    if !rest.is_empty() {
        runs.extend(cross_runs(rest, RunStyle::Plain));
    }
    words - taken
}

/// A psalm or canticle: any scripture reference, then its verses, with posture cues at their anchors.
/// The first `unrepeated` words, which the antiphon has just said, are muted.
fn psalm_verses(out: &mut Vec<Block>, text: &str, postures: &[PostureCue], mut unrepeated: usize) {
    let psalm = parse_psalm(text);
    if !psalm.scripture_ref.is_empty() {
        out.push(Block::new(BlockKind::ScriptureRef, text_runs(&psalm.scripture_ref)));
    }
    let mut drop_cap_next = true;
    let mut verse = 0;
    for item in &psalm.items {
        match item {
            PsalmItem::Section { heading } => {
                out.push(Block::new(BlockKind::CanticleSection, text_runs(heading)));
                drop_cap_next = true;
            }
            PsalmItem::Gloria { first, second } => {
                let mut runs = text_runs(first);
                if !second.is_empty() {
                    push_mediant(&mut runs, true);
                    runs.extend(text_runs(second));
                }
                out.push(Block::new(BlockKind::Verse, runs));
                drop_cap_next = false;
            }
            PsalmItem::Verse { number, first, second } => {
                let drop_cap = drop_cap_next;
                drop_cap_next = false;
                let first = if drop_cap { soften_drop_cap_opening(first) } else { first.clone() };
                let mut runs = Vec::new();
                push_postures(&mut runs, postures, PostureAnchor::BeforeVerse(verse));
                unrepeated = push_unrepeated(&mut runs, &first, unrepeated);
                let mut after_mediant = Vec::new();
                push_postures(&mut after_mediant, postures, PostureAnchor::AfterMediant(verse));
                if !second.is_empty() {
                    push_mediant(&mut runs, true);
                    runs.extend(after_mediant);
                    unrepeated = push_unrepeated(&mut runs, second, unrepeated);
                } else if !after_mediant.is_empty() {
                    // Without a mediant the cue ends the verse.
                    after_mediant.pop();
                    runs.push(Run::new(" ", RunStyle::Plain));
                    runs.extend(after_mediant);
                }
                verse += 1;
                let mut block = Block::marked(BlockKind::Verse, &typeset(number), runs);
                block.drop_cap = drop_cap;
                out.push(block);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    PreserveLines,
    Flow,
    PreserveFirstBlock,
}

/// Collects prose lines between sigil lines, and the gaps between groups.
struct Prose<T> {
    lines: Vec<T>,
    blocks: usize,
    pending_gap: bool,
}

impl<T> Prose<T> {
    fn new() -> Prose<T> {
        Prose { lines: Vec::new(), blocks: 0, pending_gap: false }
    }

    fn emit_gap(&mut self, out: &mut Vec<Block>) {
        if self.pending_gap {
            out.push(Block::new(BlockKind::Gap, Vec::new()));
            self.pending_gap = false;
        }
    }
}

/// Joins lines' runs, with a `Break` between preserved lines or a space between flowing ones.
fn join_lines(lines: impl IntoIterator<Item = Vec<Run>>, preserve: bool) -> Vec<Run> {
    let mut runs = Vec::new();
    for (i, line) in lines.into_iter().enumerate() {
        if i > 0 {
            runs.push(if preserve { Run::new("\n", RunStyle::Break) } else { Run::new(" ", RunStyle::Plain) });
        }
        runs.extend(line);
    }
    runs
}

/// The block of a sigil line: ℣., ℟., "Blessing.", or "All:".
fn sigil_line(kind: LineKind) -> Option<(BlockKind, &'static str)> {
    match kind {
        LineKind::Versicle => Some((BlockKind::Versicle, "℣.")),
        LineKind::Response => Some((BlockKind::Response, "℟.")),
        LineKind::Blessing => Some((BlockKind::Blessing, "Blessing.")),
        LineKind::All => Some((BlockKind::All, "All:")),
        LineKind::Prose | LineKind::Gap | LineKind::ScriptureRef | LineKind::LessonAttribution => None,
    }
}

fn flush_prose(out: &mut Vec<Block>, prose: &mut Prose<String>, mode: Mode) {
    if prose.lines.is_empty() {
        return;
    }
    prose.emit_gap(out);
    let lines = std::mem::take(&mut prose.lines);
    if mode == Mode::PreserveFirstBlock && prose.blocks == 0 {
        // The sung Marian antiphon's opening pair shares one block so a
        // two-line drop cap can sit beside both lines.
        let open_n = lines.len().min(2);
        let mut opening = Block::new(BlockKind::ChantLine, join_lines(lines[..open_n].iter().map(|l| chant_runs(l)), true));
        opening.drop_cap = true;
        out.push(opening);
        for l in &lines[open_n..] {
            out.push(Block::new(BlockKind::ChantLine, chant_runs(l)));
        }
    } else {
        let preserve = mode == Mode::PreserveLines && lines.len() > 1;
        out.push(Block::new(BlockKind::Paragraph, join_lines(lines.iter().map(|l| chant_runs(l)), preserve)));
    }
    prose.blocks += 1;
}

/// Versicles, responses, and prose; a short responsory opens with its response unmarked.
fn liturgical_block(out: &mut Vec<Block>, text: &str, mode: Mode, short_responsory: bool) {
    cued_block(out, text, mode, short_responsory, &[]);
}

fn cued_block(out: &mut Vec<Block>, text: &str, mode: Mode, short_responsory: bool, postures: &[PostureCue]) {
    let mut prose = Prose::new();
    // A responsory opens with its response (℟. br.). One that opens with a
    // versicle, such as Compline's Keep us / Hide us, is an ordinary pair.
    let mut opening = short_responsory;
    for (n, line) in parse_block(text).into_iter().enumerate() {
        let at_opening = opening && !matches!(line.kind, LineKind::Gap | LineKind::ScriptureRef | LineKind::LessonAttribution);
        if at_opening {
            opening = false;
        }
        match line.kind {
            LineKind::Gap => {
                flush_prose(out, &mut prose, mode);
                prose.pending_gap = true;
            }
            LineKind::ScriptureRef => {
                flush_prose(out, &mut prose, mode);
                prose.emit_gap(out);
                out.push(Block::new(BlockKind::ScriptureRef, text_runs(&line.text)));
            }
            LineKind::LessonAttribution => {
                flush_prose(out, &mut prose, mode);
                prose.emit_gap(out);
                out.push(Block::new(BlockKind::ChapterRef, text_runs(&line.text)));
            }
            LineKind::Prose => prose.lines.push(line.text),
            LineKind::Response if at_opening => {
                flush_prose(out, &mut prose, mode);
                prose.emit_gap(out);
                out.push(Block::new(BlockKind::Response, chant_runs(&line.text)));
            }
            LineKind::Versicle | LineKind::Response | LineKind::Blessing | LineKind::All => {
                let (kind, marker) = sigil_line(line.kind).expect("sigil line");
                flush_prose(out, &mut prose, mode);
                prose.emit_gap(out);
                let mut runs = chant_runs(&line.text);
                if !postures.is_empty() {
                    let mut before = Vec::new();
                    push_postures(&mut before, postures, PostureAnchor::BeforeVerse(n));
                    runs.splice(..0, before);
                    for cue in posture_cues_at(postures, PostureAnchor::AfterMediant(n)) {
                        runs.push(Run::new(" ", RunStyle::Plain));
                        runs.push(Run::with_quiet_gloss(cue, RunStyle::Posture, Some(&POSTURE_GLOSS)));
                    }
                }
                out.push(Block::marked(kind, marker, runs));
            }
        }
    }
    flush_prose(out, &mut prose, mode);
}

/// `text` as runs of spoken and secret words, by byte offset into the prayer.
fn voiced_runs(text: &str, offset: usize, spoken_at: &[bool]) -> Vec<Run> {
    let bytes = text.as_bytes();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let spoken = spoken_at[offset + i];
        let mut j = i + 1;
        while j < bytes.len() && spoken_at[offset + j] == spoken {
            j += 1;
        }
        // Span boundaries fall between whole characters of the composed text.
        runs.extend(cross_runs(&text[i..j], if spoken { RunStyle::Plain } else { RunStyle::Secret }));
        i = j;
    }
    runs
}

/// A prayer partitioned into spoken and secret spans.
fn voice_block(out: &mut Vec<Block>, spans: &[VoiceSpan], mode: Mode) {
    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
    let mut spoken_at = Vec::with_capacity(text.len());
    for span in spans {
        spoken_at.extend(std::iter::repeat_n(span.spoken, span.text.len()));
    }
    let mut prose: Prose<BlockLine> = Prose::new();
    let flush = |out: &mut Vec<Block>, prose: &mut Prose<BlockLine>| {
        if prose.lines.is_empty() {
            return;
        }
        prose.emit_gap(out);
        let lines = std::mem::take(&mut prose.lines);
        let preserve = lines.len() > 1 && (mode == Mode::PreserveLines || (mode == Mode::PreserveFirstBlock && prose.blocks == 0));
        out.push(Block::new(BlockKind::Paragraph, join_lines(lines.iter().map(|l| voiced_runs(&l.text, l.offset, &spoken_at)), preserve)));
        prose.blocks += 1;
    };
    for line in parse_block(&text) {
        match line.kind {
            LineKind::Gap => {
                flush(out, &mut prose);
                prose.pending_gap = true;
            }
            LineKind::ScriptureRef => {
                flush(out, &mut prose);
                prose.emit_gap(out);
                out.push(Block::new(BlockKind::ScriptureRef, text_runs(&line.text)));
            }
            LineKind::LessonAttribution => {
                flush(out, &mut prose);
                prose.emit_gap(out);
                out.push(Block::new(BlockKind::ChapterRef, text_runs(&line.text)));
            }
            // An `All:` line is prose in a voiced prayer.
            LineKind::All | LineKind::Prose => prose.lines.push(line),
            LineKind::Versicle | LineKind::Response | LineKind::Blessing => {
                let (kind, marker) = sigil_line(line.kind).expect("sigil line");
                flush(out, &mut prose);
                prose.emit_gap(out);
                out.push(Block::marked(kind, marker, voiced_runs(&line.text, line.offset, &spoken_at)));
            }
        }
    }
    flush(out, &mut prose);
}

/// A Marian antiphon: its sung lines preserved, its collect flowing.
fn marian_antiphon(out: &mut Vec<Block>, text: &str, score: Option<&ChantScore>) {
    const INVITATION: &str = "\n\nLet us pray.\n\n";
    let sung = |out: &mut Vec<Block>, chant: &str| match score {
        None => liturgical_block(out, chant, Mode::PreserveFirstBlock, false),
        Some(score) => {
            // The score beside the antiphon's words (up to the ℣), as the web offers them.
            let antiphon = marian_antiphon_part(chant);
            let rest = chant.trim_start()[antiphon.len()..].trim();
            out.push(Block::score(score, &score.gabc, &ChantScore::spoken(antiphon), true));
            let start = out.len();
            liturgical_block(out, antiphon, Mode::PreserveFirstBlock, false);
            for b in &mut out[start..] {
                b.chant = ChantVariant::Off;
            }
            if !rest.is_empty() {
                out.push(Block::new(BlockKind::Gap, Vec::new()));
                liturgical_block(out, rest, Mode::PreserveFirstBlock, false);
            }
        }
    };
    match text.split_once(INVITATION) {
        Some((chant, collect)) if !collect.trim().is_empty() => {
            sung(out, chant);
            out.push(Block::new(BlockKind::Gap, Vec::new()));
            out.push(Block::new(BlockKind::Paragraph, vec![Run::new("Let us pray.", RunStyle::Plain)]));
            out.push(Block::new(BlockKind::Gap, Vec::new()));
            liturgical_block(out, collect, Mode::Flow, false);
        }
        _ => sung(out, text),
    }
}

/// The corporate Lord's Prayer, split between officiant and people; any
/// incomplete partition falls back to an ordinary prayer. Said in secret up
/// to a versicle, it is a voiced block with no initial.
fn corporate_lord_prayer(out: &mut Vec<Block>, elem: &OfficeElement) {
    let start = out.len();
    let Some(parts) = elem.lord_prayer_parts() else {
        liturgical_block(out, &elem.text, Mode::Flow, false);
        mark_opening(out, start, |b| b.kind == BlockKind::Paragraph);
        return;
    };
    if parts.versicle.is_some() {
        voice_block(out, &parts.voiced(), Mode::Flow);
        return;
    }
    let officiant: String = parts.officiant.iter().map(|s| s.text.as_str()).collect();
    let flow = |s: &str| s.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    out.push(Block::new(BlockKind::Paragraph, chant_runs(&flow(&officiant))));
    out.push(Block::marked(BlockKind::Response, "℟.", chant_runs(&flow(&parts.response))));
    mark_opening(out, start, |b| b.kind == BlockKind::Paragraph);
}

/// A hymn and its score, if it has one: the tune over the first stanza, or every stanza engraved
/// (each a score, numbered after the first), beside the words they set.
fn scored_hymn(out: &mut Vec<Block>, text: &str, score: Option<&ChantScore>, initial: bool) {
    let Some(score) = score else { return hymn_stanzas(out, text, initial) };
    let stanzas = hymn_sung_stanzas(text);
    let rubrics = hymn_sung_stanza_rubrics(text);
    let parts = score.stanza_parts();
    let start = out.len();
    // The rubrics said before a stanza (kneeling for it), which a whole hymn's score does not carry.
    let rubric_blocks = |out: &mut Vec<Block>, before: Option<&Vec<String>>| {
        for r in before.into_iter().flatten() {
            let mut block = Block::new(BlockKind::HymnRubric, text_runs(r));
            block.chant = ChantVariant::On;
            out.push(block);
        }
    };
    match score.sets {
        ScoreSpan::WholeHymn if parts.len() == stanzas.len() => {
            for (i, (part, words)) in parts.iter().zip(&stanzas).enumerate() {
                rubric_blocks(out, rubrics.get(i));
                let mut block = Block::score(score, part, words, initial && i == 0);
                if i > 0 {
                    block.marker = format!("{}.", i + 1);
                }
                out.push(block);
            }
            let text_start = out.len();
            hymn_stanzas(out, text, initial);
            for b in &mut out[text_start..] {
                b.chant = ChantVariant::Off;
            }
        }
        ScoreSpan::WholeHymn => {
            rubric_blocks(out, rubrics.first());
            out.push(Block::score(score, &score.gabc, &stanzas.join(" "), initial));
            let text_start = out.len();
            hymn_stanzas(out, text, initial);
            for b in &mut out[text_start..] {
                b.chant = ChantVariant::Off;
            }
        }
        ScoreSpan::FirstStanza | ScoreSpan::Antiphon => {
            hymn_stanzas(out, text, initial);
            // The tune goes before the opening stanza, which it replaces with Chant on.
            if let Some(at) = out[start..].iter().position(|b| b.kind == BlockKind::Stanza).map(|i| start + i) {
                let words = out[at].plain_text().replace('\n', " ");
                out[at].chant = ChantVariant::Off;
                out.insert(at, Block::score(score, &score.gabc, &words, initial));
            }
        }
    }
}

/// A hymn: one block per stanza, a standalone Amen folded into the stanza before it.
fn hymn_stanzas(out: &mut Vec<Block>, text: &str, initial: bool) {
    let hymn = parse_hymn(text);
    if !hymn.title.is_empty() {
        match hymn_rubric_text(&hymn.title) {
            Some(r) => out.push(Block::new(BlockKind::HymnRubric, text_runs(r))),
            None => out.push(Block::new(BlockKind::LatinTitle, text_runs_styled(&hymn.title, RunStyle::Latin))),
        }
    }
    let mut opening = true;
    for (i, stanza) in hymn.stanzas.iter().enumerate() {
        if is_hymn_amen(stanza) && i > 0 {
            continue;
        }
        if let Some(rubrics) = hymn_rubric_stanza(stanza) {
            out.extend(rubrics.into_iter().map(|r| Block::new(BlockKind::HymnRubric, text_runs(r))));
            continue;
        }
        let mut runs = join_lines(stanza.iter().map(|l| cross_runs(l, RunStyle::Plain)), true);
        if let Some(amen) = hymn.stanzas.get(i + 1).filter(|s| is_hymn_amen(s)) {
            runs.push(Run::new(" ", RunStyle::Plain));
            runs.extend(cross_runs(&amen[0], RunStyle::Plain));
        }
        let mut block = Block::new(BlockKind::Stanza, runs);
        block.drop_cap = initial && opening;
        opening = false;
        out.push(block);
    }
}

fn is_hymn_amen(stanza: &[String]) -> bool {
    stanza.len() == 1 && stanza[0].trim().trim_end_matches(['.', '!', ' ']).eq_ignore_ascii_case("amen")
}

/// The Gloria Patri as two pointed lines, each after its posture cues.
fn gloria_patri(text: &str, postures: &[PostureCue]) -> Block {
    let lines: Vec<&str> = text.trim().split('\n').collect();
    let (first, second) = if lines.len() >= 2 { (lines[0].trim(), lines[1].trim()) } else { (text.trim(), "") };
    let cued = |n: usize, line: &str| {
        let mut runs = Vec::new();
        push_postures(&mut runs, postures, PostureAnchor::BeforeVerse(n));
        runs.extend(chant_runs(line));
        runs
    };
    let runs = if second.is_empty() { cued(0, first) } else { join_lines([cued(0, first), cued(1, second)], true) };
    Block::new(BlockKind::GloriaPatri, runs)
}

#[cfg(test)]
mod tests;
