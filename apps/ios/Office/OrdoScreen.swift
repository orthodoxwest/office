import SwiftUI
import UIKit

/// One month of the ordo, brought to `day` when one is asked for (the web's #d-date).
struct OrdoPage: View {
    let year: Int
    let month: Int
    let day: Int
    @EnvironmentObject private var model: AppModel

    var body: some View {
        let (y, mo) = (year, month)
        Loaded(key: "\(y)-\(mo)", motion: model.motion(to: .ordo(year: y, month: mo, day: day))) {
            try Office.core.get().ordoMonth(year: Int32(y), month: Int32(mo))
        } content: { view in
            OrdoScreen(month: view, focusDay: day, page: .ordo(year: y, month: mo, day: day))
        }
        .background(PlasterWall())
        .toolbar(.hidden, for: .navigationBar)
    }
}

/// A year's frontispiece: arithmetic, drawn at once; the year's course under its month strip
/// follows from the engine, in the room kept for it.
struct YearPage: View {
    let year: Int
    @EnvironmentObject private var model: AppModel
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var course: (year: Int, months: [CourseMonthView])?

    var body: some View {
        // Drawn at once, so another year moves in as soon as it is asked for.
        ZStack {
            OrdoYearScreen(view: ordoYear(year: Int32(year)), course: course?.year == year ? course?.months : nil)
                // Drawn once the year's course has come.
                .screenshotReady(.year(year), ready: course?.year == year)
                .id(year)
                .transition(inPlace(model.motion(to: .year(year)), reduceMotion: reduceMotion))
        }
        .animation(Tempo.travel.animation, value: year)
        .background(PlasterWall())
        .toolbar(.hidden, for: .navigationBar)
        .task(id: year) {
            let y = year
            if case let .success(months) = await compose({ try Office.core.get().ordoCourse(year: Int32(y)) }), !Task.isCancelled {
                course = (y, months)
            }
        }
    }
}

extension View {
    /// The ordo's column: the prayer measure on a phone, the web's 56rem calendar on a wide screen.
    func ordoColumn(_ m: Metrics, wide: Bool) -> some View {
        Group {
            if wide {
                frame(maxWidth: 896).padding(.horizontal, 24).frame(maxWidth: .infinity)
            } else {
                measured(m)
            }
        }
    }
}

/// One month of the ordo, as the web's month page: year and month navigation, then the days.
struct OrdoScreen: View {
    let month: OrdoMonthView
    let focusDay: Int
    /// The page it is, which marks itself drawn for the screenshots once the day asked for is placed.
    let page: Page
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m
    @Environment(\.wide) private var wide
    @State private var allDetails = false
    /// Whether a phone's rank key is unfolded (the web's `.calendar-ranks-toggle`); never kept.
    @State private var ranksOpen = false
    /// The month faded out while "Show office details" changes every day at once.
    @State private var dimmed = false
    @State private var focused = false
    /// Whether the day asked for has been set in place: until then the month is held unseen, so it
    /// appears at the day with nothing moving (the web's month page holds itself the same way).
    @State private var placed = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// The scroll view's height, and the pinned month heading's as last laid out.
    @State private var viewport: CGFloat = 0
    @State private var heading: CGFloat = 0
    /// The wall's frame on the screen, for the pinned heading's copy of it.
    @State private var wall: CGRect = .zero
    /// Where the month heading pins, down from the screen's top (below the sensor housing), and
    /// where the heading stands now: pinned, its wall reaches up over that strip.
    @State private var pinLine: CGFloat = 0
    @State private var headingTop: CGFloat = .infinity

    /// Where the day before a day asked for is brought: clear of the pinned month heading, a
    /// little below it (the web's `scroll-margin-top`, 3.5rem at the default size, less the row
    /// it keeps for that day). The heading grows with the reader's type; one not yet laid out is
    /// taken at its text's line and padding. The day's mark has no height, so its top stands at
    /// this share of the screen.
    private var focus: UnitPoint {
        let pinned = heading > 0 ? heading : 28 * m.type + m.px(12.8)
        return viewport > 0 ? UnitPoint(x: 0.5, y: min(1, (pinned + m.px(15.2)) / viewport)) : .top
    }

    var body: some View {
        let year = Int(month.year), number = Int(month.month)
        ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(spacing: 0, pinnedViews: [.sectionHeaders]) {
                    SiteHeader().id("top")
                    OrdoHeader(year: year, month: number, roman: nil, course: month.course, onFind: { model.open(.find("")) })
                        .ordoColumn(m, wide: wide).padding(.top, m.px(17.6))
                    tools.ordoColumn(m, wide: wide).padding(.top, m.px(wide ? 16 : 10.4))
                    // A phone keeps the key folded under "Rank key", as the web's; a wide screen
                    // keeps it open, its ranks' titles a hover away on the web.
                    VStack(spacing: 0) {
                        if wide || ranksOpen { rankKey.transition(.unfold) }
                    }
                    .ordoColumn(m, wide: wide).padding(.bottom, m.px(wide || ranksOpen ? 15.6 : 10.4))
                    // The month's heading stays pinned while its days scroll under it (the web's
                    // sticky `.month h2`), so the way back to the top stays in reach.
                    Section {
                        // The month's days are laid out together, not lazily: a lazy stack guesses
                        // the heights of rows it has not laid out, so a day brought into view landed
                        // short or long from one opening to the next.
                        VStack(spacing: 0) {
                            if wide { DayColumns().ordoColumn(m, wide: wide).opacity(dimmed ? 0 : 1) }
                            ForEach(month.days, id: \.date.day) { d in
                                // Where a day asked for is brought: a mark of no height at its top, which
                                // `focus` sets clear of the pinned heading.
                                Color.clear.frame(height: 0).id("d-\(d.date.day)")
                                DayRow(d: d, isToday: d.date == model.today, allDetails: allDetails, turning: dimmed)
                                    .ordoColumn(m, wide: wide)
                                    .opacity(dimmed ? 0 : 1)
                            }
                        }
                    } header: {
                        MonthHeading(name: monthName(number)) {
                            if reduceMotion {
                                scroll.scrollTo("top", anchor: .top)
                            } else {
                                withAnimation(Tempo.travel.animation) { scroll.scrollTo("top", anchor: .top) }
                            }
                        }
                        .ordoColumn(m, wide: wide)
                        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { heading = $0 }
                        // Only near the top, where it can pin: further down, a scroll does not set the page again.
                        .onGeometryChange(for: CGFloat.self) { min($0.frame(in: .global).minY, 160) } action: { headingTop = $0 }
                        // Pinned, it hides the days passing beneath it down to its rule with the
                        // wall's own copy, lined up with the wall, as the web's sticky heading's
                        // fixed copy and the Android app's: no box shows, pinned or at rest. Pinned
                        // below the sensor housing, the copy reaches up to the screen's top, so no
                        // day shows above the heading.
                        .background {
                            WallCopy(wall: wall)
                                .padding(.bottom, -4.5)
                                .padding(.top, headingTop <= pinLine + 0.5 ? -pinLine : 0)
                        }
                    }
                    let prev = number == 1 ? (year - 1, 12) : (year, number - 1)
                    let next = number == 12 ? (year + 1, 1) : (year, number + 1)
                    Continuation(
                        previousLabel: "Previous month",
                        previous: pickerYears.contains(prev.0) ? monthName(prev.1) : nil,
                        onPrevious: { model.open(.ordo(year: prev.0, month: prev.1, day: 0)) },
                        middle: "\(year) Ordo",
                        onMiddle: { model.open(.year(year)) },
                        nextLabel: "Next month",
                        next: pickerYears.contains(next.0) ? monthName(next.1) : nil,
                        onNext: { model.open(.ordo(year: next.0, month: next.1, day: 0)) }
                    )
                    .ordoColumn(m, wide: wide)
                    .padding(.top, m.px(44))
                    Footer()
                }
            }
            .opacity(focusDay > 0 && !placed ? 0 : 1)
            // Held unseen until placed, so drawn only then.
            .screenshotReady(page, ready: placed)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { viewport = $0 }
            .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).minY + $0.safeAreaInsets.top } action: { pinLine = $0 }
            // The wall's frame, as `PlasterWall` stands it: the whole screen, under the bars.
            .background {
                GeometryReader { _ in
                    Color.clear.onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { wall = $0 }
                }
                .ignoresSafeArea()
            }
            .onChange(of: viewport, initial: true) {
                // A day asked for is brought into view once, when the screen's height is known to
                // place it by; after that the reader's own place stands.
                guard viewport > 0, !focused else { return }
                focused = true
                if focusDay > 0 {
                    // The day before comes to rest under the heading, so the day asked for is
                    // found among its neighbours, as the web's `scroll-margin-top` keeps a row
                    // above it; the month's first day has none before it here.
                    let anchorDay = max(1, focusDay - 1)
                    // Again once the rows the first move brought in are laid out: the first
                    // lands on rows taken at a guessed height, some points off (#891).
                    DispatchQueue.main.async {
                        scroll.scrollTo("d-\(anchorDay)", anchor: focus)
                        DispatchQueue.main.async {
                            scroll.scrollTo("d-\(anchorDay)", anchor: focus)
                            placed = true
                        }
                    }
                } else {
                    placed = true
                }
            }
        }
    }

    /// The ranks spelled out, each abbreviation in its days' ink, as the web's key: a phone has no titles to hover.
    private static let rankNames = [
        ("1cl", "first class"), ("2cl", "second class"), ("gd", "greater double"), ("d", "double"),
        ("sd", "semi-double"), ("s", "simple"), ("f2", "privileged feria"),
    ]

    private var rankKey: some View {
        // No-break spaces keep each abbreviation with its name when the line wraps.
        let key = Self.rankNames.enumerated().reduce(Text("")) { line, entry in
            let (i, (abbr, name)) = entry
            let ink: Color = ["1cl", "2cl", "gd"].contains(abbr) ? p.rubric : abbr == "d" ? p.kalendarBlue : p.text
            return line + Text(i > 0 ? " · " : "") + Text(abbr).foregroundColor(ink)
                + Text("\u{00A0}" + name.replacingOccurrences(of: " ", with: "\u{00A0}"))
        }
        return key.type(Scale.small.sized(12, line: 17.4).textFigures()).foregroundStyle(p.muted)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Ranks: " + Self.rankNames.map(\.1).joined(separator: ", "))
    }

    /// "Show office details": the month fades out, every day opens or closes at once, and the
    /// month fades back in, as the web's and Android's ordo (70ms out, 140ms in), rather than
    /// thirty days unfolding together. Under Reduce Motion the days simply change.
    private func turnAll() {
        let next = !allDetails
        let notice = next ? "Office details shown" : "Office details hidden"
        guard !reduceMotion else {
            allDetails = next
            UIAccessibility.post(notification: .announcement, argument: notice)
            return
        }
        withAnimation(Tempo.monthOut.animation) { dimmed = true } completion: {
            var still = Transaction()
            still.disablesAnimations = true
            withTransaction(still) { allDetails = next }
            withAnimation(Tempo.monthIn.animation) { dimmed = false }
            UIAccessibility.post(notification: .announcement, argument: notice)
        }
    }

    /// The marks' key and "Show office details", and on a phone "Rank key", on one line where it
    /// holds them, spread across it as the web's `.calendar-tools`; else the key over the two.
    private var tools: some View {
        let small = Scale.small.sized(12, line: 17.4)
        let legend = HStack(spacing: 0) {
            Text("§ Fasting · ").type(small).foregroundStyle(p.muted)
            FishIcon(color: p.muted).padding(.trailing, m.px(3))
            Text("Abstinence").type(small).foregroundStyle(p.muted)
        }
        .fixedSize()
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Section mark: fasting. Fish: abstinence.")
        let details = Button { turnAll() } label: {
            Text(allDetails ? "Hide office details" : "Show office details").type(Scale.small).foregroundStyle(p.accent).underline()
                .fixedSize()
                .padding(.vertical, m.px(12))
        }
        .buttonStyle(Quiet())
        return ViewThatFits(in: .horizontal) {
            HStack(spacing: m.px(16)) {
                legend
                Spacer(minLength: 0)
                details
                if !wide {
                    Spacer(minLength: 0)
                    ranksToggle
                }
            }
            VStack(alignment: .leading, spacing: 0) {
                legend.frame(minHeight: 44)
                HStack(spacing: m.px(16)) {
                    details
                    Spacer(minLength: 0)
                    if !wide { ranksToggle }
                }
            }
            VStack(alignment: .leading, spacing: 0) {
                legend.frame(minHeight: 44)
                details
                if !wide { ranksToggle }
            }
        }
        .frame(minHeight: 44)
    }

    /// "Rank key ▾", in the accent, as the web's phone toggle: it unfolds the key under the tools.
    private var ranksToggle: some View {
        Button {
            withAnimation(disclosing(!ranksOpen)) { ranksOpen.toggle() }
        } label: {
            HStack(spacing: 0) {
                Text("Rank key").type(Scale.small.sized(12.48, line: 18)).foregroundStyle(p.accent)
                Caret(open: ranksOpen, color: p.accent, scale: 12.48 / 11.52)
            }
            .fixedSize()
            .frame(minHeight: 44)
        }
        .buttonStyle(Quiet())
        .accessibilityValue(ranksOpen ? "Expanded" : "Collapsed")
    }
}

/**
 * The ordo's title, year navigation and month strip. `month` is the month shown, or nil on the
 * year's frontispiece, which takes "Anno Domini" and `roman` for its subtitle. A wide screen
 * sets the title beside the year's navigation, and the twelve months on one line.
 */
private struct OrdoHeader: View {
    let year: Int
    let month: Int?
    let roman: String?
    let course: [CourseMonthView]?
    /// How much of the year's course the frontispiece's stroke has uncovered, 0 to 1.
    var laid: Double = 1
    var selectedColor: String? = nil
    var rareColors: Set<String> = []
    /// Opens the search, whose field stands between the header and the strip.
    var onFind: (() -> Void)? = nil
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m
    @Environment(\.wide) private var wide

    var body: some View {
        // As the web's ordo: the title and the year's links over a hairline, the search, then the
        // month strip, the page's parts a little apart (`.calendar`'s gap, 1rem from 701px).
        let gap = m.px(wide ? 16 : 10.4)
        VStack(spacing: 0) {
            Group {
                if wide {
                    // The web's desktop header: the title beside the year's navigation, then the months on one line.
                    HStack {
                        title
                        Spacer(minLength: 32)
                        yearNav
                    }
                } else {
                    VStack(spacing: 0) {
                        title
                        yearNav.padding(.top, m.px(8))
                    }
                }
            }
            .padding(.top, m.px(10.4))
            .padding(.bottom, m.px(16))
            .background(rules)
            if let onFind {
                // The web's search field under the ordo's title, which opens the search page.
                SearchEntry(action: onFind).padding(.top, gap)
            }
            Group {
                if wide {
                    strip.overlay(alignment: .bottom) { Rectangle().fill(p.border).frame(height: 1) }
                } else {
                    strip
                }
            }
            .padding(.top, gap)
        }
    }

    /// The frontispiece's hairline below; it opens as the hours do, with its headpiece alone and no rule above.
    private var rules: some View {
        VStack(spacing: 0) {
            Spacer()
            Rectangle().fill(p.border).frame(height: 1)
        }
    }

    private var title: some View {
        VStack(spacing: 0) {
            Headpiece()
            GlossMark(gloss: detailGlosses.ordo, label: "\(String(year)) Ordo", reaches: false) {
                Text("\(String(year)) Ordo").type(TextStyle(size: wide ? 34.4 : 28, line: wide ? 39.6 : 34, oldstyle: true)).foregroundStyle(p.text)
            }
            .padding(.top, m.px(2))
            .accessibilityAddTraits(.isHeader)
            .accessibilityHeading(.h1)
            // The frontispiece reads as the printed ordo's title page.
            let isFrontispiece = month == nil && !(roman ?? "").isEmpty
            let subtitle = isFrontispiece ? "Anno Domini \(roman ?? "")" : "Feasts & daily observances"
            Text(subtitle).type(wide ? Scale.small.sized(13.6) : Scale.small).foregroundStyle(p.muted).padding(.top, m.px(4.8))
                .accessibilityLabel(isFrontispiece ? "Anno Domini \(year)" : subtitle)
        }
    }

    /// Previous and next year keep the page's kind: a month's, or the frontispiece.
    private func sameView(_ y: Int) {
        if let month { model.open(.ordo(year: y, month: month, day: 0)) } else { model.open(.year(y)) }
    }

    private var yearNav: some View {
        // Old-style figures among the words, as the web's `.year-nav a`.
        let nav = TextStyle(size: 12.8, line: 20.5, oldstyle: true)
        let t = model.today
        return HStack(spacing: 0) {
            // The years stop where the date picker's do (pickerYears), as the web's.
            if pickerYears.contains(year - 1) {
                Button { sameView(year - 1) } label: { cell("‹ \(String(year - 1))", nav) }
                    .buttonStyle(Quiet()).accessibilityLabel("Previous year, \(String(year - 1))")
            } else {
                Color.clear.frame(maxWidth: wide ? 0 : .infinity, maxHeight: 0)
            }
            GiltPoint()
            Button { model.open(.ordo(year: Int(t.year), month: Int(t.month), day: Int(t.day))) } label: {
                // Always underlined in the gold line, in any year, as the web's `.calendar-today-link`;
                // the rule spans the cell, less its inset.
                Text("Today").type(nav).foregroundStyle(p.accent)
                    .padding(m.px(12))
                    .frame(maxWidth: wide ? nil : .infinity)
                    .goldUnderline(true, p.goldLine, inset: m.px(wide ? 12 : 24))
            }
            .buttonStyle(Quiet())
            .accessibilityHint("Opens today in the ordo")
            GiltPoint()
            if pickerYears.contains(year + 1) {
                Button { sameView(year + 1) } label: { cell("\(String(year + 1)) ›", nav) }
                    .buttonStyle(Quiet()).accessibilityLabel("Next year, \(String(year + 1))")
            } else {
                Color.clear.frame(maxWidth: wide ? 0 : .infinity, maxHeight: 0)
            }
        }
        .frame(minHeight: 44)
    }

    private func cell(_ s: String, _ style: TextStyle) -> some View {
        Text(s).type(style).foregroundStyle(p.accent).padding(m.px(12)).frame(maxWidth: wide ? nil : .infinity)
    }

    // The month strip: the shown month in the titulus under a gilt point (the web's
    // `.month-jump a[aria-current]`), clear of the year's course below; and under each
    // month the year's course (`CourseBand`), with today's lozenge hung beneath at today's place.
    // A phone sets the months six to a line; at large Dynamic Type, four, so each name keeps its line.
    private var strip: some View {
        let t = model.today
        let rows: [[Int]] = wide ? [Array(1...12)] : m.type > 1.5 ? [Array(1...4), Array(5...8), Array(9...12)] : [Array(1...6), Array(7...12)]
        return VStack(spacing: 0) {
            ForEach(rows, id: \.self) { row in
                HStack(spacing: 0) {
                    ForEach(row, id: \.self) { mo in
                        let current = mo == month
                        let todays = Int(t.year) == year && Int(t.month) == mo
                        VStack(spacing: 0) {
                            Button { model.open(.ordo(year: year, month: mo, day: 0)) } label: {
                                Text(monthShort(mo).uppercased()).type(.label(12.48, 0.06))
                                    .foregroundStyle(current ? p.titulus : p.muted)
                                    .lineLimit(1)
                                    .frame(maxWidth: .infinity, minHeight: 44)
                                    .overlay(alignment: .top) {
                                        // Centred 6.5pt below the cell's top, as on the web and Android.
                                        if current { GiltPoint().padding(.top, 4) }
                                    }
                            }
                            .buttonStyle(Quiet())
                            .accessibilityLabel(monthName(mo))
                            .accessibilityAddTraits(current ? .isSelected : [])
                            CourseBand(
                                band: course.flatMap { mo - 1 < $0.count ? $0[mo - 1] : nil },
                                today: todays ? Int(t.day) : nil,
                                index: mo - 1,
                                stroke: laid,
                                selectedColor: selectedColor,
                                rareColors: rareColors
                            )
                        }
                    }
                }
            }
        }
    }
}

/**
 * One month's band of the year's course under the strip, as the web's `.month-course`: the rows'
 * colour rails laid on their side, a day to a 31st of the month's width (`courseSpan()`), so a
 * short month ends early and the strip's hairline, the band's lowest line, shows in its tail;
 * each run's edges on whole pixels, as the web's `crispEdges`. Today's lozenge hangs beneath the
 * band at today's place. Its 11pt are kept whether the course has come or not, so nothing moves
 * when it does; drawn for the eye alone. `stroke` is how far the frontispiece's one stroke has
 * crossed the year (0 to 1), animatable so it draws frame by frame; the month at `index` (from 0)
 * is uncovered for its twelfth of it, so every band follows the one front.
 */
private struct CourseBand: View, Animatable {
    let band: CourseMonthView?
    let today: Int?
    let index: Int
    var stroke: Double
    var selectedColor: String? = nil
    var rareColors: Set<String> = []
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m
    @Environment(\.displayScale) private var scale

    var animatableData: Double {
        get { stroke }
        set { stroke = newValue }
    }

    var body: some View {
        let laid = CGFloat(min(1, max(0, stroke * 12 - Double(index))))
        let (band, today, p, scale, r) = (band, today, p, scale, m.px(2.5))
        let sel = selectedColor
        let rare = rareColors
        Canvas { ctx, size in
            let snap = { (v: CGFloat) in (v * scale).rounded() / scale }
            let top = snap(1), height = snap(3), hair = 1 / scale
            ctx.fill(Path(CGRect(x: 0, y: top + height - hair, width: size.width, height: hair)), with: .color(p.border))
            if let band {
                let span = CGFloat(courseSpan())
                // The stroke uncovers the band from the left; nothing else moves.
                ctx.clip(to: Path(CGRect(x: 0, y: 0, width: size.width * laid, height: size.height)))
                for run in band.runs {
                    let x0 = snap(size.width * CGFloat(run.start) / span)
                    let x1 = snap(size.width * CGFloat(run.start + run.days) / span)
                    let alpha = (sel == nil || sel == run.color) ? 1.0 : 0.16
                    if x1 > x0 { ctx.fill(Path(CGRect(x: x0, y: top, width: x1 - x0, height: height)), with: .color(titleColor(run.color, p).opacity(alpha))) }
                }
            }
        }
        .overlay {
            if today != nil || (sel != nil && rare.contains(sel!)) {
                Canvas { ctx, size in
                    if let band, let sel, rare.contains(sel) {
                        let span = CGFloat(courseSpan())
                        let pinCol = ordoRibbonColor(sel, p)
                        for run in band.runs where run.color == sel {
                            let midX = size.width * (CGFloat(run.start) + CGFloat(run.days) / 2.0) / span
                            ctx.fill(lozenge(CGPoint(x: midX, y: 7.5), m.px(2.4)), with: .color(pinCol))
                        }
                    }
                    if let today {
                        // The web's 0.22rem square turned on its point, centred 7.5pt under the cell.
                        ctx.fill(lozenge(CGPoint(x: size.width * CGFloat(coursePlace(day: Int32(today))), y: 7.5), r), with: .color(p.gold))
                    }
                }
            }
        }
        .frame(height: 11)
        .frame(maxWidth: .infinity)
        .accessibilityHidden(true)
    }
}

/// A Kalendar's month, its rubricated heading in the titulus over the ornament's double rule and its lozenge; the way back to the top.
private struct MonthHeading: View {
    let name: String
    let top: () -> Void
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m

    var body: some View {
        HStack(spacing: 0) {
            Text(name).type(TextStyle(size: 21.6, line: 28, tracking: 1.3, smallCaps: true, capitals: true)).foregroundStyle(p.titulus)
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
                .accessibilityHeading(.h2)
            Button(action: top) {
                Text("↑").type(Scale.body.sized(16, line: 20)).foregroundStyle(p.muted).padding(.horizontal, m.px(14)).padding(.vertical, m.px(6))
            }
            .buttonStyle(Quiet())
            .accessibilityLabel("Back to the top")
        }
        .padding(.vertical, m.px(6.4))
        // Every month's rule takes the lozenge, echoing the hour's title (the web's `.month h2::after`):
        // a 6pt square of the lining's terracotta, ringed in the ground.
        .overlay(alignment: .bottom) { OrnamentRule(lozengeSize: 4.24, ring: p.bg, ink: p.lining) }
    }
}

/**
 * The ornament's double rule along a heading's foot, with a lozenge at its centre in the gilding
 * or `ink`, ringed in the ground where `ring`.
 */
private struct OrnamentRule: View {
    let lozengeSize: CGFloat?
    let ring: Color?
    var ink: Color?
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m

    var body: some View {
        Canvas { ctx, size in
            for y in [size.height - 0.5, size.height - 2.5] {
                var line = Path()
                line.move(to: CGPoint(x: 0, y: y))
                line.addLine(to: CGPoint(x: size.width, y: y))
                ctx.stroke(line, with: .color(o.line), lineWidth: 1)
            }
            let c = CGPoint(x: size.width / 2, y: size.height - 1.5)
            if let lozengeSize {
                if let ring { ctx.fill(lozenge(c, m.px(lozengeSize + 2)), with: .color(ring)) }
                ctx.fill(lozenge(c, m.px(lozengeSize)), with: .color(ink ?? o.flat))
            }
        }
        .frame(height: 12)
        .offset(y: 4.5)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// A day of the month: its colour as a rail, the date, the feast and its marks, and its disclosures.
private struct DayRow: View {
    let d: OrdoDayView
    let isToday: Bool
    let allDetails: Bool
    /// The month is faded while "Show office details" changes every day at once.
    var turning = false
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m
    @Environment(\.wide) private var wide
    @State private var details: Bool?
    /// A finger on the day's date: the row lies under home's pool of light (`Holding`).
    @State private var held = false
    /// How far the row stands from the window's left edge: from 1000pt wide the margin holds Today.
    @State private var left: CGFloat = 0

    private var hasLauds: Bool { !d.benedictusAntiphon.isEmpty || d.laudsPreces || d.laudsSuffrage || d.laudsCross || !d.laudsComms.isEmpty }
    private var hasVespers: Bool { !d.magnificatAntiphon.isEmpty || d.vespersPreces || d.vespersSuffrage || d.vespersCross || !d.vespersComms.isEmpty || !d.vespersNote.isEmpty }
    private var hasDetails: Bool { !d.commemorations.isEmpty || hasLauds || d.hoursPreces || hasVespers }

    /// The day's commemorations that open its office details, each with its feast's page: one its
    /// Lauds or Vespers already names with an antiphon is not named twice (as the web's `build_month`).
    private var dayComms: [CommemorationView] {
        let named = Set((d.laudsComms + d.vespersComms).map { $0.name })
        return d.commemorations.enumerated()
            .map { i, name in CommemorationView(name: name, incipit: "", feastId: i < d.commemorationIds.count ? d.commemorationIds[i] : "") }
            .filter { !named.contains($0.name) }
    }

    /// One stop for VoiceOver: the date, its colour and observances, and the feast.
    private var spoken: String {
        let rank = d.rankFull.isEmpty ? d.rank : d.rankFull
        return [
            spokenDay(d.date, today: model.today),
            d.feast,
            "liturgical color: \(d.color)",
            d.fast ? "fasting" : nil,
            d.abstinence ? "abstinence" : nil,
            rank.isEmpty ? nil : rank,
        ].compactMap { $0 }.joined(separator: ". ")
    }

    var body: some View {
        if wide { table } else { card }
    }

    /// The day's page; the month's visit notes the day, so a return to it opens there.
    private func openDay() {
        model.choseInOrdo(d.date)
        model.open(.home(d.date))
    }

    /// A day's rank is its ink, as in a Book of Hours: the great feasts red-letter, doubles slate blue, lesser days black.
    private var rankInk: Color? {
        switch d.rank {
        case "1cl", "2cl", "gd": return p.rubric
        case "d": return p.kalendarBlue
        default: return nil
        }
    }

    /// The feast's name in its rank's ink, a first-class feast's with a small painted cross before it;
    /// when backed by a feast page, only the words themselves open it so blank row space still toggles
    /// Office details.
    @ViewBuilder
    private func feastName(_ style: TextStyle, fill: Bool = true) -> some View {
        let em = style.size * m.type
        let linked = !d.feastId.isEmpty
        let label = HStack(alignment: .firstTextBaseline, spacing: 0) {
            if d.rank == "1cl" {
                PaintedMark(.cross, size: em * 0.62, color: p.lining).padding(.trailing, em * 0.32)
            }
            Text(d.feast)
                .underline(linked, color: p.goldLine)
                .type(style)
                .foregroundStyle(rankInk ?? p.text)
                .multilineTextAlignment(.leading)
        }
        if linked {
            let button = Button {
                model.choseInOrdo(d.date)
                model.open(.feast(d.feastId))
            } label: {
                label
            }
            .buttonStyle(Quiet())
            .accessibilityLabel(d.feast)
            .accessibilityHint("Opens the feast's page")
            if fill {
                HStack(spacing: 0) {
                    button
                    Spacer(minLength: 0)
                }
            } else {
                button
            }
        } else {
            label
                .frame(maxWidth: fill ? .infinity : nil, alignment: .leading)
                .accessibilityHidden(true)
        }
    }

    /// The fast's §, as `glyph` draws it, naming itself in its note.
    private func fastMark<Glyph: View>(@ViewBuilder _ glyph: @escaping () -> Glyph) -> some View {
        NoteMark(name: markWords.fasting, label: "Fasting", mark: glyph)
    }

    /// The fish, naming itself in its note.
    private var abstinenceMark: some View {
        NoteMark(name: markWords.abstinence, label: "Abstinence") { FishIcon(color: p.muted) }
    }

    /// The rank's letters, as `letters` draws them, naming the rank in its note; bare where the day
    /// has no rank's name (as the web's plain span).
    @ViewBuilder private func rankMark<Letters: View>(@ViewBuilder _ letters: @escaping () -> Letters) -> some View {
        if d.rankFull.isEmpty {
            letters().accessibilityHidden(true)
        } else {
            NoteMark(name: d.rankFull, label: d.rankFull, mark: letters)
        }
    }

    /// The ordo's bracketed line for an observance kept by monastics and oblates only (the web's
    /// `.day-monastic`): quiet like a commemoration, never read as the day.
    @ViewBuilder private var monastic: some View {
        let style = TextStyle(size: 13.6, line: 20.4, italic: true, oldstyle: true)
        ForEach(d.monastic, id: \.heading) { o in
            if o.rank.isEmpty {
                monasticHeading(o, style: style)
                    .padding(.top, m.px(2.4))
            } else {
                // Beside the heading where the line holds both; a long heading takes its line and
                // the rank goes under it, as Android's FlowRow and FeastScreens' TextLabel do.
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .firstTextBaseline, spacing: m.px(4)) {
                        monasticHeading(o, style: style)
                        monasticRank(o, style: style)
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        monasticHeading(o, style: style)
                        monasticRank(o, style: style)
                    }
                }
                .padding(.top, m.px(2.4))
            }
            if !o.office.isEmpty { Text(o.office).type(style).foregroundStyle(p.muted) }
        }
    }

    @ViewBuilder private func monasticHeading(_ o: MonasticView, style: TextStyle) -> some View {
        GlossMark(gloss: detailGlosses.monastic, label: "[\(o.heading)]", reaches: false) {
            Text("[\(o.heading)]").type(style).foregroundStyle(p.muted)
        }
    }

    @ViewBuilder private func monasticRank(_ o: MonasticView, style: TextStyle) -> some View {
        if o.rankFull.isEmpty {
            Text(o.rank).type(style).foregroundStyle(p.muted)
        } else {
            NoteMark(name: o.rankFull, label: o.rankFull) {
                Text(o.rank).type(style).foregroundStyle(p.muted)
            }
        }
    }

    /// Whether the margin beside the table holds Today: the web's from 1000px, where the table
    /// stands this far in.
    private var margin: Bool { left >= 64 }

    private var anyOpen: Bool { (details ?? allDetails) && hasDetails }

    /// The day's one disclosure, "Office details", which holds its commemorations and its office.
    @ViewBuilder private var disclosureButtons: some View {
        if hasDetails { small("Office details", details ?? allDetails, toggle: toggleDetails) }
    }

    /// Opens or closes the day's details. A tap on the row, off its date, its marks and the open
    /// digest, does it too: the row is read in place, and only the date leads to the day (the
    /// web's row). A gesture, not a control: the disclosure is VoiceOver's way in, and the marks
    /// and the disclosure, which are buttons, take their own taps first.
    private func toggleDetails() {
        guard hasDetails else { return }
        let open = details ?? allDetails
        withAnimation(disclosing(!open)) { details = !open }
    }

    private var secondLine: some View {
        // Today is said once, in the gold of its number, at the right of today's second line,
        // which is otherwise empty: no row keeps a line for it.
        HStack(alignment: .center, spacing: 0) {
            disclosureButtons
            if isToday {
                Spacer(minLength: m.px(8))
                todayNote.padding(.trailing, m.px(8))
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, m.px(2.5))
    }

    /// Today's number and note: the gold, darkened by day (the web's `--today-ink`), since the
    /// gold reads 3.5:1 on today's wash, too light for type this small.
    private var todayInk: Color { p.dark ? p.gold : Color(hex: 0x76561A) }

    /// "Today", in small caps and the ink of today's number.
    private var todayNote: some View {
        Text("Today").type(TextStyle(size: 13.12, line: 18, tracking: 1.31, smallCaps: true))
            .foregroundStyle(todayInk)
            .accessibilityHidden(true)
    }

    /// What the open disclosure unfolds: the day's commemorations, and the office digest.
    @ViewBuilder private var disclosed: some View {
        let open = details ?? allDetails
        // Changed by the month's "Show office details", it is simply there or gone while the month
        // is faded; opened on its own, it unfolds.
        if open && hasDetails { Digest(d: d, dayComms: dayComms, hasLauds: hasLauds, hasVespers: hasVespers).transition(turning ? .identity : .unfold) }
    }

    private func small(_ label: String, _ open: Bool, toggle: @escaping () -> Void) -> some View {
        Button(action: toggle) {
            HStack(spacing: 0) {
                Text(label).type(Scale.small.sized(12, line: 18)).foregroundStyle(p.muted)
                Caret(open: open, color: p.muted)
            }
            // As tall as its type: no row keeps a 44pt line for it. Its thumb box is drawn round
            // it, as the web's is, not laid out.
            .contentShape(Rectangle().inset(by: -13))
        }
        .buttonStyle(Quiet())
        .accessibilityValue(open ? "Expanded" : "Collapsed")
    }

    private var card: some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 0) {
                // The day's liturgical colour as a rail beside its date ([DayRail], drawn over the
                // row): its room here, as tall as the rail stands at rest.
                Color.clear.frame(width: 3, height: m.px(1.6 + 37.6))
                Button(action: openDay) {
                    VStack(spacing: 0) {
                        Text("\(d.date.day)").type(TextStyle(size: 21.6, line: 23.76, lining: true)).foregroundStyle(isToday ? todayInk : p.accent)
                            .lineLimit(1)
                        Text(d.weekday.uppercased()).type(TextStyle.label(12, 0.06).sized(12, line: 16.8)).foregroundStyle(p.muted)
                            .lineLimit(1)
                    }
                    // Widens with large Dynamic Type so the weekday keeps one line clear of the feast's name.
                    .frame(width: max(m.px(59), 36 * m.type))
                }
                .buttonStyle(Holding(held: $held))
                .accessibilityLabel(spoken)
                .accessibilityHint("Opens the day")
                VStack(alignment: .leading, spacing: 0) {
                    VStack(alignment: .leading, spacing: 0) {
                        HStack(alignment: .top, spacing: 0) {
                            feastName(Scale.body.sized(16, line: 21.6))
                            // The card's marks stay quiet, as the web's: red in a row means rank. Each
                            // names itself in a note when tapped (`NoteMark`).
                            HStack(spacing: m.px(6)) {
                                if d.fast { fastMark { Text("§").type(Scale.small.sized(12)).foregroundStyle(p.muted) } }
                                if d.abstinence { abstinenceMark }
                                if !d.rank.isEmpty {
                                    rankMark { Text(d.rank).type(Scale.small.sized(12, line: 16.8).textFigures()).foregroundStyle(p.muted) }
                                }
                            }
                            .padding(.leading, m.px(8))
                            .padding(.top, m.px(2))
                        }
                        monastic
                        secondLine
                    }
                    .contentShape(Rectangle())
                    .onTapGesture(perform: toggleDetails)
                    disclosed
                }
            }
            // A row as tall as its type (the web's `.day-feast` on a phone: 0.7rem above, 0.6rem below).
            .padding(.top, m.px(11.2))
            .padding(.bottom, m.px(9.6))
            .overlay(alignment: .topLeading) { DayRail(day: d, palette: p, held: held, top: m.px(12.8), height: m.px(37.6)) }
            RowHairline(day: d, palette: p)
        }
        .rowPool(held, x: 0.44)
        // Today is painted, not selected: inset 8pt from the gutters.
        .background { if isToday { TodayBand(inset: 8) } }
    }

    private var table: some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 0) {
                Button(action: openDay) {
                    VStack(spacing: 0) {
                        Text("\(d.date.day)").type(TextStyle(size: 19.2, line: 23, lining: true)).foregroundStyle(isToday ? todayInk : p.accent)
                        if isToday && !margin { Text("Today").type(Scale.small.sized(11.2, line: 15.7)).foregroundStyle(p.accent) }
                    }
                    .padding(.leading, dayColumnPad)
                    .frame(width: dayColumn, alignment: .center)
                    .frame(maxHeight: .infinity, alignment: .top)
                }
                .buttonStyle(Holding(held: $held))
                .accessibilityLabel(spoken)
                .accessibilityHint("Opens the day")
                Text(d.weekday).type(Scale.small.sized(12.8)).foregroundStyle(p.muted)
                    .padding(.horizontal, 7.2).padding(.vertical, 3)
                    .frame(width: weekColumn, alignment: .leading)
                    .frame(maxHeight: .infinity, alignment: .top)
                    .contentShape(Rectangle())
                    .onTapGesture(perform: toggleDetails)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 0) {
                    // The disclosures share the feast's line, 1.25rem after the name (the web's
                    // inline `.day-disclosures` from 701px), so a month reads as one line per
                    // day; one that is open drops below the name at the column's full width.
                    let name = Scale.body.sized(16, line: 22.4)
                    // A bracketed line sits under the name, so the disclosures drop below it as on the web.
                    Group {
                        if anyOpen || !d.monastic.isEmpty {
                            VStack(alignment: .leading, spacing: 0) {
                                feastName(name)
                                monastic
                                disclosureButtons
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                        } else {
                            HStack(alignment: .firstTextBaseline, spacing: m.px(20)) {
                                feastName(name, fill: false)
                                    .layoutPriority(1)
                                disclosureButtons.fixedSize()
                                Spacer(minLength: 0)
                            }
                        }
                    }
                    .contentShape(Rectangle())
                    .onTapGesture(perform: toggleDetails)
                    disclosed
                }
                .padding(.horizontal, 7.2)
                // Fasting and abstinence stay quiet, so red in a row means rank. Each mark names
                // itself in a note when tapped (`NoteMark`).
                Group {
                    if d.fast { fastMark { Text("§").type(Scale.body.sized(16)).foregroundStyle(p.muted) } }
                }
                .frame(width: flagColumn)
                Group {
                    if d.abstinence { abstinenceMark.padding(.top, 6) }
                }
                .frame(width: flagColumn)
                // A Kalendar has no hyperlinks: the rank keeps its ink and loses the rule.
                Group {
                    if !d.rank.isEmpty { rankMark { Text(d.rank).type(Scale.small.sized(12.48, line: 17.5).textFigures()).foregroundStyle(rankInk ?? p.text) } }
                }
                .padding(.trailing, 7.2).padding(.top, 3)
                .frame(width: rankColumn, alignment: .trailing)
            }
            .fixedSize(horizontal: false, vertical: true)
            // From 1000pt Today is a note in the margin beside today's band (the web's), taking no
            // room in the row; narrower, the table has no margin and it stands under the number.
            .overlay(alignment: .topLeading) {
                if isToday && margin {
                    todayNote.fixedSize()
                        .alignmentGuide(.leading) { $0.width + 12.8 }
                        .padding(.top, 1.6)
                }
            }
            // The web's `.month-table td`: 0.5rem above and below, from 701px.
            .padding(.vertical, 8)
            // The day's liturgical colour as a rail beside its date, under the date's column.
            .overlay(alignment: .topLeading) { DayRail(day: d, palette: p, held: held, top: 8 + 1.6, foot: 8) }
            RowHairline(day: d, palette: p)
        }
        .rowPool(held, x: 0.3)
        // Today is painted, not selected: the band runs on across the row.
        .background { if isToday { TodayBand(inset: 0) } }
        .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).minX } action: { left = $0 }
    }
}

/**
 * A day's liturgical colour as a rail at the row's leading edge. At rest it stands `top` below the
 * row's top, `height` tall or down to `foot` above its foot; while the row is held it runs the
 * row's full height, to the hairline, over Tempo's reach, and goes back over its touch (the web's
 * `.month-table tr.day.is-pressed` rail).
 *
 * Days bound together (`presentation::rails`, the web's `.bound-above`, `.bound-below`): within an
 * octave the rail runs up to the row's top and down through the hairline into the next day's, so
 * the octave's days read as one long bar in the octave's colour; a feast that impedes the octave,
 * or a day of it in another colour, stands beside it as a lone bar of its own colour (the web's
 * `.day-inset`).
 *
 * A vigil said as the day's office leads into its feast the next day (needs ruling #838, question
 * 3(d); the web's `.day-thread`): a thread a third of the rail's width, on its centre, runs from
 * the vigil's lone foot to the row's foot, across the hairline (`RowHairline`), and from the
 * feast's row's top to its lone top, its colour passing from the vigil's into the feast's. It lies
 * under the rail, which covers it while the row is held, and each end runs 1pt under its rail, so
 * no rounding of the two edges leaves a line of ground between them.
 */
private struct DayRail: View {
    let day: OrdoDayView
    let palette: Palette
    let held: Bool
    let top: CGFloat
    var height: CGFloat? = nil
    var foot: CGFloat = 0

    var body: some View {
        GeometryReader { g in
            // The lone bar's foot, and the row's: through the hairline below when bound to the next day.
            let lone = height.map { top + $0 } ?? g.size.height - foot
            let end = day.boundBelow ? g.size.height + 1 : g.size.height
            let from = held || day.boundAbove ? 0 : top
            let to = held || day.boundBelow ? end : lone
            let rail = titleColor(day.railColor, palette)
            ZStack(alignment: .topLeading) {
                if !day.railLeadTo.isEmpty {
                    let mid = threadMid(rail, titleColor(day.railLeadTo, palette))
                    Rectangle().fill(LinearGradient(colors: [rail, mid], startPoint: .top, endPoint: .bottom))
                        .frame(width: 1, height: max(0, g.size.height - lone + 1)).opacity(threadOpacity).offset(x: 1, y: lone - 1)
                }
                if !day.railLeadFrom.isEmpty {
                    let mid = threadMid(titleColor(day.railLeadFrom, palette), rail)
                    Rectangle().fill(LinearGradient(colors: [mid, rail], startPoint: .top, endPoint: .bottom))
                        .frame(width: 1, height: top + 1).opacity(threadOpacity).offset(x: 1)
                }
                Rectangle().fill(rail).frame(width: 3, height: max(0, to - from)).offset(y: from)
                if !day.railInset.isEmpty {
                    Rectangle().fill(titleColor(day.railInset, palette)).frame(width: 3, height: max(0, lone - top)).offset(x: 6, y: top)
                }
            }
        }
        .frame(width: 3)
        .animation(held ? Tempo.touchReach.animation : Tempo.touchOut.animation, value: held)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/**
 * The rule under a day, leaving the rail's width where the rail runs on through it into the next
 * day, and carrying a vigil's thread across it, at its colour halfway into the feast's (`DayRail`).
 */
private struct RowHairline: View {
    let day: OrdoDayView
    let palette: Palette

    var body: some View {
        Hairline(color: palette.border)
            .padding(.leading, day.boundBelow ? 3 : 0)
            .overlay(alignment: .topLeading) {
                if !day.railLeadTo.isEmpty {
                    Rectangle().fill(threadMid(titleColor(day.railColor, palette), titleColor(day.railLeadTo, palette)))
                        .frame(width: 1, height: 1).opacity(threadOpacity).offset(x: 1)
                }
            }
            .accessibilityHidden(true)
    }
}

/// A vigil's thread is set at 70%, its colour halfway at the rule (the web's `.day-thread`).
private let threadOpacity = 0.7

/**
 * Today in the ordo: home's invitation wash, thinner (`--today-wash`), ruled top and bottom in the
 * gold line, above the row's hairline, `inset` from its sides; with an inset (a phone's card) the
 * wash thins out toward the gutters rather than stopping square.
 */
private struct TodayBand: View {
    let inset: CGFloat
    @Environment(\.palette) private var p

    var body: some View {
        let wash = HomeInk.of(p).todayWash
        VStack(spacing: 0) {
            Rectangle().fill(p.goldLine).frame(height: 1)
            if inset > 0 {
                GeometryReader { g in
                    let edge = min(0.5, 48 / max(g.size.width, 1))
                    Rectangle().fill(LinearGradient(stops: [.init(color: wash.opacity(0), location: 0), .init(color: wash, location: edge), .init(color: wash, location: 1 - edge), .init(color: wash.opacity(0), location: 1)], startPoint: .leading, endPoint: .trailing))
                }
            } else {
                Rectangle().fill(wash)
            }
            Rectangle().fill(p.goldLine).frame(height: 1)
        }
        .padding(.horizontal, inset)
        .padding(.bottom, 1)
        .accessibilityHidden(true)
    }
}

// The desktop table's column widths (`.month-table`): day, weekday, the feast, fasting, abstinence, rank.
private let dayColumn: CGFloat = 44.8
private let dayColumnPad: CGFloat = 10.4
private let weekColumn: CGFloat = 48
private let flagColumn: CGFloat = 41.6
private let rankColumn: CGFloat = 51.2

/// The table's column headings, over a hairline.
private struct DayColumns: View {
    @Environment(\.palette) private var p

    var body: some View {
        let th = TextStyle.label(11.2, 0.06)
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                Text("DAY").type(th).padding(.leading, dayColumnPad).frame(width: dayColumn)
                Text("WK").type(th).padding(.horizontal, 7.2).frame(width: weekColumn, alignment: .leading)
                Text("FEAST / OBSERVANCE").type(th).padding(.horizontal, 7.2).frame(maxWidth: .infinity, alignment: .leading)
                Text("FAST").type(th).frame(width: flagColumn)
                Text("ABST.").type(th).frame(width: flagColumn)
                Text("RANK").type(th).padding(.trailing, 7.2).frame(width: rankColumn, alignment: .trailing)
            }
            .foregroundStyle(p.muted)
            .padding(.top, 8)
            .padding(.bottom, 5.6)
            Hairline(color: p.border)
        }
        .accessibilityHidden(true)
    }
}

/// Notes for abbreviations inside Ordo Office details (`presentation::gloss`).
private let detailGlosses = ordoDetailGlosses()

/// Note for the "Ember days" heading on the Tabula Temporaria.
private let emberGloss = emberDaysGloss()

/// The office digest: each hour's gospel antiphon, preces, suffrage, and commemorations.
private struct Digest: View {
    let d: OrdoDayView
    /// The day's commemorations its Lauds and Vespers do not name, set first as the "Day".
    let dayComms: [CommemorationView]
    let hasLauds: Bool
    let hasVespers: Bool
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            // The row's tap opens these in place; this, above the digest's rule, leads on to the
            // day (the web's `.day-office-open`), sized to a comfortable 44pt thumb target.
            Button {
                model.choseInOrdo(d.date)
                model.open(.home(d.date))
            } label: {
                Text("\(markWords.openDay) ›").type(Scale.small.sized(13.6, line: 20.4)).foregroundStyle(p.accent)
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
            }
            .buttonStyle(Quiet())
            .accessibilityLabel(markWords.openDay)
            digest
        }
    }

    private var digest: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !dayComms.isEmpty {
                hour("Day", notes: [], antiphonKind: nil, antiphon: nil, preces: false, suffrage: false, comms: dayComms)
            }
            if hasLauds {
                hour("Lauds", notes: [], antiphonKind: "ben", antiphon: d.benedictusAntiphon.isEmpty ? nil : d.benedictusAntiphon, preces: d.laudsPreces, suffrage: d.laudsSuffrage, cross: d.laudsCross, comms: d.laudsComms)
            }
            if d.hoursPreces { hour("Hours", notes: [], antiphonKind: nil, antiphon: nil, preces: true, suffrage: false, comms: []) }
            if hasVespers {
                hour("Vespers", notes: d.vespersNote.isEmpty ? [] : [d.vespersNote], antiphonKind: "mag", antiphon: d.magnificatAntiphon.isEmpty ? nil : d.magnificatAntiphon, preces: d.vespersPreces, suffrage: d.vespersSuffrage, cross: d.vespersCross, comms: d.vespersComms)
            }
        }
        .padding(m.px(8))
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .leading) { Rectangle().fill(p.goldLine).frame(width: 1) }
        .padding(.bottom, m.px(8))
    }

    private func hour(_ name: String, notes: [String], antiphonKind: String?, antiphon: String?, preces: Bool, suffrage: Bool, cross: Bool = false, comms: [CommemorationView]) -> some View {
        // Old-style figures, as the web's `.day-office-hour`.
        let line = TextStyle(size: 13.6, line: 20.4, italic: true, oldstyle: true)
        let rubricLine = TextStyle(size: 13.6, line: 20.4, oldstyle: true)
        return VStack(alignment: .leading, spacing: 0) {
            Text(name.uppercased()).type(TextStyle.label(12, 0.06).sized(12, line: 18)).foregroundStyle(p.accent).padding(.bottom, m.px(2.4))
                .accessibilityLabel(name)
                .accessibilityAddTraits(.isHeader)
                .accessibilityHeading(.h3)
            ForEach(notes, id: \.self) { note in
                if let vg = vespersNoteGloss(note: note) {
                    // VoiceOver speaks the note itself ("I Vespers of All Saints"), not only the gloss's title.
                    GlossMark(gloss: vg, label: note, reaches: false) {
                        Text(note).type(line).foregroundStyle(p.muted)
                    }
                } else {
                    Text(note).type(line).foregroundStyle(p.muted)
                }
            }
            if let antiphon, let kind = antiphonKind {
                let g = kind == "ben" ? detailGlosses.benedictus : detailGlosses.magnificat
                HStack(alignment: .firstTextBaseline, spacing: m.px(4)) {
                    GlossMark(gloss: g, label: g.title, reaches: false) {
                        Text(g.term).type(line).foregroundStyle(p.muted)
                    }
                    Text("“\(antiphon)”").type(line).foregroundStyle(p.muted)
                        .multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            if preces || suffrage || cross {
                HStack(alignment: .firstTextBaseline, spacing: m.px(10)) {
                    if preces {
                        GlossMark(gloss: detailGlosses.preces, label: detailGlosses.preces.title, underlineColor: p.rubric, reaches: false) {
                            Text(detailGlosses.preces.term).type(rubricLine).foregroundStyle(p.rubric)
                        }
                    }
                    if suffrage {
                        GlossMark(gloss: detailGlosses.suffrage, label: detailGlosses.suffrage.title, underlineColor: p.rubric, reaches: false) {
                            Text(detailGlosses.suffrage.term).type(rubricLine).foregroundStyle(p.rubric)
                        }
                    }
                    if cross {
                        GlossMark(gloss: detailGlosses.cross, label: detailGlosses.cross.title, underlineColor: p.rubric, reaches: false) {
                            Text(detailGlosses.cross.term).type(rubricLine).foregroundStyle(p.rubric)
                        }
                    }
                }
            }
            // "Com." opens its note; a commemoration's name leads to its feast's page, underlined as `.feast-link`.
            ForEach(comms, id: \.self) { c in
                HStack(alignment: .firstTextBaseline, spacing: m.px(4)) {
                    GlossMark(gloss: detailGlosses.commemoration, label: detailGlosses.commemoration.title, reaches: false) {
                        Text(detailGlosses.commemoration.term).type(line).foregroundStyle(p.muted)
                    }
                    if c.feastId.isEmpty {
                        Text(c.name + (c.incipit.isEmpty ? "" : " “\(c.incipit)”"))
                            .type(line).foregroundStyle(p.muted)
                            .multilineTextAlignment(.leading)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    } else {
                        Button { model.open(.feast(c.feastId)) } label: {
                            (Text(c.name).underline(true, color: p.goldLine) + Text(c.incipit.isEmpty ? "" : " “\(c.incipit)”"))
                                .type(line).foregroundStyle(p.muted)
                                .multilineTextAlignment(.leading)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .buttonStyle(Quiet())
                        .accessibilityHint("Opens the feast's page")
                    }
                }
            }
        }
        .padding(.bottom, m.px(4))
    }
}

/**
 * A year's frontispiece, as the web's /calendar/{year}: the title page, the month strip, and the
 * Tabula Temporaria. Each date leads to its day in the ordo.
 */
private let ordoColorLegend: [AboutOrdoColorView] = ordoColors()

struct OrdoYearScreen: View {
    let view: OrdoYearView
    /// The year's course, once the engine has it.
    let course: [CourseMonthView]?
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m
    @Environment(\.wide) private var wide
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The stroke that lays the course in, the first time a frontispiece shows it this launch
    /// (`AppModel.courseLaid`); under Reduce Motion, or after, the band is simply there.
    @State private var laid: Double?
    @State private var selectedColor: String?

    var body: some View {
        let rare = rareCourseColors(course)
        ScrollView {
            VStack(spacing: 0) {
                SiteHeader()
                OrdoHeader(
                    year: Int(view.year),
                    month: nil,
                    roman: view.roman,
                    course: course,
                    laid: laid ?? (model.courseLaid ? 1 : 0),
                    selectedColor: selectedColor,
                    rareColors: rare,
                    onFind: { model.open(.find("")) }
                ).ordoColumn(m, wide: wide).padding(.top, m.px(17.6))
                OrdoColorKey(
                    colors: ordoColorLegend,
                    course: course,
                    year: view.year,
                    selected: selectedColor,
                    onSelect: { slug in selectedColor = selectedColor == slug ? nil : slug }
                // Under the strip by the page's gap and the key's own 0.85rem (`.ordo-color-key`).
                ).ordoColumn(m, wide: wide).padding(.top, m.px((wide ? 16 : 10.4) + 13.6))
                VStack(spacing: 0) {
                    TabulaHeading()
                    if wide {
                        // The web's desktop tabula: the figures in one line, the two tables side by side.
                        Figures(figures: view.figures, perRow: 4).padding(.top, m.px(24))
                        HStack(alignment: .top, spacing: 40) {
                            TabulaTable(title: "Moveable feasts", rows: view.moveable)
                            TabulaTable(title: emberGloss.term, rows: view.ember, titleGloss: emberGloss)
                        }
                        .padding(.top, m.px(24))
                    } else {
                        Figures(figures: view.figures, perRow: 2).padding(.top, m.px(24))
                        TabulaTable(title: "Moveable feasts", rows: view.moveable).padding(.top, m.px(24))
                        TabulaTable(title: emberGloss.term, rows: view.ember, titleGloss: emberGloss).padding(.top, m.px(24))
                    }
                }
                .ordoColumn(m, wide: wide)
                .padding(.top, m.px(40))
                Footer()
            }
        }
        .onChange(of: view.year) { _, _ in
            selectedColor = nil
        }
        .onChange(of: course != nil, initial: true) { _, has in
            guard has, !model.courseLaid else { return }
            model.courseLaid = true
            guard !reduceMotion else {
                laid = 1
                return
            }
            let (x1, y1, x2, y2) = Tempo.courseLayCurve
            withAnimation(.timingCurve(x1, y1, x2, y2, duration: Double(Tempo.courseLay) / 1000)) { laid = 1 }
        }
    }
}

/// Six-diamond liturgical colour key for the Ordo year frontispiece, mirroring About's legend.
private struct OrdoColorKey: View {
    let colors: [AboutOrdoColorView]
    let course: [CourseMonthView]?
    let year: Int32
    let selected: String?
    let onSelect: (String) -> Void
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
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
            if let active = colors.first(where: { $0.slug == selected }) {
                let note = (course.map { !$0.isEmpty ? colorDaysNote(course: $0, color: active.slug, year: year) : "" }) ?? ""
                let line = "\(active.name) — \(active.meaning)" + (note.isEmpty ? "" : " (\(note))")
                Text(line)
                    .type(Scale.bodyItalic.sized(14.4, line: 20))
                    .foregroundStyle(p.muted)
                    .padding(.top, m.px(6))
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// "Tabula Temporaria", a titulus in small capitals over the ornament's double rule, its lozenge at the centre.
private struct TabulaHeading: View {
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        GlossMark(gloss: detailGlosses.tabula, label: "Tabula Temporaria", reaches: false) {
            Text("Tabula Temporaria").type(TextStyle(size: 21.6, line: 28, tracking: 1.3, smallCaps: true, capitals: true)).foregroundStyle(p.titulus)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, m.px(6.4))
        // Ringed in the page's ground, as the web's box-shadow parts the rules around it.
        .overlay(alignment: .bottom) { OrnamentRule(lozengeSize: 2.5, ring: p.bg) }
        .accessibilityAddTraits(.isHeader)
        .accessibilityHeading(.h2)
    }
}

/**
 * The year's four figures, `perRow` to a row, on a painted tablet: the surface thinned so the wall
 * shows through, framed in the lining ruled twice (a thinner line 3pt inside the first), with a
 * quatrefoil knop at each corner where the rules stop short. Each numeral large in the accent, its
 * name beneath.
 */
private struct Figures: View {
    let figures: [TabulaRowView]
    let perRow: Int
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        let rows = stride(from: 0, to: figures.count, by: perRow).map { Array(figures[$0..<min($0 + perRow, figures.count)]) }
        VStack(spacing: m.px(20)) {
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                HStack(alignment: .top, spacing: m.px(16)) {
                    ForEach(row, id: \.label) { f in
                        VStack(spacing: 0) {
                            // Lining figures stand 4 and 25 level with XIII and D.
                            Text(f.value).type(TextStyle(size: 25.6, line: 30.7, lining: true)).foregroundStyle(p.accent)
                            if let gloss = f.gloss {
                                GlossMark(gloss: gloss, label: f.label) {
                                    Text(f.label.uppercased()).type(.label(11.2, 0.06)).foregroundStyle(p.muted).multilineTextAlignment(.center)
                                }
                                .padding(.top, m.px(3))
                            } else {
                                Text(f.label.uppercased()).type(.label(11.2, 0.06)).foregroundStyle(p.muted).multilineTextAlignment(.center).padding(.top, m.px(3))
                            }
                        }
                        .frame(maxWidth: .infinity)
                        // One stop, the value with its name; a figure's note is its action.
                        .accessibilityElement(children: .combine)
                    }
                }
            }
        }
        .padding(.horizontal, m.px(6.4))
        .padding(.top, m.px(17.6))
        .padding(.bottom, m.px(16))
        .background(p.surface.opacity(0.6))
        .overlay { TabletFrame() }
    }
}

/// The tablet's frame: two rules each side, stopping short of the corners, where the knops sit.
private struct TabletFrame: View {
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        let knop = m.px(14)
        ZStack {
            Canvas { ctx, size in
                for (inset, ink) in [(CGFloat(0), p.lining), (3, p.lining.opacity(0.4))] {
                    let a = inset + 0.5
                    var rule = Path()
                    rule.move(to: CGPoint(x: knop, y: a)); rule.addLine(to: CGPoint(x: size.width - knop, y: a))
                    rule.move(to: CGPoint(x: knop, y: size.height - a)); rule.addLine(to: CGPoint(x: size.width - knop, y: size.height - a))
                    rule.move(to: CGPoint(x: a, y: knop)); rule.addLine(to: CGPoint(x: a, y: size.height - knop))
                    rule.move(to: CGPoint(x: size.width - a, y: knop)); rule.addLine(to: CGPoint(x: size.width - a, y: size.height - knop))
                    ctx.stroke(rule, with: .color(ink), lineWidth: 1)
                }
            }
            let corners: [Alignment] = [.topLeading, .topTrailing, .bottomLeading, .bottomTrailing]
            ForEach(0..<corners.count, id: \.self) { i in
                PaintedMark(.quatrefoil, size: knop, color: p.lining).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: corners[i])
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// A titled list of dates, ruled between rows; a moveable feast name opens its feast overview while its date opens the ordo day.
private struct TabulaTable: View {
    let title: String
    let rows: [TabulaRowView]
    var titleGloss: GlossView? = nil
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        let rowStyle = Scale.body.sized(15.2, line: 22)
        VStack(alignment: .leading, spacing: 0) {
            if let titleGloss {
                GlossMark(gloss: titleGloss, label: title) {
                    Text(title.uppercased()).type(.label(11.2, 0.06)).foregroundStyle(p.muted)
                }
                .padding(.vertical, m.px(5.6))
                .accessibilityAddTraits(.isHeader)
                .accessibilityHeading(.h3)
            } else {
                Text(title.uppercased()).type(.label(11.2, 0.06)).foregroundStyle(p.muted).padding(.vertical, m.px(5.6)).accessibilityAddTraits(.isHeader).accessibilityHeading(.h3)
            }
            Hairline(color: p.border)
            ForEach(rows, id: \.label) { r in
                if !r.feastId.isEmpty {
                    // The whole row, but its date, opens the feast, at the row's full height; the
                    // date opens the day.
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: m.px(8)) {
                            feastButton(r, rowStyle, stacked: false)
                            dateButton(r, rowStyle, stacked: false)
                        }
                        VStack(alignment: .leading, spacing: 0) {
                            feastButton(r, rowStyle, stacked: true)
                            dateButton(r, rowStyle, stacked: true)
                        }
                    }
                } else {
                    Button {
                        if let date = r.date { model.open(.ordo(year: Int(date.year), month: Int(date.month), day: Int(date.day))) }
                    } label: {
                        ViewThatFits(in: .horizontal) {
                            HStack(spacing: m.px(8)) {
                                Text(r.label).type(rowStyle).foregroundStyle(p.text).fixedSize()
                                Spacer(minLength: 0)
                                Text(r.value).type(rowStyle).foregroundStyle(p.accent).fixedSize()
                            }
                            VStack(alignment: .leading, spacing: 0) {
                                Text(r.label).type(rowStyle).foregroundStyle(p.text)
                                Text(r.value).type(rowStyle).foregroundStyle(p.accent).frame(maxWidth: .infinity, alignment: .trailing)
                            }
                        }
                        .padding(.vertical, m.px(8.8))
                        .frame(minHeight: 44)
                    }
                    .buttonStyle(Quiet())
                    .disabled(r.date == nil)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("\(r.label), \(r.value)")
                    .accessibilityAddTraits(r.date == nil ? [] : .isButton)
                    .accessibilityHint(r.date == nil ? "" : "Opens the day in the ordo")
                }
                Hairline(color: p.border)
            }
        }
        .frame(maxWidth: .infinity)
    }

    /// A moveable feast's name, opening its page: the row's height and all its width the date
    /// leaves, or, stacked, its own line.
    private func feastButton(_ r: TabulaRowView, _ style: TextStyle, stacked: Bool) -> some View {
        Button { model.open(.feast(r.feastId)) } label: {
            Text(r.label).underline(true, color: p.goldLine).type(style).foregroundStyle(p.text)
                .fixedSize(horizontal: !stacked, vertical: true)
                .padding(stacked ? Edge.Set.top : Edge.Set.vertical, m.px(8.8))
                .frame(maxWidth: .infinity, minHeight: stacked ? nil : CGFloat(44), alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(Quiet())
        .accessibilityLabel(r.label)
        .accessibilityHint("Opens the feast's page")
    }

    /// A moveable feast's date, opening its day: the row's height, or, stacked, its own line.
    private func dateButton(_ r: TabulaRowView, _ style: TextStyle, stacked: Bool) -> some View {
        Button {
            if let date = r.date { model.open(.ordo(year: Int(date.year), month: Int(date.month), day: Int(date.day))) }
        } label: {
            Text(r.value).type(style).foregroundStyle(p.accent).fixedSize()
                .padding(stacked ? Edge.Set.bottom : Edge.Set.vertical, m.px(8.8))
                .frame(maxWidth: stacked ? CGFloat.infinity : nil, minHeight: stacked ? nil : CGFloat(44), alignment: .trailing)
                .contentShape(Rectangle())
        }
        .buttonStyle(Quiet())
        .disabled(r.date == nil)
        .accessibilityLabel("\(r.label), \(r.value)")
        .accessibilityHint(r.date == nil ? "" : "Opens the day in the ordo")
    }
}

/// What the § and the fish say in their notes, as the web's titles word them (`presentation::FAST_DAY`).
private let markWords = ordoMarkWords()

/**
 * A labelled term with a titled plaster note (Tabula figures, "Ember days", Ordo details
 * abbreviations): underlined in a hairline of its ink at 40% (solid while open, the web's
 * `.gloss-term`), opening its `NoteCard` popover above. Its touch reaches 44pt each way round the
 * mark without moving it (`Reach`); the Ordo details' close lines (`reaches: false`) keep a
 * finger's slop, so one line's target does not cover the next.
 */
struct GlossMark<Mark: View>: View {
    let gloss: GlossView
    let label: String
    var underlineColor: Color? = nil
    var reaches = true
    let mark: () -> Mark
    @Environment(\.palette) private var p
    @Environment(\.readerActivity) private var readerActivity
    @State private var open = false

    init(gloss: GlossView, label: String, underlineColor: Color? = nil, reaches: Bool = true, @ViewBuilder mark: @escaping () -> Mark) {
        self.gloss = gloss
        self.label = label
        self.underlineColor = underlineColor
        self.reaches = reaches
        self.mark = mark
    }

    var body: some View {
        let ink = (underlineColor ?? p.muted).opacity(open ? 1 : 0.4)
        Button {
            readerActivity()
            open.toggle()
        } label: {
            mark()
                .overlay(alignment: .bottom) {
                    if !gloss.quiet { Rectangle().fill(ink).frame(height: 1) }
                }
        }
        .buttonStyle(Quiet())
        .contentShape(Reach(least: reaches ? 44 : 0, slop: 8))
        .accessibilityLabel(label)
        .accessibilityHint("Explains \(label)")
        .accessibilityValue(open ? "Expanded" : "Collapsed")
        .popover(isPresented: $open, arrowEdge: .bottom) { NoteCard(title: gloss.title, note: gloss.note, acrostic: gloss.acrostic) }
    }
}

/// A small mark's touch area: `slop` round it, and at least `least` each way, centred on it,
/// reaching past its frame so the layout stays as it was.
struct Reach: Shape {
    var least: CGFloat
    var slop: CGFloat

    func path(in rect: CGRect) -> Path {
        let dx = max(slop, (least - rect.width) / 2)
        let dy = max(slop, (least - rect.height) / 2)
        return Path(rect.insetBy(dx: -dx, dy: -dy))
    }
}

/**
 * A mark whose meaning is not on its face (the ordo's rank letters, its § and fish), as the web's
 * `.month-table abbr`: a tap opens its `name` in the note a glossed word opens (`NoteCard`, in the
 * system's popover, pointing down at the mark so it never covers it). A tap elsewhere puts it
 * away. The touch reaches round so small a mark; `label` is what VoiceOver calls it, and the note
 * is read as it opens.
 */
struct NoteMark<Mark: View>: View {
    let name: String
    let label: String
    let mark: () -> Mark
    @State private var open = false

    init(name: String, label: String, @ViewBuilder mark: @escaping () -> Mark) {
        self.name = name
        self.label = label
        self.mark = mark
    }

    var body: some View {
        Button { open.toggle() } label: { mark() }
            .buttonStyle(Quiet())
            .contentShape(Rectangle().inset(by: -10))
            .accessibilityLabel(label)
            .accessibilityValue(open ? "Expanded" : "Collapsed")
            .popover(isPresented: $open, arrowEdge: .bottom) { NoteCard(title: "", note: name) }
    }
}
