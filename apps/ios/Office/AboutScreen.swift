import SwiftUI
import UIKit

/// The About page's words, as the web's /about sets them (presentation::about): read once, as they never change.
let aboutPage: AboutView = about()

/// Where a link on the About page leads: a page of the app, or the browser.
enum AboutLink: Equatable {
    case ordo
    case reminders
    case web(URL)
}

/**
 * The page an About link's target opens: the site's own paths map to the app's pages, except
 * the privacy policy, which lives only on the site the beacons go to.
 */
func aboutLink(_ target: String, defaults: UserDefaults = .standard) -> AboutLink? {
    switch target {
    case "/calendar": return .ordo
    case "/reminders": return .reminders
    case "/privacy": return Usage.siteURL("/privacy", defaults: defaults).map(AboutLink.web)
    default: return target.hasPrefix("https://") ? URL(string: target).map(AboutLink.web) : nil
    }
}

/// Width from which About sets the Horologium, hours and invitation as a right rail beside the prose.
private let aboutRailFrom: CGFloat = 840

struct AboutPage: View {
    @EnvironmentObject private var model: AppModel
    @State private var course: (year: Int32, months: [CourseMonthView])?

    var body: some View {
        let year = model.today.year
        AboutScreen(view: aboutPage, course: course?.year == year ? course?.months : nil)
            .screenshotReady(.about, ready: course?.year == year && model.snapshotAnchor != "horologium")
            .background(PlasterWall())
            .toolbar(.hidden, for: .navigationBar)
            .task(id: year) {
                if case let .success(months) = await compose({ try Office.core.get().ordoCourse(year: year) }), !Task.isCancelled {
                    course = (year, months)
                }
            }
    }
}

/// The table's hours with today's times by the sun ("sunrise · 6:48 am") in place of their
/// own, when `sun` has them; Compline, and every hour while the sun does not time them, keep theirs.
func aboutSunPeriods(_ periods: [AboutPeriodView], sun: [String: (hour: Int, minute: Int)]?) -> [AboutPeriodView] {
    guard let sun else { return periods }
    var civil = Calendar(identifier: .gregorian)
    civil.timeZone = .current
    return periods.map { period in
        AboutPeriodView(label: period.label, hours: period.hours.map { h -> AboutHourView in
            guard let t = sun[h.hour],
                  let date = civil.date(from: DateComponents(year: 2026, month: 1, day: 1, hour: t.hour, minute: t.minute))
            else { return h }
            let time = aboutSunTime(hour: h.hour, clock: date.formatted(date: .omitted, time: .shortened))
            if time.isEmpty { return h }
            return AboutHourView(hour: h.hour, name: h.name, gloss: h.gloss, time: time, angle: h.angle, night: h.night, sign: h.sign, comingSoon: h.comingSoon)
        })
    }
}

/**
 * About the Office, set as the web's `/about`: the feast page's painted frontispiece head, an
 * illuminated drop-cap introduction, the interactive Horologium over an open hand-ruled hours
 * directory, a live miniature office specimen and ruled key in Reading the page, chronological
 * marginalia, and the current year's liturgical color ribbon in The Ordo.
 */
struct AboutScreen: View {
    let view: AboutView
    var course: [CourseMonthView]? = nil
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m
    @Environment(\.openURL) private var openURL

    @State private var selection = HorologiumSelection()
    @State private var exploringHours = false
    @State private var specimenForm = "private"
    @State private var litKey: String?
    @State private var selectedColor: String?
    /// The table's hours with today's times by the sun, while the reminders follow it; nil keeps
    /// the page's own. Read again when the day turns or a new place is read.
    @State private var sunPeriods: [AboutPeriodView]?
    @ObservedObject private var location = PhoneLocation.shared

    /// The hour it is now, as home has it (`presentation::about`): nil only if the core refuses the date.
    private var now: AboutNow? { try? aboutNow(today: model.today, clockHour: Int32(model.clockHour)) }

    var body: some View {
        let now = self.now
        let currentHour = now?.current ?? ""
        let verse = view.blocks.first { $0.kind == "verse" }
        let intro = view.blocks.first { $0.kind == "intro" }?.text ?? ""
        let parsed = partitionAboutBlocks(view.blocks)
        let periods = sunPeriods ?? view.periods

        GeometryReader { geo in
            let wide = geo.size.width >= aboutRailFrom
            ScrollViewReader { scroll in
                ScrollView {
                    VStack(spacing: 0) {
                        SiteHeader()
                        Group {
                            if wide {
                                VStack(alignment: .leading, spacing: 0) {
                                    AboutHead(
                                        kicker: view.kicker,
                                        title: view.title,
                                        verseText: verse?.text ?? "",
                                        verseCite: verse?.cite ?? "",
                                        wide: true
                                    )
                                    HStack(alignment: .top, spacing: 51) {
                                        VStack(alignment: .leading, spacing: 0) {
                                            introBlock(intro)
                                            proseSections(parsed.sections)
                                        }
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        VStack(alignment: .leading, spacing: 0) {
                                            hoursColumn(parsed: parsed, periods: periods, current: currentHour)
                                            doorBlock(now: now, fillWidth: true)
                                        }
                                        .frame(width: min(376, geo.size.width * 0.36), alignment: .leading)
                                    }
                                    .padding(.top, m.px(8))
                                }
                                .frame(maxWidth: 1024)
                                .padding(.horizontal, 24)
                                .frame(maxWidth: .infinity)
                            } else {
                                VStack(alignment: .leading, spacing: 0) {
                                    AboutHead(
                                        kicker: view.kicker,
                                        title: view.title,
                                        verseText: verse?.text ?? "",
                                        verseCite: verse?.cite ?? "",
                                        wide: false
                                    )
                                    introBlock(intro)
                                    hoursColumn(parsed: parsed, periods: periods, current: currentHour)
                                        .padding(.top, m.px(10))
                                        .id("horologium")
                                        .padding(.top, m.px(12))
                                    proseSections(parsed.sections)
                                    doorBlock(now: now, fillWidth: false)
                                }
                                .measured(m)
                            }
                        }
                        .padding(.top, m.px(18))
                        Footer()
                    }
                }
                .onChange(of: course != nil, initial: true) { _, ready in
                    guard ready, model.snapshotAnchor == "horologium" else { return }
                    if wide {
                        ScreenshotReady.mark(.about, in: model)
                        return
                    }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
                        scroll.scrollTo("horologium", anchor: .top)
                        DispatchQueue.main.async {
                            scroll.scrollTo("horologium", anchor: .top)
                            ScreenshotReady.mark(.about, in: model)
                        }
                    }
                }
            }
            .scrollDisabled(exploringHours)
        }
        .task(id: "\(model.today.year)-\(model.today.month)-\(model.today.day) \(location.revision)") { readSun() }
        // A paragraph's links open the app's own pages, or the browser.
        .environment(\.openURL, OpenURLAction { url in
            switch aboutLink(url.absoluteString) {
            case .ordo?:
                let t = model.today
                model.open(.ordo(year: Int(t.year), month: Int(t.month), day: Int(t.day)))
                return .handled
            case .reminders?:
                model.open(.reminders)
                return .handled
            case let .web(site)?:
                openURL(site)
                return .handled
            case nil:
                return .discarded
            }
        })
    }

    /// Today's times by the sun at the place kept, for `model.today` (its local noon).
    private func readSun() {
        let t = model.today
        var civil = Calendar.current
        civil.timeZone = .current
        let day = civil.date(from: DateComponents(year: Int(t.year), month: Int(t.month), day: Int(t.day), hour: 12)) ?? Date()
        let sun = (try? Office.core.get()).flatMap { ReminderStore.load().sunTimes(on: day, core: $0, calendar: civil) }
        sunPeriods = sun == nil ? nil : aboutSunPeriods(view.periods, sun: sun)
    }

    @ViewBuilder private func introBlock(_ text: String) -> some View {
        if !text.isEmpty {
            BlockRow(block: BlockView(
                kind: .paragraph,
                marker: "",
                dropCap: true,
                startsElement: true,
                runs: [RunView(text: text, style: .plain, gloss: nil)],
                score: "",
                phrases: false,
                space: .none
            ), flushDropCap: true)
            .padding(.top, m.px(4))
        }
    }

    @ViewBuilder private func hoursColumn(parsed: AboutPartition, periods: [AboutPeriodView], current: String) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            if !parsed.hoursHeading.isEmpty {
                AboutSectionHeading(text: parsed.hoursHeading, seed: 110)
            }
            AboutHorologium(
                periods: periods,
                current: current,
                height: view.horologiumHeight,
                nightDepth: view.horologiumNightDepth,
                comingSoon: view.comingSoon,
                selection: $selection,
                exploring: $exploringHours
            )
        }
    }

    @ViewBuilder private func doorBlock(now: AboutNow?, fillWidth: Bool) -> some View {
        if let now {
            PrayNow(
                label: now.prayNowLabel, style: Scale.body.sized(19.2, line: 24.96), pad: 11.5,
                lifted: nil
            ) {
                model.open(.hour(now.prayNowDate, now.prayNowHour))
            }
            .frame(maxWidth: fillWidth ? .infinity : m.px(280))
            .frame(maxWidth: .infinity)
            .padding(.top, m.px(fillWidth ? 21.6 : 33.6))
            .padding(.bottom, m.px(6.4))
        }
    }

    @ViewBuilder private func proseSections(_ sections: [AboutSectionData]) -> some View {
        ForEach(Array(sections.enumerated()), id: \.offset) { idx, sec in
            VStack(alignment: .leading, spacing: 0) {
                AboutSectionHeading(text: sec.heading, seed: UInt32(111 + idx))
                let groups = groupSectionBlocks(sec.blocks)
                ForEach(Array(groups.enumerated()), id: \.offset) { gi, group in
                    switch group {
                    case let .paragraph(runs):
                        Text(linked(runs))
                            .type(Scale.body.sized(20, line: 31))
                            .foregroundStyle(p.text)
                            .padding(.bottom, gi + 1 < groups.count ? m.px(14.4) : 0)
                    case .specimen:
                        AboutSpecimenLeaf(
                            specimen: view.specimen,
                            form: specimenForm,
                            litKey: litKey,
                            onForm: { specimenForm = $0 },
                            onToggleKey: { key in litKey = litKey == key ? nil : key }
                        )
                        .padding(.bottom, m.px(16))
                    case let .keys(items):
                        AboutRuledKeyList(keys: items, litKey: litKey) { key in
                            litKey = litKey == key ? nil : key
                        }
                    case let .eras(items):
                        AboutLineageList(eras: items)
                    case .ordoRibbon:
                        AboutOrdoRibbon(
                            course: course,
                            today: model.today,
                            colors: view.ordoColors,
                            label: view.ribbonLabel,
                            selected: selectedColor,
                            onSelect: { slug in selectedColor = selectedColor == slug ? nil : slug },
                            onMonth: { y, mo in model.open(.ordo(year: y, month: mo, day: 0)) }
                        )
                    }
                }
            }
            .padding(.top, m.px(33.6))
        }
    }

    /// A paragraph's runs, its links in the accent (the app's tint) over a gold hairline, as the web's `.about a`.
    private func linked(_ runs: [AboutRunView]) -> AttributedString {
        runs.reduce(into: AttributedString()) { out, run in
            var s = AttributedString(run.text)
            if !run.link.isEmpty, let url = URL(string: run.link) {
                s.link = url
                s[AttributeScopes.SwiftUIAttributes.UnderlineStyleAttribute.self] = Text.LineStyle(pattern: .solid, color: p.goldLine)
            }
            out += s
        }
    }
}

private struct AboutSectionData {
    let heading: String
    let blocks: [AboutBlockView]
}

private struct AboutPartition {
    let hoursHeading: String
    let sections: [AboutSectionData]
}

private enum AboutGroup {
    case paragraph([AboutRunView])
    case specimen
    case keys([AboutBlockView])
    case eras([AboutBlockView])
    case ordoRibbon
}

private func partitionAboutBlocks(_ blocks: [AboutBlockView]) -> AboutPartition {
    var hoursHeading = ""
    var sections: [AboutSectionData] = []
    var curHeading: String?
    var curBlocks: [AboutBlockView] = []
    func flush() {
        if let h = curHeading { sections.append(AboutSectionData(heading: h, blocks: curBlocks)) }
        curHeading = nil
        curBlocks = []
    }
    for (i, b) in blocks.enumerated() {
        switch b.kind {
        case "verse", "intro", "invitation", "hours": break
        case "heading":
            // The heading over the hours heads their column, whatever its words.
            if i + 1 < blocks.count && blocks[i + 1].kind == "hours" {
                flush()
                hoursHeading = b.text
            } else {
                flush()
                curHeading = b.text
            }
        default:
            curBlocks.append(b)
        }
    }
    flush()
    return AboutPartition(hoursHeading: hoursHeading, sections: sections)
}

private func groupSectionBlocks(_ blocks: [AboutBlockView]) -> [AboutGroup] {
    var groups: [AboutGroup] = []
    var i = 0
    while i < blocks.count {
        let b = blocks[i]
        switch b.kind {
        case "paragraph":
            groups.append(.paragraph(b.runs))
            i += 1
        case "specimen":
            groups.append(.specimen)
            i += 1
        case "key":
            var items: [AboutBlockView] = []
            while i < blocks.count && blocks[i].kind == "key" {
                items.append(blocks[i])
                i += 1
            }
            groups.append(.keys(items))
        case "era":
            var items: [AboutBlockView] = []
            while i < blocks.count && blocks[i].kind == "era" {
                items.append(blocks[i])
                i += 1
            }
            groups.append(.eras(items))
        case "ordo_ribbon":
            groups.append(.ordoRibbon)
            i += 1
        default:
            i += 1
        }
    }
    return groups
}

/**
 * The painted frontispiece head (echoing `FeastHead`): a full-width hand-ruled terracotta course
 * broken at the centre by the consecration cross, a soft wall glow behind it, the small-caps
 * kicker, the display title, and the red Psalm epigraph.
 */
private struct AboutHead: View {
    let kicker: String
    let title: String
    let verseText: String
    let verseCite: String
    let wide: Bool
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        let crown = m.px(34.4)
        let gap = m.px(24)
        let titleSize: CGFloat = wide ? 40 : 33.6
        let light = p.dark ? Color(rgb: 150, 178, 220, 0.16) : Color(rgb: 255, 253, 248, 0.92)

        VStack(spacing: 0) {
            if !kicker.isEmpty {
                Text(kicker)
                    .type(TextStyle(size: 14.08, line: 19.7, tracking: 2.25, smallCaps: true))
                    .foregroundStyle(p.titulus)
                    .multilineTextAlignment(.center)
            }
            Text(title)
                .type(TextStyle(size: titleSize, line: titleSize * 1.12))
                .foregroundStyle(p.text)
                .multilineTextAlignment(.center)
                .padding(.top, m.px(2.4))
                .accessibilityAddTraits(.isHeader)
            if !verseText.isEmpty {
                Text(verseText)
                    .type(Scale.bodyItalic.sized(wide ? 18.6 : 17.6, line: 25))
                    .foregroundStyle(p.rubric)
                    .multilineTextAlignment(.center)
                    .padding(.top, m.px(11))
                Text(verseCite)
                    .type(TextStyle(size: 12.48, line: 18, tracking: 1.25, smallCaps: true))
                    .foregroundStyle(p.rubric.opacity(0.92))
                    .multilineTextAlignment(.center)
                    .padding(.top, m.px(2))
            }
        }
        .padding(.horizontal, m.px(8))
        .padding(.top, m.px(28))
        .padding(.bottom, m.px(wide ? 28 : 21))
        .frame(maxWidth: .infinity)
        .background {
            Canvas { ctx, size in
                let rx = size.width * 0.52
                let ry = size.height * 0.48
                guard rx > 0, ry > 0 else { return }
                var pool = ctx
                pool.translateBy(x: size.width / 2, y: size.height * 0.42)
                pool.scaleBy(x: 1, y: ry / rx)
                pool.fill(
                    Path(ellipseIn: CGRect(x: -rx, y: -rx, width: 2 * rx, height: 2 * rx)),
                    with: .radialGradient(Gradient(colors: [light, .clear]), center: .zero, startRadius: 0, endRadius: rx)
                )
            }
            .padding(.horizontal, -m.px(16))
            .padding(.top, -m.px(35))
            .padding(.bottom, -m.px(20))
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
        .overlay(alignment: .top) {
            ZStack(alignment: .top) {
                Canvas { ctx, s in
                    let mid = s.width / 2
                    ctx.fill(ruledLine(0, 0.5, mid - gap, 0.5, 1.25, seed: 101), with: .color(p.lining))
                    ctx.fill(ruledLine(mid + gap, 0.5, s.width, 0.5, 1.25, seed: 102), with: .color(p.lining))
                }
                .frame(height: 6)
                Crown(size: crown, ink: p.lining).offset(y: -crown / 2)
            }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
        .padding(.top, m.px(18))
    }
}

/// A section's heading: a titulus in small capitals over one hand-ruled stroke of the lining.
private struct AboutSectionHeading: View {
    let text: String
    let seed: UInt32
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        Text(text)
            .type(TextStyle(size: 15.68, line: 20.4, tracking: 2.35, smallCaps: true))
            .foregroundStyle(p.titulus)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.bottom, m.px(6))
            .overlay(alignment: .bottom) {
                RuledDivider(color: p.lining.opacity(0.78), weight: 1.25, seed: seed)
            }
            .padding(.bottom, m.px(13.6))
            .accessibilityAddTraits(.isHeader)
    }
}

/**
 * Where the Horologium's sign goes from `from` (its angle as it stands, unwrapped by whole turns)
 * for an hour at `angle`, as the web's: Matins stands under the horizon at 270° (−90°), and the sign
 * goes under to it by the nearer foot (through Night from an hour at 90° or less, else through
 * Dawn) and comes back up by the foot nearer the hour it goes to, never sweeping across the sky.
 * Gives the angle to animate to (unwrapped as `from` is) and how far the sign travels.
 */
func horologiumGlide(from: Double, to angle: Double) -> (end: Double, span: Double) {
    // As the web holds it, in [−90°, 270°).
    let start = from - 360 * floor((from + 90) / 360)
    var a = start
    var b = angle
    if angle > 180 {
        b = a <= 90 ? angle - 360 : angle
    } else if a < 0 && b > 90 {
        a += 360
    } else if a > 180 && b <= 90 {
        a -= 360
    }
    return (from + (b - a), abs(b - a))
}

/**
 * The gilt day on the Horologium for the sign at `angle` (unwrapped): how far round from Lauds
 * (168°) it reaches and its strength. The day so far; none while the sign is between Lauds and
 * Matins; once it has gone under past Night, the whole day (to 0°), fading to nothing as it nears
 * Matins. While it comes back up from under the horizon by the Night foot (`rising`: the drawn
 * angle increasing) there is none: the gilt fades in only on the way down to Matins (app.js's
 * `placeOrb`, its `lastDeg` and `rising`).
 */
func horologiumLit(angle: Double, rising: Bool = false) -> (to: Double, k: Double) {
    let turned = angle.truncatingRemainder(dividingBy: 360)
    let d = turned < 0 ? turned + 360 : turned
    if d > 168 && d <= 270 { return (0, 0) }
    if d > 270 { return (0, rising ? 0 : max(0, 1 - (360 - d) / 40)) }
    return (min(167.5, d), 1)
}

/// SwiftUI resets this on release and cancellation, including interruptions
/// that skip onEnded. A swipe that starts as a scroll stays a scroll.
struct HorologiumDrag: Equatable {
    private var scrolling = false
    private(set) var angle: Double? = nil

    mutating func update(translation: CGSize, location: CGPoint, size: CGSize, height: Double) {
        guard !scrolling, size.width > 0, size.height > 0 else { return }
        if angle == nil && abs(translation.height) > abs(translation.width) * 1.4 {
            scrolling = true
            return
        }
        let x = Double(location.x / size.width) * 320
        let y = Double(location.y / size.height) * height
        // Only the day's arc is draggable. Matins remains a tap away.
        angle = min(168, max(12, atan2(128 - y, x - 160) * 180 / Double.pi))
    }
}

/// Only a deliberate selection persists between gestures.
struct HorologiumSelection {
    private(set) var pinned: String? = nil

    mutating func tap(_ hour: String) {
        pinned = pinned == hour ? nil : hour
    }

    mutating func beginDrag() {
        pinned = nil
    }

    func resolve(current: String, angle: Double?, hours: [AboutHourView]) -> (active: String, preview: String?) {
        let selected: String?
        if let angle {
            selected = hours.filter { $0.angle <= 180 }.min {
                abs($0.angle - angle) < abs($1.angle - angle)
            }?.hour
        } else {
            selected = pinned
        }
        let active = selected ?? (current.isEmpty ? "compline" : current)
        return (active, selected != current ? selected : nil)
    }
}

/// The finger and a station are distinct targets even when they name the same hour.
enum HorologiumTarget: Equatable {
    case finger(Double)
    case station(Double)

    init(dragAngle: Double?, station: Double) {
        self = dragAngle.map(HorologiumTarget.finger) ?? .station(station)
    }

    func move(from: Double, reduceMotion: Bool) -> (end: Double, duration: Double) {
        switch self {
        case .finger(let angle):
            return (angle, 0)
        case .station(let angle):
            let glide = horologiumGlide(from: from, to: angle)
            return (glide.end, reduceMotion ? 0 : (glide.span > 100 ? 0.62 : 0.42))
        }
    }
}

/**
 * The painted Horologium (Arc of the Day): a semicircular solar path with seven tappable stations
 * from Dawn to Night, and Matins under the horizon on the noon axis at the foot of the night's
 * dotted course (`presentation::about::about_horologium_point`). Tapping any station glides the
 * sun/moon (the star at Matins) smoothly along the arc, under the horizon to Matins, and shifts
 * the theme-faithful wash (honest warm plaster light in Nave; vaulted night sky with subtle
 * gold-leaf stars and a travelling lantern halo in Apse).
 */
private struct AboutHorologium: View {
    let periods: [AboutPeriodView]
    let current: String
    /// The figure's height in its 320-wide units (160), and how deep the night's course dips
    /// under the horizon at 128 (22).
    let height: Double
    let nightDepth: Double
    /// "coming soon", said after Matins' stop.
    let comingSoon: String
    @Binding var selection: HorologiumSelection
    @Binding var exploring: Bool
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @GestureState private var drag = HorologiumDrag()
    /// The sign's angle as the last move left it, unwrapped by whole turns so a move to or from
    /// Matins goes under the horizon (`horologiumGlide`). Set on appearing and kept set after, so
    /// that a glide always starts from where the sign is drawn: were it nil when the hour changes,
    /// the sign would first be drawn at the new hour's own angle and sweep across the sky to it.
    /// Nil only before the figure first appears, when it stands at the active hour's own.
    @State private var orbAngle: Double?
    /// Whether the last move took the sign's angle up, which keeps the gilt dark while it comes
    /// back up from Matins (`horologiumLit`).
    @State private var orbRising = false

    private func starAlpha(for slug: String) -> Double {
        switch slug {
        case "matins": return 0.96
        case "sext": return 0.24
        case "terce", "none": return 0.38
        case "prime": return 0.50
        case "lauds", "vespers": return 0.68
        case "compline": return 0.88
        default: return 0.62
        }
    }

    private func controls(size: CGSize, hours: [AboutHourView], active: String) -> some View {
        let w = size.width
        let h = size.height
        return ZStack {
            Color.clear.contentShape(Rectangle())
            // 44pt tap targets over each station (Apple's minimum), Matins' last
            ForEach(Array(hours.enumerated()), id: \.offset) { _, hr in
                let rad = hr.angle * .pi / 180.0
                let px = w * CGFloat((160.0 + cos(rad) * 118.0) / 320.0)
                let ry: Double = sin(rad) >= 0 ? 104.0 : nightDepth
                let py = h * CGFloat((128.0 - sin(rad) * ry) / height)
                Button { selection.tap(hr.hour) } label: {
                    Color.clear.frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(drag.angle != nil)
                .position(x: px, y: py)
                // Matins' stop says it is coming, as the web's button: "Matins: The
                // night office, before dawn, coming soon".
                .accessibilityLabel("\(hr.name): \(hr.gloss), \(aboutTimeSpoken(time: hr.time))" + (hr.comingSoon ? ", \(comingSoon)" : ""))
                .accessibilityAddTraits(hr.hour == active ? .isSelected : [])
            }
        }
        // Include drags starting on a station and let vertical swipes scroll the page.
        .simultaneousGesture(
            DragGesture(minimumDistance: 8)
                .updating($drag) { value, state, _ in
                    state.update(translation: value.translation, location: value.location, size: size, height: height)
                }
        )
    }

    var body: some View {
        let hours = periods.flatMap(\.hours)
        let resolved = selection.resolve(current: current, angle: drag.angle, hours: hours)
        if let active = hours.first(where: { $0.hour == resolved.active }) ?? hours.first(where: { $0.hour == "compline" }) ?? hours.last {
            let isNow = active.hour == current && !current.isEmpty
            let largeType = m.type > 1.35
            let readoutSpoken = "\(isNow ? "Now, " : "")\(aboutTimeSpoken(time: active.time)). \(active.name), \(active.gloss)"
            let target = HorologiumTarget(dragAngle: drag.angle, station: active.angle)
            let from = orbAngle ?? active.angle
            let move = target.move(from: from, reduceMotion: reduceMotion)
            let glide: Animation? = move.duration == 0 ? nil : .easeOut(duration: move.duration)
            let stars = starAlpha(for: active.hour)
            let readout = VStack(spacing: m.px(1)) {
                Text((isNow ? "Now · " : "") + active.time)
                    .type(TextStyle(size: 11.2, line: 14.5, tracking: 1.5, smallCaps: true))
                    .foregroundStyle(p.titulus)
                    .multilineTextAlignment(.center)
                (Text(active.name).foregroundColor(p.text)
                    + Text(" · " + active.gloss).italic().foregroundColor(p.muted))
                    .type(Scale.body.sized(18, line: 22))
                    .multilineTextAlignment(.center)
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(readoutSpoken)
            .contentTransition(.opacity)
            .animation(glide, value: active.hour)
            VStack(spacing: 0) {
                ZStack {
                    HorologiumCanvas(
                        hours: hours,
                        activeSlug: active.hour,
                        activeNight: active.night,
                        activeSign: active.sign,
                        angle: move.end,
                        rising: move.end == from ? orbRising : move.end > from,
                        starAlpha: stars,
                        height: height,
                        nightDepth: nightDepth,
                        p: p,
                        o: o
                    )
                    .animation(glide, value: move.end)
                    .animation(reduceMotion ? nil : .easeInOut(duration: 0.45), value: stars)

                    GeometryReader { geo in
                        let w = geo.size.width
                        let h = geo.size.height
                        let cardinal = TextStyle(size: 8.5, line: 11, tracking: 1.2, smallCaps: true)

                        controls(size: geo.size, hours: hours, active: active.hour)

                        // Under the horizon's ends, where they stood over the day's 144 units.
                        let foot = h * CGFloat(144.0 / height) - 6
                        Text("Dawn").type(cardinal).foregroundStyle(p.muted)
                            .position(x: w * (42.0 / 320.0) + 14, y: foot)
                            .allowsHitTesting(false).accessibilityHidden(true)
                        Text("Noon").type(cardinal).foregroundStyle(p.muted)
                            .position(x: w / 2, y: 8)
                            .allowsHitTesting(false).accessibilityHidden(true)
                        Text("Night").type(cardinal).foregroundStyle(p.muted)
                            .position(x: w * (278.0 / 320.0) - 14, y: foot)
                            .allowsHitTesting(false).accessibilityHidden(true)

                        // Centered readout inside the dome belly at standard Dynamic Type, where it
                        // stood over the day's 144 units.
                        if !largeType {
                            readout
                                .frame(width: w * 0.72)
                                .position(x: w / 2, y: h * CGFloat(0.67 * 144.0 / height))
                                .allowsHitTesting(false)
                        }
                    }
                }
                .aspectRatio(320.0 / height, contentMode: .fit)

                if largeType {
                    readout
                        .frame(maxWidth: .infinity)
                        .padding(.top, m.px(8))
                }
            }
            .padding(.top, m.px(3))
            .padding(.bottom, m.px(13.6))
            .onChange(of: target, initial: true) { _, new in
                if case .finger = new, selection.pinned != nil { selection.beginDrag() }
                orbRising = move.end > from
                orbAngle = move.end
            }
            .onChange(of: drag.angle != nil) { _, on in exploring = on }
            .onDisappear { exploring = false }
        }

        AboutHoursDirectory(
            periods: periods, current: current,
            preview: resolved.preview, comingSoon: comingSoon
        )
    }
}

/// The Horologium's star at Matins (about.html's `.about-horologium-star`), about its centre.
private let horologiumStar = svg("M0,-4.2 L0.8,-1.05 L1.9,-1.9 L1.05,-0.8 L4.2,0 L1.05,0.8 L1.9,1.9 L0.8,1.05 L0,4.2 L-0.8,1.05 L-1.9,1.9 L-1.05,0.8 L-4.2,0 L-1.05,-0.8 L-1.9,-1.9 L-0.8,-1.05 Z")

private struct HorologiumCanvas: View, Animatable {
    let hours: [AboutHourView]
    let activeSlug: String
    let activeNight: Bool
    /// The active hour's sign: `star` (Matins), `moon` or `sun`.
    let activeSign: String
    /// The sign's angle, unwrapped by whole turns (`horologiumGlide`).
    var angle: Double
    /// Whether the last move takes the sign's angle up (`horologiumLit`); not animated.
    let rising: Bool
    var starAlpha: Double
    let height: Double
    let nightDepth: Double
    let p: Palette
    let o: Ornament

    var animatableData: AnimatablePair<Double, Double> {
        get { AnimatablePair(angle, starAlpha) }
        set {
            angle = newValue.first
            starAlpha = newValue.second
        }
    }

    private func washColors() -> (Color, Color, Color) {
        if p.dark {
            switch activeSlug {
            case "lauds", "vespers": return (Color(rgb: 208, 134, 102, 0.22), Color(rgb: 46, 72, 108, 0.28), Color(rgb: 18, 28, 40, 0))
            case "sext": return (Color(rgb: 232, 198, 122, 0.26), Color(rgb: 46, 72, 108, 0.26), Color(rgb: 18, 28, 40, 0))
            case "compline", "matins": return (Color(rgb: 154, 182, 224, 0.22), Color(rgb: 34, 56, 88, 0.32), Color(rgb: 18, 28, 40, 0))
            default: return (Color(rgb: 214, 178, 108, 0.22), Color(rgb: 46, 72, 108, 0.28), Color(rgb: 18, 28, 40, 0))
            }
        } else {
            switch activeSlug {
            case "lauds", "vespers": return (Color(rgb: 196, 118, 92, 0.20), Color(rgb: 216, 166, 86, 0.08), Color(rgb: 250, 243, 233, 0))
            case "sext": return (Color(rgb: 224, 178, 86, 0.26), Color(rgb: 224, 178, 86, 0.09), Color(rgb: 250, 243, 233, 0))
            case "compline", "matins": return (Color(rgb: 146, 134, 122, 0.16), Color(rgb: 146, 134, 122, 0.05), Color(rgb: 250, 243, 233, 0))
            default: return (Color(rgb: 216, 166, 86, 0.22), Color(rgb: 216, 166, 86, 0.07), Color(rgb: 250, 243, 233, 0))
            }
        }
    }

    private func ellipseArc(cx: CGFloat, cy: CGFloat, rx: CGFloat, ry: CGFloat, fromDeg: Double, toDeg: Double, steps: Int = 56, close: Bool = false) -> Path {
        var path = Path()
        for i in 0...steps {
            let t = Double(i) / Double(steps)
            let rad = (fromDeg + (toDeg - fromDeg) * t) * .pi / 180.0
            let pt = CGPoint(x: cx + CGFloat(cos(rad)) * rx, y: cy - CGFloat(sin(rad)) * ry)
            if i == 0 { path.move(to: pt) } else { path.addLine(to: pt) }
        }
        if close { path.closeSubpath() }
        return path
    }

    private func vaultStarPath(px: CGFloat, py: CGFloat, r: CGFloat, eightRay: Bool) -> Path {
        var path = Path()
        if eightRay {
            let w = r * 0.19
            let c = r * 0.25
            let d = r * 0.45
            path.move(to: CGPoint(x: px, y: py - r))
            path.addLine(to: CGPoint(x: px + w, y: py - c))
            path.addLine(to: CGPoint(x: px + d, y: py - d))
            path.addLine(to: CGPoint(x: px + c, y: py - w))
            path.addLine(to: CGPoint(x: px + r, y: py))
            path.addLine(to: CGPoint(x: px + c, y: py + w))
            path.addLine(to: CGPoint(x: px + d, y: py + d))
            path.addLine(to: CGPoint(x: px + w, y: py + c))
            path.addLine(to: CGPoint(x: px, y: py + r))
            path.addLine(to: CGPoint(x: px - w, y: py + c))
            path.addLine(to: CGPoint(x: px - d, y: py + d))
            path.addLine(to: CGPoint(x: px - c, y: py + w))
            path.addLine(to: CGPoint(x: px - r, y: py))
            path.addLine(to: CGPoint(x: px - c, y: py - w))
            path.addLine(to: CGPoint(x: px - d, y: py - d))
            path.addLine(to: CGPoint(x: px - w, y: py - c))
            path.closeSubpath()
        } else {
            let w = r * 0.21
            path.move(to: CGPoint(x: px, y: py - r))
            path.addLine(to: CGPoint(x: px + w, y: py - w))
            path.addLine(to: CGPoint(x: px + r, y: py))
            path.addLine(to: CGPoint(x: px + w, y: py + w))
            path.addLine(to: CGPoint(x: px, y: py + r))
            path.addLine(to: CGPoint(x: px - w, y: py + w))
            path.addLine(to: CGPoint(x: px - r, y: py))
            path.addLine(to: CGPoint(x: px - w, y: py - w))
            path.closeSubpath()
        }
        return path
    }

    var body: some View {
        Canvas { ctx, size in
            let sx = size.width / 320
            let sy = size.height / CGFloat(height)
            let cx = 160 * sx
            let cy = 128 * sy
            let rx = 118 * sx
            let ry = 104 * sy
            let nightRy = CGFloat(nightDepth) * sy

            // presentation::about::about_horologium_point: the day's arc above the horizon, the
            // night's shallow course under it.
            func arcPt(_ deg: Double, factor: CGFloat = 1) -> CGPoint {
                let rad = deg * .pi / 180.0
                let up = sin(rad) >= 0
                return CGPoint(x: cx + CGFloat(cos(rad)) * rx * factor, y: cy - CGFloat(sin(rad)) * (up ? ry : nightRy) * factor)
            }

            let dome = ellipseArc(cx: cx, cy: cy, rx: rx, ry: ry, fromDeg: 180, toDeg: 0, close: true)
            let orb = arcPt(angle)
            let (w0, w1, w2) = washColors()
            let washR = max(size.width, size.height) * 0.68
            ctx.fill(
                dome,
                with: .radialGradient(
                    Gradient(stops: [.init(color: w0, location: 0), .init(color: w1, location: 0.52), .init(color: w2, location: 1)]),
                    center: orb,
                    startRadius: 0,
                    endRadius: washR
                )
            )

            if p.dark {
                var clipped = ctx
                clipped.clip(to: dome)
                // Parish apse 8-ray principal stars and 4-ray minor stars, matching about.html.
                let stars: [(CGFloat, CGFloat, CGFloat, Bool, Double)] = [
                    (102, 56, 3.4, true, 0.88),
                    (134, 38, 4.2, true, 0.96),
                    (176, 35, 2.9, false, 0.78),
                    (218, 52, 3.9, true, 0.92),
                    (82, 84, 2.6, false, 0.74),
                    (154, 54, 2.4, false, 0.68),
                    (238, 82, 3.1, true, 0.82),
                    (192, 62, 2.4, false, 0.72),
                ]
                for (x, y, r, eightRay, weight) in stars {
                    let star = vaultStarPath(px: x * sx, py: y * sy, r: r * sx, eightRay: eightRay)
                    clipped.fill(star, with: .color(o.hi.opacity(min(1.0, max(0.0, starAlpha * weight)))))
                }
            }

            // Station ticks; none for Matins, under the horizon
            for hr in hours where hr.sign != "star" {
                var tick = Path()
                tick.move(to: arcPt(hr.angle, factor: 0.91))
                tick.addLine(to: arcPt(hr.angle, factor: 1.0))
                ctx.stroke(tick, with: .color(p.lining.opacity(0.32)), lineWidth: 0.7 * sx)
            }

            // Inner dashed arc
            let inner = ellipseArc(cx: cx, cy: cy, rx: rx * 0.93, ry: ry * 0.93, fromDeg: 180, toDeg: 0)
            ctx.stroke(inner, with: .color(p.lining.opacity(0.32)), style: StrokeStyle(lineWidth: 0.6 * sx, dash: [2 * sx, 4 * sx]))

            // Main solar arc
            let main = ellipseArc(cx: cx, cy: cy, rx: rx, ry: ry, fromDeg: 180, toDeg: 0)
            ctx.stroke(main, with: .color(p.lining.opacity(0.52)), lineWidth: 1.15 * sx)

            // Lit arc from Lauds (168°) to orb: the day so far (`horologiumLit`), none while the
            // sign comes back up from under the horizon.
            let gilt = horologiumLit(angle: angle, rising: rising)
            if gilt.k > 0 {
                let lit = ellipseArc(cx: cx, cy: cy, rx: rx, ry: ry, fromDeg: 168, toDeg: gilt.to, steps: 40)
                ctx.stroke(lit, with: .color(o.flat.opacity(0.78 * gilt.k)), lineWidth: 1.5 * sx)
            }

            // The night's course under the horizon, from Night round to Dawn, in the inner ring's
            // dots, let go toward each foot so it keeps clear of the words Dawn and Night.
            let under = ellipseArc(cx: cx, cy: cy, rx: rx, ry: nightRy, fromDeg: 360, toDeg: 180)
            let lining = p.lining.opacity(0.42)
            ctx.stroke(
                under,
                with: .linearGradient(
                    Gradient(stops: [
                        .init(color: lining.opacity(0), location: 0),
                        .init(color: lining.opacity(0), location: 0.13),
                        .init(color: lining, location: 0.3),
                        .init(color: lining, location: 0.7),
                        .init(color: lining.opacity(0), location: 0.87),
                        .init(color: lining.opacity(0), location: 1),
                    ]),
                    startPoint: CGPoint(x: 42 * sx, y: cy),
                    endPoint: CGPoint(x: 278 * sx, y: cy)
                ),
                style: StrokeStyle(lineWidth: 0.6 * sx, dash: [2 * sx, 4 * sx])
            )

            // Horizon line
            var horizon = Path()
            horizon.move(to: CGPoint(x: 16 * sx, y: cy))
            horizon.addLine(to: CGPoint(x: 304 * sx, y: cy))
            ctx.stroke(horizon, with: .color(p.lining.opacity(0.38)), lineWidth: 0.85 * sx)

            // Non-active diamond stations
            for hr in hours where hr.hour != activeSlug {
                let pt = arcPt(hr.angle)
                let h = 3.8 * sx
                var d = Path()
                d.move(to: CGPoint(x: pt.x, y: pt.y - h))
                d.addLine(to: CGPoint(x: pt.x + h, y: pt.y))
                d.addLine(to: CGPoint(x: pt.x, y: pt.y + h))
                d.addLine(to: CGPoint(x: pt.x - h, y: pt.y))
                d.closeSubpath()
                ctx.fill(d, with: .color(p.bg))
                ctx.stroke(d, with: .color(p.lining.opacity(0.85)), lineWidth: 1.2 * sx)
            }

            // Active Sun or Moon orb with radial halo
            let haloR = 15 * sx
            ctx.fill(
                Path(ellipseIn: CGRect(x: orb.x - haloR, y: orb.y - haloR, width: 2 * haloR, height: 2 * haloR)),
                with: .radialGradient(
                    Gradient(stops: [
                        .init(color: o.hi.opacity(p.dark ? 0.42 : 0.36), location: 0),
                        .init(color: o.flat.opacity(0.12), location: 0.55),
                        .init(color: .clear, location: 1),
                    ]),
                    center: orb,
                    startRadius: 0,
                    endRadius: haloR
                )
            )
            if activeSign == "star" {
                // Matins: the night's star, the apse's eight rays about 17 units across.
                var glyph = ctx
                glyph.translateBy(x: orb.x, y: orb.y)
                glyph.scaleBy(x: 2.05 * sx, y: 2.05 * sx)
                glyph.fill(horologiumStar, with: .color(o.flat))
            } else {
                let gScale = (activeNight ? 0.80 : 0.875) * sx
                let half = 12 * gScale
                var glyph = ctx
                glyph.translateBy(x: orb.x - half, y: orb.y - half)
                glyph.scaleBy(x: gScale, y: gScale)
                glyph.fill(activeNight ? moonPath : sunPath, with: .color(o.flat))
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/**
 * The hours in home's four periods, ruled as home's painted page: firm hand-ruled terracotta
 * frame above and below, medium dividers between periods, faint hairlines between hours inside a
 * period, and zero vertical rules or shaded cells. Matins, under the Night, is not yet prayed in
 * the app: no link, its name in the quiet ink, and `comingSoon` after its time.
 */
private struct AboutHoursDirectory: View {
    let periods: [AboutPeriodView]
    let current: String
    let preview: String?
    /// What an hour not yet prayed in the app says under its time ("coming soon").
    let comingSoon: String
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m

    private var nameStyle: TextStyle { TextStyle(size: 18.56, line: 23.2) }

    var body: some View {
        let frameInk = p.lining.opacity(0.78)
        let innerInk = p.lining.opacity(0.36)
        let hairInk = p.lining.opacity(0.19)
        let periodInk = mix(p.accent, p.muted, 0.45)
        let label = TextStyle(size: 11.2, line: 13.4, tracking: 11.2 * 0.12, smallCaps: true)
        let font = nameStyle.uiFont(m)
        let nameWidth = ceil(periods.flatMap(\.hours).map { ProseLayout.advance($0.name, font) }.max() ?? 0) + 1

        VStack(spacing: 0) {
            ForEach(Array(periods.enumerated()), id: \.offset) { i, period in
                RuledDivider(color: i == 0 ? frameInk : innerInk, weight: i == 0 ? 1.25 : 0.9, seed: UInt32(130 + i))
                HStack(spacing: 0) {
                    VStack(spacing: m.px(2.56)) {
                        PeriodIcon(period: Period.named(period.label), color: o.flat.opacity(0.9))
                        Text(period.label).type(label).foregroundStyle(periodInk).lineLimit(1).fixedSize()
                    }
                    .padding(.horizontal, m.px(4))
                    .frame(minWidth: m.px(78))
                    .frame(maxHeight: .infinity)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(period.label)
                    .accessibilityAddTraits(.isHeader)

                    VStack(spacing: 0) {
                        ForEach(Array(period.hours.enumerated()), id: \.offset) { j, h in
                            if j > 0 { RuledDivider(color: hairInk, weight: 0.75, seed: UInt32(140 + i * 5 + j)) }
                            if h.comingSoon {
                                soonRow(h, nameWidth: nameWidth)
                            } else {
                                row(h, nameWidth: nameWidth)
                            }
                        }
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
            }
            RuledDivider(color: frameInk, weight: 1.25, seed: 139)
        }
    }

    private func row(_ h: AboutHourView, nameWidth: CGFloat) -> some View {
        let isNow = h.hour == current
        let isPreview = h.hour == preview
        return Button { model.open(.hour(model.today, h.hour)) } label: {
            HStack(alignment: .firstTextBaseline, spacing: m.px(10.4)) {
                Text(h.name).type(nameStyle).foregroundStyle(isNow ? titulusNow(p, season: model.season) : p.text)
                    .lineLimit(1)
                    .fixedSize()
                    .frame(width: nameWidth, alignment: .leading)
                VStack(alignment: .leading, spacing: 0) {
                    Text(h.gloss).type(TextStyle(size: 16.32, line: 20.9, italic: true)).foregroundStyle(p.text)
                    Text(h.time).type(TextStyle(size: 13.44, line: 17.5)).foregroundStyle(p.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.vertical, m.px(7.7))
            .padding(.leading, m.px(7))
            .padding(.trailing, m.px(9))
            .background {
                if isNow {
                    PoolAlongRow(alpha: 1)
                } else if isPreview {
                    PoolAlongRow(alpha: 0.65)
                }
            }
        }
        .buttonStyle(Lit { PoolOfLight(at: UnitPoint(x: 0.3, y: 0.5), size: CGSize(width: 0.88, height: 1.16)) })
        .accessibilityElement(children: .ignore)
        .accessibilityLabel([h.name, h.gloss, aboutTimeSpoken(time: h.time), isNow ? "now" : nil].compactMap { $0 }.joined(separator: ", "))
        .accessibilityAddTraits(.isButton)
    }

    /// An hour shown but not yet prayed in the app (Matins): set as a row, but no button and never
    /// the hour that is now, its name in the muted ink and "coming soon" after its time in small
    /// capitals. While the figure shows it (tapped there), it takes the preview's pool, as the others.
    private func soonRow(_ h: AboutHourView, nameWidth: CGFloat) -> some View {
        let isPreview = h.hour == preview
        return HStack(alignment: .firstTextBaseline, spacing: m.px(10.4)) {
            Text(h.name).type(nameStyle).foregroundStyle(p.muted)
                .lineLimit(1)
                .fixedSize()
                .frame(width: nameWidth, alignment: .leading)
            VStack(alignment: .leading, spacing: 0) {
                Text(h.gloss).type(TextStyle(size: 16.32, line: 20.9, italic: true)).foregroundStyle(p.text)
                // "before dawn · coming soon", on the time's line, so the row stands as tall
                // as the others (the web's `.about-hour-soon`).
                HStack(alignment: .firstTextBaseline, spacing: m.px(4.7)) {
                    Text(h.time).type(TextStyle(size: 13.44, line: 17.5)).foregroundStyle(p.muted)
                    Text("·").type(TextStyle(size: 13.44, line: 17.5)).foregroundStyle(p.muted)
                    SoonMark(text: comingSoon, size: 13.44, tracking: 0.12, leading: 1.3)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.vertical, m.px(7.7))
        .padding(.leading, m.px(7))
        .padding(.trailing, m.px(9))
        .background {
            if isPreview {
                PoolAlongRow(alpha: 0.65)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel([h.name, h.gloss, aboutTimeSpoken(time: h.time), comingSoon].joined(separator: ", "))
    }
}

/**
 * The live miniature office specimen in "Reading the page": framed in home's double hand-ruled
 * course over the feathered tablet wash, with the hour's Private / Deacon / Priest switch and
 * soft pool-of-light illumination tied to the ruled key below.
 */
private struct AboutSpecimenLeaf: View {
    let specimen: AboutSpecimenView
    let form: String
    let litKey: String?
    let onForm: (String) -> Void
    let onToggleKey: (String) -> Void
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m

    private var lineStyle: TextStyle { Scale.body.sized(16.5, line: 24) }

    private func formNote(_ f: String) -> String {
        switch f {
        case "deacon": return specimen.deaconNote
        case "priest": return specimen.priestNote
        default: return ""
        }
    }

    var body: some View {
        let wash = HomeInk.of(p).tabletWash
        VStack(alignment: .leading, spacing: 0) {
            let label = Text(specimen.label)
                .type(TextStyle(size: 11.84, line: 16, tracking: 1.65, smallCaps: true))
                .foregroundStyle(p.titulus)
                .fixedSize(horizontal: true, vertical: false)
                .contentShape(Rectangle())
                .onTapGesture { onToggleKey("form") }
            let toggle = HStack(spacing: m.px(8)) {
                formTab(specimen.aloneLabel, selected: form == "private") { onForm("private") }
                Rectangle().fill(o.flat.opacity(0.72)).frame(width: 3.5, height: 3.5).rotationEffect(.degrees(45))
                formTab(specimen.deaconLabel, selected: form == "deacon") { onForm("deacon") }
                Rectangle().fill(o.flat.opacity(0.72)).frame(width: 3.5, height: 3.5).rotationEffect(.degrees(45))
                formTab(specimen.priestLabel, selected: form == "priest") { onForm("priest") }
            }
            .fixedSize(horizontal: true, vertical: false)

            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline) {
                    label
                    Spacer(minLength: 8)
                    toggle
                }
                VStack(alignment: .leading, spacing: m.px(4)) {
                    label
                    toggle
                }
            }
            .padding(.bottom, m.px(8))
            .background { if litKey == "form" { SpecimenLitPool() } }

            RuledDivider(color: p.lining.opacity(0.36), weight: 0.85, seed: 169)
                .padding(.bottom, m.px(10))

            // Lauds' opening as the hour prints it: its rubric, the secret Our Father, the ✠ where it falls.
            Text(specimen.rubric)
                .type(Scale.bodyItalic.sized(15, line: 22))
                .foregroundStyle(p.rubric)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.bottom, m.px(6))
                .background { if litKey == "rubric" { SpecimenLitPool() } }
                .contentShape(Rectangle())
                .onTapGesture { onToggleKey("rubric") }

            (Text(specimen.secretVoiced + " ").foregroundColor(p.text)
                + Text(specimen.secretSilent).foregroundColor(p.dark ? p.unsaid : p.muted))
                .type(lineStyle)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.bottom, m.px(8))
                .background { if litKey == "secret" { SpecimenLitPool() } }
                .contentShape(Rectangle())
                .onTapGesture { onToggleKey("secret") }

            RuledDivider(color: p.lining.opacity(0.19), weight: 0.75, seed: 171)
                .padding(.bottom, m.px(8))

            HStack(alignment: .firstTextBaseline, spacing: 0) {
                Text("℣.").type(lineStyle).foregroundStyle(p.rubric).frame(width: m.px(27), alignment: .leading)
                openingVersicle
                    .type(lineStyle)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.bottom, m.px(4))
            .background { if litKey == "vr" || litKey == "cross" { SpecimenLitPool() } }
            .contentShape(Rectangle())
            .onTapGesture { onToggleKey("vr") }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Versicle. " + specimen.openingVersicle.replacingOccurrences(of: "✠", with: "sign of the cross,"))

            HStack(alignment: .firstTextBaseline, spacing: 0) {
                Text("℟.").type(lineStyle).foregroundStyle(p.rubric).frame(width: m.px(27), alignment: .leading)
                Text(specimen.openingResponse).type(lineStyle).foregroundStyle(p.text)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.bottom, m.px(8))
            .background { if litKey == "vr" { SpecimenLitPool() } }
            .contentShape(Rectangle())
            .onTapGesture { onToggleKey("vr") }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Response. \(specimen.openingResponse)")

            // The close's greeting, as the chosen form gives it: a deacon greets as a priest does,
            // while a quiet note names how Deacon and Priest differ across the hours.
            RuledDivider(color: p.lining.opacity(0.19), weight: 0.75, seed: 170)

            let clergy = form != "private"
            let formV = clergy ? specimen.priestVersicle : specimen.aloneVersicle
            let formR = clergy ? specimen.priestResponse : specimen.aloneResponse
            let note = formNote(form)
            VStack(alignment: .leading, spacing: m.px(4)) {
                HStack(alignment: .firstTextBaseline, spacing: 0) {
                    Text("℣.").type(lineStyle).foregroundStyle(p.rubric).frame(width: m.px(27), alignment: .leading)
                    Text(formV).type(lineStyle).foregroundStyle(p.text)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                HStack(alignment: .firstTextBaseline, spacing: 0) {
                    Text("℟.").type(lineStyle).foregroundStyle(p.rubric).frame(width: m.px(27), alignment: .leading)
                    Text(formR).type(lineStyle).foregroundStyle(p.text)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                if !note.isEmpty {
                    Text(note)
                        .type(Scale.bodyItalic.sized(13.76, line: 19))
                        .foregroundStyle(p.muted)
                        .padding(.top, m.px(2))
                }
            }
            .padding(.top, m.px(7))
            .background { if litKey == "form" { SpecimenLitPool() } }
            .contentShape(Rectangle())
            .onTapGesture { onToggleKey("form") }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Versicle. \(formV) Response. \(formR)" + (note.isEmpty ? "" : " \(note)"))
        }
        .padding(.horizontal, m.px(18))
        .padding(.vertical, m.px(15))
        .frame(maxWidth: .infinity, alignment: .leading)
        .background {
            if let tablet = UIImage(named: "tablet.png") {
                Image(uiImage: tablet).renderingMode(.template).resizable().foregroundStyle(wash).padding(1)
                    .accessibilityHidden(true)
            }
        }
        .overlay {
            Canvas { ctx, size in invitationRules(ctx, size, lining: p.lining, frontal: o.flat, seed: 161, share: 0.58) }
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
        .onChange(of: form) { _, next in
            let clergy = next != "private"
            let v = clergy ? specimen.priestVersicle : specimen.aloneVersicle
            let r = clergy ? specimen.priestResponse : specimen.aloneResponse
            let note = formNote(next)
            UIAccessibility.post(notification: .announcement, argument: "Versicle. \(v) Response. \(r)" + (note.isEmpty ? "" : " \(note)"))
        }
    }

    /// The opening versicle with its ✠ in the rubrics' red, where the hour prints it.
    private var openingVersicle: Text {
        let parts = specimen.openingVersicle.components(separatedBy: "✠")
        guard parts.count == 2 else { return Text(specimen.openingVersicle).foregroundColor(p.text) }
        return Text(parts[0]).foregroundColor(p.text) + Text("✠").foregroundColor(p.rubric) + Text(parts[1]).foregroundColor(p.text)
    }

    private func formTab(_ label: String, selected: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(label)
                .type(TextStyle(size: 12.48, line: 16, tracking: 1.25, smallCaps: true))
                .foregroundStyle(selected ? p.text : p.muted)
                .padding(.vertical, 3)
                .overlay(alignment: .bottom) {
                    if selected { Rectangle().fill(p.gold).frame(height: 1.5) }
                }
        }
        .buttonStyle(Quiet())
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

private struct SpecimenLitPool: View {
    @Environment(\.palette) private var p

    var body: some View {
        let color = HomeInk.of(p).nowPool
        Canvas { ctx, size in
            let rx = size.width * 0.68
            let ry = size.height * 0.85
            guard rx > 0, ry > 0 else { return }
            var pool = ctx
            pool.translateBy(x: size.width * 0.32, y: size.height * 0.5)
            pool.scaleBy(x: 1, y: ry / rx)
            pool.fill(
                Path(ellipseIn: CGRect(x: -rx, y: -rx, width: 2 * rx, height: 2 * rx)),
                with: .radialGradient(poolGradient(color), center: .zero, startRadius: 0, endRadius: rx)
            )
        }
        .padding(.horizontal, -8)
        .padding(.vertical, -2)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// The open hand-ruled 5-row typographic key beneath the specimen leaf.
private struct AboutRuledKeyList: View {
    let keys: [AboutBlockView]
    let litKey: String?
    let onToggle: (String) -> Void
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        let desc = Scale.body.sized(15.5, line: 23)
        VStack(spacing: 0) {
            ForEach(Array(keys.enumerated()), id: \.offset) { i, k in
                if i > 0 { RuledDivider(color: p.lining.opacity(0.19), weight: 0.8, seed: UInt32(180 + i)) }
                let active = litKey == k.id
                Button { onToggle(k.id) } label: {
                    HStack(alignment: .firstTextBaseline, spacing: m.px(10)) {
                        keyMark(k, desc: desc)
                            .frame(width: m.px(104), alignment: .leading)
                        Text(k.text).type(desc).foregroundStyle(p.text)
                            .multilineTextAlignment(.leading)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.vertical, m.px(8.3))
                    .padding(.horizontal, m.px(3))
                    .background { if active { PoolAlongRow(alpha: 0.85) } }
                }
                .buttonStyle(Quiet())
                .accessibilityLabel("\(k.spoken): \(k.text)")
                .accessibilityAddTraits(active ? .isSelected : [])
            }
            RuledDivider(color: p.lining.opacity(0.36), weight: 0.9, seed: 189)
        }
    }

    @ViewBuilder private func keyMark(_ k: AboutBlockView, desc: TextStyle) -> some View {
        switch k.ink {
        case "rubric":
            Text(k.mark).type(Scale.bodyItalic.sized(15.5, line: 23)).foregroundStyle(p.rubric)
        case "symbol":
            Text(k.mark).type(TextStyle(size: 15.5, line: 23, tracking: 1.3)).foregroundStyle(p.rubric)
        case "cross":
            Text(k.mark).type(Scale.body.sized(16.8, line: 23)).foregroundStyle(p.rubric)
        case "secret":
            (Text(k.mark + " ").foregroundColor(p.text) + Text(k.tail).foregroundColor(p.dark ? p.unsaid : p.muted)).type(desc)
        case "form":
            Text(k.mark).type(TextStyle(size: 13.44, line: 20, tracking: 1.35, smallCaps: true)).foregroundStyle(p.titulus)
        default:
            Text(k.mark).type(desc).foregroundStyle(p.text)
        }
    }
}

/// The three chronological beats in "An ancient prayer", along a hand-ruled marginal thread.
private struct AboutLineageList: View {
    let eras: [AboutBlockView]
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(eras.enumerated()), id: \.offset) { i, era in
                HStack(alignment: .top, spacing: m.px(14)) {
                    Rectangle().fill(o.flat).frame(width: 6, height: 6).rotationEffect(.degrees(45))
                        .padding(.top, m.px(7))
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: m.px(4)) {
                        Text(era.period)
                            .type(TextStyle(size: 13.12, line: 18, tracking: 1.45, smallCaps: true))
                            .foregroundStyle(p.titulus)
                            .accessibilityAddTraits(.isHeader)
                        Text(era.text)
                            .type(Scale.body.sized(20, line: 31))
                            .foregroundStyle(p.text)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.bottom, i == eras.count - 1 ? 0 : m.px(16.8))
            }
        }
        .padding(.top, m.px(4))
        .background(alignment: .leading) {
            Canvas { ctx, size in
                let y0 = m.px(10)
                let y1 = max(y0 + 1, size.height - m.px(24))
                ctx.fill(ruledLine(3, y0, 3, y1, 0.9, seed: 195), with: .color(p.lining.opacity(0.36)))
            }
            .frame(width: 6)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
    }
}

/// Shared ribbon/swatch colour lift for Apse dark mode.
func ordoRibbonColor(_ slug: String, _ p: Palette) -> Color {
    if p.dark && slug == "black" { return Color(hex: 0x6A7380) }
    return dayColor(slug, p)
}

/// Rare colours in a year's course (Rose, Black: 1..rareColorMaxDays total days).
func rareCourseColors(_ course: [CourseMonthView]?) -> Set<String> {
    guard let course, !course.isEmpty else { return [] }
    let maxDays = Int(rareColorMaxDays())
    var totals: [String: Int] = [:]
    for month in course {
        for run in month.runs {
            totals[run.color, default: 0] += Int(run.days)
        }
    }
    return Set(totals.compactMap { (1...maxDays).contains($0.value) ? $0.key : nil })
}

/// The current year's liturgical color ribbon and interactive 6-color diamond legend in "The Ordo".
private struct AboutOrdoRibbon: View {
    let course: [CourseMonthView]?
    let today: CivilDate
    let colors: [AboutOrdoColorView]
    /// What VoiceOver says for the drawn ribbon.
    let label: String
    let selected: String?
    let onSelect: (String) -> Void
    let onMonth: (Int, Int) -> Void
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m

    var body: some View {
        let span = Int(courseSpan())
        let gap = 3
        let total = 12 * span + 11 * gap
        let rare = rareCourseColors(course)

        VStack(alignment: .leading, spacing: 0) {
            if let course, !course.isEmpty {
                let day = min(max(Int(today.day), 1), span)
                let todayFrac = CGFloat((Int(today.month) - 1) * (span + gap) + day - 1) + 0.5
                let frac = todayFrac / CGFloat(total)

                GeometryReader { geo in
                    Canvas { ctx, size in
                        let unit = size.width / CGFloat(total)
                        let barTop: CGFloat = 8
                        let barH: CGFloat = 5
                        for (mi, month) in course.enumerated() {
                            let ox = mi * (span + gap)
                            var end = 0
                            for r in month.runs {
                                let col = ordoRibbonColor(r.color, p)
                                let alpha = (selected == nil || selected == r.color) ? 1.0 : 0.16
                                ctx.fill(
                                    Path(CGRect(x: CGFloat(ox + Int(r.start)) * unit, y: barTop, width: CGFloat(r.days) * unit, height: barH)),
                                    with: .color(col.opacity(alpha))
                                )
                                if selected == r.color && rare.contains(r.color) {
                                    let midX = (CGFloat(ox + Int(r.start)) + CGFloat(r.days) / 2.0) * unit
                                    ctx.fill(lozenge(CGPoint(x: midX, y: barTop - 4.5), 2.4), with: .color(col))
                                }
                                end = max(end, Int(r.start + r.days))
                            }
                            if end < span {
                                ctx.fill(
                                    Path(CGRect(x: CGFloat(ox + end) * unit, y: barTop + 2, width: CGFloat(span - end) * unit, height: 1)),
                                    with: .color(p.lining.opacity(0.22))
                                )
                            }
                        }
                        // Today's gilt diamond hanging beneath today's place
                        let x = size.width * frac
                        let r: CGFloat = 2.8
                        ctx.fill(lozenge(CGPoint(x: x, y: barTop + barH + 3 + r), r), with: .color(o.flat))
                    }
                    .contentShape(Rectangle())
                    .gesture(SpatialTapGesture().onEnded { value in
                        guard geo.size.width > 0 else { return }
                        let x = (value.location.x / geo.size.width) * CGFloat(total)
                        let mi = min(11, max(0, Int(x / CGFloat(span + gap))))
                        onMonth(Int(today.year), mi + 1)
                    })
                }
                .frame(height: 23)
                .accessibilityElement()
                .accessibilityLabel(label)

                // Each name stands at its own month's start, as the web's (view.rs AboutRibbonLabel).
                GeometryReader { geo in
                    ForEach(Array(["Jan", "Mar", "May", "Jul", "Sep", "Nov"].enumerated()), id: \.offset) { i, label in
                        Text(label).type(TextStyle(size: 10.88, line: 14, tracking: 0.9, smallCaps: true)).foregroundStyle(p.muted)
                            .fixedSize()
                            .offset(x: geo.size.width * CGFloat(2 * i * (span + gap)) / CGFloat(total))
                    }
                }
                .frame(height: m.px(14))
                .padding(.top, 2)
                .accessibilityHidden(true)
            }

            MetaLine(space: m.px(14)) {
                ForEach(Array(colors.enumerated()), id: \.offset) { _, c in
                    let isSelected = selected == c.slug
                    Button { onSelect(c.slug) } label: {
                        HStack(spacing: 5.5) {
                            Rectangle().fill(ordoRibbonColor(c.slug, p)).frame(width: 5.5, height: 5.5).rotationEffect(.degrees(45))
                            Text(c.name).type(Scale.body.sized(13.76, line: 18)).foregroundStyle(isSelected ? p.text : p.muted)
                        }
                        .padding(.vertical, 3)
                        .overlay(alignment: .bottom) {
                            if isSelected { Rectangle().fill(p.gold).frame(height: 1.5) }
                        }
                    }
                    .buttonStyle(Quiet())
                    .accessibilityLabel("\(c.name): \(c.meaning)")
                    .accessibilityAddTraits(isSelected ? .isSelected : [])
                }
            }
            .padding(.top, m.px(10))

            if let active = colors.first(where: { $0.slug == selected }) {
                let note = (course.map { !$0.isEmpty ? colorDaysNote(course: $0, color: active.slug, year: today.year) : "" }) ?? ""
                let line = "\(active.name) — \(active.meaning)" + (note.isEmpty ? "" : " (\(note))")
                Text(line)
                    .type(Scale.bodyItalic.sized(14.4, line: 20))
                    .foregroundStyle(p.muted)
                    .padding(.top, m.px(6))
            }
        }
        .padding(.top, m.px(14))
        .padding(.bottom, m.px(4))
    }
}

/// One horizontal hand-ruled stroke (`ruledLine`) across the full width.
private struct RuledDivider: View {
    let color: Color
    let weight: CGFloat
    let seed: UInt32

    var body: some View {
        Canvas { ctx, size in
            ctx.fill(ruledLine(0, size.height / 2, size.width, size.height / 2, weight, seed: seed), with: .color(color))
        }
        .frame(height: max(1, weight))
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/**
 * Home's pool of light (`poolGradient`), laid along an About row as the web's
 * `.about-hour.is-current::before`: an ellipse half the row wide and nearly its height, brightest
 * behind the name (29% across, a little under the middle), feathered in from the row's start so
 * no edge of it lies on a rule.
 */
private struct PoolAlongRow: View {
    var alpha: Double = 1
    @Environment(\.palette) private var p

    var body: some View {
        let color = HomeInk.of(p).nowPool.opacity(alpha)
        Canvas { ctx, size in
            let rx = size.width * 0.5
            let ry = size.height * 0.46
            guard rx > 0, ry > 0 else { return }
            var pool = ctx
            pool.translateBy(x: size.width * 0.29, y: size.height * 0.46)
            pool.scaleBy(x: 1, y: ry / rx)
            pool.fill(
                Path(ellipseIn: CGRect(x: -rx, y: -rx, width: 2 * rx, height: 2 * rx)),
                with: .radialGradient(poolGradient(color), center: .zero, startRadius: 0, endRadius: rx)
            )
        }
        .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.14)], startPoint: .leading, endPoint: .trailing))
        .padding(.vertical, 1)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

extension Period {
    /// A period by its table's label, as the web's `period_ornament`: the star for the night, the
    /// moon for any but night, morning and day.
    static func named(_ label: String) -> Period {
        switch label.lowercased() {
        case "night": return .night
        case "morning": return .morning
        case "day": return .day
        default: return .evening
        }
    }
}
