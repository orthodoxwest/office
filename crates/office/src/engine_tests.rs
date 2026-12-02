use super::*;

#[test]
fn unresolved_markers_are_detected_in_rendered_text() {
    assert_eq!(unresolved_marker("[Text not found: ordinary/lauds/collect]"), Some("[Text not found: ordinary/lauds/collect]"));
    assert_eq!(
        unresolved_marker("Ant. [Commemoration text not found: commemoration-antiphon for st-x] V."),
        Some("[Commemoration text not found: commemoration-antiphon for st-x]")
    );
    assert!(unresolved_marker("[Little Hours versicle not found: proper/x/short-responsory]").is_some());
    // Canticle section markup and ordinary brackets are not markers.
    assert_eq!(unresolved_marker("[section: Benedicite] O all ye Works of the Lord"), None);
    assert_eq!(unresolved_marker("(which he had promised afore) [sic]"), None);
}

#[test]
fn seasonal_hymn_endings_replace_only_iambic_dimeter_quatrains() {
    // Diurnal p. 364: "all Hymns of the same metre".
    assert_eq!(syllables("All laud to God the Father be;"), 8);
    assert_eq!(syllables("To God the Holy Paraclete."), 8);
    assert_eq!(syllables("Earth's mighty fabric ruleth and directeth,"), 11);
    assert_eq!(syllables("Only and Trinal."), 5);
    let lm = "Title\n\nNow that the daylight fills the sky,\n\nAll laud to God the Father be;\nAll praise, eternal Son, to thee;\nAll glory, as is ever meet,\nTo God the Holy Paraclete.\n\nAmen.";
    assert!(has_common_metre_ending(lm));
    let sapphic = "His be the glory, power and salvation\nWho, o'er the heavens, dwelling in the highest,\nEarth's mighty fabric ruleth and directeth,\nOnly and Trinal.\n\nAmen.";
    assert!(!has_common_metre_ending(sapphic));
    let trochaic = "Glory be to God, and honour\nIn the highest, as is meet,\nTo the Son, and to the Father,\nAnd the eternal Paraclete,\nWhose is boundless praise and power\nThrough the ages infinite.\n\nAmen.";
    assert!(!has_common_metre_ending(trochaic));
    assert!(!has_common_metre_ending(
        "Father, Son eternal,\nHoly Ghost supernal,\nWith one praise we bless thee,\nThree in One confess thee.\n\nAmen."
    ));
}

/// Every scriptural canticle in the corpus is named as the Diurnal heads it
/// where its text is printed, by its singer, in its title block; the Te Deum
/// takes its traditional title ("The Ambrosian Hymn"). A Matins canticle the
/// Diurnal does not print keeps the St. Benedict Breviary's heading, which
/// names the book where it gives no singer ("Song from the Book of Wisdom",
/// p. 37*; "Song from Ecclesiasticus", p. 48*).
#[test]
fn canticles_take_the_diurnals_names() {
    let texts = crate::testutil::live_texts();
    let label = |r: &str| canticle_label(r, texts.corpus.get(r));
    assert_eq!(label("canticles/exodus-15"), "The\u{a0}Song\u{a0}of\u{a0}Moses");
    // Diurnal p. 115.
    assert_eq!(label("canticles/magnificat"), "The\u{a0}Song\u{a0}of\u{a0}the Blessed\u{a0}Virgin\u{a0}Mary");
    // The name holds together, save after a "the" within it.
    assert_eq!(label("canticles/benedicite"), "The\u{a0}Song\u{a0}of\u{a0}the Three\u{a0}Children");
    // Diurnal p. 79.
    assert_eq!(label("canticles/sirach-36"), "The\u{a0}Song\u{a0}of\u{a0}Jesus\u{a0}the Son\u{a0}of\u{a0}Sirach");
    assert_eq!(label("canticles/te-deum"), "The\u{a0}Ambrosian\u{a0}Hymn");
    // Without a title, a label from the key.
    assert_eq!(canticle_label("canticles/isaiah-12", "!Isaiah 12:1-6\n\nO Lord, I will praise thee."), "Isaiah 12");
    let refs = texts.corpus.references();
    let keys: Vec<&str> = refs.iter().filter(|r| r.starts_with("canticles/")).copied().collect();
    assert!(keys.contains(&"canticles/magnificat"), "{keys:?}");
    assert_eq!(label("canticles/wisdom-3"), "Song\u{a0}from\u{a0}the Book\u{a0}of\u{a0}Wisdom");
    let named = |l: &str| l.starts_with("The\u{a0}Song\u{a0}of\u{a0}") || l.starts_with("Song\u{a0}from\u{a0}");
    let unnamed: Vec<&&str> = keys.iter().filter(|r| **r != "canticles/te-deum" && !named(&label(r))).collect();
    assert!(unnamed.is_empty(), "canticles without the Diurnal's name: {unnamed:?}");
}

/// Fr Jason's direction, relayed 2026-10-11: the Septuagint (Vulgate) number
/// first, the Hebrew (Coverdale) number in parentheses.
#[test]
fn psalm_labels_put_the_septuagint_number_first() {
    let label = |r: &str| format_label("psalm", r).replace('\u{a0}', " ");
    assert_eq!(label("psalms/004"), "Psalm 4");
    assert_eq!(label("psalms/009a"), "Psalm 9a");
    assert_eq!(label("psalms/010"), "Psalm 9 (10)");
    assert_eq!(label("psalms/018a"), "Psalm 17a (18a)");
    assert_eq!(label("psalms/051"), "Psalm 50 (51)");
    assert_eq!(label("psalms/067"), "Psalm 66 (67)");
    assert_eq!(label("psalms/114"), "Psalm 113 (114)");
    assert_eq!(label("psalms/115"), "Psalm 113 (115)");
    assert_eq!(label("psalms/116a"), "Psalm 114 (116a)");
    assert_eq!(label("psalms/116b"), "Psalm 115 (116b)");
    assert_eq!(label("psalms/116"), "Psalm 114–115 (116)");
    assert_eq!(label("psalms/119-xxii"), "Psalm 118 xxii (119 xxii)");
    assert_eq!(label("psalms/146"), "Psalm 145 (146)");
    assert_eq!(label("psalms/147a"), "Psalm 146 (147a)");
    assert_eq!(label("psalms/147b"), "Psalm 147 (147b)");
    assert_eq!(label("psalms/148a"), "Psalm 148a");
    assert_eq!(label("psalms/150"), "Psalm 150");
    // The numbers hold together; only the space after "Psalm" may break.
    assert_eq!(format_label("psalm", "psalms/119-i"), "Psalm 118\u{a0}i\u{a0}(119\u{a0}i)");
}
