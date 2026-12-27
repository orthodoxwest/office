import SwiftUI
import UIKit

private let homeGlossesShared = homeGlosses()

/// Home's Night row, set after the day's three periods: Matins, which the app does not yet pray,
/// so it is no link, never the hour that is now, and takes no part in the light or the marks of
/// hours prayed (the web's `.home-hour-group-night`). Its words are the core's (`home_night`).
private let homeNightShared = homeNight()

private let periods: [(period: Period, label: String, hours: [String])] = [
    (.morning, "Morning", ["lauds", "prime"]),
    (.day, "Day", ["terce", "sext", "none"]),
    (.evening, "Evening", ["vespers", "compline"]),
]

/// Home for a day: its frontispiece, the invitation to pray, and the hours of the day.
struct HomePage: View {
    let date: CivilDate
    @EnvironmentObject private var model: AppModel

    /// Keep the shown date with its words, marks and picker until the next day is ready.
    private struct Day {
        let date: CivilDate
        let view: HomeView
    }

    var body: some View {
        let today = model.today
        let clock = model.clockHour
        // A new clock hour composes home again in place, its light moving if the turn was seen
        // (`HourLightPass`), rather than replacing the page.
        Loaded(key: "\(date.iso) \(today.iso) \(clock)", place: "\(date.iso) \(today.iso)", motion: model.motion(to: .home(date)), arrival: model.homeArrival) {
            Day(date: date, view: try Office.core.get().home(date: date, today: today, clockHour: Int32(clock)))
        } content: { day in
            HomeScreen(view: day.view, date: day.date)
                .onChange(of: day.view.ornament, initial: true) { _, season in model.composed(season: season, page: .home(day.date)) }
                .screenshotReady(.home(day.date))
        }
        .background(PlasterWall())
        .toolbar(.hidden, for: .navigationBar)
    }
}

struct HomeScreen: View {
    let view: HomeView
    let date: CivilDate
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m
    @Environment(\.wide) private var wide
    /// Where the crown's play finds home's parts; kept apart from the view's state, so a scroll
    /// that moves them does not lay home out again.
    @State private var crownFrames = CrownFrames()
    /// How far the page is scrolled, kept apart from the view's state as `crownFrames` is.
    @State private var page = HomeScroll()
    @ObservedObject private var crownPlayer = CrownPlayer.shared

    var body: some View {
        let rose = view.color == "rose"
        let settled = view.complineNightDate.map { model.hoursPrayed(on: $0).contains("compline") } ?? false
        let run = crownPlayer.run
        let p = self.p.seasoned(view.ornament).settled(settled)
        let o = Ornament.of(p, season: view.ornament)
        GeometryReader { geo in
            let screen = geo.size.width
            let niche = wide ? NicheTokens.of(p, rose: rose, settled: settled) : nil
            ZStack(alignment: .top) {
                if let run {
                    CrownBlend(run: run, day: wall(.nave, top: geo.safeAreaInsets.top, settled: false),
                               night: wall(.apse, top: geo.safeAreaInsets.top, settled: settled))
                        .ignoresSafeArea()
                } else {
                    wallDecoration(p, top: geo.safeAreaInsets.top, settled: settled)
                }
                ScrollViewReader { scroll in
                ScrollView {
                    Group {
                        // Home is at least a screen tall, a wide home's colophon at the foot. The
                        // tiers go by the height home has and the screen's width, in the web's pixels.
                        let tall = geo.size.height
                        if let niche {
                            // Centred between the header and the foot, as the web's wide home: a
                            // lancet for the screen's orientation at one scale, which the niche's
                            // metrics carry, so every measure inside it, its type included, is zoomed
                            // as the web's `zoom` does.
                            let layout = NicheLayout(width: screen / m.layout, height: tall / m.layout)
                            let zoomed = m.zoomed(layout.zoom)
                            let heavy = (!view.penitential.isEmpty && !view.commemorations.isEmpty)
                                || (!view.isToday && (!view.commemorations.isEmpty || !view.octaveNote.isEmpty || !view.penitential.isEmpty))
                            // Where the heaviest day does not fit with the colophon (`--niche-fits`),
                            // the header and niche take the screen and the colophon waits under the
                            // fold, rather than being cut through by it.
                            VStack(spacing: 0) {
                                VStack(spacing: 0) {
                                    SiteHeader(twilight: run).id(homeTop)
                                    Spacer(minLength: 0)
                                    Frontispiece(view: view, date: date, tier: HomeTier(screen: screen / m.layout, tall: tall / m.layout, card: layout.card, dyn: m.type / m.layout, wide: layout, heavy: heavy), niche: niche, frames: crownFrames, page: page, rose: rose, settled: settled)
                                        .background(GeometryReader { card in
                                            Color.clear.preference(key: NicheFrameKey.self, value: card.frame(in: .global))
                                        })
                                        .frame(maxWidth: zoomed.px(layout.card))
                                        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: {
                                            ScreenshotGeometry.note("home.card", "\($0) of \(zoomed.px(layout.card)) at zoom \(layout.zoom) in \(geo.size)")
                                        }
                                        .environment(\.metrics, zoomed)
                                        .padding(.horizontal, 24)
                                        // The header's last 20pt are clear wall for the top of
                                        // the reveal. They stay outside the niche's zoom.
                                        .padding(.top, m.px(20) + zoomed.px(layout.air))
                                    Spacer(minLength: 0)
                                }
                                .frame(minHeight: layout.fits ? nil : tall)
                                Footer(reserve: true, twilight: run.map { ($0, Palette.apse.settled(settled).bg) })
                            }
                            .frame(minHeight: tall)
                        } else {
                            // Leave clear wall beyond the moulding at both ends. Whatever height
                            // home has beyond its own goes to the panel above the band.
                            let card = HomeTier.phoneCardWidth(screen: screen / m.layout, height: tall / m.layout)
                            let crowded = view.commemorations.count > 1
                                || (!view.penitential.isEmpty && !view.commemorations.isEmpty)
                                || (!view.isToday && (!view.commemorations.isEmpty || !view.penitential.isEmpty))
                            PhoneHome(height: tall, foot: m.px(HomeTier.phoneFoot)) {
                                SiteHeader(twilight: run).id(homeTop)
                                Frontispiece(view: view, date: date, tier: HomeTier(screen: screen / m.layout, tall: tall / m.layout, card: card, dyn: m.type / m.layout, crowded: crowded), niche: nil, frames: crownFrames, page: page, rose: rose, settled: settled)
                                    .frame(width: m.px(card))
                                    .frame(maxWidth: .infinity)
                                    .padding(.top, m.px(22))
                            }
                        }
                    }
                    .background(alignment: .top) {
                        Color.clear.frame(height: 0)
                            .onGeometryChange(for: CGFloat.self) { -$0.frame(in: .named(homeScrollSpace)).minY } action: { page.y = $0 }
                    }
                }
                .coordinateSpace(.named(homeScrollSpace))
                .onReaderScroll { page.readerDragged() }
                .revealing(scroll)
                .onAppear { page.toTop = { scroll.scrollTo(homeTop, anchor: .top) } }
                }
                // Paint from the card's measured position in this layout pass. The light
                // starts at the niche and follows it without relaying out the whole page.
                .backgroundPreferenceValue(NicheFrameKey.self) { frame in
                    if let niche, let frame {
                        if let run {
                            CrownBlend(run: run,
                                       day: ChapelLight(t: .of(.nave, rose: rose), niche: frame),
                                       night: ChapelLight(t: .of(.apse, rose: rose, settled: settled), niche: frame))
                                .ignoresSafeArea()
                        } else {
                            ChapelLight(t: niche, niche: frame).ignoresSafeArea()
                        }
                    }
                }
                if let run { CrownReflection(run: run).ignoresSafeArea() }
            }
        }
        .onPreferenceChange(NicheFrameKey.self) { frame in
            ScreenshotGeometry.note("home.niche", "\(frame.map { "\($0)" } ?? "none")")
        }
        .onPreferenceChange(CrownFrameKey.self) { frames in
            crownFrames.value = frames
            // A scroll or a new layout ends the play. The next tap measures the new arch.
            CrownPlayer.shared.moved(crownFrames)
        }
        .onDisappear { CrownPlayer.shared.cut(owner: crownFrames) }
        .environment(\.ornament, o)
        .environment(\.palette, p)
    }

    private func wall(_ palette: Palette, top: CGFloat, settled: Bool) -> some View {
        ZStack {
            PlasterWall()
            wallDecoration(palette, top: top, settled: settled)
        }
        .environment(\.palette, palette)
    }

    /// Home's powdering clears the beam. By night the stars are in the arch alone.
    @ViewBuilder private func wallDecoration(_ palette: Palette, top: CGFloat, settled: Bool) -> some View {
        if !palette.dark {
            WallField(seam: top) { h, _ in
                let seam = (top + 64) / h
                return [(0, 0), (seam, 0), (seam, 1), (1, 1)]
            }
            .ignoresSafeArea()
        } else if settled {
            settledApseWallVeil.ignoresSafeArea()
        }
    }
}

/// The part of the calendar and foot brought into view when "Change date" opens.
private let homePickerTarget = "home-picker-target"
/// The top of home's page, and the space its scroll is measured in.
private let homeTop = "home-top"
private let homeScrollSpace = "home-scroll"

/**
 * How far home's page is scrolled, and where "Change date" found and left it: folding lets the
 * page back down to where it stood before the open raised it, so long as the reader has not
 * scrolled it since (app.js's raisedFrom and raisedTo, Android's `raised`). A class, so a scroll
 * lays nothing out again. SwiftUI scrolls only to a view, so the page is let down only when the
 * open raised it from its top, as it does from a fresh home.
 */
final class HomeScroll {
    var y: CGFloat = 0 {
        didSet {
            if raising { to = y }
        }
    }
    var from: CGFloat?
    var to: CGFloat?
    /// True while "Change date" is opening and settling, until the reader drags the page or folds
    /// the picker away: follows `UIScrollView` even past SwiftUI's animation completion or Reduce
    /// Motion layout pass, and allows a mid-open cancel to scroll back to the top.
    var raising = false
    var toTop: () -> Void = {}

    func beginOpen() {
        from = y
        to = y
        raising = true
    }

    func readerDragged() {
        raising = false
    }

    func endOpen() {
        raising = false
        from = nil
        to = nil
    }

    /// Whether the open raised the page from its top and the reader has left it where it rose to.
    var raised: Bool {
        guard let from else { return false }
        if raising { return from <= 0.5 && y > from + 0.5 }
        guard let to else { return false }
        return from <= 0.5 && to > from + 0.5 && abs(y - to) <= 1
    }
}

/// The niche's frame on the screen.
private struct NicheFrameKey: PreferenceKey {
    static let defaultValue: CGRect? = nil
    static func reduce(value: inout CGRect?, nextValue: () -> CGRect?) { value = nextValue() ?? value }
}

/**
 * A phone's home: the header and the card, at least `height` tall, the card offered the height
 * left over above `foot` as its least, so it stands from the header to `foot` above the screen's foot.
 */
private struct PhoneHome: Layout {
    let height: CGFloat
    let foot: CGFloat

    private func heights(_ width: CGFloat, _ subviews: Subviews) -> (header: CGFloat, card: CGFloat, spare: CGFloat) {
        let free = ProposedViewSize(width: width, height: nil)
        let header = subviews[0].sizeThatFits(free).height
        let spare = max(0, height - header - foot)
        let card = subviews[1].sizeThatFits(ProposedViewSize(width: width, height: spare)).height
        return (header, card, spare)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? 390
        let h = heights(width, subviews)
        return CGSize(width: width, height: max(h.header + h.card + foot, height))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let h = heights(bounds.width, subviews)
        let free = ProposedViewSize(width: bounds.width, height: nil)
        subviews[0].place(at: bounds.origin, proposal: free)
        subviews[1].place(at: CGPoint(x: bounds.minX, y: bounds.minY + h.header), proposal: ProposedViewSize(width: bounds.width, height: h.spare))
    }
}

/**
 * Home's measures at a size of screen, in the web's pixels, as style.css's home tiers set them.
 * A phone's head, its cross and the room above the date go by the height home has (`tall`): from
 * 800 high the card has height to spare, so the head rises further to a sharper point, the cross
 * and the date stand lower in it, and the spare height is parted two to three above and below the
 * day rather than centred about it; from 880 more so. From 375 wide, spare height also goes
 * gradually into the invitation and rows. A narrower phone keeps it for the lines its day
 * wraps to. A wide screen's niche (`wide`) has its own, before its zoom, which the
 * niche's metrics carry (`NicheLayout`); a heavy day there (`heavy`: a fast with a commemoration,
 * or a day opened from another with a fast, a commemoration or an octave) closes up its title so
 * the niche keeps its height. `card` is the card's width; `dyn` the reader's Dynamic Type size
 * over the text size's own scale, which `Metrics.type` carries.
 */
struct HomeTier {
    let desk: Bool
    /// The wide niche's hours one to a line (from 1000 high), else its glossed table.
    let list: Bool
    let heavy: Bool
    private let upright: Bool
    private let wideArch: Arch?
    private let zoom: CGFloat
    /// The list of seven's middle column.
    let listMiddle: CGFloat
    /// A short screen's niche (a phone on its side), fitted down to the invitation.
    let shortScreen: Bool
    /// A phone to 760 high (the web's `max-height: 760px`), or a taller one on a crowded day, at up to 130%
    /// type: Matins' band is one line, its mark after its name, as tall as the line.
    let soonInline: Bool
    /// A phone to 760 high, at any type size (the web's `max-width: 700px` and `max-height: 760px`), or a
    /// taller one on a crowded day: the Night's star stands beside its label, so its fourth band costs as
    /// little height as it can.
    let nightBeside: Bool
    private let step: Int
    private let slender: Bool
    private let roomy: Bool
    private let short: Bool
    private let card: CGFloat
    private let tall: CGFloat
    private let dyn: CGFloat

    init(screen: CGFloat, tall: CGFloat, card: CGFloat, dyn: CGFloat = 1, wide: NicheLayout? = nil, heavy: Bool = false, crowded: Bool = false) {
        let desk = wide != nil
        self.desk = desk
        list = wide?.list ?? false
        upright = wide?.upright ?? false
        wideArch = wide?.arch
        zoom = wide?.zoom ?? 1
        listMiddle = wide?.listMiddle ?? 0
        shortScreen = wide?.short ?? false
        // A taller phone sets Matins as a short one does on a day with no height to give
        // (`crowded`: two commemorations, a fast with a commemoration, or a day opened from
        // another with a commemoration or a fast), so the heaviest days still fit.
        soonInline = !desk && (tall <= 760 || crowded) && dyn <= 1.3
        nightBeside = !desk && (tall <= 760 || crowded)
        self.heavy = heavy
        // The taller designs are for a slender phone (the web's `max-aspect-ratio: 4/7`): a
        // squatter window (an iPad in split view) keeps the standard head, which fits it.
        slender = screen <= tall * 4 / 7
        step = desk || !slender ? 0 : tall >= 880 ? 2 : tall >= 800 ? 1 : 0
        roomy = screen >= 375
        short = !desk && tall <= 700
        self.card = card
        self.tall = tall
        self.dyn = dyn
    }

    /**
     * The head's type is fitted to the panel, not to Dynamic Type (the web's `--date-size`). The
     * head is as tall as the arch's rise, a share of the card's width, plus whatever height home
     * has to spare, so type set by the reader's size floats in it set small and crowds it set
     * large. The date is 7% of the card's inline size (its width inside 12pt of padding) or 2.92%
     * of home's height, whichever is more, within bounds that keep Dynamic Type; the feast and the
     * commemorations follow in proportion. A style's size is scaled by `Metrics.type` when set, so
     * Dynamic Type is divided out of the fitted size here. The usual size at 375×667 gives the
     * sizes the head had (22, 17 and 14px), a tall phone the sizes its tier had (25 and 27px for
     * the date). A niche keeps its own sizes: the date 2.1rem, 2.3rem over the list of seven
     * (2.2rem upright).
     */
    /// A niche's small words never fall under 12 on the glass, however small the niche (a short
    /// screen): each stands back from the zoom just enough, as the web's.
    private func legible(_ size: CGFloat) -> CGFloat { max(size, 12 / zoom) }

    private func fitted(_ inline: CGFloat, _ height: CGFloat, _ lo: CGFloat, _ hi: CGFloat) -> CGFloat {
        min(max(max(inline, height) / dyn, lo), hi)
    }
    private var inline: CGFloat { card - 2 * side }

    /// On its side keep the card narrow enough for the invitation to stand above the fold.
    static func phoneCardWidth(screen: CGFloat, height: CGFloat) -> CGFloat {
        let cap = screen > height ? max(344, height * 1.02) : 576
        return max(0, min(screen - 2 * 23, cap, 576))
    }

    /// Between the short, tall and tallest phone measures, avoid a jump in all four rows at once.
    private func fit(_ short: CGFloat, _ regular: CGFloat, _ high: CGFloat, _ highest: CGFloat) -> CGFloat {
        let end = roomy ? high : regular
        let first = slender ? min(1, max(0, (tall - 760) / 70)) : 0
        let second = slender && roomy ? min(1, max(0, (tall - 830) / 50)) : 0
        return short + (end - short) * first + (highest - end) * second
    }

    private func rise<T>(_ phone: T...) -> T { phone[step] }

    var arch: Arch { wideArch ?? rise(Arch.phone, Arch.tall, Arch.taller) }
    /**
     * The room under the point for the cross and air, before the date. On a phone the date's tap
     * box is a thumb's height with its line at the foot, so the room gives back the box's slack
     * above the line: the date stands where it stood centred in the box, the feast closer under it.
     * An upright niche sets its title lower in its taller head; a heavy day closes it up.
     */
    var headPad: CGFloat {
        if desk {
            // A wide head's type grows with Dynamic Type. Move it further down the curve
            // by the date's extra height, so even Wednesday has room at the largest size.
            let base: CGFloat = upright ? (heavy ? 118.4 : 144) : heavy ? 92.8 : 118.4
            return base + max(0, dyn - 1) * date.size
        }
        return rise(86.4, 105.6, 118.4) - (44 - date.line * dyn) / 2
    }
    var crownTop: CGFloat {
        if desk { return upright ? (heavy ? 62.4 : 73.6) : heavy ? 49.6 : 57.6 }
        return rise(33.6, 49.6, 54.4)
    }
    var crownSize: CGFloat { desk ? (heavy ? 32 : list ? 40 : 36.8) : rise(30.4, 35.2, 40) }
    /// Spare height under the head is parted 2:3 above and below the day, else the day is centred in it.
    var split: Bool { !desk && step > 0 }
    var side: CGFloat { desk ? 36 : 12 }
    /// The lining stands this far inside the card's edge: 20pt in the niche (`--lining-inset`).
    var lining: CGFloat { desk ? 20 : 12 }
    /**
     * How far in from the card's edge the day's words stand: inside the lining's hairline (its
     * inset, then 9pt) with clear air (12pt, a rem in the niche), so a long feast name breaks
     * rather than running over the lining.
     */
    var dayClear: CGFloat { lining + 9 + (desk ? 16 : 12) }
    var bottom: CGFloat { desk ? 17.6 : 12 }
    var date: TextStyle {
        if desk {
            let size: CGFloat = list ? (upright ? 35.2 : 36.8) : 33.6
            return Scale.body.sized(size, line: size * 1.2).tracked(size * 0.005)
        }
        let size = fitted(0.07 * inline, 0.0292 * tall, 19.2, 32)
        return Scale.body.sized(size, line: size * 1.2).tracked(size * 0.01)
    }
    /**
     * The head's width `y` below the card's top inside the lining's hairline, less the day's 12pt
     * of air each side: a line of the day set there clears the lining.
     */
    private func clear(_ y: CGFloat) -> CGFloat { max(0, archChord(arch, width: card, outset: -(lining + 9), at: y) - 24) }
    /// Fit each line at its highest possible position. The month has the weekday's height and
    /// its own ascender space above it. Larger type sets the feast further down the arch.
    var weekdayMeasure: CGFloat { clear(headPad) }
    var monthLines: Int { dyn > 1 ? 2 : 1 }
    func monthMeasure(heavy: Bool) -> CGFloat {
        clear(headPad + (weekday(heavy: heavy).size + 0.15 * rest(heavy: heavy).size) * dyn)
    }
    func feastMeasure(heavy: Bool) -> CGFloat {
        let height = (weekday(heavy: heavy).size + rest(heavy: heavy).size) * dyn
        return min(desk ? 400 : card, clear(headPad + max(44, height) + 2))
    }
    /**
     * The weekday is a titulus in spaced small caps over the rest of the date set 10% larger (6%
     * on a short phone), as the web's `.home-date-weekday` and `.home-date-rest`. A day with no
     * room to give (two commemorations, or one opened from another day) closes the title up on a
     * taller phone. In the niche the weekday is half the date, tracked wider, over the date at its
     * own size.
     */
    func weekday(heavy: Bool) -> TextStyle {
        if desk {
            let size = legible(0.5 * date.size)
            return TextStyle(size: size, line: size * (heavy ? 1.4 : 1.7), tracking: size * 0.2, smallCaps: true)
        }
        let size = max(0.66 * date.size, 15.2 / dyn)
        return TextStyle(size: size, line: size * (short ? 1.18 : heavy ? 1.06 : 1.5), tracking: size * 0.15, smallCaps: true)
    }
    func rest(heavy: Bool) -> TextStyle {
        if desk { return Scale.body.sized(date.size, line: date.size * 1.1).tracked(date.tracking) }
        let size = date.size * (short ? 1.06 : heavy ? 1.02 : 1.1)
        return Scale.body.sized(size, line: size * (short ? 1.08 : heavy ? 1 : 1.12)).tracked(size * 0.005)
    }
    var feast: TextStyle {
        if desk {
            let size = legible(list ? 22.72 : 21.12)
            return Scale.body.sized(size, line: size * 1.25)
        }
        let size = fitted(0.055 * inline, 0.0215 * tall, 15.2, 24)
        return Scale.body.sized(size, line: size * 1.25)
    }
    /// A short phone's commemorations give way, so a past date with them still fits.
    var commemoration: TextStyle {
        if short { return TextStyle(size: 13.6, line: 17.68) }
        if desk {
            let size = legible(list ? 16.64 : 16)
            return TextStyle(size: size, line: size * 1.4)
        }
        let size = fitted(0.046 * inline, 0.0175 * tall, 12.8, 17.6)
        return TextStyle(size: size, line: size * 1.4)
    }
    /// Three commemorations are the year's longest heads: on a phone their lines are set closer,
    /// and up to 760 high their type gives way a little more, so each name keeps to a line and the
    /// card still ends above the screen's foot (the web's `li + li + li` rules).
    func commemoration(count: Int) -> TextStyle {
        guard count > 2, !desk else { return commemoration }
        let size = tall <= 760 ? 12.8 : commemoration.size
        return TextStyle(size: size, line: size * 1.18)
    }
    /// The fasts, as red work: a little larger in the niche.
    var fast: TextStyle {
        let size = desk ? legible(14.4) : 14
        return TextStyle(size: size, line: size * 1.4, tracking: size * 0.08, smallCaps: true)
    }
    var also: TextStyle { .label(legible(12), 0.1) }
    var octave: TextStyle { Scale.small.sized(legible(Scale.small.size)) }
    var today: TextStyle { Scale.menu.sized(legible(Scale.menu.size)) }
    /// The day's versicle, set only where a phone is over 700 high, a measure at most 19rem wide
    /// and inside the day's clearance of the lining.
    var versicle: TextStyle? { short ? nil : TextStyle(size: legible(15.36), line: legible(15.36) * 1.32, italic: true) }
    var versicleMeasure: CGFloat { min(304, card - 2 * dayClear) }
    /// Below the day, to the band.
    var dayGap: CGFloat { desk ? 17.6 : fit(5.6, 5.6, 12, 12) }
    var band: CGFloat { desk ? legible(16) : 15.68 }
    var bandGap: CGFloat { desk ? 17.6 : fit(8, 12, 16, 20) }
    var pray: TextStyle {
        let size = desk ? max(25.6, 18 / zoom) : fit(21.12, 21.12, 24.8, 24.8)
        return Scale.body.sized(size, line: size * 1.3)
    }
    var prayGloss: CGFloat { legible(desk ? 13.76 : 15.04) }
    var prayPad: CGFloat { shortScreen ? 8.2 : desk ? 14.6 : fit(8.2, 11.9, 13.5, 15.9) }
    var prayPadBottom: CGFloat { shortScreen ? 8.2 : desk ? 15.4 : fit(9, 11.9, 13.5, 15.9) }
    var prayGap: CGFloat { desk ? 14.4 : fit(7.2, 11.2, 20, 24) }
    /// An hour's row: the niche's table 3.5rem, its list 3.1rem (a thumb's height at its least zoom).
    var row: CGFloat { desk ? max(list ? 49.6 : 56, 44 / zoom) : fit(44, 44, 54.4, 62.4) }
    var hour: CGFloat { desk ? legible(list ? 19.84 : 18.56) : 16.96 }
    /// Mark the present hour by size even where it has no gloss.
    var hourNow: CGFloat { desk ? legible(list ? 22.72 : 21.12) : 18.56 }
    /// In the list, leave space for the cross after a prayed Compline and before the point.
    var listNameWidth: CGFloat { max(113.6, 106 * dyn) }
    /// Every hour's gloss in the niche; a phone's, the hour that is now's, under the invitation's words.
    var gloss: CGFloat { legible(list ? 16 : 13.76) }
    var period: CGFloat { desk ? legible(14.4) : 13.2 }
    var periodWidth: CGFloat { desk ? max(80, 62 / zoom) : 83 }
    var periodTracking: CGFloat { desk ? 0.1 : 0.08 }
    var soon: CGFloat { legible(12.8) }
    var metaGap: CGFloat { desk ? 8.8 : fit(8.8, 8.8, 16, 19.2) }
    /// The season and "Change date" at the foot, in small caps.
    var meta: CGFloat { legible(15.04) }

    /// Keep the calendar at the reader's size even when a landscape niche is drawn at half scale.
    var pickerScale: CGFloat { max(1, 1 / zoom) }

    /// Clear wall below the phone's card, included in its scroll target.
    static let phoneFoot: CGFloat = 20

    /// The target runs from the calendar's first controls to the foot. Limit it to one
    /// viewport so a bottom-aligned scroll always leaves those controls visible.
    /// The card's metrics include the niche zoom, but the viewport does not.
    func pickerTargetHeight(toCardFoot: CGFloat, metrics m: Metrics) -> CGFloat {
        min(m.px(tall / zoom), toCardFoot + (desk ? 0 : m.px(Self.phoneFoot)))
    }

    /// At large Dynamic Type let each hour have its own line. Allow for "Compline" at 4.2em
    /// and its prayed cross, moving the period above its hours only if the margin no longer fits.
    func hourLayout(labelWidth: CGFloat) -> (single: Bool, above: Bool) {
        let width = card - 2 * side
        let beside = width - labelWidth - 1
        let name = 4.2 * hourNow * dyn
        let above = (!desk && width <= 296) || beside < name + 20
        let single = desk
            ? (list ? dyn >= 1.15 : shortScreen ? dyn > 1 : dyn >= 1.3)
            : width <= 224 || (dyn > 1 && (above ? width : beside) < 2 * name + 20)
        return (single, above)
    }
}

/// The date with its weekday and the rest each kept whole, so a break never parts a month from its day.
private func unbroken(_ date: String) -> String {
    guard let comma = date.range(of: ", ") else { return date }
    let keep = { (s: Substring) in s.replacingOccurrences(of: " ", with: "\u{00A0}") }
    return keep(date[..<comma.lowerBound]) + ", " + keep(date[comma.upperBound...])
}

/**
 * The frontispiece's courses (`.home-hero`): the lining round the head, the cross in its point,
 * the day under the head's room for them, then from the inscription band the invitation and the
 * hours. The day's part (`.home-summary`) is never shorter than the head, so the band never
 * crosses the arch, and takes whatever height the card is offered beyond its own, the day
 * centred in it or set two parts to three. "Change date"'s picker stands under the hours, apart
 * from them so the head is measured without it.
 */
private struct FrontispieceLayout: Layout {
    let tier: HomeTier
    let m: Metrics
    /// How far the picker has unfolded, from 0 to 1, eased frame by frame with the disclosure.
    var open: CGFloat

    var animatableData: CGFloat {
        get { open }
        set { open = newValue }
    }

    /// The head's height, the day's parts (its facts, the versicle when it fits, and "Go to
    /// today"), the band, the stage as far as it has turned from the hours to the calendar, the
    /// hours' height, and the whole. The versicle takes only the height the head has to spare:
    /// where it would make the card taller, the head goes without it. It is fitted to the card
    /// with the hours shown, as the web's is, so turning to the calendar never takes it away.
    private func measure(_ width: CGFloat, _ proposal: ProposedViewSize, _ subviews: Subviews) -> (summary: CGFloat, facts: CGFloat, versicle: CGFloat?, back: CGFloat, band: CGFloat, stage: CGFloat, hours: CGFloat, height: CGFloat) {
        let free = ProposedViewSize(width: width, height: nil)
        let facts = subviews[2].sizeThatFits(free).height
        let versicle = subviews[3].sizeThatFits(free).height
        let back = subviews[4].sizeThatFits(free).height
        let band = subviews[5].sizeThatFits(free).height
        let hours = subviews[6].sizeThatFits(free).height
        // The calendar's full height; none once it has turned back and been let go.
        let full = subviews[7].sizeThatFits(free).height
        let meta = subviews[8].sizeThatFits(free).height
        let turned = full > 0 ? min(max(open, 0), 1) : 0
        let foot = m.px(tier.bottom)
        let pad = m.px(tier.headPad)
        let day = facts + back + m.px(tier.dayGap)
        let rise = tier.arch.rise * width
        let least = proposal.height.map { $0.isFinite ? $0 : 0 } ?? 0
        let shut = max(pad + day, rise, least - band - hours - meta - foot)
        let fits = versicle > 0 && pad + day + versicle <= shut
        // "Change date" turns the stage from the hours to the calendar, which is taller. Where the
        // head's spare height holds the difference, it gives it up in step with the turn, so the
        // day rises as the calendar opens and nothing scrolls; where it does not, the head keeps
        // its height, the card lengthens, and the page rises with its foot in the same
        // transaction (`Reveal.alongside`), the arch never pressed down for a scroll that comes
        // anyway (the web's and Android's alike).
        let floor = max(pad + day + (fits ? versicle : 0), rise)
        let room = least - band - full - meta - foot
        let opened = room >= floor ? room : shut
        let summary = shut - (shut - opened) * turned
        let stage = hours + (full - hours) * turned
        return (summary, facts, fits ? versicle : nil, back, band, stage, hours, summary + band + stage + meta + foot)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? 390
        return CGSize(width: width, height: measure(width, proposal, subviews).height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let (summary, facts, versicle, back, band, stage, hours, height) = measure(bounds.width, proposal, subviews)
        let free = ProposedViewSize(width: bounds.width, height: nil)
        let pad = m.px(tier.headPad)
        let spare = summary - pad - facts - (versicle ?? 0) - back - m.px(tier.dayGap)
        subviews[0].place(at: bounds.origin, proposal: ProposedViewSize(width: bounds.width, height: summary))
        subviews[1].place(at: CGPoint(x: bounds.midX, y: bounds.minY + m.px(tier.crownTop)), anchor: .top, proposal: .unspecified)
        var y = bounds.minY + pad + (tier.split ? spare * 2 / 5 : spare / 2)
        subviews[2].place(at: CGPoint(x: bounds.minX, y: y), proposal: free)
        y += facts
        // Proposed no height, the versicle gives way to nothing; a point's grace keeps rounding
        // from refusing it the height it asked for.
        subviews[3].place(at: CGPoint(x: bounds.minX, y: y), proposal: ProposedViewSize(width: bounds.width, height: versicle.map { $0 + 1 } ?? 0))
        y += versicle ?? 0
        subviews[4].place(at: CGPoint(x: bounds.minX, y: y), proposal: free)
        let top = bounds.minY + summary
        subviews[5].place(at: CGPoint(x: bounds.minX, y: top), proposal: free)
        // Both faces of the stage stand at its head: the hours at their own height, the calendar
        // revealed from its top as far as the turn has opened the stage.
        subviews[6].place(at: CGPoint(x: bounds.minX, y: top + band), proposal: ProposedViewSize(width: bounds.width, height: hours))
        subviews[7].place(at: CGPoint(x: bounds.minX, y: top + band), proposal: ProposedViewSize(width: bounds.width, height: stage))
        subviews[8].place(at: CGPoint(x: bounds.minX, y: top + band + stage), proposal: free)
        // This target takes no space of its own. It follows the stage through the opening
        // animation without a second scroll when the day's marks arrive.
        let target = tier.pickerTargetHeight(toCardFoot: height - summary - band, metrics: m)
        subviews[9].place(at: CGPoint(x: bounds.minX, y: top + band), proposal: ProposedViewSize(width: bounds.width, height: target))
    }
}

/**
 * The frontispiece's frame (`.home-hero`), the same at every width; the rules within are ruled by
 * hand in the lining (`HourDirectory`, `PrayNow`).
 */
private func frontispieceFrame(_ p: Palette) -> Color {
    p.dark ? Color(rgb: 208, 176, 106, 0.34) : Color(rgb: 87, 52, 33, 0.3)
}

private struct Frontispiece: View {
    let view: HomeView
    let date: CivilDate
    let tier: HomeTier
    let niche: NicheTokens?
    /// Where home's parts stand, for the crown's play.
    let frames: CrownFrames
    /// Home's page, which "Change date" raises and lets back down.
    var page: HomeScroll? = nil
    var rose: Bool = false
    var settled: Bool = false
    @EnvironmentObject private var model: AppModel
    @ObservedObject private var crownPlayer = CrownPlayer.shared
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m
    @State private var picking = false
    /// The light moving from one hour to the next, while it moves.
    @State private var light: HourLightPass?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// Whether the picker is laid out: from its opening until it has folded away.
    @State private var unfolded = false
    @Environment(\.reveal) private var reveal

    /// By night the head is the apse's sky (the web's `.home-sky`), a phone's and the niche's alike.
    private var night: Bool { p.dark }
    private var home: HomeInk { HomeInk.of(p, rose: rose, settled: settled) }
    /// The day's red work and muted ink, lifted on the sky to keep their contrast.
    private var rubric: Color { night ? home.skyRubric : p.rubric }
    private var muted: Color { night ? home.skyMuted : p.muted }

    var body: some View {
        let desk = tier.desk
        let side = m.px(tier.side)
        let home = self.home
        let black = view.color == "black"
        let first = view.firstClass
        let comma = view.dateLabel.range(of: ", ")
        let heavy = tier.desk ? tier.heavy : view.commemorations.count > 1 || !view.isToday
        FrontispieceLayout(tier: tier, m: m, open: picking ? 1 : 0) {
            // Paint the head in the background once its bounds and the words' bounds are known.
            Color.clear.reserved("head")
                .crownFrame("head")
            // The consecration cross in the point of the head, with clear air round it: painted
            // through the pigment, gilt on a first-class feast by day, leaf by night on the sky.
            // It is also, unannounced, a button: a tap turns the look over (CrownPlay.swift).
            let crownSize = m.px(tier.crownSize)
            ZStack {
                if let run = crownPlayer.run {
                    CrownCross(run: run)
                } else {
                    crownMark(dark: night, season: view.ornament, first: first, black: black, size: crownSize)
                }
            }
                .crownFrame("crown")
                .overlay(alignment: .bottom) {
                    // At least a thumb's width, standing on the roundel's foot and growing up
                    // into the point, clear of the date's own tap box below.
                    let tap = max(m.px(44), 46)
                    Button {
                        // A light tick under the finger, as a choice gives (Android does the same).
                        chose()
                        let head = CrownHead(date: date, arch: tier.arch, first: first, black: black, season: view.ornament, crownSize: crownSize,
                                             crownTop: m.px(tier.crownTop), reserve: frames.words)
                        CrownPlayer.shared.tap(model: model, head: head, frames: frames, plain: picking)
                    } label: {
                        Color.clear.frame(width: tap, height: tap)
                    }
                    .buttonStyle(Unmarked())
                    .crownFrame("tap")
                    .offset(y: m.px(2.4))
                    // In the menu's own words, following the look.
                    .accessibilityLabel(night ? "Switch to Nave" : "Switch to Apse")
                }
            // The day.
            VStack(spacing: 0) {
                Button { model.open(.ordo(year: Int(date.year), month: Int(date.month), day: Int(date.day))) } label: {
                    if let comma {
                        // The weekday is a titulus over the rest of the date, on a phone the two a
                        // full thumb's height at least, as the web's, the rest at the foot so the
                        // feast stands close under it. A reader hears "Tuesday, November 10, 2026".
                        VStack(spacing: 0) {
                            Text(view.dateLabel[..<comma.lowerBound])
                                .type(tier.weekday(heavy: heavy))
                                .foregroundStyle(p.titulus)
                                .lineLimit(1)
                                .minimumScaleFactor(0.6)
                                .reserved("weekday")
                                .frame(maxWidth: m.px(tier.weekdayMeasure))
                            // Old-style figures, proportional, as the web's `.home-date-rest`.
                            Text(unbroken(String(view.dateLabel[comma.upperBound...])))
                                .type(tier.rest(heavy: heavy).textFigures(proportional: true))
                                .foregroundStyle(p.text)
                                .lineLimit(tier.monthLines)
                                .minimumScaleFactor(0.75)
                                .multilineTextAlignment(.center)
                                .reserved("date")
                                .frame(maxWidth: m.px(tier.monthMeasure(heavy: heavy)))
                        }
                        .frame(minHeight: max(44, m.px(44)), alignment: .bottom)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel(view.dateLabel)
                    } else {
                        Text(unbroken(view.dateLabel))
                            .type(tier.date.textFigures())
                            .foregroundStyle(p.text)
                            .multilineTextAlignment(.center)
                            .reserved("date")
                            .frame(maxWidth: m.px(tier.weekdayMeasure), minHeight: max(44, m.px(44)), alignment: .bottom)
                    }
                }
                .buttonStyle(Quiet())
                .accessibilityAddTraits(.isHeader)
                .accessibilityHeading(.h1)
                .accessibilityValue("Liturgical color: \(view.color)")
                .accessibilityHint("Opens the ordo")
                // The day's feast leads to its page, underlined as the web's `.feast-link`.
                Group {
                    if view.feastId.isEmpty {
                        if let dg = dayNameGloss(name: view.feastName) {
                            GlossMark(gloss: dg, label: view.feastName, reaches: false) {
                                FeastName(name: view.feastName, alias: view.feastAlias, style: tier.feast)
                            }
                        } else {
                            FeastName(name: view.feastName, alias: view.feastAlias, style: tier.feast)
                        }
                    } else {
                        Button { model.open(.feast(view.feastId)) } label: {
                            FeastName(name: view.feastName, alias: view.feastAlias, style: tier.feast, linked: true)
                        }
                        .buttonStyle(Quiet())
                        .accessibilityHint("Opens the feast's page")
                    }
                }
                .foregroundStyle(p.accent)
                .reserved("feast")
                .frame(maxWidth: m.px(tier.feastMeasure(heavy: heavy)))
                .padding(.top, m.px(2))
                if !view.octaveNote.isEmpty {
                    GlossMark(gloss: homeGlossesShared.octave, label: view.octaveNote, reaches: false) {
                        Text(view.octaveNote).type(tier.octave).foregroundStyle(muted).multilineTextAlignment(.center).reserved("octave")
                    }
                }
                if !view.penitential.isEmpty {
                    HStack(spacing: m.px(9.6)) {
                        ForEach(view.penitential, id: \.self) { t in
                            let pg = penitentialGloss(label: t)
                            if let pg {
                                GlossMark(gloss: pg, label: t, reaches: false) {
                                    Text(t).type(tier.fast).foregroundStyle(rubric).reserved("fast " + t)
                                }
                            } else {
                                Text(t).type(tier.fast).foregroundStyle(rubric).reserved("fast " + t)
                            }
                        }
                    }
                    .padding(.top, m.px(desk && tier.heavy ? 0 : 12))
                }
                if !view.commemorations.isEmpty {
                    VStack(spacing: 0) {
                        Text("ALSO").type(tier.also).foregroundStyle(muted).reserved("also")
                        // A second commemoration is joined to the first with "and", as the web's
                        // `.commemorations li + li::before`, so the list reads as a sentence.
                        // Each leads to its feast's page.
                        ForEach(Array(view.commemorations.enumerated()), id: \.offset) { i, c in
                            let id = i < view.commemorationIds.count ? view.commemorationIds[i] : ""
                            let style = tier.commemoration(count: view.commemorations.count)
                            let line = (i == 0 ? Text("") : Text("and ").font(Font(garamond(style.size * m.type, italic: true)))) + Text(c).underline(!id.isEmpty, color: p.goldLine)
                            if id.isEmpty {
                                line.type(style).foregroundStyle(p.text).multilineTextAlignment(.center).reserved("also \(i)")
                            } else {
                                Button { model.open(.feast(id)) } label: {
                                    line.type(style).foregroundStyle(p.text).multilineTextAlignment(.center).reserved("also \(i)")
                                }
                                .buttonStyle(Quiet())
                                .accessibilityHint("Opens the feast's page")
                            }
                        }
                    }
                    .padding(.top, m.px(8))
                }
            }
            .crownInk(inArch: true)
            .padding(.horizontal, m.px(tier.dayClear))
            .frame(maxWidth: .infinity)
            // The day's versicle, when the head has the height to spare for it: the layout
            // proposes it no height where it would make the card taller, and it gives way.
            ViewThatFits(in: .vertical) {
                if let style = tier.versicle, !view.versicle.isEmpty {
                    VStack(spacing: 0) {
                        versicleLine("℣.", view.versicle, style).reserved("versicle")
                        versicleLine("℟.", view.response, style).reserved("response")
                    }
                    .frame(maxWidth: m.px(tier.versicleMeasure))
                    .crownInk(inArch: true)
                    .padding(.top, m.px(12))
                }
                Color.clear.frame(height: 0)
            }
            .frame(maxWidth: .infinity)
            // After the day's facts, so they read together.
            VStack(spacing: 0) {
                if !view.isToday {
                    Button { model.open(.home(model.today)) } label: {
                        Text("GO TO TODAY").type(tier.today).foregroundStyle(p.accent)
                            .reserved("today")
                            .goldUnderline(true, p.goldLine)
                            .padding(.vertical, m.px(12))
                            .frame(minHeight: 44)
                    }
                    .buttonStyle(Quiet())
                    .accessibilityLabel("Go to today")
                    .crownInk(inArch: true)
                }
            }
            .frame(maxWidth: .infinity)
            // The inscription band, at the head of the stage.
            inscription
            // The stage's first face: the invitation and the hours, which "Change date" turns into
            // the calendar in their place (the web's `.home-hours-face`), fading out as it turns.
            // The light moves with the hours: drawn each frame of a pass from the shared figures
            // (`hourLightAt`), and at rest from the view.
            TimelineView(.animation(paused: light == nil)) { tick in
                let now = light.map { HourLightNow(pass: $0, frame: hourLightAt(ms: Float(tick.date.timeIntervalSince($0.start) * 1000))) }
                let lit = now?.lit ?? HourLit(view)
                VStack(spacing: 0) {
                    // A phone says what the hour is under the invitation's words, so the hours' table
                    // keeps one shape whichever hour is now; the niche glosses every hour in its table,
                    // and under the invitation only an eve's "First Vespers of …" (#959).
                    PrayNow(label: lit.label, words: now?.words ?? 1, style: tier.pray, pad: tier.prayPad, padBottom: tier.prayPadBottom,
                             compact: tier.shortScreen, color: view.color, settled: settled, lifted: night ? home.liningLifted : nil,
                             gloss: tier.desk && !lit.eve ? "" : lit.note, glossSize: tier.prayGloss, glossInk: home.nowGloss,
                             // The hour now, once prayed, on its own day (Compline after midnight is
                             // yesterday's), as the web's `.pray-now.is-prayed`.
                             prayed: view.isToday && lit.label == view.prayNowLabel && model.hoursPrayed(on: view.prayNowDate).contains(view.prayNowHour)) {
                        model.open(.hour(view.prayNowDate, view.prayNowHour))
                    }
                    .padding(.top, m.px(tier.bandGap))
                    HourDirectory(current: lit.hour, light: now, prayed: model.hoursPrayed(on: date), tier: tier, now: titulusNow(p, season: view.ornament), home: home, settled: settled) { h in model.open(.hour(date, h)) }
                        .padding(.top, m.px(tier.prayGap))
                }
            }
            // Only a turn of the hour seen while home is in front moves the light; a return, or
            // less motion asked for, shows the new hour at once. A second turn during a pass
            // starts from where the first was going.
            .onChange(of: HourLit(view)) { old, new in
                light = model.hourSeenTurning && !reduceMotion ? HourLightPass(from: old, to: new, start: .now) : nil
            }
            .task(id: light) {
                guard let pass = light else { return }
                try? await Task.sleep(for: .milliseconds(Int(hourLightTotalMs())))
                if light == pass { light = nil }
            }
            .padding(.horizontal, side)
            .frame(maxWidth: .infinity)
            .opacity(picking ? 0 : 1)
            .animation(reduceMotion ? nil : Tempo.settleOut.animation, value: picking)
            .allowsHitTesting(!picking)
            .accessibilityHidden(picking)
            // The stage's second face: the day's turn and the calendar, laid out only while shown,
            // and revealed from its top as far as the turn has opened the stage.
            VStack(spacing: 0) {
                if unfolded {
                    DayPicker(shown: date, today: model.today, centred: true) { d in
                        // Let the open calendar leave with its page. Folding it first would
                        // bring the old day's hours back for a frame as the next day loads.
                        if d == date { togglePicker() } else { model.open(.home(d)) }
                    }
                    .environment(\.metrics, m.zoomed(tier.pickerScale))
                    .transition(.identity)
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            .frame(minHeight: 0, maxHeight: .infinity, alignment: .top)
            .clipped()
            .opacity(picking ? 1 : 0)
            .animation(reduceMotion ? nil : Tempo.contentIn.animation, value: picking)
            .allowsHitTesting(picking)
            .accessibilityHidden(!picking)
            .accessibilityAction(.escape) { if picking { togglePicker() } }
            .padding(.horizontal, tier.shortScreen ? 0 : side)
            .frame(maxWidth: .infinity)
            footerControls
                .crownInk()
                .padding(.horizontal, tier.desk ? side : m.px(6))
                .frame(maxWidth: .infinity)
            Color.clear
                .allowsHitTesting(false)
                .accessibilityHidden(true)
                .id(homePickerTarget)
        }
        .coordinateSpace(name: "frontispiece")
        .crownFrame("card")
        .onPreferenceChange(ReserveKey.self) { frames.words = ReserveKey.words($0) }
        // Paint the stars clear of the words from the first frame, including when turning
        // the phone or unfolding the calendar. While the crown plays, the play owns them.
        .backgroundPreferenceValue(ReserveKey.self) { reserve in
            if let head = reserve["head"] {
                let crown = m.px(tier.crownSize)
                let top = m.px(tier.crownTop)
                let centre = top + crown / 2
                let run = crownPlayer.run
                FirstLight(date: date, enabled: !black && run == nil, atTop: { (frames.value["crown"]?.minY ?? 0) >= 0 }) { welcome in
                    ZStack {
                        if let run {
                            let apse = nightSky(centre: centre, stars: false)
                            CrownSky(run: run, night: apse.backdrop)
                            CrownBlend(run: run, day: dayLining, night: apse.lining)
                            CrownGilding(run: run)
                        } else if night {
                            let clear = Sky.starReserve(ReserveKey.words(reserve), width: head.width, crown: crown, top: top)
                            nightSky(centre: centre, stars: !black, reserve: clear, welcome: welcome)
                        } else {
                            dayLining
                        }
                        if let welcome {
                            FirstLightArch(frame: welcome, arch: tier.arch, inset: m.px(tier.lining),
                                           centre: top + crown / 2, night: night, gold: o.hi)
                        }
                    }
                }
                .frame(width: head.width, height: head.height)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            }
        }
        .background {
            if let run = crownPlayer.run {
                CrownBlend(run: run, day: panel(.nave), night: panel(.apse))
            } else {
                panel(p)
            }
        }
    }

    private var dayLining: some View {
        let hairline = view.color == "white" ? Palette.nave.goldLine : dayColor(view.color, .nave)
        return ZStack {
            if tier.desk && view.firstClass { GiltHead(arch: tier.arch) }
            Lining(arch: tier.arch, inset: m.px(tier.lining), hairline: hairline, pigmented: true)
        }
        .environment(\.palette, .nave)
        .environment(\.ornament, .of(.nave, season: view.ornament))
    }

    private func nightSky(centre: CGFloat, stars: Bool, reserve: [CGRect] = [], welcome: FirstLightFrame? = nil) -> Sky {
        let ink = HomeInk.of(.apse, rose: rose, settled: settled)
        let hairline = view.color == "white" ? ink.limeWhite : dayColor(view.color, .apse)
        return Sky(arch: tier.arch, ink: ink, leaf: Leaf(.of(.apse, season: view.ornament)),
                   lit: leafCatch(view.ornament), stars: stars, first: view.firstClass,
                   hairline: view.color == "black" ? nil : hairline, reserve: reserve, welcome: welcome,
                   centre: centre, epiphany: stars && epiphanyStar(month: date.month, day: date.day))
    }

    /// The niche's reveal by day, the phone panel and slate course by night. Their geometry
    /// comes from the same layout slot throughout the change of light.
    @ViewBuilder private func panel(_ palette: Palette) -> some View {
        let p = palette.seasoned(view.ornament).settled(settled)
        let day = dayColor(view.color, p)
        if niche != nil && !p.dark {
            let t = NicheTokens.of(p, rose: rose)
            Niche(arch: tier.arch, t: t, fillet: mix(day, t.revealMid, 0.78), rose: rose)
                .environment(\.palette, p)
        } else {
            let frame = frontispieceFrame(p)
            let ring = p.dark ? HomeInk.of(p, rose: rose, settled: settled).skyRim : mix(day, frame, 0.7)
            Panel(arch: tier.arch, ring: ring, frame: frame, rose: rose, settled: settled && p.dark)
                .environment(\.palette, p)
        }
    }

    /// Season or introduction and the date disclosure, parted by a point while on one line.
    private var footerControls: some View {
        VStack(spacing: 0) {
            let foot = TextStyle(size: tier.meta, line: tier.meta * 1.5, tracking: tier.meta * 0.075, smallCaps: true)
            let change = Disclosure(label: "Change date", open: picking, style: foot, upper: false, restingInk: p.accent) { togglePicker() }
            // In a reader's first week the introduction to About stands in the season's place
            // (each hour's header still names it), in the same small caps and gilt point, as
            // on the web.
            let newcomer = aboutNewcomer(daysSinceFirst: Usage.daysSinceFirst())
            if view.season.isEmpty && !newcomer {
                change.padding(.top, m.px(tier.metaGap + 1))
            } else {
                let sg = newcomer ? nil : seasonGloss(label: view.season)
                let season = Group {
                    if let sg {
                        GlossMark(gloss: sg, label: view.season) {
                            Text(view.season).type(foot).foregroundStyle(p.muted)
                                .multilineTextAlignment(.center)
                        }
                        .frame(minHeight: 44)
                    } else if newcomer {
                        Button { model.open(.about) } label: {
                            Text(aboutPage.introduction).type(foot).foregroundStyle(p.accent)
                                .multilineTextAlignment(.center)
                                .frame(minHeight: 44)
                        }
                        .buttonStyle(Quiet())
                        .accessibilityHint("Opens About the Office")
                    } else {
                        Text(view.season).type(foot).foregroundStyle(p.muted)
                            .multilineTextAlignment(.center)
                    }
                }
                // Keep the separator only where both phrases fit together. Opening the
                // picker changes neither one's measure, keeping VoiceOver on the control.
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 0) {
                        season.padding(.horizontal, m.px(8))
                        GiltPoint().padding(.horizontal, m.px(6.4))
                        change
                    }
                    VStack(spacing: m.px(3.2)) {
                        season
                        change
                    }
                }
                .padding(.top, m.px(tier.metaGap + 1))
            }
        }
    }

    /// Opens "Change date"'s picker, or folds it away and then lets it go, on the disclosures' curves;
    /// under Reduce Motion the stage turns at once, as the web's and Android's then do.
    private func togglePicker() {
        let opening = !picking
        let page = self.page
        // Folding, the page comes down on the same curve to where the open found it.
        let back = !opening && page?.raised == true
        if opening {
            page?.beginOpen()
        } else {
            page?.endOpen()
        }
        if reduceMotion {
            unfolded = opening
            picking.toggle()
            if picking {
                reveal.alongside(homePickerTarget)
            } else if back {
                page?.toTop()
            }
        } else if picking {
            withAnimation(folding) {
                picking = false
                if back { page?.toTop() }
            } completion: {
                // Opened again while it folded, it stays.
                if !picking { unfolded = false }
            }
        } else {
            unfolded = true
            // The page rises to show the calendar on the same curve as the stage turns.
            withAnimation(unfolding) {
                picking = true
                reveal.alongside(homePickerTarget)
            }
        }
        if UIAccessibility.isVoiceOverRunning {
            UIAccessibility.post(notification: .announcement, argument: opening ? "Date picker opened above" : "Date picker closed")
        }
    }

    /// A line of the versicle: its ℣ or ℟ upright in the rubrics' red, the words in italic, the
    /// text's ink a little withdrawn.
    private func versicleLine(_ sigil: String, _ words: String, _ style: TextStyle) -> some View {
        let spokenSigil = sigil
            .replacingOccurrences(of: "℣.", with: "Versicle.")
            .replacingOccurrences(of: "℟.", with: "Response.")
        return GlossMark(gloss: homeGlossesShared.versicle, label: "\(spokenSigil) \(words)", reaches: false) {
            (Text(sigil).font(Font(garamond(style.size * m.type))).foregroundColor(rubric) + Text(" " + words))
                .type(style)
                .foregroundStyle(p.text.opacity(0.84))
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    /// The inscription band: flat green earth between oxblood edges and leaf fillets, ruled by
    /// hand (the web's `rule()`), its letters leaf that catches the light at their heads, run
    /// through to the frame.
    private var inscription: some View {
        // Gilt lozenges either side, 5pt squares on their points.
        Lozenged(
            text: "Pray the hours",
            style: TextStyle(size: tier.band, line: tier.band * 1.3, tracking: tier.band * 0.135, smallCaps: true),
            ink: o.ink,
            letters: LinearGradient(stops: [.init(color: mix(o.ink, .white, 0.7), location: 0.2), .init(color: o.ink, location: 0.58)], startPoint: .top, endPoint: .bottom)
        )
        // SwiftUI line spacing alone gives a single line no leading.
        .frame(minHeight: tier.band * m.type * 1.3)
        .multilineTextAlignment(.center)
        .padding(.top, m.px(tier.band * 0.23))
        .padding(.bottom, m.px(tier.band * 0.17))
        .frame(maxWidth: .infinity)
        .background {
            if let run = crownPlayer.run {
                CrownBlend(run: run, day: Palette.nave.inscriptionGround, night: Palette.apse.inscriptionGround)
                    .overlay { CrownReflection(run: run, band: true) }
            } else {
                p.inscriptionGround
            }
        }
        .overlay {
            Canvas { ctx, size in
                let w = size.width
                let h = size.height
                ctx.fill(ruledLine(0, 0.6, w, 0.6, 1.3, seed: 11), with: .color(p.inscriptionEdge))
                ctx.fill(ruledLine(0, h - 0.6, w, h - 0.6, 1.3, seed: 12), with: .color(p.inscriptionEdge))
                let fillet = o.ink.opacity(0.3)
                ctx.fill(ruledLine(0, 2.2, w, 2.2, 0.9, seed: 13), with: .color(fillet))
                ctx.fill(ruledLine(0, h - 2.2, w, h - 2.2, 0.9, seed: 14), with: .color(fillet))
            }
            .allowsHitTesting(false)
        }
        .accessibilityAddTraits(.isHeader)
        .accessibilityHeading(.h2)
    }
}

/**
 * The feast's name, and its familiar name in italic: beside it where the line has room, else on a
 * line of its own, wrapping only where enlarged type needs it. A reader hears the two together.
 */
private struct FeastName: View {
    let name: String
    let alias: String
    let style: TextStyle
    /// Underlined in the gold line, as a link to the feast's page (the web's `.feast-link`).
    var linked = false
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    private var italic: TextStyle {
        var s = style
        s.italic = true
        return s
    }

    var body: some View {
        if alias.isEmpty {
            Text(name).underline(linked, color: p.goldLine).type(style).multilineTextAlignment(.center)
        } else {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline, spacing: m.px(style.size * 0.25)) {
                    Text(name).underline(linked, color: p.goldLine).type(style)
                    Text(alias).underline(linked, color: p.goldLine).type(italic)
                }
                VStack(spacing: 0) {
                    Text(name).underline(linked, color: p.goldLine).type(style).multilineTextAlignment(.center)
                    Text(alias).underline(linked, color: p.goldLine).type(italic).multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .accessibilityElement(children: .combine)
        }
    }
}

/**
 * The invitation: a thin wash (`tablet.png`, feathered so no edge of it lies on a rule) in a frame
 * ruled by hand twice, the lining and inside it the day's colour (`frontal`) stopping short of
 * the corners; neither veils with the season, and a bare black day has no wash. Its words are the
 * tituli's red ochre, or by night the lining, lifted on a phone (`lifted`). About's foot sets
 * the same tablet (`style` and `pad` are the tier's on home). On a phone's home a quiet italic
 * line under the words says what the hour is (`gloss`, the web's `.pray-now-gloss`).
 */
struct PrayNow: View {
    let label: String
    /// The words' opacity: they (and the gloss) go out and come back as the light moves to another hour.
    var words: Double = 1
    let style: TextStyle
    let pad: CGFloat
    /// The padding under the words, where it differs from `pad` over them (a short phone's home).
    var padBottom: CGFloat? = nil
    /// In a phone's landscape niche, the 44pt tap height includes the padding.
    var compact = false
    /// About has the same tablet with a plain inner rule.
    var color: String? = nil
    var settled = false
    let lifted: Color?
    /// What the hour is ("Evening prayer"), under the words; empty for none.
    var gloss: String = ""
    var glossSize: CGFloat = 13.76
    var glossInk: Color = .secondary
    /// The hour now, already prayed: a small gilt cross at the words' shoulder, as the directory's.
    var prayed: Bool = false
    let action: () -> Void
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        Button(action: action) {
            VStack(spacing: m.px(1.3)) {
                Text(label).type(style.tracked(style.size * 0.012))
                    .foregroundStyle(lifted ?? (p.dark ? p.lining : p.titulus))
                    .crownInk()
                    // Taking no room, so the tablet keeps its height and still opens the hour.
                    .overlay(alignment: .topTrailing) {
                        if prayed {
                            CrownPaint { palette, _ in
                                PaintedMark(.cross, size: m.px(style.size * 0.42), color: palette.gold)
                            }
                            .offset(x: m.px(style.size * 0.6), y: m.px(style.size * 0.18))
                            .accessibilityHidden(true)
                        }
                    }
                if !gloss.isEmpty {
                    // One line: a long "First Vespers of …" is cut short rather than growing the tablet.
                    Text(gloss)
                        .type(TextStyle(size: glossSize, line: glossSize * 1.2, italic: true))
                        .foregroundStyle(glossInk)
                        .lineLimit(1)
                        .truncationMode(.tail)
                        .crownInk()
                }
            }
            .opacity(words)
            .multilineTextAlignment(.center)
            .frame(maxWidth: .infinity, minHeight: compact ? nil : 44)
            .padding(.top, m.px(pad))
            .padding(.bottom, m.px(padBottom ?? pad))
            .padding(.horizontal, m.px(13.8))
            .frame(minHeight: 44)
        }
        .accessibilityValue(prayed ? "prayed" : "")
        .buttonStyle(Tablet(color: color, settled: settled))
    }
}

/**
 * The invitation's tablet, and its answer to the finger as a thing rather than a dimmed word (the
 * web's `.pray-now:active`): its inner rule takes the accent and its wash deepens, at once, and both
 * go back over Tempo's touch; the outer lining stands, and nothing scales.
 */
private struct Tablet: ButtonStyle {
    let color: String?
    let settled: Bool

    private func frontal(_ p: Palette) -> Color {
        guard let color else { return p.lining }
        if color == "black" { return p.lining.opacity(0.8) }
        if color == "white" { return p.dark ? HomeInk.of(p).limeWhite : p.goldLine }
        return dayColor(color, p)
    }

    func makeBody(configuration: Configuration) -> some View {
        let held = configuration.isPressed
        return configuration.label
            .background {
                if let tablet = UIImage(named: "tablet.png") {
                    CrownPaint { p, _ in
                        let wash = color == "black" ? Color.clear : HomeInk.of(p, settled: settled).tabletWash
                        let deeper = p.dark ? Color(rgb: 132, 160, 204, 0.2) : ochre.opacity(0.29)
                        ZStack {
                            Image(uiImage: tablet).renderingMode(.template).resizable().foregroundStyle(wash).opacity(held ? 0 : 1)
                            Image(uiImage: tablet).renderingMode(.template).resizable().foregroundStyle(deeper).opacity(held ? 1 : 0)
                        }
                    }
                    .padding(1)
                    .accessibilityHidden(true)
                }
            }
            .overlay {
                CrownPaint { p, _ in
                    let inner = frontal(p)
                    ZStack {
                        Canvas { ctx, size in invitationRules(ctx, size, lining: p.lining, frontal: inner) }
                        // The inner rule in the accent, over the day's.
                        Canvas { ctx, size in invitationRules(ctx, size, lining: .clear, frontal: p.accent, share: 1) }
                            .opacity(held ? 1 : 0)
                    }
                }
                .allowsHitTesting(false)
            }
            .contentShape(Rectangle())
            .animation(held ? nil : Tempo.touchOut.animation, value: held)
    }
}

/**
 * The hours by period in horizontal bands, ruled as a fine book rules a table (the web's
 * `.home-hour-links`): a firmer rule above and below and finer ones between the periods, by hand,
 * in the lining, and none upright. The periods are the margin's index in the quiet ink, with no
 * cell of their own; gilt points part the hours in a band. The hour that is now lies under a pool
 * of light with no edge, its name rubricated (`now`). On a phone no hour carries a gloss, so the
 * table keeps one shape whichever hour is now: the invitation says what the hour is (`PrayNow`).
 * The present hour is larger on every screen. In the wide niche every hour carries its gloss
 * and from 1000 high the hours stand one to a line there (`HourList`).
 */
private struct HourDirectory: View {
    let current: String
    /// The light moving from one hour to the next, at this frame; nil at rest.
    let light: HourLightNow?
    /// The hours prayed on this day.
    let prayed: Set<String>
    let tier: HomeTier
    let now: Color
    let home: HomeInk
    let settled: Bool
    let open: (String) -> Void
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        let desk = tier.desk
        let label = TextStyle(size: tier.period, line: tier.period * 1.6, tracking: tier.period * tier.periodTracking, smallCaps: true)
        let labelInk = mix(p.accent, p.muted, desk ? 0.7 : 0.45)
        // One width for the four period labels, widened past the web's 83pt only when the
        // reader's font size needs it, so the hours still line up in columns.
        let font = label.uiFont(m)
        let night = homeNightShared
        let widest = ([night.label] + periods.map(\.label)).map { ProseLayout.advance($0, font) + label.tracking * m.type * CGFloat($0.count) }.max() ?? 0
        let labelWidth = max(widest + m.px(8), m.px(tier.periodWidth))
        let layout = tier.hourLayout(labelWidth: labelWidth / m.layout)
        let band = layout.above ? AnyLayout(VStackLayout(spacing: 0)) : AnyLayout(HStackLayout(spacing: 1))
        let cells = layout.single ? AnyLayout(VStackLayout(spacing: 0)) : AnyLayout(HStackLayout(spacing: 0))
        VStack(spacing: 0) {
            ForEach(Array(periods.enumerated()), id: \.offset) { i, row in
                Group {
                    if tier.list && !layout.single {
                        HourList(period: row.period, label: row.label, hours: row.hours, current: current, light: light, prayed: prayed, tier: tier, now: now, home: home, settled: settled, labelStyle: label, labelInk: labelInk, open: open)
                    } else {
                        band {
                            periodHead(row.period, row.label, row.hours, label: label, labelInk: labelInk, width: labelWidth, above: layout.above)
                            cells {
                                ForEach(Array(row.hours.enumerated()), id: \.offset) { j, h in
                                    cell(h, separated: j > 0 && !layout.single, stacked: layout.single)
                                }
                            }
                        }
                    }
                }
                .modifier(HourBand(i: i))
            }
            // The Night last, after the evening: Matins alone and centred in its band, coming soon.
            Group {
                if tier.list && !layout.single {
                    HourList(period: .night, label: night.label, hours: [night.hour], current: current, light: light, prayed: prayed, tier: tier, now: now, home: home, settled: settled, labelStyle: label, labelInk: labelInk, night: night, open: open)
                } else {
                    band {
                        periodHead(.night, night.label, [night.hour], label: label, labelInk: labelInk, width: labelWidth, above: layout.above, night: true, stacked: layout.single)
                        soonCell(night, stacked: layout.single || tier.shortScreen)
                            .frame(minHeight: tier.soonInline || tier.desk ? 0 : m.px(tier.row))
                    }
                }
            }
            .modifier(HourBand(i: periods.count))
        }
        .padding(.bottom, 1)
        .overlay(alignment: .bottom) {
            CrownPaint { palette, _ in
                Canvas { ctx, size in
                    ctx.fill(ruledLine(0, size.height - 0.5, size.width, size.height - 0.5, 1.3, seed: 32), with: .color(palette.lining.opacity(0.78)))
                }
            }
            .frame(height: 2)
            .allowsHitTesting(false)
        }
    }

    /// A band's period in the margin: its sign over its label, the sign dimmed while another
    /// period's hour is now. The Night's (`night`) gives its band only a line's height where its
    /// one hour takes no more: on a short or crowded phone, and in the niche's table, its star stands
    /// beside "Night", not over it (the web's row, 0.25rem over and under on a phone, no padding of
    /// its own in the niche); either way its label's line is 1.2, as the web's.
    private func periodHead(_ period: Period, _ text: String, _ hours: [String], label: TextStyle, labelInk: Color, width: CGFloat, above: Bool, night: Bool = false, stacked: Bool = false) -> some View {
        // The Night's star stands beside its word wherever Matins' band is one line (a short or
        // crowded phone, the niche's table). The word keeps the column's centre as the other
        // periods' do, the star hanging before it (3.2 apart on a phone, so the row shifts by
        // half the star and the gap); the niche's column is narrower, so there the word stands
        // 4.8 right of centre, the star against it (style.css's "Night's label on one line").
        // Not where the hours stand one to a line (Android's `stackHours`).
        let hung = night && !above && !stacked && (tier.nightBeside || (tier.desk && !tier.list))
        let beside = above || hung
        let tight = night && (tier.nightBeside || tier.desk)
        let stack = beside ? AnyLayout(HStackLayout(spacing: m.px(above ? 6.4 : !hung ? 4.8 : tier.desk ? 0 : 3.2))) : AnyLayout(VStackLayout(spacing: m.px(2)))
        return stack {
            CrownPaint { _, gold in
                PeriodIcon(period: period, color: gold.flat, alpha: periodSignAlpha(hours, current))
            }
            .scaleEffect(tier.desk ? 1.12 : 1.1)
            Text(text).type(tight ? label.sized(label.size, line: label.size * 1.2) : label).foregroundStyle(labelInk).lineLimit(1).fixedSize().crownInk()
        }
        .offset(x: hung ? m.px(tier.desk ? -4.7 : -11.1) : 0)
        .padding(.vertical, m.px(hung && tier.desk ? 0 : beside ? 4 : tight ? 0 : 6))
        .padding(.leading, m.px(1.4))
        .frame(width: above ? nil : width)
        .frame(minHeight: above ? m.px(28.8) : nil, maxHeight: above ? nil : .infinity)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(text)
        .accessibilityAddTraits(.isHeader)
        .accessibilityHeading(.h3)
    }

    /**
     * The Night's one hour, alone and centred in its band (the web's `.home-hour-soon`): Matins,
     * not yet prayed in the app, so no button, no pool and no gilt point. Its name stands in the
     * quiet ink, and "coming soon" in small capitals: in the niche's table on the name's line after
     * its gloss ("Matins  The night office · coming soon"), on a phone under the name, and on a
     * phone to 760 high after the name on one line, the band no taller than that line.
     */
    private func soonCell(_ night: HomeNightView, stacked: Bool) -> some View {
        let gloss = tier.desk ? night.gloss : ""
        let name = Text(night.name)
            .type(TextStyle(size: tier.hour, line: tier.hour * 1.2, tracking: 0.15))
            .foregroundStyle(p.muted)
            .lineLimit(1)
            .minimumScaleFactor(0.7)
        let mark = SoonMark(text: night.comingSoon, size: tier.soon, ink: p.muted)
        return Group {
            if tier.soonInline && !stacked {
                HStack(alignment: .firstTextBaseline, spacing: m.px(9.6)) {
                    name
                    mark
                }
                .padding(.vertical, m.px(1.6))
            } else if !gloss.isEmpty && !stacked {
                // The niche's table: one line, centred, on one baseline, with no thumb's height,
                // only 0.35rem over it and 0.3rem under (the band 2.156rem, as `NicheFigures`' fit
                // counts it): the name, 0.75em (of the link's 1.1875rem), the gloss, a point, the mark.
                HStack(alignment: .firstTextBaseline, spacing: m.px(14.25)) {
                    name
                    HStack(alignment: .firstTextBaseline, spacing: m.px(5.1)) {
                        Text(gloss)
                            .type(TextStyle(size: tier.gloss, line: tier.gloss * 1.15, italic: true))
                            .foregroundStyle(p.muted)
                            .lineLimit(1)
                            .fixedSize()
                        Text("·").type(TextStyle(size: tier.gloss, line: tier.gloss * 1.15)).foregroundStyle(p.muted)
                        mark
                    }
                }
                .padding(.top, m.px(5.6))
                .padding(.bottom, m.px(4.8))
            } else {
                // A taller phone: "coming soon" under the name, wrapping centred at a large type size.
                VStack(spacing: 0) {
                    name
                    if !gloss.isEmpty {
                        Text(gloss)
                            .type(TextStyle(size: tier.gloss, line: tier.gloss * 1.15, italic: true))
                            .foregroundStyle(p.muted)
                            .multilineTextAlignment(.center)
                    }
                    SoonMark(text: night.comingSoon, size: tier.soon, wraps: true, ink: p.muted)
                }
                .padding(.vertical, stacked ? m.px(5.6) : 0)
            }
        }
        .crownInk()
        .padding(.horizontal, m.px(2))
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel([night.name, gloss.isEmpty ? nil : gloss, night.comingSoon].compactMap { $0 }.joined(separator: ", "))
    }

    /// One hour of a band: its name, its gloss (in the niche every hour's, on a phone none), the
    /// pool of light on the hour that is now, a gilt point before it.
    private func cell(_ h: String, separated: Bool, stacked: Bool = false) -> some View {
        let desk = tier.desk
        let done = prayed.contains(h)
        let isNow = h == current
        let gloss = desk ? hourNote(slug: h) : ""
        let size = isNow ? tier.hourNow : tier.hour
        let pool = light?.pool(h) ?? (isNow ? 1 : 0)
        // A phone on its side: a gloss wider than its cell takes a second line, so the cells start
        // at their names, which keep one line, the glosses hanging under them, and the point stands
        // on the names' line, clear of a long gloss (the web's short-screen niche). Not where the
        // hours stand one to a line, as Android's.
        let hang = tier.shortScreen && !stacked
        return Button { open(h) } label: {
            VStack(spacing: 0) {
                // Never broken mid-word: at the largest sizes a name steps down to fit its cell.
                Text(hourLabel(h))
                    .type(TextStyle(size: size, line: size * 1.2, tracking: desk ? 0.31 : 0.15))
                    .foregroundStyle(light?.ink(h, now: done ? p.muted : now, plain: done ? p.muted : p.text) ?? (done ? p.muted : isNow ? now : p.text))
                    .lineLimit(1)
                    .minimumScaleFactor(0.7)
                    .opacity(light?.name(h) ?? 1)
                    .crownInk()
                    // An hour prayed today withdraws to the muted ink, a small gilt cross
                    // at its shoulder, as the web's `.is-prayed`; the cross takes no width.
                    .overlay(alignment: .topTrailing) {
                        if done {
                            CrownPaint { palette, _ in PaintedMark(.cross, size: m.px(7), color: palette.gold) }
                                .offset(x: m.px(9), y: m.px(2))
                        }
                    }
                    .offset(y: desk ? 0 : m.px(1.6))
                // What the hour is, for a newcomer, as the web's `.home-hour-link-note`.
                if !gloss.isEmpty {
                    // A gloss can take another line at a large type size or in landscape.
                    Text(gloss)
                        .type(TextStyle(size: tier.gloss, line: tier.gloss * 1.15, italic: true))
                        .foregroundStyle(glossInk(h, isNow))
                        .crownInk()
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .padding(.horizontal, m.px(2))
            .padding(.top, hang ? m.px(7.2) : 0)
            .frame(minWidth: 0, maxWidth: .infinity, minHeight: max(44, m.px(tier.row)), maxHeight: .infinity, alignment: hang ? .top : .center)
            // A gilt point before every hour but the first of its band.
            .overlay(alignment: hang ? .topLeading : .leading) {
                if separated {
                    let nameLine = TextStyle(size: tier.hour, line: tier.hour * 1.2).uiFont(m).lineHeight
                    CrownPaint { _, gold in gold.flat.opacity(0.7) }
                        .frame(width: 3.5, height: 3.5)
                        .rotationEffect(.degrees(45))
                        .offset(x: -1.75, y: hang ? m.px(7.2) + nameLine / 2 - 1.75 : 0)
                        .accessibilityHidden(true)
                }
            }
        }
        // The light rests on the hour that is now: a pool with no edge, at most 9.5rem across
        // (11rem in the niche). A finger lights any hour's pool (`Lit`).
        .buttonStyle(Lit(strength: p.dark ? 1 : 0.7, current: isNow, resting: pool) {
            CrownPaint { palette, _ in
                let gradient = poolGradient(HomeInk.of(palette, settled: settled).nowPool)
                Canvas { ctx, size in
                    let r = min(size.width + (desk ? 12 : 8), desk ? 176 : 152) / 2
                    let ry = (size.height + (desk ? 8 : 4)) / 2
                    var pool = ctx
                    pool.translateBy(x: size.width / 2, y: size.height / 2)
                    pool.scaleBy(x: 1, y: ry / r)
                    pool.fill(
                        Path(ellipseIn: CGRect(x: -r, y: -r, width: 2 * r, height: 2 * r)),
                        with: .radialGradient(gradient, center: .zero, startRadius: 0, endRadius: r)
                    )
                }
            }
            .padding(.horizontal, desk ? -12 : -8)
            .padding(.vertical, desk ? -8 : -4)
        })
        .accessibilityLabel([hourLabel(h), gloss.isEmpty ? nil : gloss, isNow ? "now" : nil, done ? "prayed" : nil].compactMap { $0 }.joined(separator: ", "))
    }

    /// A gloss's ink: the hour that is now's, or in the niche another's, turning with the light.
    private func glossInk(_ h: String, _ isNow: Bool) -> Color {
        light?.ink(h, now: home.nowGloss, plain: p.muted) ?? (isNow ? home.nowGloss : p.muted)
    }

}

/**
 * One period of the niche's list of seven (the web's from 1000px high upright, 1203px on its
 * side): its label in the margin beside its hours, and each hour on a line of its own, its name and
 * its gloss on one baseline parted by a gilt point; the label and the hours, read as one block,
 * stand centred in the niche (`NicheLayout.listMiddle`).
 */
private struct HourList: View {
    let period: Period
    let label: String
    let hours: [String]
    let current: String
    let light: HourLightNow?
    let prayed: Set<String>
    let tier: HomeTier
    let now: Color
    let home: HomeInk
    let settled: Bool
    let labelStyle: TextStyle
    let labelInk: Color
    /// The Night's band: its one hour, Matins, coming soon, in place of `hours`' lines.
    var night: HomeNightView? = nil
    let open: (String) -> Void
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        HourListLayout(middle: m.px(tier.listMiddle)) {
            VStack(spacing: m.px(4)) {
                CrownPaint { _, gold in
                    PeriodIcon(period: period, color: gold.flat, alpha: periodSignAlpha(hours, current))
                }
                .scaleEffect(1.25)
                Text(label).type(labelStyle).foregroundStyle(labelInk).lineLimit(1).fixedSize().crownInk()
            }
            .padding(.trailing, m.px(22.4))
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label)
            .accessibilityAddTraits(.isHeader)
            .accessibilityHeading(.h3)
            VStack(alignment: .leading, spacing: 0) {
                if let night {
                    soonLine(night)
                } else {
                    ForEach(hours, id: \.self) { h in line(h) }
                }
            }
            .padding(.vertical, m.px(4.8))
        }
    }

    /**
     * Matins on its line, not yet prayed in the app: no button and no pool, its name in the quiet
     * ink with its gloss beside it as the others', and "coming soon" under the gloss.
     */
    private func soonLine(_ night: HomeNightView) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 0) {
            Text(night.name)
                .type(TextStyle(size: tier.hour, line: tier.hour * 1.2, tracking: 0.31))
                .foregroundStyle(p.muted)
                .lineLimit(1)
                .fixedSize()
                .crownInk()
                .frame(width: m.px(tier.listNameWidth), alignment: .leading)
            // The gilt point stands at the gloss's middle, as on the hours' lines.
            CrownPaint { _, gold in
                Canvas { ctx, s in ctx.fill(lozenge(CGPoint(x: s.width / 2, y: s.height / 2), 1.75), with: .color(gold.flat.opacity(0.7))) }
            }
            .frame(width: 5, height: 5)
            .alignmentGuide(.firstTextBaseline) { d in d[VerticalAlignment.center] + m.px(tier.gloss * 0.3) }
            .padding(.trailing, m.px(13.6))
            .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: m.px(1.6)) {
                Text(night.gloss)
                    .type(TextStyle(size: tier.gloss, line: tier.gloss * 1.15, italic: true))
                    .foregroundStyle(p.muted)
                    .lineLimit(1)
                    .fixedSize()
                SoonMark(text: night.comingSoon, size: tier.soon, ink: p.muted)
            }
            .crownInk()
            Spacer(minLength: 0)
        }
        .frame(minHeight: m.px(tier.row))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel([night.name, night.gloss, night.comingSoon].joined(separator: ", "))
    }

    private func line(_ h: String) -> some View {
        let done = prayed.contains(h)
        let isNow = h == current
        let gloss = hourNote(slug: h)
        let size = isNow ? tier.hourNow : tier.hour
        let pool = light?.pool(h) ?? (isNow ? 1 : 0)
        return Button { open(h) } label: {
            HStack(alignment: .firstTextBaseline, spacing: 0) {
                Text(hourLabel(h))
                    .type(TextStyle(size: size, line: size * 1.2, tracking: 0.31))
                    .foregroundStyle(light?.ink(h, now: done ? p.muted : now, plain: done ? p.muted : p.text) ?? (done ? p.muted : isNow ? now : p.text))
                    .lineLimit(1)
                    .fixedSize()
                    .opacity(light?.name(h) ?? 1)
                    .crownInk()
                    .overlay(alignment: .topTrailing) {
                        if done {
                            CrownPaint { palette, _ in PaintedMark(.cross, size: m.px(7), color: palette.gold) }
                                .offset(x: m.px(9), y: m.px(2))
                        }
                    }
                    .frame(width: m.px(tier.listNameWidth), alignment: .leading)
                CrownPaint { _, gold in
                    Canvas { ctx, s in ctx.fill(lozenge(CGPoint(x: s.width / 2, y: s.height / 2), 1.75), with: .color(gold.flat.opacity(0.7))) }
                }
                .frame(width: 5, height: 5)
                .alignmentGuide(.firstTextBaseline) { d in d[VerticalAlignment.center] + m.px(tier.gloss * 0.3) }
                .padding(.trailing, m.px(13.6))
                .accessibilityHidden(true)
                Text(gloss)
                    .type(TextStyle(size: tier.gloss, line: tier.gloss * 1.15, italic: true))
                    .foregroundStyle(light?.ink(h, now: home.nowGloss, plain: p.muted) ?? (isNow ? home.nowGloss : p.muted))
                    .lineLimit(1)
                    .fixedSize()
                    .crownInk()
                Spacer(minLength: 0)
            }
            .frame(minHeight: max(44, m.px(tier.row)))
            .contentShape(Rectangle())
        }
        // The pool of light under the hour that is now, from a little before its name; a finger
        // lights any hour's (`Lit`).
        .buttonStyle(Lit(strength: p.dark ? 1 : 0.7, current: isNow, resting: pool) {
            CrownPaint { palette, _ in
                let gradient = poolGradient(HomeInk.of(palette, settled: settled).nowPool)
                Canvas { ctx, size in
                    let r = m.px(136)
                    let ry = size.height / 2
                    var pool = ctx
                    pool.translateBy(x: r - m.px(19.2), y: size.height / 2)
                    pool.scaleBy(x: 1, y: ry / r)
                    pool.fill(
                        Path(ellipseIn: CGRect(x: -r, y: -r, width: 2 * r, height: 2 * r)),
                        with: .radialGradient(gradient, center: .zero, startRadius: 0, endRadius: r)
                    )
                }
            }
            .frame(width: m.px(272))
            .padding(.vertical, -3)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        })
        .accessibilityLabel([hourLabel(h), gloss, isNow ? "now" : nil, done ? "prayed" : nil].compactMap { $0 }.joined(separator: ", "))
    }
}

/**
 * The list of seven's columns (the web's `minmax(0, 1fr) 6.75rem minmax(0, 1fr)`): the period's
 * label right-aligned in the first, centred on the hours' height, and its hours across the other
 * two. The hours take the height they need, so their rows grow with Dynamic Type.
 */
private struct HourListLayout: Layout {
    let middle: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? 600
        let side = max(0, (width - middle) / 2)
        let hours = subviews[1].sizeThatFits(ProposedViewSize(width: width - side, height: nil))
        let label = subviews[0].sizeThatFits(ProposedViewSize(width: side, height: nil))
        return CGSize(width: width, height: max(hours.height, label.height))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let side = max(0, (bounds.width - middle) / 2)
        let label = subviews[0].sizeThatFits(ProposedViewSize(width: side, height: nil))
        subviews[0].place(at: CGPoint(x: bounds.minX + side, y: bounds.midY), anchor: .trailing, proposal: ProposedViewSize(width: side, height: label.height))
        subviews[1].place(at: CGPoint(x: bounds.minX + side, y: bounds.minY), proposal: ProposedViewSize(width: bounds.width - side, height: nil))
    }
}

/// The frame's upper rule over the first period and finer rules between the others.
private struct HourBand: ViewModifier {
    let i: Int

    func body(content: Content) -> some View {
        content
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, 1)
            .overlay(alignment: .top) {
                CrownPaint { palette, _ in
                    Canvas { ctx, size in
                        let rule = i == 0
                            ? ruledLine(0, 0.5, size.width, 0.5, 1.3, seed: 31)
                            : ruledLine(0, 0.5, size.width, 0.5, 0.9, seed: UInt32(41 + i - 1))
                        ctx.fill(rule, with: .color(palette.lining.opacity(i == 0 ? 0.78 : 0.36)))
                    }
                }
                .frame(height: 2)
                .allowsHitTesting(false)
            }
    }
}

/// "Coming soon" in letter-spaced small capitals, in the muted ink at home.
struct SoonMark: View {
    let text: String
    let size: CGFloat
    /// Its spacing and leading, in ems.
    var tracking: CGFloat = 0.105
    var leading: CGFloat = 1.2
    /// Free to take a second line, centred, where a large type size needs it (home's taller
    /// phone, where it stands alone under the name); otherwise one line at its own width.
    var wraps = false
    var ink: Color? = nil
    @Environment(\.palette) private var p

    var body: some View {
        let mark = Text(text)
            .type(TextStyle(size: size, line: size * leading, tracking: size * tracking, smallCaps: true))
            .foregroundStyle(ink ?? mix(p.accent, p.muted, 0.5))
        if wraps {
            mark
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
        } else {
            mark
                .lineLimit(1)
                .fixedSize()
        }
    }
}

/// A period's sign in home's table: lit while one of its hours is now, the others standing back,
/// and all alike when no hour is (the web's `.home-hour-group:has(.is-current)`). The Night's
/// Matins is never now, so its star only ever stands back or stands with the rest.
func periodSignAlpha(_ hours: [String], _ current: String) -> Double {
    if current.isEmpty { return 0.9 }
    return hours.contains(current) ? 1 : 0.64
}

/// What home's light rests on: the hour that is now (none in the small hours, when Compline is the
/// day before's), and the invitation's words and gloss (the hour it opens), and whether that gloss
/// is the eve's "First Vespers of …" (`eve`).
struct HourLit: Equatable {
    let hour: String
    let note: String
    let label: String
    let eve: Bool

    init(_ view: HomeView) {
        hour = view.currentHour
        note = view.prayNowGloss
        label = view.prayNowLabel
        eve = view.prayNowEve
    }
}

/// The light moving with the hours (the web's `HOUR_LIGHT`, `render_blocks::hour_light`): begun at
/// `start` when the hour that is now turned from `from` to `to` while home was in front.
struct HourLightPass: Equatable {
    let from: HourLit
    let to: HourLit
    let start: Date
}

/**
 * One frame of a pass. The pool under the old hour dies as the new one's gathers, the names' ink
 * turns, and a name whose seat changes, along with the invitation's words (and a phone's gloss
 * under them), go out where they stood and come back where they belong (`lit` changes while they
 * are out), never sliding.
 */
struct HourLightNow {
    let pass: HourLightPass
    let frame: LightFrame

    /// What the page is laid out for: the old hour's until the words are out, then the new's.
    var lit: HourLit { frame.seated ? pass.to : pass.from }
    private var moves: Bool { pass.from.hour != pass.to.hour }
    private func touched(_ h: String) -> Bool { moves && (h == pass.from.hour || h == pass.to.hour) }

    /// The invitation's words, and on a phone the gloss under them.
    var words: Double { pass.from.label == pass.to.label && pass.from.note == pass.to.note ? 1 : Double(frame.words) }
    /// The pool under `h`, or nil where the pass leaves it as it is.
    func pool(_ h: String) -> Double? {
        guard touched(h) else { return nil }
        return Double(h == pass.from.hour ? frame.leavingPool : frame.comingPool)
    }
    /// A name's opacity: out and back as its seat changes.
    func name(_ h: String) -> Double { touched(h) ? Double(frame.words) : 1 }
    /// The ink of `h`'s name or gloss, between its ink as the hour that is now and its plain ink.
    func ink(_ h: String, now: Color, plain: Color) -> Color? {
        guard touched(h) else { return nil }
        let share = CGFloat(h == pass.from.hour ? 1 - frame.ink : frame.ink)
        return mix(now, plain, share)
    }
}
