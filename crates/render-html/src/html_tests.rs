use liturgy::{ElementType, OfficeElement, Posture, PostureAnchor, PostureCue, RubricSpan, VoiceRole, VoiceSpan};

use crate::html::*;

fn elem(kind: ElementType, text: &str) -> OfficeElement {
    OfficeElement::new(kind, text)
}

fn render(e: &OfficeElement) -> String {
    render_office_element(e, None)
}

fn short_responsory(text: &str) -> String {
    render_block(text, Mode::Responsory { announce: false })
}

#[track_caller]
fn has(html: &str, want: &str) {
    assert!(html.contains(want), "missing {want:?} in {html}");
}

#[track_caller]
fn lacks(html: &str, unwanted: &str) {
    assert!(!html.contains(unwanted), "unexpected {unwanted:?} in {html}");
}

#[test]
fn soften_drop_cap_opening_cases() {
    let cases = [
        ("GOD be merciful unto us", "God be merciful unto us"),
        ("HAVE mercy upon me, O God", "Have mercy upon me, O God"),
        ("BLESSED are those", "Blessed are those"),
        ("WHEREWITHAL shall a young man", "Wherewithal shall a young man"),
        ("MY SOUL cleaveth to the dust", "My soul cleaveth to the dust"),
        ("IT IS a good thing", "It is a good thing"),
        ("BE MERCIFUL unto me, O God", "Be merciful unto me, O God"),
        ("MY GOD, my God, look upon me", "My God, my God, look upon me"),
        ("IN JEWRY is God known", "In Jewry is God known"),
        ("O LORD GOD of hosts", "O Lord God of hosts"),
        ("O GIVE thanks unto the Lord", "O give thanks unto the Lord"),
        ("O ALL ye Works of the Lord", "O all ye Works of the Lord"),
        // Single-letter capitals are left alone.
        ("O God", "O God"),
        ("I will magnify thee", "I will magnify thee"),
        // Trailing punctuation is stripped from the letter run, then restored.
        ("GOD, be merciful", "God, be merciful"),
        ("BLESSED!", "Blessed!"),
        ("MY SOUL,", "My soul,"),
        // Leading and trailing whitespace is preserved exactly.
        ("  GOD be merciful", "  God be merciful"),
        ("GOD be merciful  ", "God be merciful  "),
        ("  GOD  ", "  God  "),
        ("\tGOD be", "\tGod be"),
        // A pure-punctuation token ends the opening run without rewriting it.
        ("... GOD be", "... GOD be"),
        ("— GOD be", "— GOD be"),
        // Already mixed or sentence case: unchanged.
        ("Blessed be the Lord God of Israel", "Blessed be the Lord God of Israel"),
        ("That thy way may be known", "That thy way may be known"),
        ("God be merciful", "God be merciful"),
        // A non-letter inside the letter run fails all-caps.
        ("PSA6LM is", "PSA6LM is"),
        // Trailing digits are kept after the title-cased letter run.
        ("PSALM67 is", "Psalm67 is"),
        ("", ""),
        ("   ", "   "),
    ];
    for (input, want) in cases {
        assert_eq!(soften_drop_cap_opening(input), want, "soften_drop_cap_opening({input:?})");
    }
}

/// Softening applies to the first verse of each block, including the first
/// after a mid-canticle section break, and never to later verses. Verse
/// numbers in either source form ("2." or "2 ") move to the gutter.
#[test]
fn psalm_softens_drop_cap_after_section_break() {
    let html = render_psalm_verses(
        "Psalm 67\n\n\
         GOD be merciful unto us, and bless us * and shew us the light of his countenance.\n\
         2. That thy way may be known upon earth * thy saving health among all nations.\n",
        &[],
        0,
    );
    has(&html, ">God be merciful unto us");
    lacks(&html, ">GOD be merciful");
    // Numbered verses keep their source capitalisation.
    has(&html, "That thy way may be known upon earth");

    let html = render_psalm_verses(
        "Song of the Three Children\n\n\
         O ALL ye Works of the Lord, bless ye the Lord: * praise him, and magnify him forever.\n\
         2 O ye Angels of the Lord, bless ye the Lord: * O ye Heavens, bless ye the Lord.\n\
         10 O let the Earth bless the Lord: * yea, let it praise him, and magnify him for ever.\n",
        &[],
        0,
    );
    has(&html, r#"<p class="verse numbered"><span class="verse-num" aria-hidden="true">2</span> <span class="verse-body">"#);
    has(&html, r#"<span class="verse-num" aria-hidden="true">10</span>"#);
    lacks(&html, ">2 O ye Angels");

    let html = render_psalm_verses(
        "Benedicite\n\n\
         O ALL ye Works of the Lord, bless ye the Lord: * praise him forever.\n\
         2 O ye Angels of the Lord, bless ye the Lord: * O ye Heavens, bless ye the Lord.\n\
         [section: Part II]\n\
         O LET the Earth bless the Lord: * yea, let it praise him forever.\n\
         10 O ye Mountains and Hills, bless ye the Lord: * praise him forever.\n",
        &[],
        0,
    );
    has(&html, "O all ye Works of the Lord");
    has(&html, "O let the Earth bless the Lord");
    lacks(&html, "O LET the Earth");
    lacks(&html, "O ALL ye Works");
    has(&html, "O ye Mountains and Hills");
}

#[test]
fn posture_cues_follow_their_mediants_and_precede_the_doxology_lines() {
    let mut psalm = elem(
        ElementType::Psalm,
        "Psalm 93\n\nTHE Lord is King * and hath put on glorious apparel.\n2. He hath made the round world so sure * that it cannot be moved.\n3. Without a mediant",
    );
    psalm.postures = vec![
        PostureCue::new(Posture::Sit, PostureAnchor::AfterMediant(0)),
        PostureCue::new(Posture::Stand, PostureAnchor::AfterMediant(2)),
        PostureCue::new(Posture::Bow, PostureAnchor::BeforeVerse(1)),
    ];
    let mut gloria = elem(
        ElementType::PsalmDoxology,
        "Glory be to the Father, * and to the Holy Ghost;\nAs it was in the beginning, * world without end. Amen.",
    );
    gloria.postures = vec![
        PostureCue::new(Posture::Bow, PostureAnchor::BeforeVerse(0)),
        PostureCue::new(Posture::StandUpright, PostureAnchor::BeforeVerse(1)),
    ];
    let html = render_section_elements(&[psalm, gloria]);
    has(&html, r#"<span class="mediant" aria-hidden="true">*</span> <span class="posture gloss-quiet""#);
    has(&html, r#">Sit.</span> and hath put on"#);
    has(&html, r#"<span class="verse-body"><span class="posture gloss-quiet""#);
    has(&html, r#">Bow.</span> He hath made"#);
    has(&html, r#"Without a mediant <span class="posture gloss-quiet""#);
    has(&html, r#">Stand.</span></span>"#);
    has(&html, r#"<span class="source-line"><span class="posture gloss-quiet""#);
    has(&html, r#">Bow.</span> Glory be"#);
    has(&html, r#">Stand upright.</span> As it was"#);
    // Without cues nothing is added.
    lacks(&render_psalm_verses("Psalm 93\n\nTHE Lord is King * and hath put on glorious apparel.\n", &[], 0), "posture");
}

#[test]
fn collect_reflows_prose_and_preserves_semantic_lines() {
    let html = render(&elem(
        ElementType::Collect,
        "Almighty God, who hast brought us\nto the beginning of this day.\n\nV. O Lord, hear my prayer.\nR. And let my cry come unto thee.",
    ));
    has(
        &html,
        r#"<div class="collect"><div class="liturgical-block"><p class="plain-line">Almighty God, who hast brought us to the beginning of this day.</p>"#,
    );
    lacks(&html, "brought us<br>to");
    has(&html, r#"<span class="sigil"><span aria-hidden="true">℣.</span><span class="sr-only">Versicle.</span></span> "#);
    has(&html, r#"<span class="sigil"><span aria-hidden="true">℟.</span><span class="sr-only">Response.</span></span> "#);
    has(&html, r#"<div class="liturgical-gap"></div>"#);
    let html = render(&elem(ElementType::Prayer, "Thy kingdom come.\nThy will be done."));
    has(&html, "Thy kingdom come. Thy will be done.");
    // Pointed prose (the Gloria) keeps its source lines instead.
    let html =
        render_liturgical_block("Glory be to the Father, * and to the Holy Ghost;\nAs it was in the beginning, * world without end. Amen.");
    has(&html, r#"<p class="plain-line"><span class="source-line">Glory be to the Father,"#);
    has(&html, r#"Holy Ghost;</span><span class="source-line">As it was"#);
    lacks(&html, "<br>");
    let single = render_liturgical_block("Almighty God have mercy upon us.");
    has(&single, r#"<p class="plain-line">Almighty God have mercy upon us.</p>"#);
}

/// Words said secretly (wholly, partly, or the Triduum's silent prayers) are
/// set apart from the spoken words.
#[test]
fn secret_prayer_voice_spans() {
    let mut e = elem(ElementType::Prayer, "Our Father, who art in heaven.\nThy kingdom come.");
    e.voice = vec![VoiceSpan::new("Our Father", true, None), VoiceSpan::new(", who art in heaven.\nThy kingdom come.", false, None)];
    let html = render(&e);
    has(&html, r#"<span class="spoken-text">Our Father</span>"#);
    has(&html, r#"<span class="secret-text">, who art in heaven.</span>"#);
    has(&html, r#"<span class="secret-text">Thy kingdom come.</span>"#);
    has(&html, r#"heaven.</span> <span class="secret-text">Thy kingdom"#);

    let mut e = elem(ElementType::Prayer, "Our Father, middle.\nAnd lead us not into temptation,\nBut deliver us from evil.");
    e.voice = vec![
        VoiceSpan::new("Our Father", true, None),
        VoiceSpan::new(", middle.\n", false, None),
        VoiceSpan::new("And lead us not into temptation,\nBut deliver us from evil.", true, None),
    ];
    let html = render(&e);
    has(&html, r#"<span class="spoken-text">Our Father</span><span class="secret-text">, middle.</span>"#);
    has(&html, r#"<span class="spoken-text">And lead us not into temptation,</span>"#);
    has(&html, r#"<span class="spoken-text">But deliver us from evil.</span>"#);

    let mut prayer = elem(ElementType::Prayer, "Our Father, who art in heaven.");
    prayer.voice = vec![VoiceSpan::new(prayer.text.clone(), false, None)];
    let html = render(&prayer);
    lacks(&html, r#"class="spoken-text""#);
    has(&html, r#"<span class="secret-text">Our Father, who art in heaven.</span>"#);
    let mut collect = elem(ElementType::Collect, "Almighty God, behold thy family.\nWho with thee liveth.\nAmen.");
    collect.voice =
        vec![VoiceSpan::new("Almighty God, behold thy family.\n", true, None), VoiceSpan::new("Who with thee liveth.\nAmen.", false, None)];
    let html = render(&collect);
    for want in [
        r#"class="collect""#,
        r#"<span class="spoken-text">Almighty God, behold thy family.</span>"#,
        r#"<span class="secret-text">Who with thee liveth.</span>"#,
        r#"<span class="secret-text">Amen.</span>"#,
    ] {
        has(&html, want);
    }
}

#[test]
fn marian_antiphon_preserves_verse_and_reflows_prayer() {
    let text = "[Ave Regina Caelorum]\n\nQueen of the heavens, we hail thee,\nHail thee, Lady of all the Angels;\nTo thee the faithful send up their sighs.\n\nV. Vouchsafe that I may praise thee.\nR. Give me strength.\n\nLet us pray.\n\nGrant us, O merciful God, protection in our weakness:\nthat we may rise again from our sins.";
    let html = render_marian_antiphon(text);
    has(&html, r#"<div class="collect"><div class="liturgical-block"><p class="plain-line">Grant us"#);
    lacks(&html, r#"<p class="chant-line">Grant us"#);
    // The opening pair shares one block so a two-line drop cap can float
    // across both source lines; later verse lines stay discrete.
    has(
        &html,
        r#"<p class="chant-line chant-line-opening">Queen of the heavens, we hail thee,<br><span class="chant-line-second">Hail thee, Lady of all the Angels;</span></p>"#,
    );
    has(&html, r#"<p class="chant-line">To thee the faithful send up their sighs.</p>"#);
    has(&html, "Grant us, O merciful God, protection in our weakness: that we may rise again from our sins.");
}

#[test]
fn antiphon_styles_mediant() {
    let html = render(&elem(ElementType::Antiphon, "The Lord said * to my Lord: Sit thou at my right hand."));
    has(&html, &format!("The Lord said{MEDIANT}to my Lord: Sit thou at my right hand."));
    // The mark ends its half-verse; a wrap may follow it but never precede it.
    lacks(&html, r#" <span class="mediant">"#);
    let html = render_liturgical_block("R. Great is our Lord * and great is his power.");
    has(&html, &format!(r#"<span class="sigil-text">Great is our Lord{MEDIANT}and great is his power.</span>"#));
    let html = render_liturgical_block("V. Serve the Lord in fear: * and rejoice unto him with reverence.");
    has(&html, &format!(r#"<span class="sigil-text">Serve the Lord in fear:{MEDIANT}and rejoice unto him with reverence.</span>"#));
}

#[test]
fn announced_antiphon_prints_incipit_only() {
    let mut e = elem(ElementType::Antiphon, "Do away, O Lord, * mine offenses.");
    e.announce = true;
    let html = render(&e);
    has(&html, r#"class="antiphon antiphon-announce""#);
    has(&html, "Do away, O Lord.");
    lacks(&html, r#"class="mediant""#);
    lacks(&html, "mine offenses");
    // An incipit that already ends a sentence gains no second stop.
    let mut e =
        elem(ElementType::Antiphon, "I have yet many things to say unto you, but ye cannot bear them now. * Howbeit, when He is come.");
    e.announce = true;
    let html = render(&e);
    has(&html, "but ye cannot bear them now.");
    lacks(&html, "now..");
}

#[test]
fn rubric_keeps_quoted_prayer_words_black() {
    let mut e = elem(ElementType::Rubric, "Our Father is said secretly.");
    e.rubric_spans =
        vec![RubricSpan { text: "Our Father".into(), prayed: true }, RubricSpan { text: " is said secretly.".into(), prayed: false }];
    has(&render(&e), r#"<span class="rubric-prayed">Our Father</span> is said "#);
}

/// The note rides in attributes: the rubric's words on the page are its own, word for word with
/// the native blocks.
#[test]
fn rubric_marks_its_glossed_term_with_the_note() {
    let mut e = elem(ElementType::Rubric, "Our Father is said secretly.");
    e.rubric_spans =
        vec![RubricSpan { text: "Our Father".into(), prayed: true }, RubricSpan { text: " is said secretly.".into(), prayed: false }];
    let html = render(&e);
    has(&html, r#"is said <span class="gloss-term" data-gloss-title="Secretly" data-gloss="Only the first words are said aloud."#);
    has(&html, r#"is said silently.">secretly</span>.</p>"#);

    let plain = render(&elem(ElementType::Rubric, "Then secretly, Our Father, Hail Mary, and I believe."));
    has(&plain, r#"<p class="rubric">Then <span class="gloss-term" data-gloss-title="Secretly""#);

    let mut whole = elem(ElementType::Rubric, "Our Father entirely in secret. Then confession is made:");
    whole.rubric_spans = vec![
        RubricSpan { text: "Our Father".into(), prayed: true },
        RubricSpan { text: " entirely in secret. Then confession is made:".into(), prayed: false },
    ];
    has(
        &render(&whole),
        r#"data-gloss-title="Entirely in secret" data-gloss="The whole prayer, shown in gray, is said silently.">entirely in secret</span>"#,
    );

    lacks(&render(&elem(ElementType::Rubric, "All kneel.")), "gloss");
}

#[test]
fn short_responsory_drops_only_first_response_sigil() {
    let html = short_responsory("R. The Lord hath set his love upon me.\nV. He shall deliver me.\nR. The Lord hath set his love upon me.");
    has(&html, r#"class="response-line short-responsory-opening"><span class="sigil-text">The Lord"#);
    let matins = render(&elem(ElementType::Responsory, "R. The Lord hath set his love upon me."));
    has(&matins, r#"<span class="sr-only">Responsory. </span><span class="sigil-text">The Lord"#);
    assert_eq!(html.matches("<span aria-hidden=\"true\">℟.</span>").count(), 1, "{html}");
    // Compline's slot holds a versicle and its response, not a responsory.
    let html = short_responsory("V. Keep us, O Lord, as the apple of an eye.\nR. Hide us under the shadow of thy wings.");
    lacks(&html, "short-responsory-opening");
    has(
        &html,
        r#"<span class="sigil"><span aria-hidden="true">℟.</span><span class="sr-only">Response.</span></span> <span class="sigil-text">Hide us"#,
    );
}

#[test]
fn dialogue_and_corporate_lord_prayer_roles() {
    let dialogue = render_liturgical_block("V. Kyrie, eleison.\nR. Christe, eleison.\nAll: Kyrie, eleison.");
    has(&dialogue, r#"<span aria-hidden="true">℣.</span><span class="sr-only">Versicle.</span>"#);
    has(&dialogue, r#"<span aria-hidden="true">℟.</span><span class="sr-only">Response.</span>"#);
    has(&dialogue, ">All:</span> ");
    let mut prayer = elem(
        ElementType::CorporateLordPrayer,
        "Our Father, who art in heaven.\nAnd lead us not into temptation,\nBut deliver us from evil.",
    );
    prayer.voice = vec![
        VoiceSpan::new("Our Father, who art in heaven.\nAnd lead us not into temptation,\n", true, Some(VoiceRole::Officiant)),
        VoiceSpan::new("But deliver us from evil.", true, Some(VoiceRole::Response)),
    ];
    let html = render(&prayer);
    has(&html, r#"corporate-lord-prayer-officiant">Our Father"#);
    has(
        &html,
        r#"<span aria-hidden="true">℟.</span><span class="sr-only">Response.</span></span> <span class="sigil-text">But deliver us from evil.</span>"#,
    );
    // Said in secret until its ℣ at the little Hours (Diurnal p. 10; #671):
    // no initial, the middle muted.
    prayer.voice = vec![
        VoiceSpan::new("Our Father", true, Some(VoiceRole::Officiant)),
        VoiceSpan::new(", who art in heaven.\n", false, Some(VoiceRole::Officiant)),
        VoiceSpan::new("And lead us not into temptation,\n", true, Some(VoiceRole::Officiant)),
        VoiceSpan::new("But deliver us from evil.", true, Some(VoiceRole::Response)),
    ];
    let secret = render(&prayer);
    lacks(&secret, "corporate-lord-prayer-officiant");
    has(&secret, r#"<span class="spoken-text">Our Father</span><span class="secret-text">, who art in heaven.</span>"#);
    has(
        &secret,
        r#"<span aria-hidden="true">℣.</span><span class="sr-only">Versicle.</span></span> <span class="sigil-text"><span class="spoken-text">And lead us not into temptation.</span>"#,
    );
    has(
        &secret,
        r#"<span aria-hidden="true">℟.</span><span class="sr-only">Response.</span></span> <span class="sigil-text"><span class="spoken-text">But deliver us from evil.</span>"#,
    );
    let fallback = render(&elem(ElementType::CorporateLordPrayer, "Our Father, who art in heaven."));
    lacks(&fallback, "corporate-lord-prayer-officiant");
    has(&fallback, r#"<p class="plain-line">Our Father, who art in heaven.</p>"#);
}

#[test]
fn hymn_joins_amen_coda_to_final_line() {
    let html = render_hymn_stanzas("Title\n\nFirst line,\nSecond line.\n\nAmen.");
    has(&html, r#"<span class="hymn-line">Second line.<span class="sr-only"> </span><span class="hymn-amen">Amen.</span></span>"#);
    lacks(&html, r#"<p class="hymn-stanza hymn-amen">"#);
    has(
        &html,
        r#"<p class="hymn-stanza hymn-stanza-opening"><span class="hymn-line">First line,</span><span class="hymn-line">Second line.<span class="sr-only"> </span><span class="hymn-amen">Amen.</span></span></p>"#,
    );
    // An opening Amen stays a stanza; only a later coda is attached.
    let html = render_hymn_stanzas("Title\n\nAmen.\n\nSecond stanza.\n\nAmen.");
    has(&html, r#"<p class="hymn-stanza hymn-stanza-opening"><span class="hymn-line">Amen.</span></p>"#);
    has(
        &html,
        r#"<p class="hymn-stanza"><span class="hymn-line">Second stanza.<span class="sr-only"> </span><span class="hymn-amen">Amen.</span></span></p>"#,
    );
    assert_eq!(html.matches(r#"class="hymn-amen""#).count(), 1, "{html}");
    // Amen glued to the last verse line is a corpus problem; the renderer
    // must not invent the class.
    lacks(&render_hymn_stanzas("Title\n\nLast line ends with Amen."), "hymn-amen");
}

#[test]
fn is_hymn_amen_cases() {
    let s = |v: &[&str]| v.iter().map(|l| l.to_string()).collect::<Vec<_>>();
    let cases: [(&[&str], bool); 11] = [
        (&["Amen."], true),
        (&["Amen"], true),
        (&["amen!"], true),
        (&["AMEN."], true),
        (&["  Amen.  "], true),
        (&["Amen.", "Again."], false),
        (&["Amen, amen."], false),
        (&["So be it. Amen."], false),
        (&["First line,"], false),
        (&[], false),
        (&[""], false),
    ];
    for (stanza, want) in cases {
        assert_eq!(is_hymn_amen(&s(stanza)), want, "is_hymn_amen({stanza:?})");
    }
}

#[test]
fn hymn_rubric_is_instruction_not_latin_title() {
    let html = render_hymn_stanzas(
        "/:The first stanza of the following hymn is said kneeling.:/\n\nStar of ocean fairest,\nMother, God who barest.\n",
    );
    has(&html, r#"<p class="rubric hymn-rubric">The first stanza of the following hymn is said kneeling.</p>"#);
    lacks(&html, "/:");
    lacks(&html, ":/");
    lacks(&html, "hymn-latin");
    lacks(&html, r#"lang="la""#);
    has(&html, r#"<p class="hymn-stanza hymn-stanza-opening"><span class="hymn-line">Star of ocean fairest,</span>"#);

    let html = render_hymn_stanzas(
        "Title\n\nThe royal banners forward go.\n\n/:The following stanza is said kneeling.:/\n\nO Cross, our one reliance, hail!\n",
    );
    has(&html, r#"<p class="hymn-latin" lang="la">Title</p>"#);
    has(&html, r#"<p class="rubric hymn-rubric">The following stanza is said kneeling.</p>"#);
    assert_eq!(html.matches("hymn-stanza-opening").count(), 1, "{html}");
    has(&html, r#"<p class="hymn-stanza hymn-stanza-opening"><span class="hymn-line">The royal banners forward go.</span></p>"#);
}

#[test]
fn commemoration_heading_preserves_name_and_escapes_markup() {
    let got = render_section_heading("Commemoration of St A & St B <test>");
    has(&got, r#"class="commemoration-kicker gloss-quiet""#);
    has(&got, r#">Commemoration of</span> "#);
    has(&got, "St A &amp; St\u{a0}B &lt;test&gt;");
    assert_eq!(render_section_heading("Lauds"), r#"<h2 class="section-heading">Lauds</h2>"#);
}

#[test]
fn short_lesson_gloss_applies_only_to_compline_chapter_not_matins_lesson() {
    let mut compline_short = elem(ElementType::Chapter, "Brethren, be sober, be vigilant.");
    compline_short.source_ref = liturgy::COMPLINE_SHORT_LESSON_REF.into();
    let compline_html = render_section_elements(&[compline_short]);
    has(&compline_html, r#"data-gloss-title="Short Lesson""#);
    has(&compline_html, "Compline");

    let mut matins_short = elem(ElementType::Lesson, "Watch ye, stand fast in the faith.");
    matins_short.label = "Short Lesson".into();
    let matins_html = render_section_elements(&[matins_short]);
    has(&matins_html, r#"<h3 class="lesson-heading">Short Lesson</h3>"#);
    lacks(&matins_html, "data-gloss-title");
    lacks(&matins_html, "Compline");
}

#[test]
fn the_cross_commemoration_kicker_carries_the_cross_note() {
    let cross = presentation::gloss::COMMEMORATION_OF_CROSS_GLOSS;
    has(&render_section_heading("Commemoration of the Cross"), &format!(r#"data-gloss-title="{}""#, cross.title));
    let other = render_section_heading("Commemoration of St Mark");
    has(&other, &format!(r#"data-gloss-title="{}""#, presentation::gloss::ORDO_COMMEMORATION_GLOSS.title));
    lacks(&other, cross.title);
}

fn psalm_67(incipit: &str) -> OfficeElement {
    let mut e = elem(ElementType::Psalm, "Psalm 67\n\n1. Be merciful unto us * and bless us.");
    e.label = "Psalm 66\u{a0}(67)".into();
    e.incipit = incipit.into();
    e
}

#[test]
fn psalm_label_carries_latin_incipit() {
    let html = render_section_elements(&[psalm_67("Deus misereatur nostri")]);
    has(
        &html,
        concat!(
            "<h3 class=\"item-label\">Psalm <span class=\"psalm-num\">66\u{a0}",
            "<span class=\"psalm-heb gloss-quiet\" data-gloss-title=\"Psalm numbering\" data-gloss=\"The first number follows the traditional Septuagint and Vulgate psalter; the number in parentheses follows the Hebrew and King James numbering.\">(67)</span></span>",
            "<span class=\"label-sep\" aria-hidden=\"true\">\u{a0}·</span> ",
            "<span class=\"psalm-incipit gloss-quiet\" lang=\"la\" data-gloss-title=\"Latin incipit\" data-gloss=\"The traditional Latin opening words by which this psalm or canticle is known in the Western Office.\">Deus misereatur nostri</span></h3>"
        ),
    );
    // Canticles are labeled by their incipit too.
    let mut e = elem(ElementType::Canticle, "!Luke 1:46-55\n\n1. My soul doth magnify the Lord * and my spirit.");
    e.label = "Magnificat".into();
    e.incipit = "Magnificat anima mea Dominum".into();
    let html = render_section_elements(&[e]);
    has(&html, r#"<div class="canticle">"#);
    has(
        &html,
        "<span class=\"psalm-incipit gloss-quiet\" lang=\"la\" data-gloss-title=\"Latin incipit\" data-gloss=\"The traditional Latin opening words by which this psalm or canticle is known in the Western Office.\">Magnificat anima mea Dominum</span>",
    );
    // Without a recorded incipit there is no empty span or orphaned separator.
    let html = render_section_elements(&[psalm_67("")]);
    has(
        &html,
        concat!(
            "<h3 class=\"item-label\">Psalm <span class=\"psalm-num\">66\u{a0}",
            "<span class=\"psalm-heb gloss-quiet\" data-gloss-title=\"Psalm numbering\" data-gloss=\"The first number follows the traditional Septuagint and Vulgate psalter; the number in parentheses follows the Hebrew and King James numbering.\">(67)</span></span></h3>",
        ),
    );
    lacks(&html, "label-sep");
    lacks(&html, "psalm-incipit");
    let html = render_section_elements(&[psalm_67("Deus <b>misereatur</b> & nostri")]);
    lacks(&html, "<b>misereatur</b>");
    has(&html, "&lt;b&gt;misereatur&lt;/b&gt; &amp; nostri");
}

#[test]
fn martyrology_reading_renders_paragraphs_without_chapter_heading() {
    let got = render(&elem(ElementType::Reading, "First notice.\n\nSecond notice."));
    lacks(&got, "Chapter");
    assert_eq!(got.matches("<p").count(), 2, "{got}");
    has(&got, "First notice.");
    has(&got, "Second notice.");
    let response = render(&elem(ElementType::Response, "R. Thanks be to God."));
    has(&response, "℟.");
    has(&response, "Thanks be to God.");
}

#[test]
fn a_lesson_sets_its_heading_and_reference_over_flowing_text() {
    let mut lesson = elem(ElementType::Lesson, "Let me alone, O Lord, for my days are vanity.");
    lesson.label = "Lesson I".into();
    lesson.incipit = "Job 7:16-21".into();
    let got = render(&lesson);
    has(&got, "<h3 class=\"lesson-heading\">Lesson I</h3>");
    has(&got, "<p class=\"chapter-ref\">Job 7:16–21</p>");
    has(&got, "Let me alone");
    lacks(&got, "psalm-incipit");
}

#[test]
fn an_invitatory_sets_its_antiphon_lines_as_antiphons() {
    let mut invitatory = elem(
        ElementType::Invitatory,
        "Ant. The King unto whom all live, * O come, let us worship.\nO come, let us sing unto the Lord: † let us heartily rejoice.\nAnt. O come, let us worship.",
    );
    invitatory.label = "Psalm 94\u{a0}(95)".into();
    let got = render(&invitatory);
    // "Ant." marks the first saying only, its note naming the invitatory's repeats; the
    // repeats stand unmarked, as the Diurnal prints them.
    assert_eq!(got.matches("<p class=\"antiphon\">").count(), 1, "{got}");
    assert_eq!(got.matches("<span aria-hidden=\"true\">Ant.</span>").count(), 1, "{got}");
    has(&got, "data-gloss-title=\"Invitatory\"");
    has(&got, "Lord:\u{a0}<span class=\"flex\" aria-hidden=\"true\">†</span> let us");
    has(&got, "<p class=\"antiphon antiphon-repeat\"><span class=\"sr-only\">Antiphon. </span>O come, let us worship.</p>");
    // The psalm's strophes are set as a psalm's unnumbered verses, the first on the initial.
    assert_eq!(got.matches("<div class=\"psalm-verses\"><p class=\"verse\">").count(), 1, "{got}");
    lacks(&got, "plain-line");
    has(&got, "<h3 class=\"item-label\">");
    // Its label is set as a psalm's: the Septuagint number, the Hebrew one muted.
    has(&got, "<span class=\"psalm-num\">94");
    has(&got, "psalm-heb gloss-quiet");
    lacks(&got, "Ant. The King");
}

#[test]
fn composed_preces_creed_renders_silent_middle_and_spoken_tail() {
    let src = tools::fs::FsData::new("../../data");
    let engine = office::Engine::load(&src).unwrap();
    // A bare Pentecost-season day with no celebration.
    let day = office::Day {
        cal: calendar::CalendarDay {
            date: calendar::Date::new(2026, 9, 7),
            season: calendar::Season::Pentecost,
            tempora: None,
            celebration: None,
            commemorations: Vec::new(),
            color: calendar::Color::White,
            resolution_rule: String::new(),
            occurrence_decisions: Vec::new(),
            feria_commemoration: None,
            temporal_week_id: None,
            within_octave_of: None,
            octave_office: None,
            penitential: Default::default(),
            monastic: Vec::new(),
        },
        vespers: office::concurrence::VespersDesignation::unowned(),
        evening: None,
    };
    let moveable = calendar::MoveableDates::compute(2026);
    for name in ["prime", "compline"] {
        let hour = engine.compose_hour(name, &day, &moveable, liturgy::PrayerForm::Private).unwrap();
        let creeds: Vec<&OfficeElement> = hour
            .sections
            .iter()
            .filter(|s| s.label == "Preces")
            .flat_map(|s| &s.elements)
            .filter(|e| e.source_ref == "ordinary/shared/apostles-creed")
            .collect();
        assert!(!creeds.is_empty(), "{name} missing Creed");
        for e in creeds {
            let html = render(e);
            for want in [
                r#"class="spoken-text">I believe</span>"#,
                r#"class="secret-text"> in God"#,
                r#"class="spoken-text">The Resurrection of the body"#,
                "And the Life everlasting. Amen.</span>",
            ] {
                has(&html, want);
            }
        }
    }
}

#[test]
fn typeset_cases() {
    for (input, want) in [
        ("even unto Aaron's beard", "even unto Aaron’s beard"),
        ("the angels' song", "the angels’ song"),
        ("Safe on th' eternal shore.", "Safe on th’ eternal shore."),
        ("Disperse th'oppressive shades", "Disperse th’oppressive shades"),
        ("'Mid the Twelve, his chosen band,", "’Mid the Twelve, his chosen band,"),
        ("'Tis the season", "’Tis the season"),
        ("his name of 'the Watchful'.", "his name of ‘the Watchful’."),
        ("Whose name 'God's might' doth signify:", "Whose name ‘God’s might’ doth signify:"),
        ("'The Lord is risen from the dead.'", "‘The Lord is risen from the dead.’"),
        (r#"He said, "Peace be unto you.""#, "He said, “Peace be unto you.”"),
        ("Luke 1:46-55", "Luke 1:46–55"),
        ("2 Cor. 1:3-4", "2 Cor. 1:3–4"),
        ("eye-lids to slumber", "eye-lids to slumber"),
        ("resting-place", "resting-place"),
        ("No punctuation to change.", "No punctuation to change."),
    ] {
        assert_eq!(typeset(input), want, "typeset({input:?})");
    }
    // Typesetting runs before escaping, so an apostrophe curls rather than becoming &#39;.
    assert_eq!(esc_text("David's <b>"), "David’s &lt;b&gt;");
}

#[test]
fn prayer_speaker_labels_keep_responses_in_order() {
    let mut e = elem(ElementType::Prayer, "Have mercy upon thee.\nR. Amen.");
    e.voice = vec![
        VoiceSpan::new("Have mercy upon thee.\n", true, Some(VoiceRole::Response)),
        VoiceSpan::new("R. Amen.", true, Some(VoiceRole::Priest)),
    ];
    let html = render(&e);
    has(&html, r#"data-speaker="response"><p class="prayer-speaker">People</p>"#);
    has(&html, r#"data-speaker="priest"><p class="prayer-speaker">Priest</p>"#);
    assert!(html.find("People</p>") < html.find("Have mercy"), "speaker must precede their words: {html}");
    assert!(html.find("Priest</p>") < html.find("Amen."), "speaker must precede their words: {html}");
    // Invalid metadata must not truncate the prayer or invent labels.
    e.voice.truncate(1);
    let html = render(&e);
    has(&html, "Amen.");
    lacks(&html, "prayer-speaker");
}

#[test]
fn unrepeated_words_are_muted_across_the_mediant() {
    let html = render_psalm_verses("Psalm 133\n\nBEHOLD, how good * brethren, to dwell.\n2. It is * like.\n", &[], 5);
    has(&html, r#"<span class="unrepeated">Behold, how good</span>"#);
    has(&html, r#"<span class="unrepeated">brethren, to</span> dwell."#);
    has(&html, "It is");
    lacks(&html, r#"<span class="unrepeated">It"#);
}

#[test]
fn psalm_flex_is_printed_in_the_first_half() {
    let html = render_psalm_verses(
        "Psalm 1\n\nBLESSED is the man that hath not walked in the counsel of the ungodly, † nor stood in the way of sinners * and hath not sat in the seat of the scornful.\n",
        &[],
        0,
    );
    has(
        &html,
        "of the ungodly, <span class=\"flex\" aria-hidden=\"true\">†</span> nor stood in the way of sinners\u{a0}<span class=\"mediant\" aria-hidden=\"true\">*</span> and hath not sat",
    );
}

#[test]
fn screen_reader_liturgical_marks_are_clean() {
    let ant = render(&elem(ElementType::Antiphon, "The Lord said * to my Lord."));
    has(&ant, r#"<span aria-hidden="true">Ant.</span><span class="sr-only">Antiphon.</span></em> "#);
    has(&ant, r#"<span class="mediant" aria-hidden="true">*</span> "#);

    let v = render_liturgical_block("V. O God, ✠ make speed to save me.\nR. Our help ✠ is in the Name of the Lord.");
    has(&v, r#"<span aria-hidden="true">℣.</span><span class="sr-only">Versicle.</span></span> "#);
    has(
        &v,
        r#"O God, <span class="cross"><span aria-hidden="true">✠</span><span class="sr-only">sign of the cross,</span></span> make speed"#,
    );
    has(&v, r#"<span aria-hidden="true">℟.</span><span class="sr-only">Response.</span></span> "#);
    has(
        &v,
        r#"Our help <span class="cross"><span aria-hidden="true">✠</span><span class="sr-only">, sign of the cross,</span></span> is in the Name"#,
    );

    let canticle =
        render_psalm_verses("Canticle\n\nO GIVE ear * ye heavens.\n[section: Second Part]\n2. My doctrine * shall drop.", &[], 0);
    has(&canticle, r#"<h4 class="canticle-section">Second Part</h4>"#);
}

/// "Blessing." runs in before its words as a small red label, not a sigil in the ℣/℟ column.
#[test]
fn a_blessing_runs_its_label_in() {
    let html = render_liturgical_block(
        "V. Lord, grant a blessing.\nBlessing. The Lord Almighty grant us a quiet night and a perfect end.\nR. Amen.",
    );
    has(&html, "<p class=\"blessing-line\"><span class=\"blessing-label\">Blessing.</span> The Lord Almighty grant us");
    assert!(!html.contains("sigil-word"), "{html}");
    let matins =
        render(&elem(ElementType::Blessing, "Blessing. May the grace of the Holy Spirit enlighten our senses and hearts.\nR. Amen."));
    has(
        &matins,
        "<div class=\"liturgical-block\"><p class=\"blessing-line\"><span class=\"blessing-label\">Blessing.</span> May the grace",
    );
}

#[test]
fn lesson_attribution_renders_as_chapter_ref_subhead() {
    let mut lesson = elem(ElementType::Lesson, "~Sermon by S. Leo the Great\nDearly beloved.");
    lesson.label = "Lesson V".into();
    let html = render(&lesson);
    has(&html, "<p class=\"chapter-ref lesson-attribution\">Sermon by S. Leo the Great</p>");
}

#[test]
fn great_o_antiphons_illuminate_opening_o_and_reveal_acrostic() {
    // 17 December: O Sapientia illuminates O without spoiling ERO CRAS.
    let mut sapientia = elem(ElementType::Antiphon, "O Wisdom, * which camest out of the mouth of the Most High: Come and teach us.");
    sapientia.source_ref = "seasonal/advent/magnificat-antiphon-december-17".into();
    let full = render(&sapientia);
    has(&full, r#"<span class="o-initial gloss-quiet" data-gloss-title="O Sapientia" data-gloss=""#);
    has(&full, ">O</span> Wisdom,\u{a0}<span class=\"mediant\" aria-hidden=\"true\">*</span> which camest");
    lacks(&full, "data-gloss-acrostic");

    // Synthetic input only. The engine always doubles a principal Great O Antiphon.
    sapientia.announce = true;
    let announced = render(&sapientia);
    has(&announced, r#"<p class="antiphon antiphon-announce">"#);
    has(&announced, r#"<span class="o-initial gloss-quiet" data-gloss-title="O Sapientia""#);
    has(&announced, ">O</span> Wisdom.</p>");

    // 23 December: O Emmanuel carries the reverse-order ERO CRAS acrostic and spoken spelling.
    let mut emmanuel = elem(ElementType::Antiphon, "O Emmanuel, * our King and Lawgiver: Come and save us, O Lord our God.");
    emmanuel.source_ref = "seasonal/advent/magnificat-antiphon-december-23".into();
    let dec23 = render(&emmanuel);
    has(&dec23, r#"data-gloss-title="O Emmanuel""#);
    has(&dec23, r#"data-gloss-acrostic="Emmanuel|Rex Gentium|Oriens|Clavis David|Radix Jesse|Adonai|Sapientia""#);
    has(&dec23, r#"data-gloss-phrase="Ero cras""#);
    has(&dec23, r#"data-gloss-translation="“Tomorrow I shall come.”""#);
    has(&dec23, "E, R, O. C, R, A, S");

    // An ordinary antiphon beginning with O (e.g. Expectation of the B.V.M., 17 Dec) stays untouched.
    let mut virgin = elem(ElementType::Antiphon, "O holy Mary, * help thou the suffering,");
    virgin.source_ref = "proper/expectation-bvm/magnificat-antiphon-first".into();
    let ordinary = render(&virgin);
    lacks(&ordinary, "o-initial");
    has(&ordinary, "</em> O holy Mary,");

    // Defensive fallback: if a matching source_ref ever lacked a leading 'O', render plain text.
    let mut non_o = elem(ElementType::Antiphon, "Wisdom, * which camest out of the mouth of the Most High.");
    non_o.source_ref = "seasonal/advent/magnificat-antiphon-december-17".into();
    let fallback = render(&non_o);
    lacks(&fallback, "o-initial");
    has(&fallback, "</em> Wisdom,");
}

#[test]
fn responsory_styles_both_repeat_marks() {
    let html = short_responsory("R. Deliver me * When heaven * When thou");
    assert_eq!(html.matches(MEDIANT).count(), 2);
    lacks(&html, " * ");
}
