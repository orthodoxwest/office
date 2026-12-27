import Observation
import SwiftUI
import UIKit

/**
 * Whether an hour's prayers before or after the Office open, as the web's `office-prayers-open`:
 * the core's default for the hour (Lauds, Prime and Vespers open, the rest closed) until the reader
 * opens or closes them, then that choice, kept on this device for the hour's section
 * ("sext/Prayers Before the Office"). A section a day leaves out (the Triduum's prayers after the
 * Office) keeps its choice for when it returns.
 */
private enum SessionPrayers {
    private static func key(_ hour: String, _ label: String) -> String { "prayers-open.\(hour)/\(label)" }

    static func opens(_ hour: String, _ label: String) -> Bool {
        UserDefaults.standard.object(forKey: key(hour, label)) as? Bool ?? prayersOpenByDefault(hour: hour)
    }

    static func choose(_ hour: String, _ label: String, open: Bool) {
        UserDefaults.standard.set(open, forKey: key(hour, label))
    }
}

/**
 * What a page shows once its content is composed. Composing reads the corpus, so it runs off
 * the main thread; the page keeps what it had until the new content is ready, then moves to it
 * as `motion` says, from the top of the new page. Content composed again for the same `place`
 * (an hour in another prayer form) is the same page: it changes where it stands, keeping the
 * reader's place and what they had opened, as the web's prayer form does.
 */
struct Loaded<Value, Content: View>: View {
    let key: String
    let place: String
    let motion: Motion
    /// Asked as the first content arrives whether it comes into the light (home, once a launch)
    /// rather than simply appearing.
    let arrival: Arrival?
    let load: () throws -> Value
    let content: (Value) -> Content
    /// What the page says if it cannot be composed, under `failureWords().title`: by default that
    /// the page could not be put together; an hour says it of the hour.
    let failed: String?
    @State private var shown: (place: String, value: Value)?
    @State private var failure: Error?
    /// The first content coming into the light, as it is inserted.
    @State private var lighting = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// `key` names what is composed; `place`, the page it is (by default the same).
    init(key: String, place: String? = nil, motion: Motion = .fade, arrival: Arrival? = nil, failed: String? = nil, load: @escaping () throws -> Value, @ViewBuilder content: @escaping (Value) -> Content) {
        self.key = key
        self.failed = failed
        self.place = place ?? key
        self.motion = motion
        self.arrival = arrival
        self.load = load
        self.content = content
    }

    var body: some View {
        ZStack {
            if let shown {
                content(shown.value).id(shown.place).transition(lighting ? AnyTransition.opacity.animation(Tempo.dimIn.animation) : transition)
            } else if let failure {
                // The engine's own words go to the log, never to the reader.
                if failure is NoFeast {
                    Failure(title: failureWordsShared.feastMissing, message: "")
                } else {
                    let words = failureWordsShared
                    Failure(title: words.title, message: failed ?? words.page)
                }
            } else {
                Preparing()
            }
        }
        .task(id: key) {
            let place = self.place
            let result = await compose(load)
            // Another key was asked for while this one composed: what it asked for is coming.
            guard !Task.isCancelled else { return }
            switch result {
            case let .success(v):
                failure = nil
                // The first content simply appears (the stack's push brings it), unless it comes
                // into the light on the wall the launch screen showed (home, once a launch: the
                // wall first, over Tempo's dim, opacity only); the same page composed again
                // changes in place; another page replaces it in motion.
                // The arrival's dim belongs to its coming in only: once it has come, the page
                // carries the ordinary transition again, so it leaves as any page does and two
                // pages are never seen over each other.
                if shown == nil, arrival?.take() == true, !reduceMotion {
                    lighting = true
                    withAnimation(Tempo.dimIn.animation) { shown = (place, v) } completion: { lighting = false }
                } else if shown == nil || shown?.place == place {
                    shown = (place, v)
                } else {
                    if lighting {
                        // Replaced while still coming into the light: put the dim away in an
                        // update of its own, a frame before the page goes.
                        lighting = false
                        try? await Task.sleep(for: .milliseconds(20))
                        guard !Task.isCancelled else { return }
                    }
                    withAnimation(Tempo.travel.animation) { shown = (place, v) }
                }
            case let .failure(e):
                shown = nil
                NSLog("Office: could not show %@: %@", key, "\(e)")
                failure = e
            }
        }
    }

    private var transition: AnyTransition { inPlace(motion, reduceMotion: reduceMotion) }
}

/**
 * The wall first: a page's first content that comes into the light on the wall the launch screen
 * showed, over Tempo's dim, once (`AppModel.homeArrival`: home, once a launch). Taken, it is spent,
 * so a return to the page within the session has no entrance.
 */
final class Arrival {
    private var spent = false

    /// True the first time it is asked.
    func take() -> Bool {
        defer { spent = true }
        return !spent
    }
}

/**
 * How a page replaced in place moves, as the Android app's do along Material's shared axis:
 * later from the trailing side, earlier from the leading, the leaving page gone before the
 * coming one settles; a fade where there is no order, or the reader has asked for less motion.
 */
func inPlace(_ motion: Motion, reduceMotion: Bool) -> AnyTransition {
    let fadeIn = AnyTransition.opacity.animation(Tempo.turnIn.animation)
    let fadeOut = AnyTransition.opacity.animation(Tempo.turnOut.animation)
    guard motion != .fade, !reduceMotion else { return .asymmetric(insertion: fadeIn, removal: fadeOut) }
    let on: CGFloat = motion == .next ? 1 : -1
    return .asymmetric(
        insertion: AnyTransition.offset(x: 30 * on).combined(with: fadeIn),
        removal: AnyTransition.offset(x: -30 * on).combined(with: fadeOut)
    )
}

/// Runs `load` on a background queue.
func compose<V>(_ load: @escaping () throws -> V) async -> Result<V, Error> {
    await withCheckedContinuation { done in
        DispatchQueue.global(qos: .userInitiated).async {
            done.resume(returning: Result { try load() })
        }
    }
}

/// An hour of a day, in the reader's prayer form, and Prime with the Martyrology when the reader reads it.
struct HourPage: View {
    let date: CivilDate
    let hour: String
    @EnvironmentObject private var model: AppModel

    var body: some View {
        let form = model.form
        let martyrology = model.martyrology
        let chant = model.chant
        let composition = "\(form) \(martyrology) \(chant)"
        // Another prayer form, or the Martyrology or Chant turned on or off, is the same page
        // composed again: the reader keeps their place and the sections they opened.
        Loaded(key: "\(date.iso) \(hour) \(composition)", place: "\(date.iso) \(hour)", motion: model.motion(to: .hour(date, hour)), failed: failureWordsShared.hour) { () throws -> ComposedHour in
            let view = try Office.core.get().compose(hour: hour, year: date.year, month: date.month, day: date.day, form: form, martyrology: martyrology, chant: chant)
            return ComposedHour(view: view, composition: composition)
        } content: { (composed: ComposedHour) in
            let view = composed.view
            HourScreen(view: view, date: date, composition: composed.composition)
                // Reported whenever the page comes forward (an earlier Prime gone back to
                // included), and again when its Martyrology or Chant is turned on or off.
                .onAppear { model.composed(view, page: .hour(date, hour)) }
                .onChange(of: view.martyrology) { model.composed(view, page: .hour(date, hour)) }
                .onChange(of: view.chant) { model.composed(view, page: .hour(date, hour)) }
                .onChange(of: view.ornament, initial: true) { _, season in model.composed(season: season, page: .hour(date, hour)) }
        }
        .background(PlasterWall())
        .toolbar(.hidden, for: .navigationBar)
    }
}

/// Tracks which mounted hour screens currently want the screen kept awake, so overlapping
/// transitions between hours never clear each other's hold and failed or loading pages never hold it.
@MainActor
final class WakeHold {
    static let shared = WakeHold()

    private let apply: (Bool) -> Void
    private var holders: Set<UUID> = []

    init(apply: @escaping (Bool) -> Void = { awake in
        if UIApplication.shared.isIdleTimerDisabled != awake {
            UIApplication.shared.isIdleTimerDisabled = awake
        }
    }) {
        self.apply = apply
    }

    var isAwake: Bool { !holders.isEmpty }

    func setAwake(_ id: UUID, _ awake: Bool) {
        let wasAwake = !holders.isEmpty
        if awake {
            holders.insert(id)
        } else {
            holders.remove(id)
        }
        let nowAwake = !holders.isEmpty
        if nowAwake != wasAwake {
            apply(nowAwake)
        }
    }
}

/// An hour as composed, and the prayer form and Martyrology setting it was composed in.
private struct ComposedHour {
    let view: HourView
    let composition: String
}

/**
 * One row of an hour's page: a collapsible section's toggle, or a block with the space above it
 * and, before a heading between the office's parts, the small painted cross. A row's id is its
 * content's, the same in every prayer form where the row is: its section's key, then the block's
 * kind, marker and words, and which of the blocks so made in that section it is.
 */
private enum Row: Identifiable {
    case toggle(section: String, label: String, open: Bool, atTop: Bool)
    case block(BlockAt, BlockView, id: String, space: Space, cross: Bool)

    var id: String {
        switch self {
        case let .toggle(key, _, _, _): return "toggle \(key)"
        case let .block(_, _, id, _, _): return id
        }
    }
}

/// Each section's key, the same in every prayer form: its label, and which of the sections so
/// labelled it is.
private func sectionKeys(_ sections: [SectionView]) -> [String] {
    var seen: [String: Int] = [:]
    return sections.map { section in
        let n = seen[section.label, default: 0]
        seen[section.label] = n + 1
        return "\(section.label)#\(n)"
    }
}

/// Include posture cues so a form change that reflows a line also changes its id.
func hourBlockID(_ block: BlockView, section: String, counts: inout [String: Int]) -> String {
    let make = "\(section)|\(block.kind)|\(block.marker)|\(block.runs.map(\.text).joined())"
    let n = counts[make, default: 0]
    counts[make] = n + 1
    return "\(make)#\(n)"
}

/**
 * Where the reader was when the prayer form or the Martyrology changed, as the web's prayer form
 * notes it (leader.js): the office's rows then on screen, top-most first, each with the anchor
 * that would stand it where it stood; and every row's id, to tell whether the office changed.
 */
private struct Held {
    let marks: [(id: String, anchor: UnitPoint)]
    let ids: [String]
}

/**
 * The ribbon: where the reader was in an hour when the app went into the background, kept with
 * the scene, so that an hour iOS closes in the background and brings back (the way back
 * restores it) opens again at that place (the core's `reopensAtPlace`, as the web's
 * `office-place` and the Android app's saved visit): the row then top-most on screen and the
 * anchor that stands it where it stood, and when. An hour the reader leaves by the app's own
 * ways (home, another hour, Back) keeps none, so a deliberate return opens at its top. It
 * carries how far the hour had been prayed, so an hour reopened mid-psalm can still earn its mark.
 */
struct HourPlace: Codable {
    /// The hour's day and name: "2026-11-13 vespers".
    let page: String
    let row: String
    let anchor: Double
    /// When it was kept, in seconds since 1970.
    let at: Double
    /// The prayed watch's reading then: the stretches of the hour's words read, as start and end
    /// pairs (`PrayedReading`); absent from a place kept before it was carried.
    var spans: [Double]?
    /// Locate the nearest line if the words change. Older places have only the row id.
    var index: Int?

    /// Hold the reader's place like officeHoldPlace in leader.js. Only an exact row keeps its
    /// anchor. Try the same words, then the nearest line in the section or its closed heading.
    func restoredRow(in ids: [String]) -> String? {
        guard !ids.isEmpty else { return nil }
        if ids.contains(row) { return row }
        let section = row.hasPrefix("toggle ") ? String(row.dropFirst("toggle ".count)) : String(row.prefix { $0 != "|" })
        let spots = ids.indices.filter { ids[$0].hasPrefix(section + "|") }
        guard let first = spots.first else {
            if ids.contains("toggle " + section) { return "toggle " + section }
            return index.map { ids[min(max(0, $0), ids.count - 1)] }
        }
        // A block id is section|kind|marker|words#n. Words may themselves contain | or #.
        func words(_ id: String) -> String {
            let parts = id.split(separator: "|", maxSplits: 3, omittingEmptySubsequences: false)
            guard parts.count == 4, let end = parts[3].lastIndex(of: "#") else { return "" }
            return parts[3][..<end].split(whereSeparator: { $0.isWhitespace }).joined(separator: " ")
        }
        let said = words(row)
        if !said.isEmpty, let suffix = row.lastIndex(of: "#"),
           let n = Int(row[row.index(after: suffix)...]), n >= 0 {
            let same = spots.filter { words(ids[$0]) == said }
            if !same.isEmpty { return ids[same[min(n, same.count - 1)]] }
        }
        guard let index else { return ids[first] }
        let i = max(0, index)
        return ids[spots.min { abs($0 - i) < abs($1 - i) } ?? first]
    }

    /// The reading the hour's prayed watch takes up again at the place.
    var reading: PrayedReading { prayedReadingKept(spans: spans ?? []) }

    var encoded: String { (try? JSONEncoder().encode(self)).flatMap { String(data: $0, encoding: .utf8) } ?? "" }

    static func decode(_ s: String) -> HourPlace? {
        s.isEmpty ? nil : try? JSONDecoder().decode(HourPlace.self, from: Data(s.utf8))
    }
}

/// Only a kept place can start a restore. The two layout passes have no visible mark,
/// and a late completion after leaving the hour cannot put the stroke back.
enum PlaceStroke: Equatable {
    case absent
    case restoring(String)
    case visible(String)

    var placing: Bool {
        if case .restoring = self { return true }
        return false
    }

    mutating func settled(at id: String) {
        if self == .restoring(id) { self = .visible(id) }
    }

    mutating func readerScrolled() {
        if case .visible = self { self = .absent }
    }

    /// Centre the stroke in the existing gutter, including beside a centred tablet measure.
    static func leading(width: CGFloat, inset: CGFloat, metrics m: Metrics) -> CGFloat {
        max(inset + m.px(gutter), (width - m.px(measure)) / 2) - m.px(12)
    }
}

/// How far the hour has been prayed. Another prayer form is the same hour, so it carries over, as
/// the Android app's does; another hour or day begins again (`page`, the one it was prayed on).
private final class PrayedSoFar {
    var page = ""
    var reading = PrayedReading(spans: [], read: 0)
    var done = false
}

/// An hour, as the web's hour page: colour band, header, title, controls, the office, its epilogue.
struct HourScreen: View {
    let view: HourView
    let date: CivilDate
    /// The prayer form and Martyrology setting `view` was composed in.
    let composition: String
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m
    /// The collapsible sections, open or not, by their keys, so they stay as the reader left them
    /// in another prayer form.
    @State private var open: [String: Bool]
    /// How far through the office, for the hairline across the top.
    @State private var reading = Reading()
    /// The page's width, and the heights of what stands above and below a first-class day's frame.
    @State private var width: CGFloat = 0
    @State private var headerHeight: CGFloat = 0
    @State private var epilogueHeight: CGFloat = 0
    /// Where the reader was when the prayer form or the Martyrology changed, until the hour is
    /// composed again.
    @State private var held: Held?
    @State private var prayed = PrayedSoFar()
    /// The leaf on the cross that ends the hour (`presentation::EndLeaf`), as the page it was found
    /// on opened, and since.
    @State private var endLeaf: (page: String, leaf: EndLeaf)?
    /// The ribbon's place, kept with the scene; and whether the page is held unseen while it is
    /// set, so it appears at the place with nothing moving.
    @SceneStorage("hour-place") private var kept = ""
    @State private var stroke = PlaceStroke.absent
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// Whether this hour is the page on screen: an hour under another page in the way back is
    /// kept alive and hears the scene go into the background too, but keeps no place.
    @State private var onScreen = false
    /// This mounted hour's identity in `WakeHold`, so transitions between hours never clobber it.
    @State private var wakeID = UUID()
    @Environment(\.scenePhase) private var phase

    init(view: HourView, date: CivilDate, composition: String) {
        self.view = view
        self.date = date
        self.composition = composition
        var open: [String: Bool] = [:]
        for (key, s) in zip(sectionKeys(view.sections), view.sections) where s.collapsible { open[key] = SessionPrayers.opens(view.hour, s.label) }
        _open = State(initialValue: open)
    }

    var body: some View {
        let p = self.p.seasoned(view.ornament)
        // A bare hour (the Triduum, the Office of the Dead) takes off its leaf, as the web's
        // `hour-bare`: its capitals are set in the muted ink, as lettering the painter left ungilt.
        let o: Ornament = {
            var o = Ornament.of(p, season: view.ornament)
            if view.bare { o.cap = p.muted }
            return o
        }()
        // A bare section in a gilt hour (Vespers of the Dead after Vespers of the day, the eve of
        // All Souls) sets its capitals in the same muted ink, as the web's `section-bare`.
        let bareO: Ornament = {
            var b = o
            b.cap = p.muted
            return b
        }()
        // From 920pt the prayer's text is a step larger, 21px for 20 (the web's `.elements` from
        // 920px, where it read a touch small on a laptop); the header, the title and the epilogue
        // keep their type. `type` carries the step, and the hour's rhythm, set in body lines, grows with it
        // (the web's `--line: 1.6em`).
        let prayer: Metrics = {
            var scaled = m
            if width >= m.px(widePrayerFrom) { scaled.type *= widePrayerStep }
            return scaled
        }()
        let columns = hymnColumns(view.sections, p, o, prayer)
        let index = model.hours.firstIndex(of: view.hour) ?? -1
        let rows = self.rows
        // A first-class day's frame takes a little of a phone's measure (the web's 12px side
        // columns under 920px); where the lines stand outside the measure, the text keeps it.
        let inset: CGFloat = view.firstClass && width < m.px(frameClear) ? m.px(12) : 0
        // A block's column: the measure inside the page's gutters and the frame's inset.
        let scoreColumn = min(m.px(measure), width - 2 * (inset + m.px(gutter)))
        ScrollViewReader { scroll in
            ScrollView {
                HourStack(eager: model.snapshotAnchor != nil || anchoredShot) {
                    // The day's colour band lies across the header's top, as the web's fixed `.color-band`
                    // does at the page's top, rather than above it; it scrolls away with the header.
                    SiteHeader()
                        .overlay(alignment: .top) {
                            Rectangle().fill(bandColor(view.color, p)).frame(height: 3).accessibilityHidden(true)
                        }
                        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { headerHeight = $0 }
                    HourTitle(view: view, date: date, pageWidth: width, atTop: {
                        !stroke.placing && keptHere == nil && reading.contentTop >= -1
                    })
                        .padding(.horizontal, inset)
                    ForEach(Array(rows.enumerated()), id: \.element.id) { n, row in
                        Group {
                            switch row {
                            case let .toggle(key, label, expanded, atTop):
                                Button {
                                    readerHere()
                                    withAnimation(disclosing(!expanded)) { open[key] = !expanded }
                                    SessionPrayers.choose(view.hour, label, open: !expanded)
                                } label: {
                                    HStack(spacing: 0) {
                                        Text(label).type(Scale.heading).foregroundStyle(p.titulus)
                                        // A section's caret is 0.75em of its heading (`.session-prayers summary::after`).
                                        Caret(open: expanded, color: p.titulus, scale: 0.75 * Scale.heading.size / (0.85 * 11.52))
                                    }
                                    .frame(maxWidth: .infinity, minHeight: 44)
                                }
                                .buttonStyle(Quiet())
                                .accessibilityAddTraits(.isHeader)
                                .accessibilityHeading(.h2)
                                .accessibilityValue(expanded ? "Expanded" : "Collapsed")
                                // A section's label stands as a part's heading does: a section's
                                // space above it, unless it opens the hour, and a bind's below.
                                .padding(.top, atTop ? 0 : prayer.space(.section))
                                .padding(.bottom, expanded ? prayer.space(.bind) : 0)
                                .measured(m)
                                .padding(.horizontal, inset)
                                .environment(\.metrics, prayer)
                            case let .block(at, block, _, space, cross):
                                VStack(spacing: 0) {
                                    if cross {
                                        PaintedMark(.cross, size: m.px(9.92), color: p.lining).padding(.bottom, prayer.space(.bind))
                                    }
                                    BlockRow(block: block, column: columns[at])
                                        .environment(\.ornament, view.sections[at.section].bare ? bareO : o)
                                        .environment(\.scoreColumn, scoreColumn)
                                }
                                .padding(.top, prayer.space(space))
                                .measured(m)
                                .padding(.horizontal, inset)
                                .environment(\.metrics, prayer)
                            }
                        }
                        .read(row.id, at: n, into: reading)
                        .overlay(alignment: .topLeading) {
                            if stroke == .visible(row.id) {
                                placeStroke(for: row, inset: inset, prayer: prayer, ink: p.rubric)
                            }
                        }
                    }
                    Epilogue(
                        leaf: leaf,
                        endsWithAlleluia: view.endsWithAlleluia,
                        previous: index > 0 ? model.hours[index - 1] : nil,
                        next: index >= 0 && index + 1 < model.hours.count ? model.hours[index + 1] : nil,
                        // Compline's next is the morrow's Lauds, as on the web.
                        morrow: index >= 0 && index + 1 == model.hours.count ? model.hours.first : nil,
                        reportUrl: view.reportUrl,
                        date: date,
                        // Under the veil a bare hour's vault goes dark (the Triduum; All Souls keeps its stars).
                        lit: !(view.bare && view.ornament == "passiontide")
                    )
                    .read(Reading.ending, at: rows.count, into: reading)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { epilogueHeight = $0 }
                }
                .onGeometryChange(for: CGFloat.self) { $0.frame(in: .named(Reading.space)).minY } action: { reading.contentTop = $0 }
                .background(alignment: .top) {
                    if view.firstClass {
                        FirstClassFrame(top: headerHeight, bottom: epilogueHeight + m.px(20))
                    }
                }
            }
            // Held unseen for the moment the kept place is set.
            .opacity(stroke.placing ? 0 : 1)
            .onReaderScroll {
                MainActor.assumeIsolated { readerHere() }
                guard case .visible = stroke else { return }
                withAnimation(reduceMotion ? nil : Tempo.settleOut.animation) { stroke.readerScrolled() }
            }
            .coordinateSpace(name: Reading.space)
            .onGeometryChange(for: CGSize.self) { $0.size } action: { reading.viewport = $0; width = $0.width }
            // The cross's place in the ending moves with the text size (the menu's Text row).
            .onChange(of: m, initial: true) { reading.endMark = (top: m.px(endCrossTop), size: m.px(endCrossSize)) }
            .onChange(of: rows.count, initial: true) { reading.rows = rows.count }
            .overlay(alignment: .top) { ProgressHairline(reading: reading).ignoresSafeArea(edges: .top) }
            .revealing(scroll)
            // Begun again on the hour composed in another form, so it reads the rows now shown.
            .task(id: "\(date.iso)/\(view.hour)/\(composition)") { await watchPrayed() }
            .task(id: "\(date.iso)/\(view.hour)") { await keepAwake() }
            // The cross takes its gold once the hour is marked and it stands wholly on the screen.
            .onChange(of: page, initial: true) {
                endLeaf = (page: page, leaf: endLeafOpens(bare: endBare, prayed: model.hoursPrayed(on: date).contains(view.hour)))
            }
            .onChange(of: reading.endMarkShown) { lookAtLeaf() }
            .onChange(of: model.prayed) { lookAtLeaf() }
            // The row the reader is at stays where it stood while the office changes around it, as
            // the web's prayer form keeps the first element on screen in its place.
            .onChange(of: model.form) {
                readerHere()
                hold()
            }
            .onChange(of: model.martyrology) {
                readerHere()
                hold()
            }
            .onChange(of: model.chant) {
                readerHere()
                hold()
            }
            .onChange(of: composition) { restore(scroll) }
            .onChange(of: phase) { _, now in
                if now == .background, onScreen {
                    keep()
                    WakeHold.shared.setAwake(wakeID, false)
                }
                // Back from the background, the idle clock starts again (the web's visibilitychange).
                if now == .active, onScreen { readerHere() }
            }
            // Left by the app's own ways (home, another hour, Back, a page over it): no place.
            .onDisappear {
                onScreen = false
                reading.onMove = nil
                WakeHold.shared.setAwake(wakeID, false)
                stroke = .absent
                forget()
            }
            // A new text size sets every row again; the row the reader is at stands where it stood,
            // as the web holds the line at the top of the screen.
            .onChange(of: model.textSize) {
                readerHere()
                // At the hour's head the page stays at its top.
                if let top = reading.shownRows().first, top.id == rows.first?.id, top.frame.minY >= 0 { return }
                hold()
                guard let mark = held?.marks.first else { held = nil; return }
                held = nil
                DispatchQueue.main.async { scroll.scrollTo(mark.id, anchor: mark.anchor) }
            }
            .onAppear {
                onScreen = true
                let id = wakeID
                reading.onMove = {
                    MainActor.assumeIsolated {
                        if UIApplication.shared.applicationState == .active {
                            WakeHold.shared.setAwake(id, true)
                        }
                    }
                }
                // Come back to, from the background or a page over it: the idle clock starts again.
                readerHere()
                if let place = keptHere, let id = place.restoredRow(in: rows.map(\.id)) {
                    let point = id == place.row ? UnitPoint(x: 0.5, y: place.anchor) : .top
                    stroke = .restoring(id)
                    // The prayed watch takes up the reading where it was (watchPrayed keeps it for this page).
                    prayed.page = page
                    prayed.reading = place.reading
                    prayed.done = false
                    // Once the rows are laid out, and again once those the first move brought in are.
                    DispatchQueue.main.async {
                        guard stroke == .restoring(id) else { return }
                        scroll.scrollTo(id, anchor: point)
                        DispatchQueue.main.async {
                            guard stroke == .restoring(id) else { return }
                            scroll.scrollTo(id, anchor: point)
                            stroke.settled(at: id)
                            ScreenshotReady.mark(.hour(date, view.hour), in: model)
                        }
                    }
                    return
                }
                // For review screenshots: `-anchor hymn` or `-anchor psalm` opens at the first one.
                guard let id = anchor(rows) else { return ScreenshotReady.mark(.hour(date, view.hour), in: model) }
                // Again once the rows the first move brought in are laid out, as a kept place is:
                // the first lands on rows taken at a guessed height, a fraction of a point off (#891).
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
                    scroll.scrollTo(id, anchor: .top)
                    DispatchQueue.main.async {
                        scroll.scrollTo(id, anchor: .top)
                        // The screenshot waits for the scroll, not a guess at its time.
                        ScreenshotReady.mark(.hour(date, view.hour), in: model)
                    }
                }
            }
        }
        .environment(\.readerActivity, { MainActor.assumeIsolated { readerHere() } })
        .environment(\.ornament, o)
        .environment(\.palette, p)
    }

    private func placeStroke(for row: Row, inset: CGFloat, prayer: Metrics, ink: Color) -> some View {
        let centre: CGFloat
        switch row {
        case let .toggle(_, _, _, atTop):
            centre = (atTop ? 0 : prayer.space(.section)) + 22
        case let .block(_, block, _, space, cross):
            let ornament = cross ? m.px(9.92) + prayer.space(.bind) : 0
            // "All:" can hang into the gutter. Keep the stroke above its ink.
            let line = block.kind == .all ? m.px(2) : Scale.body.line * prayer.type / 2
            centre = prayer.space(space) + ornament + line
        }
        return Capsule()
            .fill(ink)
            .frame(width: m.px(8), height: m.px(2))
            .offset(x: PlaceStroke.leading(width: width, inset: inset, metrics: m), y: centre - m.px(1))
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            .transition(.opacity)
    }

    /**
     * Marks the hour prayed once its end is reached after its words were read on screen at a
     * praying pace (the core's `PrayedReading`, as the web's): a quick scroll to the end, or a
     * wait there, does not.
     */
    @MainActor private func watchPrayed() async {
        // Reached in place from another hour, the page keeps its state: that hour's reading is not this one's.
        let page = "\(date.iso) \(view.hour)"
        if prayed.page != page {
            prayed.page = page
            prayed.reading = PrayedReading(spans: [], read: 0)
            prayed.done = false
        }
        var last = Date()
        while !Task.isCancelled && !prayed.done {
            try? await Task.sleep(for: .seconds(1))
            let now = Date()
            let seconds = now.timeIntervalSince(last)
            last = now
            guard UIApplication.shared.applicationState == .active else { continue }
            var spans: [(from: Double, to: Double)] = []
            var total = 0.0
            for row in rows {
                var words = 0.0
                if case let .block(_, block, _, _, _) = row { words = Double(blockWords(block: block)) }
                spans.append((total, total + words))
                total += words
            }
            let seen = reading.onScreen()
            let shown = seen.rows.filter { $0 < spans.count }.map { spans[$0] }
            let first = shown.map(\.from).min() ?? (seen.ending ? total : 0)
            let through = shown.map(\.to).max() ?? first
            prayed.reading = prayedReadingAdvance(reading: prayed.reading, first: first, through: through, seconds: seconds)
            if prayedReadingDone(reading: prayed.reading, total: total, atEnd: seen.ending) {
                prayed.done = true
                model.markPrayed(date, view.hour)
                return
            }
        }
    }

    /// An hour ending bare (the core's `endBare`) takes no leaf.
    private var endBare: Bool { view.endBare }

    /// The leaf on the cross that ends the hour now; before the page has looked, as it opens.
    private var leaf: EndLeaf {
        if let endLeaf, endLeaf.page == page { return endLeaf.leaf }
        return endLeafOpens(bare: endBare, prayed: model.hoursPrayed(on: date).contains(view.hour))
    }

    /// Like the web's wake lock: the screen stays on while an hour is open (`WakeHold`), and
    /// sleeps once the reader is done: three minutes after the closing cross came wholly onto the
    /// screen (or after the page last moved, if later) while it stays there, a phone set down on
    /// Compline's end at night; or ten minutes after the page last moved anywhere. Any scroll
    /// counts, VoiceOver's too (`Reading.onMove`), and so do a return to the page, a section or
    /// disclosure opened, a gloss tapped, and a setting or form chosen (`readerHere`).
    @MainActor private func keepAwake() async {
        reading.moved = Date()
        while !Task.isCancelled {
            try? await Task.sleep(for: .seconds(5))
            guard !Task.isCancelled, onScreen else { continue }
            WakeHold.shared.setAwake(wakeID, reading.keepsAwake(at: Date()))
        }
    }

    /// The reader is at the page: the idle clock starts again and the screen stays on.
    @MainActor private func readerHere() {
        reading.moved = Date()
        if onScreen { WakeHold.shared.setAwake(wakeID, true) }
    }

    /**
     * The cross under the last Amen takes its gold (`presentation::EndLeaf`): not as the hour is
     * marked, which is as the ending first comes into sight, but once it has been marked and the
     * cross stands wholly on the screen.
     */
    private func lookAtLeaf() {
        let now = leaf
        guard now == .paint, reading.endMarkShown else { return }
        let next = endLeafNext(leaf: now, bare: endBare, prayed: model.hoursPrayed(on: date).contains(view.hour), whollyShown: true)
        if next != now { endLeaf = (page: page, leaf: next) }
    }

    private func anchor(_ rows: [Row]) -> String? {
        let asked = model.snapshotAnchor ?? UserDefaults.standard.string(forKey: "anchor")
        let at = rows.firstIndex { row in
            guard case let .block(_, block, _, _, _) = row else { return false }
            switch asked {
            case "hymn": return block.kind == .stanza
            case "psalm": return block.kind == .verse && block.dropCap
            case "score": return block.kind == .score
            default: return false
            }
        }
        // Two rows before it, so its label shows below the status bar.
        return at.map { rows[max(0, $0 - 2)].id }
    }

    /// The office's rows on screen, top-most first, each with the anchor that would stand it where it stands.
    private func marks() -> [(id: String, anchor: UnitPoint)] {
        let height = reading.viewport.height
        return reading.shownRows().compactMap { shown -> (id: String, anchor: UnitPoint)? in
            // `scrollTo` stands the row's point at the anchor's height on the screen's: for its top
            // to stay where it is, that height is its top over the room the screen has beside it.
            let room = height - shown.frame.height
            guard room > 0, shown.frame.minY >= 0, shown.frame.minY <= room else { return nil }
            return (id: shown.id, anchor: UnitPoint(x: 0.5, y: shown.frame.minY / room))
        }
    }

    /**
     * Notes the rows on screen as the prayer form or the Martyrology changes, while the hour shown
     * is still the one composed before.
     */
    private func hold() {
        held = Held(marks: marks(), ids: rows.map(\.id))
    }

    /// This hour's day and name, as its kept place names it.
    private var page: String { "\(date.iso) \(view.hour)" }

    /// The place kept for this hour, if it opens there: left within the core's limit, and not yet prayed.
    private var keptHere: HourPlace? {
        guard let place = HourPlace.decode(kept), place.page == page else { return nil }
        let away = Date().timeIntervalSince1970 - place.at
        return reopensAtPlace(prayed: model.hoursPrayed(on: date).contains(view.hour), secondsAway: away) ? place : nil
    }

    /// Keeps the reader's place as the app goes into the background; none while still at the hour's head.
    private func keep() {
        guard reading.ratio > 0, let mark = marks().first else { return forget() }
        let sofar = prayed.page == page ? prayed.reading : PrayedReading(spans: [], read: 0)
        kept = HourPlace(
            page: page, row: mark.id, anchor: Double(mark.anchor.y), at: Date().timeIntervalSince1970,
            spans: sofar.spans, index: rows.firstIndex { $0.id == mark.id }
        ).encoded
    }

    /// Lets this hour's place go.
    private func forget() {
        if HourPlace.decode(kept)?.page == page { kept = "" }
    }

    /// Once the hour is composed again, stands the top-most row held that is still in it where it stood.
    private func restore(_ scroll: ScrollViewProxy) {
        guard let was = held else { return }
        held = nil
        let ids = rows.map(\.id)
        // The office reads the same in this form (the Martyrology away from Prime): nothing moved.
        guard ids != was.ids else { return }
        let present = Set(ids)
        guard let mark = was.marks.first(where: { present.contains($0.id) }) else { return }
        // Once the new rows are laid out.
        DispatchQueue.main.async { scroll.scrollTo(mark.id, anchor: mark.anchor) }
    }

    /// The page's rows. Each block's space depends on the one before it, across sections.
    private var rows: [Row] {
        var out: [Row] = []
        var prev: BlockView?
        var afterClosed = false
        var afterOpen = false
        for ((i, section), key) in zip(view.sections.enumerated(), sectionKeys(view.sections)) {
            if section.collapsible {
                // A section new to this form opens as the hour's sections open.
                let expanded = open[key] ?? SessionPrayers.opens(view.hour, section.label)
                out.append(.toggle(section: key, label: section.label, open: expanded, atTop: out.isEmpty))
                prev = nil
                afterClosed = !expanded
                afterOpen = expanded
                if !expanded { continue }
            }
            // How many blocks of each make this section has had, so that two alike differ.
            var made: [String: Int] = [:]
            for (j, block) in section.blocks.enumerated() {
                let heading = block.kind == .heading
                let space: Space
                if prev != nil {
                    space = block.space
                } else if afterClosed {
                    // Under a closed section's label: its own space, at most a group's.
                    space = spaceLines(space: block.space) < spaceLines(space: .group) ? block.space : .group
                } else if afterOpen {
                    // An open section's label holds the space below itself.
                    space = .none
                } else {
                    space = heading ? .bind : .none
                }
                afterClosed = false
                afterOpen = false
                // Between the office's parts, one small painted cross: before each heading of the
                // office's own (the web's `.elements > .section-heading`), the Hymn's and the
                // Chapter's included, but the page's first.
                let part = (heading || block.kind == .commemorationHeading) && !section.collapsible
                let id = hourBlockID(block, section: key, counts: &made)
                out.append(.block(BlockAt(section: i, block: j), block, id: id, space: space, cross: part && !out.isEmpty))
                prev = block
            }
        }
        return out
    }
}

/**
 * How far the reader has come through the office, as the web's `.hour-scroll-progress`: nothing
 * while the band, header and title pass, then the office as it reaches the top of the screen,
 * and all of it once the office's end reaches the bottom; the hour's ending keeps it full. Each
 * row reports where it stands as it is laid out; rows not yet laid out are taken at the average
 * height of those that have been.
 */
@Observable
final class Reading {
    /// The scroll view's coordinates, from the top of the screen below the status bar.
    static let space = "hour"
    /// The hour's ending's id among the rows' (theirs hold a `|`, or begin "toggle ").
    static let ending = "ending"
    /// How far below the screen's top a row may stand and still be the one at the top: under a point.
    static let atTop: CGFloat = 0.5
    /// How much of the office has passed, from 0 to 1; the only thing the hairline watches.
    private(set) var ratio: CGFloat = 0
    /// The office's rows in number; the ending stands at this index. A section opened or closed
    /// moves every row after it, so the heights are learned again.
    @ObservationIgnored var rows = 0 {
        didSet { if rows != oldValue { heights = [:] } }
    }
    @ObservationIgnored var viewport: CGSize = .zero {
        didSet { if viewport.width != oldValue.width { heights = [:] }; update() }
    }
    /// Each row's height as last laid out, by index; and where those on screen now stand, by the
    /// row's id, so a row leaving never clears the place of one that has taken its index.
    @ObservationIgnored private var heights: [Int: CGFloat] = [:]
    /// Called when `contentTop` changes, so VoiceOver and programmatic scrolls immediately restore wake.
    @ObservationIgnored var onMove: (() -> Void)?
    /// Where the list's top stands on screen: minus how far it has scrolled.
    @ObservationIgnored var contentTop: CGFloat = 0 {
        didSet {
            guard contentTop != oldValue else { return }
            moved = Date()
            onMove?()
            update()
        }
    }
    /// When the page last moved, by any hand: the reader's, VoiceOver's or the page's own; the
    /// screen's idle clock (HourScreen's `keepAwake`).
    @ObservationIgnored var moved = Date()
    /// When the cross that ends the hour came wholly onto the screen, while it stays there.
    @ObservationIgnored private(set) var endSeen: Date?
    /// How long the screen stays on with the closing cross wholly shown, and anywhere else, after
    /// the page last moved (app.js's WAKE_END_MS and WAKE_IDLE_MS, Android's WAKE_END_MS and
    /// WAKE_IDLE_MS).
    static let wakeEnd: TimeInterval = 180
    static let wakeIdle: TimeInterval = 600

    /// Whether the screen stays on at `now`: until three minutes after the closing cross came
    /// wholly onto the screen, or after the page last moved if later, while it stays there; or
    /// ten minutes after the page last moved anywhere.
    func keepsAwake(at now: Date) -> Bool {
        if endMarkShown, let endSeen {
            return now.timeIntervalSince(max(moved, endSeen)) < Reading.wakeEnd
        }
        return now.timeIntervalSince(moved) < Reading.wakeIdle
    }
    @ObservationIgnored private var frames: [String: (row: Int, frame: CGRect)] = [:]
    /// Where the cross that ends the hour stands in the ending, from its top, and its size; and
    /// whether it stands wholly on the screen now, for its leaf.
    @ObservationIgnored var endMark: (top: CGFloat, size: CGFloat) = (top: 0, size: .infinity) {
        didSet { update() }
    }
    private(set) var endMarkShown = false

    func place(_ id: String, at row: Int, _ frame: CGRect?) {
        if let frame {
            frames[id] = (row: row, frame: frame)
            heights[row] = frame.height
        } else {
            frames[id] = nil
        }
        update()
    }

    /// The office's rows on screen now, by id, and where each stands, top-most first.
    func shownRows() -> [(id: String, frame: CGRect)] {
        frames.filter { $0.value.row < rows && $0.value.frame.maxY > 0 && $0.value.frame.minY < viewport.height }
            .sorted { $0.value.frame.minY < $1.value.frame.minY }
            .map { (id: $0.key, frame: $0.value.frame) }
    }

    /// The rows on screen now, and whether the office's ending is.
    func onScreen() -> (rows: [Int], ending: Bool) {
        let shown = frames.values.filter { $0.frame.maxY > 0 && $0.frame.minY < viewport.height }.map { $0.row }
        return (shown.filter { $0 < rows }, shown.contains(rows))
    }

    /// Whether a mark from `from`, `size` tall, lies wholly between the screen's top (0) and `foot`.
    static func whollyShown(from: CGFloat, size: CGFloat, foot: CGFloat) -> Bool {
        from >= 0 && from + size <= foot
    }

    private func update() {
        let now = read()
        ScreenshotGeometry.note("hour.reading", "ratio \(now), rows \(rows), frames \(frames.count), heights \(heights.count), viewport \(viewport)")
        // Where the rows on screen stand, to the bit, and the list's own top (minus the scroll
        // offset): two launches whose shots differ by a hair say which moved (#948).
        if ScreenshotGeometry.on {
            let shown = shownRows().map { "\($0.id) \(exact($0.frame.minY))+\(exact($0.frame.height))" }
            ScreenshotGeometry.note("hour.rows", "content top \(exact(contentTop)); " + shown.joined(separator: ", "))
        }
        if abs(now - ratio) > 0.0005 || (now != ratio && (now == 0 || now == 1)) { ratio = now }
        let mark = frames[Reading.ending].map { $0.frame.minY + endMark.top }
        let shown = mark.map { Reading.whollyShown(from: $0, size: endMark.size, foot: viewport.height) } ?? false
        if shown != endMarkShown { endMarkShown = shown }
        if !shown {
            endSeen = nil
        } else if endSeen == nil {
            endSeen = Date()
        }
    }

    private func read() -> CGFloat {
        let end = rows
        guard end > 0 else { return 0 }
        let bottom = viewport.height
        let ending = frames[Reading.ending]?.frame
        if let ending, ending.minY <= bottom { return 1 }
        // The row at the screen's top: a row stood there by `scrollTo` can land a fraction of a
        // point below it, which is still at the top (#891).
        guard let top = frames.values.filter({ $0.frame.minY <= Reading.atTop }).max(by: { $0.row < $1.row }), top.row < end else { return 0 }
        let known = (0..<end).compactMap { heights[$0] }
        let average = known.isEmpty ? 1 : known.reduce(0, +) / CGFloat(known.count)
        func height(_ i: Int) -> CGFloat { heights[i] ?? average }
        let passed = (0..<top.row).reduce(0) { $0 + height($1) } - top.frame.minY
        // Once the ending is in sight its distance is known exactly.
        let left = ending.map { $0.minY - bottom } ?? ((0..<end).reduce(0) { $0 + height($1) } - bottom - passed)
        return passed + left <= 0 ? 1 : min(1, max(0, passed / (passed + left)))
    }
}

/**
 * The hour's rows: lazily, as a reader has them, or all laid out at once for a screenshot opened
 * at an anchor (`-anchor`). A lazy list scrolled straight to a row far down stands it where the
 * heights guessed for the rows above leave it, a fraction of a pixel that changes from launch to
 * launch with how many of them were laid out, and its text draws a hair apart from one launch to
 * the next (#948: the probe, ios.yml probe=N, found the list's top at -6350 or -6386.333 points
 * and the Hymn heading 0.029 or 0.092 points below the screen's top). With every row laid out the
 * rows above have their real heights, and the row lands on the same fraction every time.
 */
private struct HourStack<Content: View>: View {
    let eager: Bool
    @ViewBuilder let content: Content

    var body: some View {
        if eager {
            VStack(spacing: 0) { content }
        } else {
            LazyVStack(spacing: 0) { content }
        }
    }
}

/// Whether this launch is a screenshot opened at an anchor (apps/ios/screenshots.sh's -anchor).
private let anchoredShot = UserDefaults.standard.string(forKey: "anchor") != nil

/// Every digit a CGFloat holds, for the screenshots' geometry notes.
private func exact(_ v: CGFloat) -> String { String(format: "%.6f", Double(v)) }

extension View {
    /// A programmatic scrollTo never enters the interacting phase. On iOS 17,
    /// observe the vertical drag alongside the scroll view's own gesture.
    @ViewBuilder
    func onReaderScroll(_ action: @escaping () -> Void) -> some View {
        if #available(iOS 18.0, *) {
            onScrollPhaseChange { _, phase in
                if phase == .interacting { action() }
            }
        } else {
            simultaneousGesture(DragGesture().onChanged { value in
                if abs(value.translation.height) > abs(value.translation.width) { action() }
            })
        }
    }
}

private extension View {
    /// Reports the place on screen of this row, `id`, the `row`th, to `reading`, and its leaving.
    func read(_ id: String, at row: Int, into reading: Reading) -> some View {
        onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Reading.space)) } action: { reading.place(id, at: row, $0) }
            .onDisappear { reading.place(id, at: row, nil) }
    }
}

/**
 * The frame of a first-class day's hour, as the web's `.rank-first-class`: a thin double line in
 * the lining down each side, from the hour's title (`top` below the page's head) to 20pt above
 * the epilogue (`bottom` from the page's foot), where the consecration cross closes the hour. On
 * a phone the lines stand 5pt from the screen's edges and the text gives them 12pt; on a wide
 * screen they stand 40pt outside the measure, as the web's from 920px.
 */
private struct FirstClassFrame: View {
    let top: CGFloat
    let bottom: CGFloat
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        Canvas { ctx, size in
            let height = size.height - top - bottom
            guard height > 0 else { return }
            let side = size.width < m.px(frameClear) ? m.px(5) : (size.width - m.px(measure)) / 2 - m.px(24)
            let ink = GraphicsContext.Shading.color(p.lining.opacity(0.6))
            for x in [side, size.width - side - 3] {
                ctx.fill(Path(CGRect(x: x, y: top, width: 1, height: height)), with: ink)
                ctx.fill(Path(CGRect(x: x + 2, y: top, width: 1, height: height)), with: ink)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// Where the cross that ends the hour stands in the epilogue, and its size.
private let endCrossTop: CGFloat = 26.4
private let endCrossSize: CGFloat = 40

/**
 * The consecration cross that ends the hour, in the lining, and its leaf over it: gilt from the
 * first paint, or coming up evenly by its opacity alone over `Tempo.gild` in the visit that marks
 * the hour prayed, and laid at once under Reduce Motion.
 */
private struct EndCross: View {
    let leaf: EndLeaf
    let endsWithAlleluia: Bool
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m
    @Environment(\.ornament) private var o
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The leaf's opacity once it has gilded in front of the reader.
    @State private var gold: Double?

    var body: some View {
        let size = m.px(endCrossSize)
        HStack(spacing: m.px(12)) {
            if endsWithAlleluia { GiltPoint() }
            ZStack {
                PaintedMark(.consecration, size: size, color: p.lining)
                Crown(size: size, ink: o.flat, shading: endLeafShading(o, dark: p.dark, size: size))
                    .opacity(gold ?? (leaf == .gilt ? 1 : 0))
            }
            if endsWithAlleluia { GiltPoint() }
        }
        .accessibilityHidden(true)
        .onChange(of: leaf) { _, now in
            if now == .gilding { withAnimation(reduceMotion ? nil : Tempo.gild.animation) { gold = 1 } }
        }
        // Laid out again (scrolled away and back) after it has gilded, it stands gilt.
        .onAppear { if leaf == .gilding { gold = 1 } }
    }
}

/// Where the prayer's text steps up to 21px, and by how much (the web's `.elements` from 920px).
private let widePrayerFrom: CGFloat = 920
private let widePrayerStep: CGFloat = 1.05

/// The width from which a first-class frame stands clear of the measure: room for 40pt outside the text each side.
private let frameClear: CGFloat = measure + 80

/**
 * The gold hairline across the top, in the season's ornament gold. The band scrolls away with
 * the page here, so the line runs along the screen's top edge, above the status bar: just below
 * it the line would strike through the text passing under the bar. On a screen with rounded
 * corners it runs between them, so its first and last stretches are not lost behind the curve
 * (as the Android app's, which reads the corners from the system).
 */
private struct ProgressHairline: View {
    let reading: Reading
    @Environment(\.ornament) private var o

    var body: some View {
        GeometryReader { geo in
            let clear = cornerReach(at: 1)
            let span = max(0, geo.size.width - 2 * clear)
            Rectangle().fill(o.flat).frame(width: span * reading.ratio).offset(x: span > 0 ? clear : 0)
        }
        .frame(height: 2)
        .allowsHitTesting(false)
        .accessibilityElement()
        .accessibilityLabel("Progress through the prayer text")
        .accessibilityValue("\(Int((reading.ratio * 100).rounded())) percent")
    }
}

/**
 * How far in from each side a screen's rounded top corner reaches, `y` points below its top edge.
 * iOS does not give the corners' radius, but on every iPhone and iPad with rounded corners it is
 * close to the deepest of the window's safe-area insets (the status bar's in portrait, the
 * sensor housing's in landscape), from 39pt to 62pt on a phone; a screen whose insets are no
 * deeper than the old 20pt status bar has square corners.
 */
@MainActor
private func cornerReach(at y: CGFloat) -> CGFloat {
    let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
    let window = windows.first(where: \.isKeyWindow) ?? windows.first
    guard let insets = window?.safeAreaInsets else { return 0 }
    let r = max(insets.top, insets.left, insets.right)
    guard r > 20, y < r else { return 0 }
    return r - (r * r - (r - y) * (r - y)).squareRoot()
}

/// The hour's title, framed; the day; and the date and prayer-form controls.
private struct HourTitle: View {
    let view: HourView
    let date: CivilDate
    /// The page's width, for the web's 540px step in the date picker's navigation.
    let pageWidth: CGFloat
    let atTop: () -> Bool
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var ornament
    @Environment(\.metrics) private var m
    @Environment(\.wide) private var wide
    @State private var picking = false
    @Environment(\.reveal) private var reveal
    @Environment(\.readerActivity) private var readerActivity
    @State private var choosing = false
    @State private var reading = false

    private static let key = readingKey()

    var body: some View {
        let title = view.title.uppercased()
        let style = Scale.hourTitle
        let font = style.uiFont(m)
        // The rules take the title's width, at least 24rem (the measure, on a phone), as the web's h1.
        let titleWidth = ProseLayout.advance(title, font) + style.tracking * m.type * CGFloat(title.count) + 2 * m.px(20.8)
        VStack(spacing: 0) {
            VStack(spacing: 0) {
                // The hour's sign is set into the title's upper rule, the rule itself its line; the
                // day's colour reaches the lower one's lozenge.
                // One height whatever the sign (the web's 1.05rem headpiece), so the title stands
                // at the same place on every hour.
                // A bare hour's headpiece carries no sun or moon, and the rule closes over the
                // place where it stood; the little hours keep their cross, the one sign that is
                // not an image.
                let sign = HourSign(hour: view.hour)
                let signless = view.bare && sign != .cross
                FirstLight(date: date, hour: view.hour, enabled: !view.bare, atTop: atTop) { light in
                    ZStack {
                        DoubleRule(gap: signless ? 0 : 40, heavy: true, welcome: light)
                        if !signless {
                            TitleSign(sign: sign)
                                .brightness(0.28 * Double(light?.glow ?? 0))
                                .shadow(color: ornament.hi.opacity(0.45 * Double(light?.glow ?? 0)), radius: 12)
                        }
                    }
                    .frame(height: m.px(16.8))
                }
                // In the web's h1 box: its 39.68px line, its 10.8px padding over the headpiece's
                // -11.4px margin above, and its 3.2px padding over the rule's 3px below (the rule
                // here is 9pt with its lines about the middle, so 3pt of that padding is in it).
                Text(title).typeInLineBox(style).foregroundStyle(p.text)
                    .multilineTextAlignment(.center)
                    .padding(.top, m.px(10.8 - 11.4))
                    .padding(.bottom, m.px(3.2 + 1.5 - 4.5))
                    .padding(.horizontal, m.px(20.8))
                    .accessibilityLabel(view.title)
                    .accessibilityAddTraits(.isHeader)
                    .accessibilityHeading(.h1)
                DoubleRule(lozengeColor: titleColor(view.color, p))
            }
            .frame(maxWidth: max(m.px(384), titleWidth))
            // The date and the season share one muted line when they fit, parted by a middot bound
            // to the date by a no-break space; when large type wraps them onto two centred lines,
            // the dot drops away rather than stranding at the end of the first line (Android's MetaLine).
            let space = ProseLayout.advance(" ", Scale.meta.uiFont(m))
            let datePart = Button(action: togglePicker) {
                Text(view.dateLabel).typeInLineBox(Scale.meta).foregroundStyle(picking ? p.accent : p.muted).multilineTextAlignment(.center)
            }
            .buttonStyle(Quiet())
            .accessibilityLabel(view.dateLabel)
            .accessibilityHint("Changes the date")
            .accessibilityValue(picking ? "Expanded" : "Collapsed")
            VStack(spacing: 0) {
                if !view.dateLabel.isEmpty && !view.seasonLabel.isEmpty {
                    ViewThatFits(in: .horizontal) {
                        HStack(alignment: .firstTextBaseline, spacing: 0) {
                            datePart.fixedSize(horizontal: true, vertical: false)
                            Text("\u{00a0}·").typeInLineBox(Scale.meta).foregroundStyle(p.muted)
                                .padding(.trailing, space)
                                .fixedSize()
                                .accessibilityHidden(true)
                            seasonPart(view.seasonLabel).fixedSize(horizontal: true, vertical: false)
                        }
                        VStack(spacing: 0) {
                            datePart
                            seasonPart(view.seasonLabel)
                        }
                    }
                } else if !view.dateLabel.isEmpty {
                    datePart
                } else if !view.seasonLabel.isEmpty {
                    seasonPart(view.seasonLabel)
                }
                if !view.feast.isEmpty {
                    if !view.feastId.isEmpty {
                        Button { model.open(.feast(view.feastId)) } label: {
                            Text(view.feast).typeInLineBox(Scale.dayName).foregroundStyle(p.text)
                                .multilineTextAlignment(.center)
                        }
                        .buttonStyle(Quiet())
                        .padding(.top, m.px(1.9))
                        .accessibilityHint("About this feast")
                    } else if let dg = dayNameGloss(name: view.feast) {
                        GlossMark(gloss: dg, label: view.feast, reaches: false) {
                            Text(view.feast).typeInLineBox(Scale.dayName).foregroundStyle(p.text)
                                .multilineTextAlignment(.center)
                        }
                        .padding(.top, m.px(1.9))
                    } else {
                        Text(view.feast).typeInLineBox(Scale.dayName).foregroundStyle(p.text)
                            .multilineTextAlignment(.center)
                            .padding(.top, m.px(1.9))
                    }
                }
            }
            // The date and the day in their line boxes (`.hour-meta`), 4px under the h1's rule:
            // the rule's 9pt frame holds 3pt of it below its lines.
            .padding(.top, m.px(4 + 1.5 - 4.5))
            if date != model.today {
                Button { model.open(.hour(model.today, view.hour)) } label: {
                    Text("Go to today").type(TextStyle(size: 16, line: 25.6, tracking: 1.28, smallCaps: true)).foregroundStyle(p.accent)
                        .goldUnderline(true, p.goldLine)
                        .frame(minHeight: max(44, m.px(44)))
                }
                .buttonStyle(Quiet())
                .padding(.top, m.px(5.6))
            }
            // In home's foot letter, kept to one line each: Prayer form and How to read sit side by
            // side and wrap cleanly onto two centred lines when narrow or at large Dynamic Type.
            MetaLine(space: m.px(4)) {
                Disclosure(label: "Prayer form:", open: choosing, value: prayerForms.first { $0.value == model.form }?.label, style: Scale.smallCapsControl, upper: false) {
                    readerActivity()
                    withAnimation(disclosing(!choosing)) {
                        choosing.toggle()
                        picking = false
                        reading = false
                    } completion: {
                        if choosing { reveal("disclosed") }
                    }
                }
                Disclosure(label: Self.key.label, open: reading, style: Scale.smallCapsControl, upper: false) {
                    readerActivity()
                    withAnimation(disclosing(!reading)) {
                        reading.toggle()
                        choosing = false
                        picking = false
                    } completion: {
                        if reading { reveal("disclosed") }
                    }
                }
            }
            // 5.6px under the day (`.hour-meta`'s margin), or 8px under "Go to today" (the notice's).
            .padding(.top, m.px(date != model.today ? 8 : 5.6))
            if picking {
                DayPicker(shown: date, today: model.today, centred: pageWidth > 540, offersToday: false) { d in
                    picking = false
                    model.open(.hour(d, view.hour))
                }
                .id("disclosed")
                .transition(.unfold)
            }
            if choosing {
                FormChooser(form: model.form) { f in
                    let changed = f != model.form
                    // The prayers change once the chooser has folded away, so the reader's place is
                    // held where the rows then stand, not where they stood below the open chooser.
                    withAnimation(disclosing(false)) { choosing = false } completion: { model.chooseForm(f) }
                    // VoiceOver hears that the prayers changed, as the web's status line says it;
                    // a moment later, so the chooser folding away does not cut it short.
                    if changed, let phrase = prayerForms.first(where: { $0.value == f })?.phrase {
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                            UIAccessibility.post(notification: .announcement, argument: "Prayers updated. \(phrase).")
                        }
                    }
                }
                .id("disclosed")
                .transition(.unfold)
            }
            if reading {
                ReadingKeyPanel(key: Self.key) {
                    reading = false
                    model.open(.about)
                }
                .id("disclosed")
                .transition(.unfold)
            }
            Hairline(color: p.lining.opacity(0.3)).padding(.top, m.px(7.2))
        }
        .padding(.top, m.px(17.6))
        .measured(m)
        .accessibilityElement(children: .contain)
    }

    @ViewBuilder
    private func seasonPart(_ part: String) -> some View {
        if let sg = seasonGloss(label: part) {
            GlossMark(gloss: sg, label: part, reaches: false) {
                Text(part).typeInLineBox(Scale.meta).foregroundStyle(p.muted).multilineTextAlignment(.center)
            }
        } else {
            Text(part).typeInLineBox(Scale.meta).foregroundStyle(p.muted).multilineTextAlignment(.center)
                .accessibilityLabel(part)
        }
    }

    /// The header's date opens and closes the date picker, closing the other header disclosures.
    private func togglePicker() {
        readerActivity()
        withAnimation(disclosing(!picking)) {
            picking.toggle()
            choosing = false
            reading = false
        } completion: {
            // Once unfolded, as Android waits on the transition rather than a clock.
            if picking { reveal("disclosed") }
        }
    }
}

/// In-hour "How to read" legend panel (matches web's `.reading-key-panel`).
private struct ReadingKeyPanel: View {
    let key: ReadingKeyView
    let onAbout: () -> Void
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        let desc = TextStyle(size: 14.1, line: 20.4)
        VStack(alignment: .leading, spacing: 0) {
            Text(key.title.uppercased())
                .type(.label(11.2, 0.1))
                .foregroundStyle(p.muted)
                .padding(.bottom, m.px(8.8))
                .accessibilityLabel(key.title)
                .accessibilityAddTraits(.isHeader)
                .accessibilityHeading(.h2)
            Hairline(color: p.border)
            ForEach(Array(key.items.enumerated()), id: \.offset) { i, item in
                if i > 0 { Hairline(color: p.surfaceEdge) }
                HStack(alignment: .firstTextBaseline, spacing: m.px(12)) {
                    markView(item)
                        .frame(width: m.px(82), alignment: .leading)
                    Text(item.text)
                        .type(desc)
                        .foregroundStyle(p.text)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.vertical, m.px(8.3))
                .padding(.horizontal, m.px(3.2))
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("\(item.spoken): \(item.text)")
            }
            Hairline(color: p.border)
            Button(action: onAbout) {
                (Text(key.footBefore).foregroundColor(p.muted)
                    + Text(key.footLink).foregroundColor(p.accent).underline(true, color: p.goldLine)
                    + Text(key.footAfter).foregroundColor(p.muted))
                    .type(TextStyle(size: 12.8, line: 19.2))
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            }
            .buttonStyle(Quiet())
            .padding(.top, m.px(10.4))
            .accessibilityLabel("\(key.footBefore)\(key.footLink)\(key.footAfter)")
            .accessibilityHint("Opens About the Office")
        }
        .frame(maxWidth: m.px(384))
        .padding(.top, m.px(10))
        .padding(.bottom, m.px(8))
    }

    @ViewBuilder
    private func markView(_ item: ReadingKeyItemView) -> some View {
        switch item.style {
        case "rubric":
            Text(item.mark).type(TextStyle(size: 14.1, line: 20.4, italic: true)).foregroundStyle(p.rubric).fixedSize()
        case "titulus":
            Text(item.mark).type(TextStyle(size: 14.1, line: 20.4, tracking: 1.1, smallCaps: true)).foregroundStyle(p.titulus).fixedSize()
        case "unsaid":
            Text(item.mark).type(TextStyle(size: 14.1, line: 20.4)).foregroundStyle(p.unsaid).fixedSize()
        case "psalm":
            let parts = item.mark.split(separator: " ", maxSplits: 1)
            let primary = String(parts.first ?? "")
            let secondary = parts.count > 1 ? " " + String(parts[1]) : ""
            (Text(primary).foregroundColor(p.titulus)
                + Text(secondary).font(Font(garamond(11.8 * m.type, lining: true))).foregroundColor(p.muted))
                .type(TextStyle(size: 14.1, line: 20.4, lining: true))
                .fixedSize()
        default:
            Text(item.mark).type(TextStyle(size: 14.1, line: 20.4)).foregroundStyle(p.text).fixedSize()
        }
    }
}

/**
 * A line of the hour's date, day and season (`.hour-meta-part`), each kept whole: as many to a line
 * as fit, centred, so a line breaks between parts and never inside one, unless a part alone is
 * wider than the line, which then wraps within itself. `space` follows each part's separator. The feast
 * page's rank line is set the same.
 */
struct MetaLine: Layout {
    let space: CGFloat

    private typealias Row = (items: [(index: Int, size: CGSize)], width: CGFloat, height: CGFloat)

    private func arrange(_ width: CGFloat, _ subviews: Subviews) -> [Row] {
        var rows: [Row] = []
        var row: Row = (items: [], width: 0, height: 0)
        for (i, view) in subviews.enumerated() {
            var size = view.sizeThatFits(.unspecified)
            if size.width > width { size = view.sizeThatFits(ProposedViewSize(width: width, height: nil)) }
            let next = row.items.isEmpty ? size.width : row.width + space + size.width
            if next > width && !row.items.isEmpty {
                rows.append(row)
                row = (items: [(index: i, size: size)], width: size.width, height: size.height)
            } else {
                row = (items: row.items + [(index: i, size: size)], width: next, height: max(row.height, size.height))
            }
        }
        if !row.items.isEmpty { rows.append(row) }
        return rows
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = arrange(proposal.width ?? .infinity, subviews)
        return CGSize(width: rows.map { $0.width }.max() ?? 0, height: rows.reduce(0) { $0 + $1.height })
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        // Arranged at the width it was measured at, so the lines break where they were measured.
        for row in arrange(proposal.width ?? bounds.width, subviews) {
            var x = bounds.midX - row.width / 2
            for item in row.items {
                subviews[item.index].place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(item.size))
                x += item.size.width + space
            }
            y += row.height
        }
    }
}

/**
 * After the prayer: the consecration cross the hour ends on, the other hours, and the foot, with
 * the report line under its colophon. The wall's field shows only below the hour navigation: the
 * Apse vault by night, the Nave's powdering by day.
 */
private struct Epilogue: View {
    let leaf: EndLeaf
    let endsWithAlleluia: Bool
    let previous: String?
    let next: String?
    let morrow: String?
    let reportUrl: String
    let date: CivilDate
    /// Whether the vault keeps its stars; a veiled bare hour's does not.
    var lit: Bool = true
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m
    @Environment(\.wide) private var wide
    @Environment(\.openURL) private var openURL

    var body: some View {
        VStack(spacing: 0) {
            EndCross(leaf: leaf, endsWithAlleluia: endsWithAlleluia)
                .padding(.top, m.px(endCrossTop))
            Continuation(
                previousLabel: "Previous hour",
                previous: previous.map(hourLabel),
                onPrevious: { if let previous { model.open(.hour(date, previous)) } },
                middle: "All hours",
                onMiddle: { model.open(.home(date)) },
                nextLabel: morrow == nil ? "Next hour" : "Tomorrow",
                next: (next ?? morrow).map(hourLabel),
                onNext: {
                    if let next { model.open(.hour(date, next)) } else if let morrow { model.open(.hour(date.adding(days: 1), morrow)) }
                },
                ruled: true
            )
            .measured(m)
            .padding(.top, m.px(83.2))
            // The field is phased from the seam where the ending's air (3.25rem) meets the footer.
            // By night it fades in over the first rem and thins down the footer.
            let air = m.px(52)
            // A full thumb's height to tap the report line on a phone, the line centred in it: the
            // web's link grows its line box so, and the foot with it.
            let reach = wide ? 0 : max(0, (44 - 18.9 * m.type) / 2)
            Footer(gap: 52 + 53.6, reserve: true) {
                Button {
                    if let url = URL(string: reportUrl) { openURL(url) }
                } label: {
                    (Text("Spotted an error on this page? ") + Text("Report a problem").foregroundColor(p.accent).underline())
                        .type(Scale.small.sized(11.84, line: 18.9))
                        .foregroundStyle(p.muted)
                        .multilineTextAlignment(.center)
                        .padding(.vertical, reach)
                }
                .buttonStyle(Quiet())
                .accessibilityHint("Opens the report form in your browser")
                .measured(m)
                .reserve(p.bg, m)
                .padding(.top, m.px(4.8))
            }
            .background(
                WallField(seam: air, lit: lit, sky: true) { h, dark in
                    let seam = air / h
                    return dark
                        ? [(0, 0), (m.px(16) / h, 1), (seam + 0.45 * (1 - seam), 1), (seam + 0.8 * (1 - seam), 0.5), (1, 0.25)]
                        : [(0, 1), (1, 1)]
                }
            )
        }
    }
}
