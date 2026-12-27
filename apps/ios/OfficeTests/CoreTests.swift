import SwiftUI
import UserNotifications
import XCTest
@testable import Office

/// The Rust core, linked into the app for iPhone: its embedded corpus loads and composes.
final class CoreTests: XCTestCase {
    func testTempoKeepsCoordinatedFadesTogether() {
        func check(_ beat: Beat, _ ms: Int, _ delay: Int, _ curve: TempoCurve) {
            XCTAssertEqual(beat.ms, ms)
            XCTAssertEqual(beat.delay, delay)
            XCTAssertEqual(beat.curve, curve)
        }
        check(Tempo.travel, 300, 0, .standard)
        check(Tempo.contentIn, 200, 60, .arrive)
        XCTAssertEqual(Tempo.contentIn.delay + Tempo.contentIn.ms, Tempo.unfoldIn.ms)
        check(Tempo.contentOut, 100, 0, .leave)
        check(Tempo.pickerIn, 180, 60, .arrive)
        check(Tempo.preparing, 200, 0, .arrive)
        check(Tempo.monthOut, 70, 0, .leave)
        check(Tempo.monthIn, 140, 0, .arrive)
        check(Tempo.tickIn, 140, 0, .arrive)
        check(Tempo.tickOut, 120, 0, .leave)
    }

    func testComposesAnHourFromTheEmbeddedCorpus() throws {
        let vespers = try Office.core.get().compose(hour: "vespers", year: 2026, month: 3, day: 15, form: "private")
        XCTAssertEqual(vespers.title, "Vespers")
        XCTAssertEqual(vespers.color, "violet")
        XCTAssertFalse(vespers.sections.isEmpty)
        XCTAssertTrue(vespers.sections.flatMap(\.blocks).contains { $0.kind == .versicle })
    }

    /// A feast is found by name, and its page leads to the days it is kept, with its texts.
    func testAFeastIsFoundAndItsPageLeadsToItsDays() throws {
        let core = try Office.core.get()
        let found = try core.findFeasts(query: "raphael", year: 2026)
        let brooklyn = try XCTUnwrap(found.results.first)
        XCTAssertEqual(brooklyn.id, "st-raphael-of-brooklyn")
        let today = CivilDate(year: 2026, month: 10, day: 27)
        let page = try XCTUnwrap(core.feastPage(id: brooklyn.id, today: today, chant: false))
        XCTAssertEqual(page.next?.date, CivilDate(year: 2027, month: 2, day: 27))
        XCTAssertTrue(page.texts.contains { $0.label == "Collect" && !$0.blocks.isEmpty })
        XCTAssertNil(try core.feastPage(id: "no-such-feast", today: today, chant: false))
        let home = try core.home(date: CivilDate(year: 2026, month: 2, day: 27), today: today, clockHour: 9)
        XCTAssertEqual(home.commemorationIds, ["st-raphael-of-brooklyn"])
    }

    func testFeastHymnFollowsChantWithoutADroppedInitial() throws {
        let core = try Office.core.get()
        let today = CivilDate(year: 2026, month: 8, day: 15)
        func hymn(chant: Bool) throws -> [BlockView] {
            let page = try XCTUnwrap(core.feastPage(id: "assumption-bvm", today: today, chant: chant))
            return try XCTUnwrap(page.texts.first { $0.hymnTitle == "Ave, maris stella" }).blocks
        }
        let plain = try hymn(chant: false)
        XCTAssertTrue(plain.contains { $0.kind == .stanza })
        XCTAssertFalse(plain.contains { $0.kind == .score || $0.dropCap })
        let sung = try hymn(chant: true)
        let score = try XCTUnwrap(sung.first { $0.kind == .score })
        XCTAssertFalse(score.score.isEmpty)
        XCTAssertTrue(spoken(score).contains("Star of ocean fairest"))
        XCTAssertFalse(sung.contains { $0.dropCap })
        XCTAssertFalse(sung.contains { $0.kind == .stanza && spoken($0).contains("Star of ocean fairest") })
    }

    /// A part's heading takes the rhythm's full step, a body line, which grows with the reader's text.
    func testEachShortcutOpensTheDayItIsChosen() {
        let sunday = CivilDate(year: 2026, month: 3, day: 15), monday = CivilDate(year: 2026, month: 3, day: 16)
        XCTAssertEqual(Shortcuts.page("vespers", today: sunday, clockHour: 19), .hour(sunday, "vespers"))
        XCTAssertEqual(Shortcuts.page(Shortcuts.ordo, today: sunday, clockHour: 19), .ordo(year: 2026, month: 3, day: 15))
        // Compline after midnight is the day before's; Lauds at that hour is already the new day's.
        XCTAssertEqual(Shortcuts.page("compline", today: monday, clockHour: 1), .hour(sunday, "compline"))
        XCTAssertEqual(Shortcuts.page("lauds", today: monday, clockHour: 1), .hour(monday, "lauds"))
        XCTAssertNil(Shortcuts.page("matins", today: sunday, clockHour: 19))
    }

    func testTheGapsFollowTheSharedRhythm() throws {
        let blocks = try Office.core.get().compose(hour: "lauds", year: 2026, month: 3, day: 15, form: "private").sections.flatMap(\.blocks)
        let heading = try XCTUnwrap(blocks.indices.dropFirst().first { blocks[$0].kind == .heading })
        XCTAssertEqual(blocks[heading].space, .section)
        XCTAssertEqual(Metrics().space(.section), 32)
        XCTAssertEqual(Metrics(textSize: .large).space(.section), 32 * 1.1, accuracy: 0.001)
    }

    func testHomeScalesContinuouslyAndReflowsEnlargedHours() {
        func phone(_ height: CGFloat, dyn: CGFloat = 1) -> HomeTier {
            HomeTier(screen: 390, tall: height, card: 344, dyn: dyn)
        }
        XCTAssertEqual(HomeTier.phoneCardWidth(screen: 390, height: 844), 344)
        XCTAssertEqual(HomeTier.phoneCardWidth(screen: 667, height: 375), 382.5, accuracy: 0.001)
        XCTAssertEqual(HomeTier.phoneCardWidth(screen: 568, height: 290), 344)
        XCTAssertEqual(phone(667).row, 44)
        XCTAssertEqual(phone(795).row, 49.2, accuracy: 0.001)
        for height in 760...880 {
            let tier = phone(CGFloat(height))
            let difference = phone(CGFloat(height + 1)).row - tier.row
            XCTAssertGreaterThanOrEqual(difference, 0)
            XCTAssertLessThan(difference, 0.17)
            XCTAssertGreaterThan(tier.hourNow, tier.hour)
        }
        XCTAssertFalse(phone(844).hourLayout(labelWidth: 83).single)
        XCTAssertTrue(phone(844, dyn: 1.65).hourLayout(labelWidth: 107).single)
        let narrow = HomeTier(screen: 320, tall: 568, card: 274).hourLayout(labelWidth: 83)
        XCTAssertTrue(narrow.above)
        XCTAssertFalse(narrow.single)
        let sliver = HomeTier(screen: 294, tall: 568, card: 248).hourLayout(labelWidth: 83)
        XCTAssertTrue(sliver.above)
        XCTAssertTrue(sliver.single)
        let small = HomeTier(screen: 320, tall: 568, card: 274, dyn: 2)
        XCTAssertTrue(small.hourLayout(labelWidth: 130).above)
    }

    func testSkyUsesOnlyTheWordsAsStarExclusions() {
        let date = CGRect(x: 44, y: 90, width: 200, height: 32)
        let head = CGRect(x: 0, y: 0, width: 288, height: 240)
        XCTAssertEqual(ReserveKey.words(["date": date]), [date])
        XCTAssertEqual(ReserveKey.words(["head": head, "date": date]), [date])
    }

    func testHomePickerFollowsTheFootOnlyWhileItsFirstControlsFit() {
        for size in TextSize.allCases {
            let m = Metrics(textSize: size, dynamicType: .accessibility3)
            let width = 844 / m.layout, height = 390 / m.layout
            let niche = NicheLayout(width: width, height: height)
            let wide = HomeTier(screen: width, tall: height, card: niche.card, dyn: m.type / m.layout, wide: niche)
            // A zoomed niche still has the full 390pt viewport to show the calendar.
            for span in [CGFloat(320), 389, 390, 391, 640] {
                let target = wide.pickerTargetHeight(toCardFoot: span, metrics: m.zoomed(niche.zoom))
                XCTAssertEqual(target, min(span, 390), accuracy: 0.001)
            }
            let phone = HomeTier(screen: height, tall: width, card: HomeTier.phoneCardWidth(screen: height, height: width))
            XCTAssertEqual(phone.pickerTargetHeight(toCardFoot: 480, metrics: m), 480 + m.px(20), accuracy: 0.001)
            XCTAssertEqual(phone.pickerTargetHeight(toCardFoot: 840, metrics: m), 844, accuracy: 0.001)
        }
    }

    func testHomeKeepsThePickerLegibleAndTheDayInsideTheArch() {
        for (width, height) in [(844, 390), (1024, 768), (834, 1194)] {
            let screen = CGFloat(width), tall = CGFloat(height)
            let niche = NicheLayout(width: screen, height: tall)
            let tier = HomeTier(screen: screen, tall: tall, card: niche.card, wide: niche, heavy: true)
            XCTAssertEqual(niche.zoom * tier.pickerScale, 1, accuracy: 0.001)
            XCTAssertGreaterThanOrEqual(tier.row * niche.zoom, 44 - 0.001)
            XCTAssertGreaterThanOrEqual(tier.meta * niche.zoom, 12 - 0.001)
            XCTAssertGreaterThanOrEqual(tier.periodWidth * niche.zoom, 62 - 0.001)
            XCTAssertGreaterThanOrEqual(tier.pray.size * niche.zoom, 18 - 0.001)
            let month = tier.monthMeasure(heavy: true)
            let feast = tier.feastMeasure(heavy: true)
            XCTAssertLessThan(tier.weekdayMeasure, month)
            XCTAssertLessThan(month, feast)
            let chord = archChord(tier.arch, width: niche.card, outset: -(tier.lining + 9), at: tier.headPad + tier.weekday(heavy: true).line + tier.rest(heavy: true).line + 2)
            XCTAssertLessThanOrEqual(feast, chord - 24)
            let large = HomeTier(screen: screen, tall: tall, card: niche.card, dyn: 1.65, wide: niche)
            XCTAssertTrue(large.hourLayout(labelWidth: 130).single)
        }
    }

    func testTheAboutPageHasTheSevenHoursAndLinksOnlyWhereTheAppCanGo() {
        let page = about()
        XCTAssertFalse(page.title.isEmpty)
        XCTAssertFalse(page.kicker.isEmpty)
        // The seven the app prays, then Matins under the Night, coming soon, after the evening.
        XCTAssertEqual(page.periods.map(\.label), ["Morning", "Day", "Evening", "Night"])
        let hours = page.periods.flatMap(\.hours)
        XCTAssertEqual(hours.map(\.hour), hourNames() + ["matins"])
        XCTAssertEqual(hours.filter { !$0.comingSoon }.map(\.hour), hourNames())
        XCTAssertEqual(hours.count, 8)
        XCTAssertEqual(hours.last?.sign, "star")
        XCTAssertEqual(hours.last?.angle, 270)
        XCTAssertEqual(hours.first?.night, false)
        XCTAssertEqual(hours.dropLast().last?.night, true)
        XCTAssertEqual(hours.map(\.sign), ["sun", "sun", "sun", "sun", "sun", "moon", "moon", "star"])
        let seven = hours.dropLast()
        XCTAssertTrue(zip(seven, seven.dropFirst()).allSatisfy { $0.angle > $1.angle })
        XCTAssertEqual(page.comingSoon, "coming soon")
        XCTAssertEqual(page.horologiumHeight, 160)
        XCTAssertEqual(page.horologiumNightDepth, 22)
        // The epigraph is two verses, one to a line, and no note follows the hours.
        let verse = page.blocks.first { $0.kind == "verse" }
        XCTAssertEqual(verse?.text.split(separator: "\n").count, 2)
        XCTAssertFalse(page.blocks.contains { $0.kind == "note" && $0.text.contains("Matins") })
        XCTAssertFalse(page.specimen.aloneVersicle.isEmpty)
        XCTAssertFalse(page.specimen.priestVersicle.isEmpty)
        XCTAssertFalse(page.specimen.deaconNote.isEmpty)
        XCTAssertFalse(page.specimen.priestNote.isEmpty)
        XCTAssertEqual(page.ordoColors.count, 6)
        XCTAssertEqual(ordoColors().count, 6)
        XCTAssertEqual(dayNameGloss(name: "Feria")?.term, "Feria")
        let links = page.blocks.flatMap(\.runs).map(\.link).filter { !$0.isEmpty }
        XCTAssertFalse(links.isEmpty)
        for link in links {
            XCTAssertTrue(["/calendar", "/reminders", "/privacy"].contains(link) || link.hasPrefix("https://"), link)
            XCTAssertNotNil(aboutLink(link), link)
        }
        // The privacy policy is the production site's until a beacon's reply names a new address.
        UserDefaults().removePersistentDomain(forName: "about-tests")
        let defaults = UserDefaults(suiteName: "about-tests")!
        XCTAssertEqual(aboutLink("/privacy", defaults: defaults), .web(URL(string: "https://orthodoxwestbreviary.com/privacy")!))
        defaults.set("https://example.org/api/usage", forKey: "usage-endpoint")
        XCTAssertEqual(aboutLink("/privacy", defaults: defaults), .web(URL(string: "https://example.org/privacy")!))
    }

    /// While the hours follow the sun, About gives today's sun's times, and Compline keeps its words.
    func testAboutGivesTheSunsTimesButCompline() {
        let periods = about().periods
        XCTAssertEqual(aboutSunPeriods(periods, sun: nil), periods)
        let sun: [String: (hour: Int, minute: Int)] = ["lauds": (6, 48), "sext": (12, 14), "vespers": (17, 19), "compline": (21, 0)]
        let hours = aboutSunPeriods(periods, sun: sun).flatMap(\.hours)
        let time = { (slug: String) in hours.first { $0.hour == slug }?.time ?? "" }
        XCTAssertTrue(time("lauds").hasPrefix("sunrise · "), time("lauds"))
        XCTAssertTrue(time("sext").hasPrefix("solar noon · "), time("sext"))
        XCTAssertTrue(time("vespers").hasPrefix("sunset · "), time("vespers"))
        XCTAssertEqual(time("compline"), periods.flatMap(\.hours).first(where: { $0.hour == "compline" })?.time)
        XCTAssertEqual(time("prime"), periods.flatMap(\.hours).first { $0.hour == "prime" }?.time)
        // Matins is not timed by the sun: it keeps its words, and that it is coming soon.
        XCTAssertEqual(hours.last, periods.last?.hours.last)
        XCTAssertEqual(aboutSunTime(hour: "lauds", clock: "6:48 AM"), "sunrise · 6:48 AM")
        XCTAssertEqual(aboutTimeSpoken(time: "sunrise · 6:48 AM"), "sunrise, 6:48 AM")
    }

    /// Home's Night row is Matins, coming soon, in the core's words; its sign is the night's star,
    /// and dims with the others' when another hour is now, as it is never the hour that is now.
    func testHomeSetsMatinsUnderTheNightComingSoon() throws {
        let night = homeNight()
        XCTAssertEqual(night.label, "Night")
        XCTAssertEqual(night.hour, "matins")
        XCTAssertEqual(night.name, "Matins")
        XCTAssertEqual(night.gloss, "The night office")
        XCTAssertEqual(night.comingSoon, "coming soon")
        XCTAssertEqual(Period.named(night.label), .night)
        XCTAssertEqual(Period.named("Evening"), .evening)
        XCTAssertFalse(hourNames().contains(night.hour))
        XCTAssertEqual(periodSignAlpha([night.hour], "terce"), 0.64)
        XCTAssertEqual(periodSignAlpha(["terce", "sext", "none"], "terce"), 1)
        XCTAssertEqual(periodSignAlpha([night.hour], ""), 0.9)
        let core = try Office.core.get()
        let today = CivilDate(year: 2026, month: 3, day: 15)
        for hour in 0..<24 {
            XCTAssertNotEqual(try core.home(date: today, today: today, clockHour: Int32(hour)).currentHour, "matins", "\(hour)")
        }
    }

    func testHorologiumKeepsScrollsAndDragsSeparateUntilReset() {
        let size = CGSize(width: 320, height: 160)
        let vertical = CGSize(width: 1, height: 12)
        let horizontal = CGSize(width: 12, height: 1)
        let noon = CGPoint(x: 160, y: 24)
        var drag = HorologiumDrag()
        drag.update(translation: vertical, location: noon, size: size, height: 160)
        drag.update(translation: horizontal, location: noon, size: size, height: 160)
        XCTAssertNil(drag.angle)
        drag = HorologiumDrag()
        drag.update(translation: horizontal, location: noon, size: size, height: 160)
        XCTAssertEqual(drag.angle, 90)
        drag.update(translation: vertical, location: CGPoint(x: 278, y: 128), size: size, height: 160)
        XCTAssertEqual(drag.angle, 12)
    }

    func testHorologiumSweepReplacesAPinAndReleasesToThePresentHour() {
        let hours = about().periods.flatMap(\.hours)
        var selection = HorologiumSelection()
        selection.tap("matins")
        XCTAssertEqual(selection.resolve(current: "none", angle: nil, hours: hours).active, "matins")
        selection.beginDrag()
        XCTAssertNil(selection.pinned)
        for stop in hours.dropLast() {
            let angle = max(12, stop.angle)
            let reading = selection.resolve(current: "none", angle: angle, hours: hours)
            XCTAssertEqual(reading.active, stop.hour)
            XCTAssertEqual(reading.preview, stop.hour == "none" ? nil : stop.hour)
        }
        let released = selection.resolve(current: "none", angle: nil, hours: hours)
        XCTAssertEqual(released.active, "none")
        XCTAssertNil(released.preview)
        selection.tap("prime")
        XCTAssertEqual(selection.resolve(current: "none", angle: nil, hours: hours).preview, "prime")
        selection.tap("prime")
        XCTAssertNil(selection.pinned)
    }

    func testHorologiumCancellationUsesTheLatestHourAndNightFallback() {
        let hours = about().periods.flatMap(\.hours)
        var selection = HorologiumSelection()
        selection.tap("prime")
        var drag = HorologiumDrag()
        drag.update(translation: CGSize(width: 12, height: 0), location: CGPoint(x: 42, y: 128),
                    size: CGSize(width: 320, height: 160), height: 160)
        selection.beginDrag()
        XCTAssertEqual(selection.resolve(current: "vespers", angle: drag.angle, hours: hours).active, "lauds")
        // GestureState restores its initial value without an onEnded callback.
        drag = HorologiumDrag()
        for current in ["compline", ""] {
            let cancelled = selection.resolve(current: current, angle: drag.angle, hours: hours)
            XCTAssertEqual(cancelled.active, "compline")
            XCTAssertNil(cancelled.preview)
        }
        let night = HorologiumTarget(dragAngle: nil, station: 10)
        XCTAssertEqual(night.move(from: 168, reduceMotion: false).duration, 0.62)
        XCTAssertEqual(night.move(from: 168, reduceMotion: true).duration, 0)
        XCTAssertEqual(night.move(from: 168, reduceMotion: true).end, 10)
    }

    func testHorologiumShortDragGlidesEvenWhenTheHourDoesNotChange() {
        let hours = about().periods.flatMap(\.hours)
        let selection = HorologiumSelection()
        XCTAssertEqual(selection.resolve(current: "sext", angle: 96, hours: hours).active, "sext")
        let finger = HorologiumTarget(dragAngle: 96, station: 90)
        let release = HorologiumTarget(dragAngle: nil, station: 90)
        XCTAssertNotEqual(finger, release)
        let drawn = finger.move(from: 90, reduceMotion: false)
        XCTAssertEqual(drawn.end, 96)
        XCTAssertEqual(drawn.duration, 0)
        let glide = release.move(from: drawn.end, reduceMotion: false)
        XCTAssertEqual(glide.end, 90)
        XCTAssertEqual(glide.duration, 0.42)
        XCTAssertEqual(release.move(from: drawn.end, reduceMotion: true).duration, 0)
    }

    /// The Horologium's sign goes under the horizon to Matins by the nearer foot, and comes back
    /// up by the foot nearer the hour it goes to, never across the sky; a long move is said so.
    func testTheHorologiumGoesUnderToMatinsByTheNearerFoot() {
        // From Compline (10°) through Night to −90°; from Lauds (168°) through Dawn to 270°.
        XCTAssertEqual(horologiumGlide(from: 10, to: 270).end, -90)
        XCTAssertEqual(horologiumGlide(from: 168, to: 270).end, 270)
        XCTAssertEqual(horologiumGlide(from: 90, to: 270).end, -90)
        // Back up: to Lauds by Dawn, to Compline by Night, wherever it went under.
        XCTAssertEqual(horologiumGlide(from: -90, to: 168).end, -192)
        XCTAssertEqual(horologiumGlide(from: 270, to: 168).end, 168)
        XCTAssertEqual(horologiumGlide(from: -90, to: 10).end, 10)
        XCTAssertEqual(horologiumGlide(from: 270, to: 10).end, 370)
        // On the day's arc a move is as it was; a whole turn on is the same place.
        XCTAssertEqual(horologiumGlide(from: 168, to: 90).end, 90)
        XCTAssertEqual(horologiumGlide(from: 370, to: 34).end, 394)
        XCTAssertEqual(horologiumGlide(from: 168, to: 156).span, 12)
        XCTAssertEqual(horologiumGlide(from: 10, to: 270).span, 100)
        XCTAssertEqual(horologiumGlide(from: 156, to: 270).span, 114)
        XCTAssertEqual(horologiumGlide(from: 270, to: 168).span, 102)
        XCTAssertEqual(horologiumGlide(from: 0, to: 0).span, 0)
        // The gilt day: so far on the day's arc; none between Lauds and Matins; past Night the
        // whole day, fading in on the way down to Matins and dark on the way back up.
        XCTAssertEqual(horologiumLit(angle: 90).to, 90)
        XCTAssertEqual(horologiumLit(angle: 90).k, 1)
        XCTAssertEqual(horologiumLit(angle: 90, rising: true).k, 1)
        XCTAssertEqual(horologiumLit(angle: 200).k, 0)
        XCTAssertEqual(horologiumLit(angle: 270).k, 0)
        XCTAssertEqual(horologiumLit(angle: -90).k, 0)
        XCTAssertEqual(horologiumLit(angle: -10).k, 0.75, accuracy: 1e-9)
        XCTAssertEqual(horologiumLit(angle: -10).to, 0)
        XCTAssertEqual(horologiumLit(angle: -10, rising: true).k, 0)
        XCTAssertEqual(horologiumLit(angle: 350, rising: true).k, 0)
    }

    /// About lights the hour home lights, none from midnight to 2 am, and ends with home's invitation.
    func testAboutLightsAndInvitesToTheHourHomeDoes() throws {
        let today = CivilDate(year: 2026, month: 11, day: 13)
        let afternoon = try aboutNow(today: today, clockHour: 15)
        XCTAssertEqual(afternoon.current, "none")
        XCTAssertEqual(afternoon.prayNowLabel, "Pray None")
        XCTAssertEqual(afternoon.prayNowDate, today)
        let late = try aboutNow(today: today, clockHour: 1)
        XCTAssertEqual(late.current, "")
        XCTAssertEqual(late.prayNowHour, "compline")
        XCTAssertEqual(late.prayNowDate, CivilDate(year: 2026, month: 11, day: 12))
        XCTAssertEqual(about().blocks.last?.kind, "invitation")
    }

    /// A rubric's "secretly" carries its note, as the web's `.gloss-term`, and the typesetter finds
    /// its box to draw the hairline and anchor the note.
    func testARubricsSecretlyCarriesItsNote() throws {
        let blocks = try Office.core.get().compose(hour: "lauds", year: 2026, month: 3, day: 15, form: "private").sections.flatMap(\.blocks)
        let rubric = try XCTUnwrap(blocks.first { $0.kind == .rubric && $0.runs.contains { $0.gloss != nil } })
        let term = try XCTUnwrap(rubric.runs.first { $0.gloss != nil })
        XCTAssertEqual(term.text, "secretly")
        XCTAssertEqual(term.gloss?.title, "Secretly")
        let layout = ProseLayout(spec: proseSpec(rubric, .nave, .of(.nave, season: ""), Metrics()), width: 358)
        XCTAssertEqual(layout.glossTerms.count, 1)
        XCTAssertFalse(layout.glossTerms[0].rects.isEmpty)
    }

    /// Home carries the active prayer day's date for Apse's post-Compline night across midnight
    /// until 02:00 Lauds, and leaves unrelated dates nil; Rose Sundays and settled Apse adjust
    /// HomeInk and NicheTokens while leaving Nave unchanged by Compline.
    func testComplineNightDateAndRoseLighting() throws {
        let core = try Office.core.get()
        let oct7 = CivilDate(year: 2026, month: 10, day: 7)
        let oct8 = CivilDate(year: 2026, month: 10, day: 8)
        let oct9 = CivilDate(year: 2026, month: 10, day: 9)
        XCTAssertNil(try core.home(date: oct7, today: oct7, clockHour: 19).complineNightDate)
        XCTAssertEqual(try core.home(date: oct7, today: oct7, clockHour: 20).complineNightDate, oct7)
        XCTAssertEqual(try core.home(date: oct8, today: oct8, clockHour: 1).complineNightDate, oct7)
        XCTAssertEqual(try core.home(date: oct7, today: oct8, clockHour: 1).complineNightDate, oct7)
        XCTAssertNil(try core.home(date: oct8, today: oct8, clockHour: 2).complineNightDate)
        XCTAssertNil(try core.home(date: oct7, today: oct8, clockHour: 2).complineNightDate)
        XCTAssertNil(try core.home(date: oct9, today: oct8, clockHour: 1).complineNightDate)

        // Gaudete and Laetare supply the liturgical rose color; ordinary Sundays stay violet.
        XCTAssertEqual(try core.home(date: CivilDate(year: 2026, month: 12, day: 13), today: oct7, clockHour: 10).color, "rose")
        XCTAssertEqual(try core.home(date: CivilDate(year: 2026, month: 3, day: 22), today: oct7, clockHour: 10).color, "rose")
        XCTAssertEqual(try core.home(date: CivilDate(year: 2026, month: 3, day: 15), today: oct7, clockHour: 10).color, "violet")

        // Rose and settled lighting tokens shift in Apse and Nave without letting Compline touch Nave.
        XCTAssertEqual(HomeInk.of(.nave, settled: true).tabletWash, HomeInk.of(.nave).tabletWash)
        XCTAssertNotEqual(HomeInk.of(.apse, settled: true).skyLow, HomeInk.of(.apse).skyLow)
        XCTAssertNotEqual(HomeInk.of(.apse, rose: true).skyLow, HomeInk.of(.apse).skyLow)
        XCTAssertNotEqual(HomeInk.of(.apse, rose: true, settled: true).skyLow, HomeInk.of(.apse, settled: true).skyLow)
        XCTAssertNotEqual(NicheTokens.of(.nave, rose: true).warm, NicheTokens.of(.nave).warm)
        XCTAssertEqual(NicheTokens.of(.nave, settled: true).pool, NicheTokens.of(.nave).pool)
        XCTAssertNotEqual(NicheTokens.of(.apse, settled: true).pool, NicheTokens.of(.apse).pool)
    }

    /// Great O Antiphons (17–23 Dec, commemorations included) illuminate their opening O, carry
    /// their Latin invocation as a quiet gloss alongside Ant., and reveal ERO CRAS at O Emmanuel;
    /// an ordinary antiphon beginning with O (O holy Mary, 17 Dec) stays unchanged.
    @MainActor
    func testGreatOAntiphonsIlluminateAndRevealEroCras() throws {
        let core = try Office.core.get()
        let dec23 = try core.compose(hour: "vespers", year: 2026, month: 12, day: 23, form: "private").sections.flatMap(\.blocks)
        let illuminated = dec23.filter { $0.runs.first?.style == .illuminatedInitial }
        XCTAssertEqual(illuminated.count, 2)
        for block in illuminated {
            XCTAssertEqual(block.kind, .antiphon)
            XCTAssertEqual(block.runs.first?.text, "O")
            XCTAssertEqual(block.runs.first?.gloss?.title, "O Emmanuel")
            XCTAssertNotNil(block.runs.first?.gloss?.acrostic)
            XCTAssertTrue(spoken(block).hasPrefix("Antiphon. O Emmanuel, our King and Lawgiver"))
        }

        let emmanuel = try XCTUnwrap(illuminated.last)
        let lead = try XCTUnwrap(emmanuel.runs.first)
        XCTAssertEqual(lead.gloss?.acrostic?.phrase, "Ero cras")
        XCTAssertTrue(lead.gloss?.acrostic?.spoken.contains("E, R, O. C, R, A, S") == true)

        let palette = Palette.apse.seasoned("quiet")
        let layout = ProseLayout(spec: proseSpec(emmanuel, palette, .of(.apse, season: "quiet"), Metrics()), width: 358)
        XCTAssertEqual(layout.glossTerms.count, 2)
        XCTAssertEqual(layout.glossTerms[0].note.title, "Antiphon")
        XCTAssertEqual(layout.glossTerms[1].note.title, "O Emmanuel")
        XCTAssertNotNil(layout.glossTerms[1].note.acrostic)
        XCTAssertNotNil(layout.glossTerms[1].illuminatedInk)
        XCTAssertNotEqual(layout.glossTerms[0].color, layout.glossTerms[1].illuminatedInk)
        let marker = try XCTUnwrap(layout.glossTerms[0].rects.first)
        let letter = try XCTUnwrap(layout.glossTerms[1].rects.first)
        let view = ProseView(frame: CGRect(x: 0, y: 0, width: 358, height: layout.height))
        view.spec = layout.spec
        view.updateGlossActions()
        XCTAssertEqual(view.accessibilityCustomActions?.map { $0.name }, ["Explain “Antiphon”", "Explain “O Emmanuel”"])
        XCTAssertEqual(view.gloss(at: CGPoint(x: marker.maxX - 1, y: marker.midY))?.0, 0)
        XCTAssertEqual(view.gloss(at: CGPoint(x: letter.minX + 1, y: letter.midY))?.0, 1)

        // Commemoration on 20 December 2026 (I Vespers of St Thomas Apostle): O Clavis David.
        let dec20 = try core.compose(hour: "vespers", year: 2026, month: 12, day: 20, form: "private").sections.flatMap(\.blocks)
        let clavis = try XCTUnwrap(dec20.first { $0.runs.first?.style == .illuminatedInitial })
        XCTAssertEqual(clavis.runs.first?.gloss?.title, "O Clavis David")
        XCTAssertNil(clavis.runs.first?.gloss?.acrostic)

        // Ordinary O-opening antiphon on 17 December 2026 (Expectation of the BVM) stays untouched.
        let dec17 = try core.compose(hour: "vespers", year: 2026, month: 12, day: 17, form: "private").sections.flatMap(\.blocks)
        let virgin = try XCTUnwrap(dec17.first { $0.runs.map(\.text).joined().contains("O holy Mary") })
        XCTAssertEqual(virgin.runs.first?.style, .plain)
        XCTAssertNil(virgin.runs.first?.gloss)
    }
}

/// What VoiceOver says for the office: every word, and none of the marks meant for the eye.
final class SpokenTests: XCTestCase {
    private lazy var blocks: [BlockView] = {
        let core = try! Office.core.get()
        return [(3, 15), (4, 5), (12, 25)].flatMap { month, day in
            hourNames().flatMap { hour in (try! core.compose(hour: hour, year: 2026, month: Int32(month), day: Int32(day), form: "priest")).sections.flatMap(\.blocks) }
        }
    }()

    func testTheMarksForTheEyeAreSilent() {
        for b in blocks {
            let said = spoken(b)
            for mark in ["*", "†", "℣", "℟", "✠", "\u{E000}"] { XCTAssertFalse(said.contains(mark), "\(mark) in: \(said)") }
            XCTAssertTrue(!said.trimmingCharacters(in: .whitespaces).isEmpty || b.kind == .gap, "empty: \(b.kind)")
        }
    }

    func testSigilsAreNamedAndTheCrossIsSaid() {
        let said = blocks.map(spoken)
        XCTAssertTrue(said.contains { $0.hasPrefix("Versicle. ") })
        XCTAssertTrue(said.contains { $0.hasPrefix("Response. ") })
        XCTAssertTrue(said.contains { $0.hasPrefix("Antiphon. ") })
        let cross = said.filter { $0.contains("sign of the cross") }
        XCTAssertFalse(cross.isEmpty)
        for s in cross { XCTAssertTrue(!s.contains(", ,") && !s.contains(",.") && !s.hasSuffix(","), s) }
    }

    func testAPostureCueIsAnAside() throws {
        let verse = try XCTUnwrap(blocks.first { b in b.kind == .verse && b.runs.contains { $0.style == .posture } })
        let cue = try XCTUnwrap(verse.runs.first { $0.style == .posture }).text.trimmingCharacters(in: .whitespaces)
        XCTAssertTrue(spoken(verse).contains("(\(cue))"), spoken(verse))
    }

    func testChantScoresSpeakCleanWordsAndStanzaNumbers() throws {
        let core = try Office.core.get()
        // (Plain loops: the nested flatMaps took the type checker past its limit.)
        var scored: [BlockView] = []
        for (month, day) in [(3, 15), (4, 5), (12, 25)] {
            for hour in hourNames() {
                let view = try core.compose(hour: hour, year: 2026, month: Int32(month), day: Int32(day), form: "priest", martyrology: false, chant: true)
                for section in view.sections {
                    scored += section.blocks.filter { $0.kind == .score }
                }
            }
        }
        XCTAssertFalse(scored.isEmpty)
        for b in scored {
            let said = spoken(b)
            for mark in ["*", "†", "℣", "℟", "✠", "\u{E000}"] { XCTAssertFalse(said.contains(mark), "\(mark) in: \(said)") }
            XCTAssertFalse(said.trimmingCharacters(in: .whitespaces).isEmpty)
        }
        XCTAssertTrue(scored.contains { b in
            let num = b.marker.trimmingCharacters(in: CharacterSet(charactersIn: ". "))
            return !num.isEmpty && spoken(b).hasPrefix("Stanza \(num).")
        })
    }
}

/// The typesetter keeps the web's line boxes and seats the initial as the web does.
final class ProseTests: XCTestCase {
    private func spec(_ text: String, initial: Bool, adapt: Initial.Adapt = .prose) -> ProseSpec {
        let font = Scale.body.uiFont()
        var s = ProseSpec(text: NSAttributedString(string: text, attributes: [.font: font]), font: font, line: 32)
        if initial {
            let raised = NSAttributedString(string: "O", attributes: [.font: garamond(33)])
            s.initial = Initial(
                letter: "O", deep: garamond(69), raised: raised, left: 0, drop: 32, edge: 50, tuck: 0, rows: 2, adapt: adapt, color: .brown
            )
        }
        return s
    }

    func testEveryLineBoxIsTheStylesLineHeight() {
        let short = ProseLayout(spec: spec("Lord, have mercy.", initial: false), width: 320)
        XCTAssertEqual(short.height, 32)
        let long = ProseLayout(spec: spec(String(repeating: "Glory be to the Father, and to the Son, and to the Holy Ghost. ", count: 4), initial: false), width: 320)
        XCTAssertEqual(long.height.truncatingRemainder(dividingBy: 32), 0)
        XCTAssertGreaterThan(long.height, 32 * 4)
    }

    func testALongOpeningRunsBesideADeepInitial() {
        let text = String(repeating: "ord, open thou our lips, and our mouth shall shew forth thy praise. ", count: 3)
        let plain = ProseLayout(spec: spec(text, initial: false), width: 320)
        let opened = ProseLayout(spec: spec(text, initial: true), width: 320)
        // Two lines stand beside the capital, so the text takes at least as many lines, and no raised space above.
        XCTAssertGreaterThanOrEqual(opened.height, plain.height)
        XCTAssertEqual(opened.height.truncatingRemainder(dividingBy: 32), 0)
    }

    func testEveryLineBesideADeepInitialStartsAtItsEdge() {
        let words = String(repeating: "ord, open thou our lips, and our mouth shall shew forth thy praise. ", count: 3)
        // A verse's or prose's rest indent is the text's edge: beside the capital its wraps and the
        // line after a break start where the first line does, and below it at the edge.
        for text in [words, "ord, open thou our lips.\n" + words] {
            var s = spec(text, initial: true, adapt: .dropped)
            s.restIndent = 28.8
            s.restIsEdge = true
            let starts = ProseLayout(spec: s, width: 320).lineStarts
            XCTAssertGreaterThan(starts.count, 2)
            XCTAssertEqual(starts[0], 50, accuracy: 0.5)
            XCTAssertEqual(starts[1], 50, accuracy: 0.5)
            XCTAssertEqual(starts[2], 28.8, accuracy: 0.5)
        }
        // A hymn's rest indent hangs a wrap beneath its own line: its next line starts at the
        // capital's edge, and a wrap beside the capital hangs past it.
        var hymn = spec("ord of all, we pray.\n" + words, initial: true, adapt: .dropped)
        hymn.restIndent = 17.6
        let lines = ProseLayout(spec: hymn, width: 320).lineStarts
        XCTAssertEqual(lines[1], 50, accuracy: 0.5)
        var wrapped = spec(words, initial: true, adapt: .dropped)
        wrapped.restIndent = 17.6
        XCTAssertEqual(ProseLayout(spec: wrapped, width: 320).lineStarts[1], 50 + 17.6, accuracy: 0.5)
    }

    func testAShortOpeningRaisesItsInitial() {
        let opened = ProseLayout(spec: spec("men.", initial: true), width: 320)
        // The raised capital is a letter of its line, whose height it leaves as it was.
        XCTAssertEqual(opened.height, 32)
    }

    func testAShortPsalmOpeningElevatesItsInitial() {
        let opened = ProseLayout(spec: spec("men.", initial: true, adapt: .psalm), width: 320)
        // The full capital rises into a line pitch above its one line.
        XCTAssertEqual(opened.height, 64)
    }

    func testTheSmallCapsTakeTheRestOfTheFirstWord() throws {
        let core = try Office.core.get()
        let blocks = try core.compose(hour: "lauds", year: 2026, month: 3, day: 15, form: "private").sections.flatMap(\.blocks)
        let opening = try XCTUnwrap(blocks.first { $0.dropCap && $0.runs.first?.style == .plain })
        let text = runs(opening, Scale.body, color: .black, .nave, Metrics())
        let split = try XCTUnwrap(splitInitial(opening, text))
        XCTAssertEqual(split.letter.count, 1)
        XCTAssertTrue(split.letter.first?.isLetter ?? false)
        XCTAssertEqual(split.letter + split.rest.string, String(text.string.drop { $0.isWhitespace }))
    }

    func testEachHymnHasOneCentredColumn() throws {
        let core = try Office.core.get()
        let hour = try core.compose(hour: "vespers", year: 2026, month: 3, day: 15, form: "private")
        let columns = hymnColumns(hour.sections, .nave, Ornament.of(.nave, season: ""), Metrics())
        let stanzas = hour.sections.enumerated().flatMap { si, s in s.blocks.enumerated().filter { $0.element.kind == .stanza }.map { BlockAt(section: si, block: $0.offset) } }
        XCTAssertFalse(stanzas.isEmpty)
        for at in stanzas {
            let column = try XCTUnwrap(columns[at])
            XCTAssertGreaterThan(column, 150)
            XCTAssertLessThanOrEqual(column, 448)
        }
    }
}

/// The web's ornaments, drawn from their SVG paths.
/// The chrome's panels keep the heights their rows give them, whatever the screen offers.
@MainActor
final class ChromeLayoutTests: XCTestCase {
    private func height<V: View>(_ view: V, width: CGFloat = 390, offered: CGFloat) -> CGFloat {
        UIHostingController(rootView: view).sizeThatFits(in: CGSize(width: width, height: offered)).height
    }

    func testTheMenuKeepsItsOwnHeight() {
        let model = AppModel()
        model.path = []
        model.open(.hour(CivilDate(year: 2026, month: 3, day: 15), "prime"))
        for wide in [false, true] {
            let menu = MenuPanel(prefsOnly: wide).environmentObject(model)
            // A tall screen leaves the panel as a short one does: no row takes up the room below it.
            XCTAssertEqual(height(menu, offered: 2400), height(menu, offered: 700), accuracy: 0.5)
        }
    }

    func testMenuStacksNavigationLinksBeforeRemindersShrinks() {
        let model = AppModel()
        model.path = []
        model.open(.hour(CivilDate(year: 2026, month: 3, day: 15), "prime"))
        func navBandHeight(_ size: DynamicTypeSize) -> CGFloat {
            let m = Metrics(textSize: .standard, dynamicType: size)
            let full = MenuPanel(prefsOnly: false).environmentObject(model).environment(\.metrics, m)
            let prefs = MenuPanel(prefsOnly: true).environmentObject(model).environment(\.metrics, m)
            return height(full, width: 390, offered: 2400) - height(prefs, width: 390, offered: 2400)
        }
        // Standard Dynamic Type keeps Ordo, Reminders and About on one 44pt row (+ hairline & padding).
        XCTAssertLessThan(navBandHeight(.large), 80)
        // At 165% and 200% Dynamic Type, EqualRow refuses to shrink "REMINDERS" and stacks into three rows.
        XCTAssertGreaterThan(navBandHeight(.accessibility1), 120)
        XCTAssertGreaterThan(navBandHeight(.accessibility3), 120)
    }

    func testThePickersWeeksKeepADaysHeightAtAnySize() {
        // February 2026 fills four weeks and leaves two blank; August 2026 fills all six.
        for size in [DynamicTypeSize.large, .accessibility3] {
            let m = Metrics(textSize: .large, dynamicType: size)
            func picker(_ month: Int32) -> some View {
                DayPicker(shown: CivilDate(year: 2026, month: month, day: 1), today: CivilDate(year: 2026, month: 3, day: 15), centred: true) { _ in }
                    .environment(\.metrics, m)
            }
            XCTAssertEqual(height(picker(2), offered: 2400), height(picker(8), offered: 2400), accuracy: 0.5)
        }
    }
}

final class SVGTests: XCTestCase {
    func testArcsAndRelativeCommands() {
        // The morning engraving's sun: a half circle of radius 5 standing on y = 13.
        let sun = svg("M7 13a5 5 0 0 1 10 0").boundingRect
        XCTAssertEqual(sun.minX, 7, accuracy: 0.01)
        XCTAssertEqual(sun.maxX, 17, accuracy: 0.01)
        XCTAssertEqual(sun.minY, 8, accuracy: 0.05)
        XCTAssertEqual(sun.maxY, 13, accuracy: 0.01)
        // The evening star, relative from its first point, closed.
        let star = svg("m12 1 1.8 4.7L19 7.5l-5.2 1.8L12 14l-1.8-4.7L5 7.5l5.2-1.8Z").boundingRect
        XCTAssertEqual(star, CGRect(x: 5, y: 1, width: 14, height: 13))
        // The day's full circle, two arcs.
        let disc = svg("M8.5 8a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0").boundingRect
        XCTAssertEqual(disc.width, 7, accuracy: 0.05)
        XCTAssertEqual(disc.height, 7, accuracy: 0.05)
    }

    func testThePaintedMarksStandInTheirBoxes() {
        // The consecration cross's ring, its arcs' flags set off by commas: radius 19.3 about the box's centre.
        let ring = Mark.consecration.drawing.shapes[0].path.boundingRect
        XCTAssertEqual(ring.minX, 0.7, accuracy: 0.05)
        XCTAssertEqual(ring.maxX, 39.3, accuracy: 0.05)
        XCTAssertEqual(ring.minY, 0.7, accuracy: 0.05)
        XCTAssertEqual(ring.maxY, 39.3, accuracy: 0.05)
        // The moon: its outer disc's left, top and foot, cut on the right by the inner arc.
        let moon = Mark.moon.drawing.shapes[0].path.boundingRect
        XCTAssertEqual(moon.minX, 2.4, accuracy: 0.05)
        XCTAssertEqual(moon.minY, 2.4, accuracy: 0.05)
        XCTAssertEqual(moon.maxX, 20.18, accuracy: 0.05)
        XCTAssertEqual(moon.maxY, 21.6, accuracy: 0.05)
        for mark in [Mark.consecration, .cross, .sun, .moon] {
            let drawing = mark.drawing
            for shape in drawing.shapes {
                let bounds = shape.path.boundingRect
                XCTAssertFalse(bounds.isEmpty, "\(mark)")
                XCTAssertTrue(CGRect(x: 0, y: 0, width: drawing.box, height: drawing.box).contains(bounds), "\(mark)")
            }
        }
    }
}

/// The way back, and where the app opens again.
final class PlaceTests: XCTestCase {
    private let day = CivilDate(year: 2026, month: 3, day: 15)

    func testPagesRoundTripThroughSavedState() {
        let pages: [Page] = [
            .home(day), .hour(day, "vespers"), .ordo(year: 2026, month: 3, day: 15), .year(2027), .reminders, .about,
            .find(""), .find("st  benedict"), .feast("st-benedict"),
        ]
        for page in pages { XCTAssertEqual(Page.decode(page.encoded), page) }
        XCTAssertNil(Page.decode("hour 2026-03-15 matins"))
        XCTAssertNil(Page.decode("ordo 2026 13 1"))
    }

    func testAPageOfTheSameKindReplacesTheOneShown() {
        let model = AppModel()
        model.path = []
        model.open(.hour(day, "lauds"))
        let visit = model.path[0].id
        model.open(.hour(day, "prime"))
        // The same visit, so the stack changes it in place, moving on to the next hour.
        XCTAssertEqual(model.path[0].id, visit)
        XCTAssertEqual(model.motion(to: .hour(day, "prime")), .next)
        XCTAssertEqual(model.pages, [.hour(day, "prime")])
        model.open(.ordo(year: 2026, month: 3, day: 0))
        XCTAssertEqual(model.path.count, 2)
        model.open(.home(day.adding(days: 1)))
        XCTAssertEqual(model.path.count, 3)
        let saved = model.saved
        let again = AppModel()
        again.restore(saved)
        XCTAssertEqual(again.pages, model.pages)
        XCTAssertEqual(again.root, model.root)
        model.goHome()
        XCTAssertTrue(model.path.isEmpty)
    }

    /// A day chosen in the ordo's month brings the month's visit to that day, so a return to it,
    /// Back or the way back restored, opens at the day chosen; the same visit, nothing composed.
    func testTheOrdoOpensAgainAtTheDayChosen() {
        let model = AppModel()
        model.path = []
        model.open(.ordo(year: 2026, month: 11, day: 0))
        let visit = model.path[0].id
        let chosen = CivilDate(year: 2026, month: 11, day: 20)
        model.choseInOrdo(chosen)
        model.open(.home(chosen))
        XCTAssertEqual(model.path[0].id, visit)
        XCTAssertEqual(model.pages, [.ordo(year: 2026, month: 11, day: 20), .home(chosen)])
        let again = AppModel()
        again.restore(model.saved)
        XCTAssertEqual(again.pages.first, .ordo(year: 2026, month: 11, day: 20))
        // Only the month shown takes it.
        model.choseInOrdo(CivilDate(year: 2026, month: 12, day: 1))
        XCTAssertEqual(model.pages.first, .ordo(year: 2026, month: 11, day: 20))
    }

    /// The ribbon's rule is the core's: within its limit, and not once prayed.
    func testAnInterruptedHourOpensAtItsPlaceOnlyWithinTheLimit() {
        XCTAssertTrue(reopensAtPlace(prayed: false, secondsAway: 600))
        XCTAssertFalse(reopensAtPlace(prayed: true, secondsAway: 600))
        XCTAssertFalse(reopensAtPlace(prayed: false, secondsAway: 3 * 3600))
        XCTAssertFalse(reopensAtPlace(prayed: false, secondsAway: -60))
    }

    func testTheStrokeAppearsOnlyAfterTheKeptRowSettlesAndLeavesOnce() throws {
        let row = "Psalm#0|verse|12|That our sons may grow up#0"
        let place = HourPlace(page: "2026-11-13 vespers", row: row, anchor: 0.1, at: 1000)
        var stroke = PlaceStroke.absent
        // A fresh visit or Back has no restore in progress.
        XCTAssertFalse(stroke.placing)
        stroke.settled(at: row)
        XCTAssertEqual(stroke, .absent)
        XCTAssertNil(place.restoredRow(in: []))

        let target = try XCTUnwrap(place.restoredRow(in: [row]))
        stroke = .restoring(target)
        XCTAssertTrue(stroke.placing)
        stroke.readerScrolled()
        stroke.settled(at: "another row")
        XCTAssertEqual(stroke, .restoring(target))
        stroke.settled(at: target)
        XCTAssertFalse(stroke.placing)
        XCTAssertEqual(stroke, .visible(row))
        stroke.readerScrolled()
        XCTAssertEqual(stroke, .absent)
        stroke.settled(at: target)
        XCTAssertEqual(stroke, .absent)
    }

    func testAChangedPrayerMarksItsReplacementUnlessTheHourHasGoneAway() throws {
        let place = HourPlace(page: "2026-11-13 vespers", row: "Collect#0|prayer||Old words#0", anchor: 0, at: 1000)
        let replacement = "Collect#0|prayer||New words#0"
        let target = try XCTUnwrap(place.restoredRow(in: [replacement]))
        var stroke = PlaceStroke.restoring(target)
        stroke.settled(at: target)
        XCTAssertEqual(stroke, .visible(replacement))
        stroke = .restoring(target)
        stroke = .absent
        stroke.settled(at: target)
        XCTAssertEqual(stroke, .absent)
    }

    func testTheStrokeFitsBetweenTheFrameAndThePrayerAtEveryTextSize() {
        for size in TextSize.allCases {
            let m = Metrics(textSize: size, dynamicType: .accessibility3)
            for width: CGFloat in [320, 360, 390, 1024] {
                for inset in [0, m.px(12)] {
                    let x = PlaceStroke.leading(width: width, inset: inset, metrics: m)
                    let column = min(width - 2 * (inset + m.px(16)), m.px(608))
                    XCTAssertGreaterThan(x, inset == 0 ? 0 : m.px(8))
                    XCTAssertLessThan(x + m.px(8), (width - column) / 2)
                }
            }
        }
    }

    func testThePointsFollowTheDoubleAlleluiaInTheDismissal() throws {
        let core = try Office.core.get()
        func points(_ hour: String, _ month: Int32, _ day: Int32) throws -> Bool {
            try core.compose(hour: hour, year: 2026, month: month, day: day, form: "private").endsWithAlleluia
        }
        XCTAssertFalse(try points("vespers", 1, 17))
        XCTAssertTrue(try points("vespers", 2, 7))
        XCTAssertFalse(try points("vespers", 2, 8))
        XCTAssertTrue(try points("lauds", 4, 12))
        XCTAssertFalse(try points("sext", 4, 12))
        XCTAssertTrue(try points("vespers", 4, 12))
        XCTAssertTrue(try points("lauds", 4, 18))
        XCTAssertFalse(try points("vespers", 4, 18))
    }

    /// The screen stays on as the web's wake lock keeps it (app.js and Android's WakeTest): ten
    /// minutes after the page last moved anywhere; three minutes after the closing cross came
    /// wholly onto the screen, or after the page last moved if later, while it stays there, and
    /// not while it only peeps in. Any move of the page, VoiceOver's scroll too, restarts it.
    func testTheScreenSleepsThreeMinutesAfterTheEndCameWhollyIntoView() {
        let reading = Reading()
        reading.rows = 3
        reading.viewport = CGSize(width: 390, height: 800)
        reading.endMark = (top: 20, size: 40)
        let start = reading.moved
        XCTAssertTrue(reading.keepsAwake(at: start + 300))
        XCTAssertFalse(reading.keepsAwake(at: start + 601))
        // The cross only partly on the screen starts nothing: still the ten minutes.
        reading.place(Reading.ending, at: 3, CGRect(x: 0, y: 750, width: 390, height: 200))
        XCTAssertFalse(reading.endMarkShown)
        reading.contentTop = -100
        let moved = reading.moved
        XCTAssertGreaterThanOrEqual(moved, start)
        XCTAssertTrue(reading.keepsAwake(at: moved + 300))
        XCTAssertFalse(reading.keepsAwake(at: moved + 601))
        // Wholly shown, three minutes from when it came.
        reading.place(Reading.ending, at: 3, CGRect(x: 0, y: 450, width: 390, height: 200))
        XCTAssertTrue(reading.endMarkShown)
        let seen = max(reading.moved, reading.endSeen!)
        XCTAssertTrue(reading.keepsAwake(at: seen + 170))
        XCTAssertFalse(reading.keepsAwake(at: seen + 181))
        // A later move (a return to the page, a scroll by any hand) counts from itself.
        reading.moved = seen + 1000
        XCTAssertTrue(reading.keepsAwake(at: seen + 1170))
        XCTAssertFalse(reading.keepsAwake(at: seen + 1181))
        reading.moved = .distantPast
        reading.contentTop = -101
        XCTAssertGreaterThan(reading.moved, Date.distantPast)
        // Scrolled back up from the end: the ten minutes again.
        reading.place(Reading.ending, at: 3, CGRect(x: 0, y: 900, width: 390, height: 200))
        XCTAssertFalse(reading.endMarkShown)
        XCTAssertNil(reading.endSeen)
        XCTAssertTrue(reading.keepsAwake(at: reading.moved + 300))
        // Moving contentTop fires onMove only when the offset changes, waking VoiceOver scrolls immediately.
        var moves = 0
        reading.onMove = { moves += 1 }
        reading.contentTop = -101
        XCTAssertEqual(moves, 0)
        reading.contentTop = -102
        XCTAssertEqual(moves, 1)
    }

    @MainActor
    func testWakeHoldReferenceCountsOverlappingHours() {
        var applied: [Bool] = []
        let hold = WakeHold { applied.append($0) }
        // Failure and preparing screens never register a holder, so the screen stays allowed to sleep.
        XCTAssertFalse(hold.isAwake)
        XCTAssertEqual(applied, [])

        let first = UUID()
        let second = UUID()
        hold.setAwake(first, true)
        XCTAssertTrue(hold.isAwake)
        XCTAssertEqual(applied, [true])
        // Repeated activity on an already-awake hour does not toggle again.
        hold.setAwake(first, true)
        XCTAssertEqual(applied, [true])

        // An overlapping transition to a second hour keeps the screen awake when the first disappears.
        hold.setAwake(second, true)
        XCTAssertTrue(hold.isAwake)
        XCTAssertEqual(applied, [true])
        hold.setAwake(first, false)
        XCTAssertTrue(hold.isAwake)
        XCTAssertEqual(applied, [true])

        // Timeout releases the hold; a contentTop move fires onMove and restores wake immediately.
        hold.setAwake(second, false)
        XCTAssertFalse(hold.isAwake)
        XCTAssertEqual(applied, [true, false])
        let reading = Reading()
        reading.onMove = { MainActor.assumeIsolated { hold.setAwake(second, true) } }
        reading.contentTop = -24
        XCTAssertTrue(hold.isAwake)
        XCTAssertEqual(applied, [true, false, true])

        // Disappearing clears the final hold; releasing an unknown ID is a no-op.
        hold.setAwake(second, false)
        XCTAssertFalse(hold.isAwake)
        XCTAssertEqual(applied, [true, false, true, false])
        hold.setAwake(UUID(), false)
        XCTAssertEqual(applied, [true, false, true, false])
    }

    func testHomeScrollTracksSettleAndMidOpenCancelWithoutClobberingUserDrag() {
        let scroll = HomeScroll()
        // Opening from top follows UIScrollView even after animation completion or Reduce Motion.
        scroll.y = 0
        scroll.beginOpen()
        scroll.y = 85
        // Mid-open cancel still returns to homeTop.
        XCTAssertTrue(scroll.raised)
        scroll.y = 210
        XCTAssertTrue(scroll.raised)
        // A manual user drag stops tracking so folding leaves the page where the reader moved it.
        scroll.readerDragged()
        scroll.y = 140
        XCTAssertFalse(scroll.raised)
        scroll.endOpen()
        XCTAssertFalse(scroll.raised)
        // Opening from a scrolled position never pulls back to the top.
        scroll.y = 90
        scroll.beginOpen()
        scroll.y = 240
        XCTAssertFalse(scroll.raised)
    }

    func testHeaderFootClearsOnOverlayCloseAndNavigation() {
        let model = AppModel()
        model.path = []
        model.hang(from: 56)
        XCTAssertEqual(model.headerFoot, 56)
        model.closeOverlay()
        XCTAssertNil(model.headerFoot)

        model.hang(from: 56)
        model.open(.hour(day, "lauds"))
        XCTAssertNil(model.headerFoot)

        let entry = model.path[0].id
        model.hang(from: 56)
        model.back(from: entry)
        XCTAssertNil(model.headerFoot)

        model.open(.hour(day, "vespers"))
        model.hang(from: 56)
        model.goHome()
        XCTAssertNil(model.headerFoot)

        model.toggle(.menu)
        model.hang(from: 56)
        model.toggle(.menu)
        XCTAssertNil(model.headerFoot)
    }

    /// The cross under the last Amen takes its gold by the core's rule: once the hour is marked
    /// and the cross stands wholly on the screen, not as its top first peeps in; once; gilt from
    /// the first paint when prayed before; never on a bare hour.
    func testTheEndCrossGildsOnceMarkedAndWhollyShown() {
        XCTAssertTrue(Reading.whollyShown(from: 760, size: 40, foot: 800))
        XCTAssertFalse(Reading.whollyShown(from: 792, size: 40, foot: 800))
        XCTAssertFalse(Reading.whollyShown(from: -1, size: 40, foot: 800))
        let open = endLeafOpens(bare: false, prayed: false)
        XCTAssertEqual(open, .paint)
        XCTAssertEqual(endLeafNext(leaf: open, bare: false, prayed: true, whollyShown: false), .paint)
        XCTAssertEqual(endLeafNext(leaf: open, bare: false, prayed: true, whollyShown: true), .gilding)
        XCTAssertEqual(endLeafNext(leaf: .gilding, bare: false, prayed: true, whollyShown: false), .gilding)
        XCTAssertEqual(endLeafOpens(bare: false, prayed: true), .gilt)
        XCTAssertEqual(endLeafOpens(bare: true, prayed: true), .paint)
    }

    func testTheKeptRowTakesPrecedenceOverTheSameWordsAndTheOldIndex() {
        let row = "Blessing#0|response|R.|Amen.#1"
        let place = HourPlace(page: "2026-03-15 prime", row: row, anchor: 0.2, at: 1000, index: 0)
        let ids = ["Blessing#0|response|R.|Amen.#0", "Blessing#0|prayer||Amen.#0", row]
        XCTAssertEqual(place.restoredRow(in: ids), row)
    }

    func testTheNewPrayerFormStandsInAtTheSameOccurrenceWithinTheSection() {
        let place = HourPlace(page: "2026-03-15 prime", row: "Collect#1|response|R.|And  with\nthy spirit.#1", anchor: 0.2, at: 1000)
        let first = "Collect#1|prayer||And with thy spirit.#0"
        let second = "Collect#1|prayer||And with thy spirit.#1"
        let ids = ["Collect#0|prayer||And with thy spirit.#0", "Collect#1|heading||Collect#0", first, second]
        XCTAssertEqual(place.restoredRow(in: ids), second)
        XCTAssertEqual(place.restoredRow(in: Array(ids.dropLast())), first)
    }

    func testAPostureCueKeepsTheGloriaPatriOfTheSamePsalmAtSext() throws {
        let core = try Office.core.get()
        func psalmody(_ form: String) throws -> (ids: [String], gloria: Int) {
            let view = try core.compose(hour: "sext", year: 2026, month: 1, day: 13, form: form)
            let section = try XCTUnwrap(view.sections.first { $0.blocks.contains { $0.kind == .verse } })
            let blocks = section.blocks
            let gloria = try XCTUnwrap(blocks.indices.filter { blocks[$0].kind == .gloriaPatri }.dropFirst().first)
            var counts: [String: Int] = [:]
            return (blocks.map { hourBlockID($0, section: "\(section.label)#0", counts: &counts) }, gloria)
        }
        let before = try psalmody("private")
        let after = try psalmody("priest")
        let row = before.ids[before.gloria]
        let replacement = after.ids[after.gloria]
        XCTAssertFalse(row.contains("Bow."))
        XCTAssertTrue(replacement.contains("Bow."))
        let place = HourPlace(page: "2026-01-13 sext", row: row, anchor: 0.2, at: 1000, index: before.gloria)
        XCTAssertEqual(place.restoredRow(in: after.ids), replacement)
    }

    func testAnOlderPlaceWithoutAnIndexUsesTheFirstLineOrClosedHeading() {
        let place = HourPlace(page: "2026-03-15 prime", row: "Before#0|prayer||Old words#0", anchor: 0.2, at: 1000)
        let heading = "toggle Before#0"
        let first = "Before#0|rubric||New words#0"
        let other = "After#0|prayer||Old words#0"
        XCTAssertEqual(place.restoredRow(in: [other, heading, first]), first)
        XCTAssertEqual(place.restoredRow(in: [other, heading]), heading)
        XCTAssertNil(place.restoredRow(in: [other]))
        XCTAssertNil(place.restoredRow(in: []))
    }

    func testAnOmittedSectionUsesTheNearestRemainingPosition() {
        let place = HourPlace(page: "2026-03-15 prime", row: "#3|rubric||Martyrology#0", anchor: 0, at: 1000, index: 4)
        let next = "toggle After#0"
        XCTAssertEqual(HourPlace.decode(place.encoded)?.restoredRow(in: ["toggle Before#0", next]), next)
        XCTAssertNil(place.restoredRow(in: []))
    }

    /// The kept place carries the prayed watch's reading, so an hour reopened mid-psalm can still
    /// earn its mark; a place kept before the reading was carried begins the reading again.
    func testTheKeptPlaceCarriesTheReading() {
        let place = HourPlace(page: "2026-11-13 vespers", row: "b-3-1", anchor: 0.2, at: 1_000, spans: [0, 384, 512, 640])
        let again = HourPlace.decode(place.encoded)
        XCTAssertEqual(again?.page, "2026-11-13 vespers")
        XCTAssertEqual(again?.reading.spans, [0, 384, 512, 640])
        XCTAssertEqual(again?.reading.read, 512)
        let older = HourPlace.decode(#"{"page":"2026-11-13 vespers","row":"b-3-1","anchor":0.2,"at":1000}"#)
        XCTAssertEqual(older?.row, "b-3-1")
        XCTAssertEqual(older?.reading.read, 0)
    }

    /// The search takes its words in place: the same visit, with no move between pages.
    func testTheSearchTakesItsWordsInPlace() {
        let model = AppModel()
        model.path = []
        model.open(.ordo(year: 2026, month: 3, day: 0))
        model.open(.find(""))
        let visit = model.path[1].id
        model.search("benedict")
        XCTAssertEqual(model.path[1].id, visit)
        XCTAssertEqual(model.pages, [.ordo(year: 2026, month: 3, day: 0), .find("benedict")])
        model.open(.feast("st-benedict"))
        XCTAssertEqual(model.path.count, 3)
        model.search("raphael")
        XCTAssertEqual(model.page, .feast("st-benedict"), "only the search page takes words")
        // A feast page's way to the search goes back to the words the reader found it by.
        model.findAgain()
        XCTAssertEqual(model.pages, [.ordo(year: 2026, month: 3, day: 0), .find("benedict")])
        model.open(.feast("st-benedict"))
        model.path.remove(at: 1)
        model.findAgain()
        XCTAssertEqual(model.pages, [.ordo(year: 2026, month: 3, day: 0), .feast("st-benedict"), .find("")])
    }

    /// A feast page's way back names the page it was opened from and goes back to it, as the web's.
    func testAFeastPageNamesItsWayBack() {
        let model = AppModel()
        model.path = []
        model.open(.feast("st-raphael-of-brooklyn"))
        let fromHome = model.path[0].id
        let today = feastWordsShared.backToday
        XCTAssertEqual(model.feastBack(fromHome), model.root == model.today ? today : feastBackToDay(date: model.root, today: model.today))
        model.back(from: fromHome)
        XCTAssertTrue(model.path.isEmpty, "back to home, not a new home over the feast")

        model.open(.ordo(year: 2026, month: 2, day: 27))
        model.open(.feast("st-raphael-of-brooklyn"))
        XCTAssertEqual(model.feastBack(model.path[1].id), "Ordo, February 2026")
        model.open(.home(CivilDate(year: 2027, month: 2, day: 27)))
        model.open(.feast("st-raphael-of-brooklyn"))
        // "February 27", with its year when that is not this year's.
        XCTAssertEqual(model.feastBack(model.path[3].id), feastBackToDay(date: CivilDate(year: 2027, month: 2, day: 27), today: model.today))
        XCTAssertTrue(model.feastBack(model.path[3].id)?.hasPrefix("February 27") ?? false)
        model.back(from: model.path[1].id)
        XCTAssertEqual(model.path.count, 4, "only the page in front goes back")
        model.back(from: model.path[3].id)
        XCTAssertEqual(model.page, .home(CivilDate(year: 2027, month: 2, day: 27)))

        model.open(.find("raphael"))
        model.open(.feast("st-raphael-of-brooklyn"))
        XCTAssertNil(model.feastBack(model.path[4].id), "from the search the way back is the search")

        // From an hour, the hour, with its day when it is not today's.
        model.open(.hour(CivilDate(year: 2027, month: 2, day: 27), "lauds"))
        model.open(.feast("st-raphael-of-brooklyn"))
        XCTAssertEqual(model.feastBack(model.path[6].id), feastBackToHour(hour: "lauds", date: CivilDate(year: 2027, month: 2, day: 27), today: model.today))
        XCTAssertTrue(model.feastBack(model.path[6].id)?.hasPrefix("Lauds, February 27") ?? false)
    }

    func testCivilDatesStepAcrossMonths() {
        XCTAssertEqual(CivilDate(year: 2026, month: 2, day: 28).adding(days: 1), CivilDate(year: 2026, month: 3, day: 1))
        XCTAssertEqual(CivilDate(year: 2026, month: 3, day: 15).weekday, 1)
        XCTAssertEqual(CivilDate.parse("2026-03-15"), day)
    }
}

/// The reminders iOS is asked to keep.
final class ReminderTests: XCTestCase {
    private func settings(_ chosen: [String: (Int, Int)], days: Set<Int> = Set(1...7), lead: Int = 10) -> ReminderSettings {
        let hours = reminderDefaults().map { d -> HourReminder in
            let t = chosen[d.hour]
            return HourReminder(hour: d.hour, name: d.name, chosen: t != nil, hourOfDay: t?.0 ?? Int(d.hourOfDay), minute: t?.1 ?? Int(d.minute))
        }
        return ReminderSettings(on: true, hours: hours, days: days, lead: lead)
    }

    private let calendar: Calendar = {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = TimeZone(identifier: "America/New_York")!
        return c
    }()

    func testEachReminderRingsItsLeadBeforeTheOffice() throws {
        let now = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 3, day: 15, hour: 6, minute: 0)))
        let plan = try ReminderScheduler.plan(settings(["lauds": (7, 0), "vespers": (17, 30)]), now: now, core: Office.core.get(), calendar: calendar)
        let first = try XCTUnwrap(plan.first)
        XCTAssertEqual(first.hour, "lauds")
        XCTAssertEqual(first.at.hour, 6)
        XCTAssertEqual(first.at.minute, 50)
        XCTAssertEqual(first.title, "Lauds")
        XCTAssertFalse(first.feast.isEmpty)
        XCTAssertEqual(plan[1].hour, "vespers")
        XCTAssertEqual(plan[1].at.hour, 17)
        XCTAssertEqual(plan[1].at.minute, 20)
        XCTAssertEqual(Set(plan.map(\.id)).count, plan.count)
        let content = ReminderScheduler.content(first)
        XCTAssertEqual(content.categoryIdentifier, ReminderScheduler.category)
        XCTAssertEqual(content.userInfo["hour"] as? String, "lauds")
        XCTAssertEqual(content.userInfo["date"] as? String, "2026-03-15")
        // "Lauds · 7:00 AM" (or 07:00): the office's own time, not the lead's.
        XCTAssertEqual(content.title, ReminderScheduler.title("Lauds", office: first.office))
        XCTAssertTrue(content.title.hasPrefix("Lauds · "))
        XCTAssertEqual(calendar.component(.hour, from: first.office), 7)
        XCTAssertNotNil(content.userInfo["office"] as? Double)
        XCTAssertNotNil(Bundle.main.url(forResource: "bell", withExtension: "caf"))
    }

    /// The page's "Next:" line is read again as its reminder comes, or at midnight when none comes first (#808).
    func testTheNextLineIsReadAgainAsItsReminderComesOrTheDayTurns() throws {
        let now = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 3, day: 15, hour: 17, minute: 0)))
        let compline = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 3, day: 15, hour: 20, minute: 50)))
        let midnight = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 3, day: 16, hour: 0, minute: 0)))
        let lauds = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 3, day: 16, hour: 5, minute: 50)))
        XCTAssertEqual(ReminderScheduler.nextLineStale(now: now, next: compline, calendar: calendar), compline)
        XCTAssertEqual(ReminderScheduler.nextLineStale(now: now, next: lauds, calendar: calendar), midnight)
        XCTAssertEqual(ReminderScheduler.nextLineStale(now: now, next: nil, calendar: calendar), midnight)
        // The first plan once a reminder comes names the one after it: the line moves on.
        let s = settings(["vespers": (17, 30), "compline": (21, 0)])
        let first = try XCTUnwrap(ReminderScheduler.plan(s, now: now, core: Office.core.get(), calendar: calendar).first)
        let after = try XCTUnwrap(ReminderScheduler.plan(s, now: first.fireDate, core: Office.core.get(), calendar: calendar).first)
        XCTAssertGreaterThan(after.fireDate, first.fireDate)
    }

    /// The bells are silent from Vespers of Maundy Thursday through None of Holy Saturday (#950).
    func testTheTriduumsRemindersComeWithoutTheBell() throws {
        let now = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 4, day: 9, hour: 0, minute: 0)))
        let plan = try ReminderScheduler.plan(settings(["lauds": (7, 0), "vespers": (18, 0)]), now: now, core: Office.core.get(), calendar: calendar)
        let silent = plan.prefix(6).map { "\($0.date.iso) \($0.hour) \($0.silent)" }
        XCTAssertEqual(silent, [
            "2026-04-09 lauds false", "2026-04-09 vespers true",
            "2026-04-10 lauds true", "2026-04-10 vespers true",
            "2026-04-11 lauds true", "2026-04-11 vespers false",
        ])
        XCTAssertNil(ReminderScheduler.content(plan[1]).sound)
        XCTAssertNotNil(ReminderScheduler.content(plan[0]).sound)
    }

    func testTheScheduleStopsAtIOSsLimit() throws {
        let now = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 3, day: 15, hour: 0, minute: 0)))
        let all = Dictionary(uniqueKeysWithValues: hourNames().enumerated().map { ($0.element, (6 + 2 * $0.offset, 0)) })
        let plan = try ReminderScheduler.plan(settings(all), now: now, core: Office.core.get(), calendar: calendar)
        XCTAssertEqual(plan.count, ReminderScheduler.capacity)
        XCTAssertEqual(plan.map(\.fireDate), plan.map(\.fireDate).sorted())
    }

    func testOnlyTheChosenDaysAndNothingWhenOff() throws {
        let now = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 3, day: 15, hour: 0, minute: 0)))
        let sundays = try ReminderScheduler.plan(settings(["vespers": (18, 0)], days: [1]), now: now, core: Office.core.get(), calendar: calendar)
        XCTAssertEqual(sundays.count, 4)
        XCTAssertTrue(sundays.allSatisfy { $0.date.weekday == 1 })
        var off = settings(["vespers": (18, 0)])
        off.on = false
        XCTAssertTrue(try ReminderScheduler.plan(off, now: now, core: Office.core.get(), calendar: calendar).isEmpty)
    }

    private let philadelphia = StoredPlace(latitude: 39.9526, longitude: -75.1652, readAt: Date(timeIntervalSince1970: 1_781_971_200))

    private func bySun(_ place: StoredPlace) -> ReminderSettings {
        var s = settings(["lauds": (6, 45), "vespers": (18, 0), "compline": (21, 0)])
        s.followSun = true
        s.place = place
        return s
    }

    func testTheSunTimesTheHoursAtThePlaceKept() throws {
        // Philadelphia at midsummer: Lauds at sunrise (5:32), Vespers at sunset (8:33), Compline
        // an hour after it rather than at nine; each ten minutes early.
        let now = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 6, day: 21, hour: 3, minute: 0)))
        let plan = try ReminderScheduler.plan(bySun(philadelphia), now: now, core: Office.core.get(), calendar: calendar)
        let first = plan.prefix(3).map { "\($0.hour) \($0.at.hour ?? -1):\($0.at.minute ?? -1)" }
        XCTAssertEqual(first, ["lauds 5:22", "vespers 20:23", "compline 21:23"])
    }

    /// About gives the same day's sun as the reminders: Philadelphia at midsummer.
    func testAboutGivesTheSunsTimesAtThePlaceKept() throws {
        let day = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 6, day: 21, hour: 12)))
        let core = try Office.core.get()
        XCTAssertNil(settings(["lauds": (6, 45)]).sunTimes(on: day, core: core, calendar: calendar))
        let sun = bySun(philadelphia).sunTimes(on: day, core: core, calendar: calendar)
        let hours = aboutSunPeriods(about().periods, sun: sun).flatMap(\.hours)
        let time = { (slug: String) in hours.first { $0.hour == slug }?.time ?? "" }
        XCTAssertTrue(time("lauds").hasPrefix("sunrise · 5:32"), time("lauds"))
        XCTAssertTrue(time("vespers").hasPrefix("sunset · ") && time("vespers").contains(":33"), time("vespers"))
        XCTAssertTrue(time("prime").hasPrefix("first hour · "), time("prime"))
        // Compline keeps its own time. Night (Matins) now follows it in About.
        XCTAssertEqual(time("compline"), about().periods.flatMap(\.hours).first(where: { $0.hour == "compline" })?.time)
    }

    func testEachDayTakesItsOwnOffsetAcrossAClockChange() throws {
        // Summer time ends on 1 November 2026.
        let from = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 10, day: 30, hour: 3)))
        let place = try XCTUnwrap(bySun(philadelphia).sunPlace(from: from, days: 4, calendar: calendar))
        XCTAssertEqual(place.utcOffsets, [-240, -240, -300, -300])
        XCTAssertNil(settings(["lauds": (6, 45)]).sunPlace(from: from, days: 4, calendar: calendar))
    }

    func testPastTheLimitTheChosenTimesStand() throws {
        let fairbanks = StoredPlace(latitude: 64.84, longitude: -147.72, readAt: Date())
        XCTAssertFalse(fairbanks.sunAvailable)
        XCTAssertFalse(bySun(fairbanks).sunActive)
        let now = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 6, day: 21, hour: 3, minute: 0)))
        let first = try XCTUnwrap(ReminderScheduler.plan(bySun(fairbanks), now: now, core: Office.core.get(), calendar: calendar).first)
        XCTAssertEqual(first.at.hour, 6)
        XCTAssertEqual(first.at.minute, 35)
        XCTAssertFalse(sunUnavailableNote().isEmpty)
    }

    func testTodaysSunTimesForThePage() throws {
        let day = try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 6, day: 21, hour: 9)))
        let times = try XCTUnwrap(bySun(philadelphia).sunTimes(on: day, core: Office.core.get(), calendar: calendar))
        XCTAssertEqual(times["lauds"]?.hour, 5)
        XCTAssertEqual(times["lauds"]?.minute, 32)
        XCTAssertEqual(times["sext"]?.hour, 13)
        XCTAssertEqual(times["sext"]?.minute, 3)
        XCTAssertEqual(times["compline"]?.hour, 21)
        XCTAssertEqual(times["compline"]?.minute, 33)
    }

    func testTheSettingAndPlaceAreKept() {
        let saved = ReminderStore.load()
        defer { ReminderStore.save(saved) }
        ReminderStore.save(bySun(philadelphia))
        XCTAssertEqual(ReminderStore.load().place, philadelphia)
        XCTAssertTrue(ReminderStore.load().followSun)
        var off = bySun(philadelphia)
        off.followSun = false
        off.place = nil
        ReminderStore.save(off)
        XCTAssertNil(ReminderStore.load().place)
        XCTAssertFalse(ReminderStore.load().followSun)
    }
}

/// The daily usage beacon: what counts, once a day, under an identifier that lasts the day.
final class UsageTests: XCTestCase {
    private let suite = "usage-tests"
    private var posted: [(id: String, body: String)] = []
    private var endpoints: [String] = []
    private var online = true
    private var advertised: String?
    // 15 March 2026, mid-morning in New York.
    private var now = Date(timeIntervalSince1970: 1_773_586_800)
    private let today = CivilDate(year: 2026, month: 3, day: 15)

    override func setUp() {
        UserDefaults().removePersistentDomain(forName: suite)
        posted = []
        endpoints = []
        online = true
        advertised = nil
    }

    private func usage() -> Usage {
        Usage(enabled: true, defaults: UserDefaults(suiteName: suite)!, now: { [unowned self] in self.now }) { [unowned self] endpoint, id, body, done in
            if self.online {
                self.posted.append((id, body))
                self.endpoints.append(endpoint)
            }
            done(self.online, self.online ? self.advertised : nil)
        }
    }

    func testEachPageCountsOnceADay() {
        let usage = usage()
        usage.record(.home(date: today), dark: false, form: "private")
        usage.record(.home(date: today), dark: false, form: "private")
        usage.record(.hour(date: today, hour: "vespers"), dark: true, form: "priest")
        usage.record(.remindersOn, dark: true, form: "priest")
        XCTAssertEqual(posted.map { $0.body }, [
            "site appearance:nave screen:mobile visit:first client:ios week:first month:first version:2 tenure:week",
            "vespers appearance:apse screen:mobile prayer-form:priest visit:first client:ios week:first month:first version:2 tenure:week",
            "reminders appearance:apse screen:mobile visit:first client:ios week:first month:first version:2 tenure:week",
        ])
        XCTAssertEqual(Set(posted.map { $0.id }).count, 1)
        XCTAssertNotNil(posted[0].id.range(of: "^[0-9a-f]{32}$", options: .regularExpression))
    }

    func testAnHourWithAScoreSaysWhetherItsNotationWasShown() {
        let usage = usage()
        usage.record(.hour(date: today, hour: "compline"), dark: false, form: "private", chant: false)
        usage.record(.hour(date: today, hour: "compline"), dark: false, form: "private", chant: true)
        usage.record(.home(date: today), dark: false, form: "private", chant: true)
        XCTAssertEqual(posted.map { $0.body }, [
            "compline appearance:nave screen:mobile prayer-form:private chant:off visit:first client:ios week:first month:first version:2 tenure:week",
            "compline appearance:nave screen:mobile prayer-form:private chant:on visit:first client:ios week:first month:first version:2 tenure:week",
            "site appearance:nave screen:mobile visit:first client:ios week:first month:first version:2 tenure:week",
        ])
    }

    func testTheArchiveIsNotCounted() {
        let usage = usage()
        usage.record(.hour(date: CivilDate(year: 2019, month: 3, day: 4), hour: "lauds"), dark: false, form: "private")
        usage.record(.ordo(year: 2031), dark: false, form: "private")
        usage.record(Page.year(2026).usageEvent!, dark: false, form: "private")
        XCTAssertNil(Page.about.usageEvent)
        // The search and the feast pages are not counted, as on the web.
        XCTAssertNil(Page.find("benedict").usageEvent)
        XCTAssertNil(Page.feast("st-benedict").usageEvent)
        XCTAssertEqual(posted.map { $0.body }, ["ordo appearance:nave screen:mobile visit:first client:ios week:first month:first version:2 tenure:week"])
    }

    func testTheIdentifierLastsOneReportingDay() {
        usage().record(.home(date: today), dark: false, form: "private")
        // Half past midnight in New York: a new identifier, and home counts again.
        now = Date(timeIntervalSince1970: 1_773_635_400)
        XCTAssertEqual(Usage.reportingDay(now), "2026-03-16")
        let later = usage()
        later.record(.home(date: today), dark: false, form: "private")
        later.record(.hour(date: today, hour: "compline"), dark: false, form: "private")
        XCTAssertEqual(posted.count, 3)
        XCTAssertNotEqual(posted[0].id, posted[1].id)
        XCTAssertEqual(posted[1].id, posted[2].id)
    }

    func testAFailedBeaconIsTriedAgainOnTheNextVisit() {
        let usage = usage()
        online = false
        usage.record(.home(date: today), dark: false, form: "private")
        online = true
        usage.record(.home(date: today), dark: false, form: "private")
        XCTAssertEqual(posted.count, 1)
    }

    func testAnInstallationIsNewOnItsFirstDayOnly() {
        usage().record(.home(date: today), dark: false, form: "private")
        now = now.addingTimeInterval(86_400)
        usage().record(.home(date: CivilDate(year: 2026, month: 3, day: 16)), dark: false, form: "private")
        XCTAssertEqual(posted.map { $0.body.contains("visit:first") }, [true, false])
        XCTAssertTrue(posted[1].body.contains("visit:returning"))
    }

    // Sunday 15 March 2026 closes a week; Monday opens the next in the same month.
    func testAWeekAndAMonthOpenOnTheirFirstCountedDay() {
        let start = now
        for (days, date) in [(0, today), (1, CivilDate(year: 2026, month: 3, day: 16)), (3, CivilDate(year: 2026, month: 3, day: 18)), (17, CivilDate(year: 2026, month: 4, day: 1))] {
            now = start.addingTimeInterval(Double(days) * 86_400)
            let usage = usage()
            usage.record(.home(date: date), dark: false, form: "private")
            usage.record(.hour(date: date, hour: "lauds"), dark: false, form: "private")
        }
        let periods = ["week:first month:first", "week:first month:again", "week:again month:again", "week:first month:first"]
        XCTAssertEqual(posted.map { periodWords($0.body) }, periods.flatMap { [$0, $0] })
    }

    // A beacon that never arrived leaves the week unopened: the next day's is still its first.
    func testAWeekOpensOnlyWhenABeaconIsCounted() {
        let start = now
        online = false
        usage().record(.home(date: today), dark: false, form: "private")
        online = true
        for days in [2, 3] {
            now = start.addingTimeInterval(Double(days) * 86_400)
            usage().record(.home(date: CivilDate(year: 2026, month: 3, day: Int32(15 + days))), dark: false, form: "private")
        }
        XCTAssertEqual(posted.map { periodWords($0.body) }, ["week:first month:first", "week:again month:again"])
    }

    private func periodWords(_ body: String) -> String {
        body.range(of: #"week:\w+ month:\w+"#, options: .regularExpression).map { String(body[$0]) } ?? ""
    }

    // How long it has been counted, last week's days on the new week's first, an hour at its own
    // time by the phone's clock and prayed, and the reminders: as the core writes them.
    func testAnInstallationSaysHowItKeepsTheHours() {
        usage().record(.home(date: today), dark: false, form: "private")
        // Monday: whichever hour the phone's clock is in then is opened at its time.
        now = now.addingTimeInterval(86_400)
        let office = currentOffice(clockHour: Int32(Calendar.current.component(.hour, from: now)))
        let local = CivilDate.of(now).adding(days: Int(office.dayOffset))
        let other = office.hour == "vespers" ? "lauds" : "vespers"
        let usage = usage()
        usage.record(.hour(date: local, hour: office.hour), dark: false, form: "private", prayed: true, reminders: true)
        usage.record(.hour(date: local, hour: other), dark: false, form: "private", reminders: false)
        XCTAssertEqual(posted.dropFirst().map { $0.body.components(separatedBy: "client:ios ").last ?? "" }, [
            "week:first month:again version:2 tenure:week last-week:1 timely:\(office.hour) prayed:\(office.hour) reminder:on",
            "week:first month:again version:2 tenure:week reminder:off",
        ])
    }

    // An hour whose beacon did not arrive is said on the next that does, and then no more.
    func testAnHourThatCouldNotReportIsSaidNextTime() {
        let usage = usage()
        online = false
        usage.record(.hour(date: today, hour: "prime"), dark: false, form: "private")
        online = true
        usage.record(.home(date: today), dark: false, form: "private")
        usage.record(.hour(date: today, hour: "vespers"), dark: false, form: "private")
        XCTAssertEqual(posted.map { $0.body.contains(" offline:yes") }, [true, false])
    }

    func testAnInstallationThatReportedBeforeIsReturning() {
        // An app updated from a build that counted readers but not new ones.
        let defaults = UserDefaults(suiteName: suite)!
        defaults.set("2026-03-10", forKey: "usage-day")
        defaults.set(String(repeating: "0", count: 32), forKey: "usage-id")
        usage().record(.home(date: today), dark: false, form: "private")
        XCTAssertEqual(posted.count, 1)
        XCTAssertTrue(posted[0].body.contains("visit:returning"))
    }

    func testBeaconsFollowTheSiteToTheAddressItNames() {
        advertised = "https://example.org/api/usage"
        let usage = usage()
        usage.record(.home(date: today), dark: false, form: "private")
        usage.record(.hour(date: today, hour: "lauds"), dark: false, form: "private")
        // Anything but a plain HTTPS usage endpoint is ignored.
        advertised = "http://elsewhere.example/api/usage"
        usage.record(.hour(date: today, hour: "vespers"), dark: false, form: "private")
        self.usage().record(.hour(date: today, hour: "compline"), dark: false, form: "private")
        let moved = "https://example.org/api/usage"
        XCTAssertEqual(endpoints, [usageEndpoint(), moved, moved, moved])
    }

    func testANewcomerIsOfferedTheIntroductionForAWeek() {
        let defaults = UserDefaults(suiteName: suite)!
        XCTAssertEqual(Usage.daysSinceFirst(defaults: defaults, now: now), 0)
        XCTAssertEqual(Usage.daysSinceFirst(defaults: defaults, now: now.addingTimeInterval(6 * 86_400)), 6)
        XCTAssertTrue(aboutNewcomer(daysSinceFirst: 6))
        XCTAssertFalse(aboutNewcomer(daysSinceFirst: Usage.daysSinceFirst(defaults: defaults, now: now.addingTimeInterval(7 * 86_400))))
        XCTAssertFalse(aboutNewcomer(daysSinceFirst: -1))
        // An installation that reported before first days were kept is no newcomer, whether its
        // first day is still to be kept or the beacon's first day was kept as "before".
        let clean = { for key in ["about-first", "usage-first", "usage-day"] { defaults.removeObject(forKey: key) } }
        clean()
        defaults.set("2026-03-10", forKey: "usage-day")
        XCTAssertEqual(Usage.daysSinceFirst(defaults: defaults, now: now), -1)
        clean()
        defaults.set("before", forKey: "usage-first")
        XCTAssertEqual(Usage.daysSinceFirst(defaults: defaults, now: now), -1)
    }

    // A device Apple checks a build on is done with it soon after installing; a reader's later
    // pages count, as New.
    func testAFreshInstallationWaitsBeforeReporting() {
        let usage = Usage(enabled: true, defaults: UserDefaults(suiteName: suite)!, now: { [unowned self] in self.now },
                          installed: now.addingTimeInterval(-600)) { [unowned self] _, id, body, done in
            self.posted.append((id, body))
            done(true, nil)
        }
        usage.record(.home(date: today), dark: false, form: "private")
        XCTAssertTrue(posted.isEmpty)
        now = now.addingTimeInterval(Usage.settling)
        usage.record(.home(date: today), dark: false, form: "private")
        XCTAssertEqual(posted.map { $0.body }, ["site appearance:nave screen:mobile visit:first client:ios week:first month:first version:2 tenure:week"])
    }

    // Home's introduction counts days from the first opening; the count waits for the install to
    // settle, and a reader who first opens the app late in the evening is still New the next day.
    func testOpeningTheAppDoesNotSpendItsFirstDay() {
        let defaults = UserDefaults(suiteName: suite)!
        XCTAssertEqual(Usage.daysSinceFirst(defaults: defaults, now: now), 0)
        now = now.addingTimeInterval(86_400)
        usage().record(.home(date: CivilDate(year: 2026, month: 3, day: 16)), dark: false, form: "private")
        XCTAssertEqual(posted.map { $0.body }, ["site appearance:nave screen:mobile visit:first client:ios week:first month:first version:2 tenure:week"])
        XCTAssertEqual(Usage.daysSinceFirst(defaults: defaults, now: now), 1)
    }

    func testDebugBuildsNeverReport() {
        XCTAssertNotEqual(Bundle.main.object(forInfoDictionaryKey: "OfficeCountsUsage") as? String, "YES")
    }
}

/// Home's crown, the plain change, the shared sky and its local clock.
final class CrownTests: XCTestCase {
    private var savedTheme: String?

    override func setUp() {
        savedTheme = UserDefaults.standard.string(forKey: "theme")
    }

    override func tearDown() {
        CrownPlayer.shared.cut()
        UserDefaults.standard.set(savedTheme, forKey: "theme")
    }

    // The look always turns over, a look matching the device's is saved as Default, and the tap
    // back restores the choice the last tap turned from (presentation::crown).
    func testTheTapTurnsTheLookAndTheTapBackRestoresTheChoice() {
        var light = CrownMemory()
        XCTAssertEqual(light.next(stored: .system, deviceDark: false), .apse)
        XCTAssertEqual(light.next(stored: .apse, deviceDark: false), .system)
        var dark = CrownMemory()
        XCTAssertEqual(dark.next(stored: .apse, deviceDark: true), .nave)
        XCTAssertEqual(dark.next(stored: .nave, deviceDark: true), .apse, "Apse chosen on a dark phone comes back as Apse")
        // The menu chose meanwhile: the memory is of another choice and is let go.
        var changed = CrownMemory()
        XCTAssertEqual(changed.next(stored: .apse, deviceDark: true), .nave)
        XCTAssertEqual(changed.next(stored: .system, deviceDark: true), .nave)
    }

    // A tap that takes the menu's own change (a black day here) saves the turned theme as the
    // Theme row does, starts no play, and the next tap turns it back.
    func testAPlainTapSettlesOnTheTurnedThemeAndSavesIt() {
        let model = AppModel()
        model.turnTheme(.nave)
        let deviceDark = CrownPlayer.deviceDark(CrownPlayer.keyWindow())
        let head = CrownHead(date: CivilDate(year: 2026, month: 4, day: 3), arch: .phone, first: false, black: true,
                             season: "", crownSize: 40, crownTop: 20, reserve: [])
        CrownPlayer.shared.tap(model: model, head: head, frames: CrownFrames())
        XCTAssertNil(CrownPlayer.shared.run)
        XCTAssertEqual(model.theme, deviceDark ? .system : .apse)
        XCTAssertEqual(UserDefaults.standard.string(forKey: "theme"), model.theme.rawValue)
        CrownPlayer.shared.tap(model: model, head: head, frames: CrownFrames(), plain: true)
        XCTAssertEqual(model.theme, .nave)
        // The menu's choice is the later word, and there is no play to end.
        model.chooseTheme(.apse)
        XCTAssertEqual(model.theme, .apse)
    }

    private func play(dusk: Bool, month: Int32 = 3, day: Int32 = 15) throws -> CrownRun {
        let frames = CrownFrames()
        frames.value = [
            "card": CGRect(x: 16, y: 60, width: 358, height: 760),
            "head": CGRect(x: 16, y: 60, width: 358, height: 330),
        ]
        let head = CrownHead(date: CivilDate(year: 2026, month: month, day: day), arch: .phone, first: false,
                             black: false, season: "", crownSize: 40, crownTop: 20, reserve: [])
        return try XCTUnwrap(CrownRun(model: AppModel(), choice: dusk ? .apse : .nave, head: head, frames: frames,
                                      screen: CGSize(width: 390, height: 844), deviceDark: false, dusk: dusk, now: 100))
    }

    func testDisplayTimeDrivesTheWholeSkyEvenAcrossALateFrame() throws {
        for dusk in [true, false] {
            let run = try play(dusk: dusk)
            XCTAssertEqual(run.duration, dusk ? 18_000 : 16_000)
            XCTAssertEqual(run.sample.light.opacity, 0)
            XCTAssertEqual(run.sample.light.daylight, dusk ? 1 : 0)
            XCTAssertEqual(run.sample.ink(inArch: false, night: !dusk).strength, 0)
            XCTAssertNil(run.clouds)
            XCTAssertFalse(run.scene.stars.isEmpty)
            for star in run.scene.stars { XCTAssertEqual(run.sample.visibility(of: star), dusk ? 0 : 1) }
            run.advance(to: 195)
            XCTAssertLessThan(run.sample.light.press, 1)
            run.advance(to: 7000)
            let sample = run.sample
            XCTAssertEqual(sample.ms, 6900)
            let reference = twilightFrame(toDark: dusk, month: 3, day: 15, ms: 6900)
            XCTAssertEqual(sample.light.sky.map(\.r), reference.sky.map(\.r))
            XCTAssertEqual(sample.light.stars, reference.stars)
            XCTAssertEqual(sample.light.ink, reference.ink)
            XCTAssertEqual(sample.light.archInk, reference.archInk)
            XCTAssertGreaterThan(sample.light.gild, 0)
            XCTAssertGreaterThan(sample.light.glow, 0)
            XCTAssertEqual(sample.ink(inArch: true, night: !dusk).strength, 1)
            run.advance(to: 6900)
            XCTAssertEqual(run.sample.ms, 6900)
            run.advance(to: 19_500)
            XCTAssertEqual(run.sample.ms, run.duration)
            XCTAssertEqual(run.sample.light.daylight, dusk ? 0 : 1)
            XCTAssertEqual(run.sample.light.opacity, 0)
            XCTAssertEqual(run.sample.light.shimmer, 0)
            for star in run.scene.stars { XCTAssertEqual(run.sample.visibility(of: star), dusk ? 1 : 0) }
        }
    }

    @MainActor
    func testCloudsReachThePaintedSkyAndReuseTheDaysImage() async throws {
        // Render the production Canvas at the same instant with and without its texture.
        @MainActor func pixels(_ run: CrownRun) throws -> [UInt8] {
            let sky = CrownSky(run: run, night: Color.black).frame(width: 358, height: 330)
            let image = try XCTUnwrap(ImageRenderer(content: sky).cgImage)
            let space = try XCTUnwrap(CGColorSpace(name: CGColorSpace.sRGB))
            var bytes = [UInt8](repeating: 0, count: 358 * 330 * 4)
            try bytes.withUnsafeMutableBytes { buffer in
                let context = try XCTUnwrap(CGContext(data: buffer.baseAddress, width: 358, height: 330,
                    bitsPerComponent: 8, bytesPerRow: 358 * 4, space: space,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
                context.draw(image, in: CGRect(x: 0, y: 0, width: 358, height: 330))
            }
            return bytes
        }

        let cache = CrownCloudCache()
        let first = await cache.image(for: 6)
        let original = try XCTUnwrap(first)
        for dusk in [false, true] {
            let run = try play(dusk: dusk, month: 1, day: 6)
            let clear = try play(dusk: dusk, month: 1, day: 6)
            await run.prepareClouds(from: cache).value
            let again = await cache.image(for: run.sample.light.seed)
            XCTAssertTrue(original === again)
            let peak = dusk ? 6854.0 : 8613.0
            run.advance(to: 100 + peak)
            clear.advance(to: 100 + peak)
            let a = try pixels(run), b = try pixels(clear)
            let brighter = stride(from: 1, to: a.count, by: 4).filter { Int(a[$0]) - Int(b[$0]) > 5 }
            XCTAssertGreaterThan(brighter.count, 1000)

            // A worker that finishes after the clear opening cannot flash a whole cloud.
            await clear.prepareClouds(from: cache).value
            clear.advance(to: 100 + peak + 600)
            XCTAssertEqual(clear.cloudOpacity, 0)
            clear.advance(to: 100 + peak + 700)
            XCTAssertEqual(clear.cloudOpacity, Double(clear.sample.light.clouds) * 0.15625, accuracy: 0.0001)
            clear.rush(at: 100 + peak + 700)
            clear.advance(to: 100 + peak + 730)
            XCTAssertEqual(clear.cloudOpacity, Double(clear.sample.light.clouds) * 0.15625, accuracy: 0.0001)
        }
        let next = await cache.image(for: 7)
        let prior = await cache.image(for: 6)
        XCTAssertNotNil(next)
        XCTAssertNotNil(prior)
        XCTAssertFalse(original === prior)
    }

    func testArchAndWallInkFollowTheirSharedTintsOverBothPalettes() throws {
        for dusk in [true, false] {
            let run = try play(dusk: dusk)
            var page = Set<Color>(), sky = Set<Color>()
            for ms in stride(from: 0.0, through: run.duration, by: 32) {
                run.advance(to: 100 + ms)
                let sample = run.sample
                let wall = sample.ink(inArch: false, night: false)
                let arch = sample.ink(inArch: true, night: false)
                page.insert(wall.color)
                sky.insert(arch.color)
                for (inArch, share) in [(false, sample.light.ink), (true, sample.light.archInk)] {
                    let t = Double(share)
                    let gold = 0.41 * 4 * t * (1 - t)
                    let red = (255 - 229 * t) * (1 - gold) + 237 * gold
                    let green = (249 - 232 * t) * (1 - gold) + 189 * gold
                    let blue = (234 - 202 * t) * (1 - gold) + 120 * gold
                    let expected = Color(rgb: red, green, blue, 1)
                    for night in [true, false] {
                        let ink = sample.ink(inArch: inArch, night: night)
                        XCTAssertEqual(ink.color, expected)
                        XCTAssertEqual(ink.shadow, 0.77 * (1 - pow(2 * t - 1, 4)), accuracy: 0.000001)
                        if t > 0 && t < 1 { XCTAssertEqual(ink.strength, 1) }
                    }
                }
            }
            XCTAssertGreaterThan(page.count, 3)
            XCTAssertGreaterThan(sky.count, 3)
        }
    }

    func testAnotherTouchFinishesFromTheDisplayedLightInThreeTenths() throws {
        let run = try play(dusk: true)
        run.advance(to: 5000)
        run.again = true
        run.rush(at: 5000)
        XCTAssertFalse(run.again)
        run.advance(to: 5150)
        XCTAssertEqual(run.sample.ms, (4900 + run.duration) / 2, accuracy: 0.001)
        run.rush(at: 5200)
        run.advance(to: 5300)
        XCTAssertEqual(run.sample.ms, run.duration)
    }

    func testEpiphanyExtendsOneRayOnTheSameStarAtRestAndDuringDawn() throws {
        let plain = try play(dusk: false, month: 1, day: 5)
        let stars = plain.scene.stars
        XCTAssertFalse(stars.contains { $0.mark.epiphany })
        let brightest = try XCTUnwrap(stars.first { $0.single })
        XCTAssertEqual(brightest.mark.size, try XCTUnwrap(stars.map { $0.mark.size }.max()))
        let centre = CGPoint(x: 179, y: 40)
        func distance(_ star: CrownStar) -> CGFloat {
            hypot(star.mark.center.x - centre.x, star.mark.center.y - centre.y)
        }
        for day in [Int32(6), 13] {
            let dawn = try play(dusk: false, month: 1, day: day)
            let marked = dawn.scene.stars
            XCTAssertEqual(marked.map { $0.mark.center }, stars.map { $0.mark.center })
            XCTAssertEqual(marked.filter { $0.mark.epiphany }.count, 1)
            XCTAssertEqual(marked.map(\.single), stars.map(\.single))
            let nearest = try XCTUnwrap(marked.first { $0.mark.epiphany })
            XCTAssertEqual(distance(nearest), try XCTUnwrap(marked.map(distance).min()))
            let end = nearest.mark.center.y + 1.65 * nearest.mark.size
            XCTAssertEqual(nearest.mark.path.boundingRect.maxY, end, accuracy: 0.01)
            let reserve = Sky.starReserve([], width: 358, crown: 40, top: 20)
            let still = SkyStar.placed(.phone, width: 358, band: 330, first: false, reserve: reserve, epiphanyCentre: centre)
            XCTAssertEqual(still.map { $0.path.boundingRect }, marked.map { $0.mark.path.boundingRect })
            dawn.advance(to: 15_400)
            XCTAssertGreaterThan(dawn.sample.visibility(of: nearest), 0)
            for star in marked where !star.mark.epiphany { XCTAssertEqual(dawn.sample.visibility(of: star), 0) }
            // With no other star in view, the nearest is also the brightest.
            let lone = try XCTUnwrap(CrownStar.field([nearest.mark], width: 358, height: 330).first)
            XCTAssertTrue(lone.single)
            XCTAssertEqual(dawn.sample.visibility(of: lone), Double(dawn.sample.light.epiphany))
        }
        plain.advance(to: 15_400)
        XCTAssertEqual(plain.sample.visibility(of: brightest), 0)
        XCTAssertFalse(epiphanyStar(month: 1, day: 14))
    }

    func testEpiphanyExtendsTheExistingRayOfATiltedStar() throws {
        let arch = Arch.taller
        let width: CGFloat = 320
        let field = SkyStar.of(arch)
        let tilted = try XCTUnwrap(field.first { star in
            let ys = stride(from: 1, to: star.outline.count, by: 2)
            guard let tip = ys.max(by: { star.outline[$0] < star.outline[$1] }) else { return false }
            return abs(star.outline[tip - 1]) > 0.01
        })
        let centre = CGPoint(x: tilted.x * width, y: tilted.y * width)
        let stars = SkyStar.placed(arch, width: width, band: 900, first: true, reserve: [], epiphanyCentre: centre)
        let marked = try XCTUnwrap(stars.first { $0.epiphany })
        XCTAssertEqual(marked.center, centre)
        var vertices: [CGPoint] = []
        marked.path.forEach { element in
            switch element {
            case .move(to: let point), .line(to: let point): vertices.append(point)
            default: break
            }
        }
        XCTAssertEqual(vertices.count, tilted.outline.count / 2)
        let tip = try XCTUnwrap(vertices.indices.max { vertices[$0].y < vertices[$1].y })
        for (i, point) in vertices.enumerated() {
            let x = tilted.outline[2 * i], y = tilted.outline[2 * i + 1]
            let scale: CGFloat = i == tip ? 1.14 * 1.65 * tilted.r / y : 1.14
            XCTAssertEqual(point.x, centre.x + x * scale, accuracy: 0.001)
            XCTAssertEqual(point.y, centre.y + y * scale, accuracy: 0.001)
        }
    }

    func testEpiphanyKeepsDuskAndEveryOtherStarsTiming() throws {
        for dusk in [true, false] {
            let plain = try play(dusk: dusk, month: 1, day: 5)
            let feast = try play(dusk: dusk, month: 1, day: 6)
            for ms in [0.0, 4600, 7900, 10_000, 13_000, 15_300, 16_000, 18_000] {
                feast.advance(to: ms + 100)
                for (star, marked) in zip(plain.scene.stars, feast.scene.stars) {
                    // Use the same date's sunlight on both fields. The direction
                    // changes a little between the 5th and the 6th.
                    let normal = feast.sample.visibility(of: star)
                    let extra = !dusk && marked.mark.epiphany ? Double(feast.sample.light.epiphany) : 0
                    XCTAssertEqual(feast.sample.visibility(of: marked), max(normal, extra))
                }
            }
        }
    }

    func testDisplayedSeasonTintsTheSkyWithoutChangingTheClock() throws {
        let winter = try play(dusk: true, month: 1)
        let summer = try play(dusk: true, month: 7)
        winter.advance(to: 7000)
        summer.advance(to: 7000)
        XCTAssertLessThan(winter.sample.x, summer.sample.x)
        XCTAssertLessThan(winter.sample.light.halo, summer.sample.light.halo)
        XCTAssertGreaterThan(winter.sample.light.clouds, 0)
        XCTAssertGreaterThan(winter.sample.light.reflection, 0)
        XCTAssertNotEqual(winter.sample.light.sky.map(\.b), summer.sample.light.sky.map(\.b))
        XCTAssertEqual(winter.sample.light.daylight, summer.sample.light.daylight)
    }
}
