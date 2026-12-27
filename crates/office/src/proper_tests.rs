use calendar::{Category, Season};

use crate::proper::resolve_proper_text;
use crate::testutil::{celebrating, date, day, feast, texts};

fn resolve(d: &crate::Day, hour: &str, r: &str, t: &crate::texts::OfficeTexts) -> (String, String) {
    resolve_proper_text(d, hour, r, t)
}

#[test]
fn shared_fallback_and_not_found() {
    let d = day(date(2026, 3, 16), Season::Lent);
    assert_eq!(resolve(&d, "lauds", "collect", &texts(&[("ordinary/shared/collect", "Shared collect")])).0, "Shared collect");
    assert_eq!(resolve(&d, "lauds", "missing-ref", &texts(&[])), ("[Proper text not found: missing-ref]".into(), "missing-ref".into()));
}

#[test]
fn paschal_commons_use_explicit_hymns() {
    let t = crate::testutil::live_texts();
    for (category, hour, r, want) in [
        (Category::Martyr, "lauds", "hymn", "Thou foll'west, Martyr of thy God"),
        (Category::Martyrs, "lauds", "hymn", "All glorious King of Martyrs thou"),
        (Category::Martyrs, "vespers", "hymn", "All glorious King of Martyrs thou"),
        (Category::BishopMartyr, "lauds", "hymn", "Thou foll'west, Martyr of thy God"),
        (Category::BishopMartyr, "vespers", "hymn", "Of all thy warrior Saints"),
        (Category::Evangelist, "lauds", "hymn", "In this our bright and Paschal day"),
        (Category::Evangelist, "vespers", "hymn", "Th'Apostles' hearts were full of pain"),
        (Category::Confessor, "lauds", "hymn", "O Jesu, Crown above the sky"),
        (Category::Confessor, "vespers", "hymn", "This the Confessor of the Lord"),
        (Category::ConfessorDoctor, "lauds", "hymn", "Jesu, the world's Redeemer"),
        (Category::ConfessorDoctor, "vespers", "hymn", "This the Confessor of the Lord"),
        (Category::Virgin, "lauds", "hymn", "Jesu, the Virgins'"),
        (Category::Virgin, "vespers", "hymn", "Jesu, the Virgins'"),
        (Category::VirginMartyr, "lauds", "hymn", "Jesu, the Virgins'"),
        (Category::VirginMartyr, "vespers", "hymn", "Jesu, the Virgins'"),
        (Category::HolyWoman, "lauds", "hymn", "High let us all our voices raise"),
        (Category::HolyWoman, "vespers", "hymn", "High let us all our voices raise"),
        (Category::Martyrs, "vespers", "psalm-antiphon-4", "Then shall the righteous"),
        (Category::Martyrs, "vespers", "short-responsory", "Light perpetual shall shine"),
        (Category::Martyrs, "vespers", "versicle-first", "O ye holy and righteous"),
    ] {
        let mut d = celebrating(date(2026, 4, 23), Season::Easter, feast("test-martyrs", Some(category)));
        let mut r = r;
        if r == "versicle-first" {
            d.set_first_vespers(true);
            r = "versicle";
        }
        let (text, source) = resolve(&d, hour, r, t);
        assert!(text.contains(want), "{category} {hour} {r}: {text:?}");
        assert!(source.starts_with(&format!("commons/{category}-paschal/")), "{category} {hour} {r}: {source}");
    }
}

/// #640: in Paschaltide a proper's `@use` into a Common reads the Common's
/// paschal form, unless the proper has its own paschal or Easter text; a text
/// the paschal Common lacks (a collect) and every hour outside Paschaltide
/// keep the redirect's own target.
#[test]
fn common_redirects_take_the_paschal_form_in_paschaltide() {
    let file = |rel_path: &str, content: &str| corpus::TextFile { rel_path: rel_path.into(), content: content.into() };
    let files = [
        file(
            "commons/confessor.txt",
            "[magnificat-antiphon-doctor]\nO Teacher.\n[collect]\nCollect.\n[benedictus-antiphon]\nWell done.\n[versicle]\nV. Plain.",
        ),
        file(
            "commons/confessor-paschal.txt",
            "[magnificat-antiphon-doctor]\nO Teacher, alleluia.\n[benedictus-antiphon]\nWell done, alleluia.\n[versicle]\nV. Paschal.",
        ),
        file(
            "proper/test-doctor.txt",
            "[magnificat-antiphon]\n@use commons/confessor/magnificat-antiphon-doctor\n[collect]\n@use commons/confessor/collect\n\
             [benedictus-antiphon]\n@use commons/confessor/benedictus-antiphon\n[benedictus-antiphon-easter]\nOwn Easter.\n\
             [versicle]\n@use commons/confessor/versicle",
        ),
        file("proper/test-doctor-paschal.txt", "[versicle]\nV. Own paschal."),
    ];
    let t = crate::texts::OfficeTexts::from_corpus(corpus::Corpus::load(&files, None, None).unwrap());
    let doctor = || feast("test-doctor", Some(Category::ConfessorDoctor));
    // Eastertide, and the Octave of Pentecost until None of Ember Saturday
    // (Pentecost 2026: 31 May).
    for (when, season, hour) in [
        (date(2026, 4, 23), Season::Easter, "vespers"),
        (date(2026, 6, 2), Season::Pentecost, "vespers"),
        (date(2026, 6, 6), Season::Pentecost, "none"),
    ] {
        let d = celebrating(when, season, doctor());
        let at = |r: &str| resolve(&d, hour, r, &t);
        let paschal = ("O Teacher, alleluia.".to_string(), "commons/confessor-paschal/magnificat-antiphon-doctor".to_string());
        assert_eq!(at("magnificat-antiphon"), paschal, "{when} {hour}");
        assert_eq!(at("collect"), ("Collect.".into(), "proper/test-doctor/collect".into()), "{when} {hour}");
        assert_eq!(at("versicle").0, "V. Own paschal.", "{when} {hour}");
        if season == Season::Easter {
            assert_eq!(at("benedictus-antiphon").0, "Own Easter.", "{when} {hour}");
        }
    }
    for (when, hour) in [(date(2026, 6, 6), "vespers"), (date(2026, 8, 1), "lauds")] {
        let d = celebrating(when, Season::Pentecost, doctor());
        let plain = ("O Teacher.".to_string(), "proper/test-doctor/magnificat-antiphon".to_string());
        assert_eq!(resolve(&d, hour, "magnificat-antiphon", &t), plain, "{when} {hour}");
        assert_eq!(resolve(&d, hour, "versicle", &t).0, "V. Plain.", "{when} {hour}");
    }
}

#[test]
fn vespers_fourth_takes_lauds_fifth_omitting_the_fourth() {
    let d = celebrating(date(2026, 11, 11), Season::Pentecost, feast("test-omit", Some(Category::ConfessorBishop)));
    let five = [
        ("proper/test-omit/psalm-antiphon", "Generic."),
        ("proper/test-omit/psalm-antiphon-4", "Benedicite."),
        ("proper/test-omit/psalm-antiphon-5", "Fifth."),
    ];
    let t = texts(&five);
    assert_eq!(resolve(&d, "vespers", "psalm-antiphon-4", &t), ("Fifth.".into(), "proper/test-omit/psalm-antiphon-5".into()));
    // Lauds and the Little Hours keep the fourth.
    assert_eq!(resolve(&d, "lauds", "psalm-antiphon-4", &t).0, "Benedicite.");
    assert_eq!(resolve(&d, "terce", "psalm-antiphon-4", &t).0, "Benedicite.");
    // A Vespers antiphon of the feast's own wins.
    let mut own = five.to_vec();
    own.push(("proper/test-omit/psalm-antiphon-4-vespers", "Own Vespers."));
    assert_eq!(resolve(&d, "vespers", "psalm-antiphon-4", &texts(&own)).0, "Own Vespers.");
    // With no fifth, the fourth stands, never the generic antiphon.
    let four = [("proper/test-omit/psalm-antiphon", "Generic."), ("proper/test-omit/psalm-antiphon-4", "Benedicite.")];
    assert_eq!(resolve(&d, "vespers", "psalm-antiphon-4", &texts(&four)).0, "Benedicite.");
}

#[test]
fn sunday_superseding_feast_first_vespers_keeps_own_texts_not_seasonal_sunday() {
    let t = crate::testutil::live_texts();
    // Finding of the Holy Cross (May 3, 2026 = Sunday): I Vespers on Saturday May 2
    // must take the feast's own Vespers short responsory, hymn, and versicle rather
    // than seasonal/easter/*-first-vespers.
    let mut cross = celebrating(date(2026, 5, 3), Season::Easter, feast("finding-holy-cross", Some(Category::Lord)));
    cross.set_first_vespers(true);
    assert!(!cross.is_sunday_first_vespers());
    assert_eq!(resolve(&cross, "vespers", "short-responsory", t).1, "proper/finding-holy-cross/short-responsory-vespers");
    assert_eq!(resolve(&cross, "vespers", "hymn", t).1, "proper/finding-holy-cross/hymn-vespers");
    assert_eq!(resolve(&cross, "vespers", "versicle", t).1, "proper/finding-holy-cross/versicle-vespers");

    // St George superseding a Sunday in Paschaltide (Apr 23, 2034 = Sunday): I Vespers
    // must take the Paschal Martyr Common, not seasonal/easter/*-first-vespers.
    let mut george = celebrating(date(2034, 4, 23), Season::Easter, feast("st-george", Some(Category::Martyr)));
    george.set_first_vespers(true);
    assert!(!george.is_sunday_first_vespers());
    assert_eq!(resolve(&george, "vespers", "short-responsory", t).1, "commons/martyr-paschal/short-responsory-vespers");
    assert_eq!(resolve(&george, "vespers", "hymn", t).1, "commons/martyr-paschal/hymn-vespers");

    // Low Sunday (Category::Lord, Apr 19, 2026 = Sunday) and ordinary Eastertide Sundays
    // remain Sunday I Vespers and keep the seasonal Easter Saturday forms.
    let mut low = celebrating(date(2026, 4, 19), Season::Easter, feast("low-sunday", Some(Category::Lord)));
    low.set_first_vespers(true);
    assert!(low.is_sunday_first_vespers());
    assert_eq!(resolve(&low, "vespers", "short-responsory", t).1, "seasonal/easter/short-responsory-first-vespers");
    assert_eq!(resolve(&low, "vespers", "hymn", t).1, "seasonal/easter/hymn-first-vespers");

    let mut easter3 = celebrating(date(2026, 5, 3), Season::Easter, feast("easter-sunday-3", Some(Category::Sunday)));
    easter3.set_first_vespers(true);
    assert!(easter3.is_sunday_first_vespers());
    assert_eq!(resolve(&easter3, "vespers", "short-responsory", t).1, "seasonal/easter/short-responsory-first-vespers");
    assert_eq!(resolve(&easter3, "vespers", "hymn", t).1, "seasonal/easter/hymn-first-vespers");
    assert_eq!(resolve(&easter3, "vespers", "versicle", t).1, "seasonal/easter/versicle-first-vespers");
}

#[test]
fn given_names_drop_ranks_places_epithets_and_ordinals_but_keep_groups() {
    use crate::proper::derive_proper_name_from_title as derive;
    for (title, name) in [
        ("St Apollinaris of Ravenna, Bishop & Martyr", "Apollinaris"),
        ("Vigil of St. Gregory the Wonder-worker", "Gregory"),
        ("St John before the Latin Gate", "John"),
        ("Commemoration of St Marcellus I of Rome, Bishop & Martyr", "Marcellus"),
        ("St Gregory  II, Bishop & Confessor", "Gregory"),
        ("The Second Feast of St Agnes, Virgin Martyr", "Agnes"),
        ("St Helen, Empress", "Helen"),
        ("Ss Peter & Paul, Apostles", "Peter & Paul"),
        ("Saints John of Rome and Paul, Martyrs", "John of Rome and Paul"),
        ("The Forty Holy Martyrs", "The Forty Holy Martyrs"),
    ] {
        assert_eq!(derive(title), name, "{title}");
    }
    for numeral in ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XVI", "XXIII"] {
        assert_eq!(derive(&format!("St Boniface {numeral}, Bishop & Confessor")), "Boniface");
    }
}

#[test]
fn principal_collect_uses_the_same_fallback_and_explicit_override() {
    let t = texts(&[("commons/martyr/collect", "Blessed N., thy Martyr.")]);
    let mut f = feast("test", Some(Category::Martyr));
    f.name = "St John of Rome, Martyr".into();
    for (name, expected) in [(None, "Blessed John, thy Martyr."), (Some("John Paul"), "Blessed John Paul, thy Martyr.")] {
        f.proper_name = name.map(str::to_owned);
        let d = celebrating(date(2026, 9, 1), Season::Pentecost, f.clone());
        assert_eq!(crate::proper::resolve_proper_collect_text(&d, "lauds", &t).0, expected);
    }
}

#[test]
fn feast_collects_use_liturgical_names_and_keep_authored_wording() {
    use crate::commemoration::lookup_commemoration;
    use crate::testutil::{TestData, live_texts};
    let t = live_texts();
    let feasts = calendar::loader::load_feasts(&TestData("../../data".into())).unwrap();
    for (id, phrase) in [
        ("comm-01-11-st-hyginus-of-rome-bishop-and-martyr", "blessed Hyginus,"),
        ("comm-05-08-st-boniface-iv-bishop-and-confessor", "blessed Boniface,"),
        ("comm-11-17-st-gregory-the-wonder-worker-bishop-and-confessor", "blessed Gregory,"),
        ("comm-11-14-st-gregory-palamas-bishop-and-confessor", "blessed Gregory,"),
        ("comm-03-30-st-john-climacus-abbot", "blessed John thine Abbot"),
        ("comm-extra-07-16-ss-nicholas-and-habib-khasha-martyrs", "Martyrs Nicholas and Habib:"),
        ("comm-extra-09-20-st-eustace-and-companions-martyrs", "Martyrs Eustace and his Companions:"),
        ("comm-02-04-the-new-martyrs-of-russia", "Martyrs of Russia:"),
        ("st-perpetua-felicitas", "Perpetua and Felicitas,"),
        ("st-john-chrysostom", "blessed John Chrysostom,"),
        ("st-mary-magdalene", "blessed Mary Magdalene:"),
    ] {
        let f = feasts.iter().find(|f| f.id == id).unwrap();
        let (text, _) = lookup_commemoration(f, Season::Pentecost, "lauds", "commemoration-collect", t);
        assert!(text.contains(phrase), "{id}: {text}");
    }
    for f in feasts {
        for season in [Season::Pentecost, Season::Easter] {
            for hour in ["lauds", "vespers"] {
                let (text, key) = lookup_commemoration(&f, season, hour, "commemoration-collect", t);
                assert!(!text.contains("N."), "{}: {text}", f.id);
                if t.get(&key).contains("N.") {
                    let name = crate::proper::feast_proper_name(&f);
                    assert!(name.split_whitespace().count() == 1 || name.contains(" and ") || name == "of Russia", "{}: {name}", f.id);
                }
            }
        }
    }
}
