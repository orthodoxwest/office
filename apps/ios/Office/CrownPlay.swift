import SwiftUI
import UIKit
import UIKit.UIGestureRecognizerSubclass

/// Where the play's parts stand on the screen, read as home lays them out.
final class CrownFrames {
    var value: [String: CGRect] = [:]
    /// The day's text in card coordinates, for the stars as the sky changes.
    var words: [CGRect] = []
}

/// Frames of home's parts by name, in the window's space: "card" (the frontispiece), "head" (the
/// day's part, under the arch), "crown" and "tap".
struct CrownFrameKey: PreferenceKey {
    static let defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue()) { $1 }
    }
}

extension View {
    /// Enters this view's frame among the crown's parts under `key`.
    func crownFrame(_ key: String) -> some View {
        background(GeometryReader { g in
            Color.clear.preference(key: CrownFrameKey.self, value: [key: g.frame(in: .global)])
        })
    }

    func crownInk(inArch: Bool = false) -> some View {
        modifier(CrownInk(inArch: inArch))
    }
}

private struct CrownInk: ViewModifier {
    let inArch: Bool
    @ObservedObject private var player = CrownPlayer.shared
    @Environment(\.palette) private var p

    func body(content: Content) -> some View {
        let ink = player.run?.sample.ink(inArch: inArch, night: p.dark)
        return content.overlay {
            if let ink {
                ink.color.opacity(ink.strength)
                    .blendMode(.sourceAtop)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
        }
        .compositingGroup()
        .shadow(color: .black.opacity(ink?.shadow ?? 0), radius: 0.3, x: 0, y: 1)
    }
}

/// A button that shows nothing of being one: the crown is never announced.
struct Unmarked: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.contentShape(Rectangle())
    }
}

/// What the crown is on a day: what its looks are made from, whichever way it turns.
struct CrownHead {
    let date: CivilDate
    let arch: Arch
    let first: Bool
    let black: Bool
    let season: String
    let crownSize: CGFloat
    let crownTop: CGFloat
    /// The day's words, in the card's own space, which the sky's stars keep clear of.
    let reserve: [CGRect]
}

/**
 * The look of home's consecration cross on a page dark or light: leaf on the night sky, gilt on a
 * first-class feast by day, painted otherwise; thin on a bare black night.
 */
func crownMark(dark: Bool, season: String, first: Bool, black: Bool, size: CGFloat) -> Crown {
    let p = (dark ? Palette.apse : Palette.nave).seasoned(season)
    let o = Ornament.of(p, season: season)
    if dark && black {
        let muted = HomeInk.of(p).skyMuted.opacity(0.7)
        return Crown(size: size, ink: muted, shading: .color(muted))
    }
    if dark {
        let leaf = Leaf(o)
        return Crown(size: size, ink: leaf.mid, shading: .linearGradient(Gradient(stops: [.init(color: leaf.hi, location: 0), .init(color: leaf.mid, location: 0.55), .init(color: leaf.lo, location: 1)]), startPoint: .zero, endPoint: CGPoint(x: size, y: size)), alpha: 0.35 + 0.65 * leafCatch(season))
    }
    if first {
        return Crown(size: size, ink: o.flat, shading: .linearGradient(Gradient(stops: [.init(color: o.hi, location: 0.08), .init(color: mix(o.hi, .white, 0.55), location: 0.3), .init(color: o.flat, location: 0.52), .init(color: o.lo, location: 0.92)]), startPoint: .zero, endPoint: CGPoint(x: size, y: size)))
    }
    return Crown(size: size, ink: p.lining)
}

/**
 * The tap's memory: the choice the last tap turned away from, kept only while the saved choice is
 * still the one that tap wrote, and never saved (presentation::crown's `restore`).
 */
struct CrownMemory {
    private(set) var turned: (from: ThemeChoice, wrote: ThemeChoice)?

    /// The choice a tap on the crown saves, `stored` being the saved one.
    mutating func next(stored: ThemeChoice, deviceDark: Bool) -> ThemeChoice {
        let restore = turned.flatMap { $0.wrote == stored ? $0.from : nil }
        let after = afterCrownTap(choice: stored.rawValue, deviceDark: deviceDark, restore: restore?.rawValue)
        let choice = ThemeChoice(rawValue: after.choice) ?? .system
        turned = after.restore.flatMap(ThemeChoice.init(rawValue:)).map { (from: $0, wrote: choice) }
        return choice
    }
}

/// Home stays live throughout. The display link is the sole clock. Only the paint views
/// observe its samples, so changes in the sky never lay out the page or take it off screen.
final class CrownPlayer: NSObject, ObservableObject {
    static let shared = CrownPlayer()

    @Published private(set) var run: CrownRun?

    private var memory = CrownMemory()
    private var lastTap = -Double.infinity
    private var link: CADisplayLink?
    private var watcher: CrownTouches?

    private override init() {
        super.init()
        let center = NotificationCenter.default
        for event in [UIApplication.didEnterBackgroundNotification, UIAccessibility.reduceMotionStatusDidChangeNotification,
                      UIAccessibility.darkerSystemColorsStatusDidChangeNotification, UIAccessibility.voiceOverStatusDidChangeNotification] {
            center.addObserver(forName: event, object: nil, queue: .main) { [weak self] _ in self?.cut() }
        }
    }

    static func now() -> Double { CACurrentMediaTime() * 1000 }

    func tap(model: AppModel, head: CrownHead, frames: CrownFrames, plain: Bool = false) {
        let now = CrownPlayer.now()
        defer { lastTap = now }
        if let run {
            // Ignore a double tap. A deliberate second tap queues the way back, and a third
            // cancels it, without breaking the light that is already moving.
            if !run.rushing && now - lastTap > 450 { run.again.toggle() }
            return
        }
        turn(model: model, head: head, frames: frames, plain: plain)
    }

    private func turn(model: AppModel, head: CrownHead, frames: CrownFrames, plain: Bool = false) {
        let window = CrownPlayer.keyWindow()
        let deviceDark = CrownPlayer.deviceDark(window)
        let choice = memory.next(stored: model.theme, deviceDark: deviceDark)
        let dusk = choice.dark(deviceDark ? .dark : .light)
        let still = plain || UIAccessibility.isReduceMotionEnabled || UIAccessibility.isDarkerSystemColorsEnabled
            || UIAccessibility.isVoiceOverRunning || head.black || model.overlay != .none
        guard !still, let window,
              let run = CrownRun(model: model, choice: choice, head: head, frames: frames, screen: window.bounds.size,
                                 deviceDark: deviceDark, dusk: dusk, now: CrownPlayer.now())
        else {
            withAnimation(restyling) { model.turnTheme(choice) }
            if UIAccessibility.isVoiceOverRunning {
                UIAccessibility.post(notification: .announcement, argument: dusk ? "Switched to Apse, dark theme" : "Switched to Nave, light theme")
            }
            return
        }
        // Save at the tap. The system bars and text colours will follow the ambient light.
        model.saveTheme(choice)
        self.run = run
        let touches = CrownTouches { [weak self] point in self?.touched(point) }
        window.addGestureRecognizer(touches)
        watcher = touches
        let link = CADisplayLink(target: self, selector: #selector(tick(_:)))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    @objc private func tick(_ link: CADisplayLink) {
        guard let run else { return }
        guard let window = watcher?.view as? UIWindow, window.bounds.size == run.screen else {
            cut()
            return
        }
        if CrownPlayer.deviceDark(window) != run.deviceDark { run.rush(at: CrownPlayer.now()) }
        run.advance(to: link.targetTimestamp * 1000)
        // Change the underlying text palette while contrast is controlled by the light.
        let ink = run.sample.light.ink
        if !run.applied && (run.dusk ? ink <= 0.5 : ink >= 0.5) {
            run.applied = true
            run.model.showTheme(run.choice)
        }
        if !run.ticked, run.sample.ms >= run.duration - 800 {
            run.ticked = true
            if !run.rushing && !run.again { cameToRest() }
        }
        if run.sample.ms >= run.duration {
            cut()
            if run.again { turn(model: run.model, head: run.head, frames: run.frames) }
        }
    }

    /// Navigation, a new theme or leaving home discards the light immediately.
    func cut(owner: CrownFrames? = nil) {
        guard let run, owner == nil || owner === run.frames else { return }
        self.run = nil
        link?.invalidate()
        link = nil
        if let watcher { watcher.view?.removeGestureRecognizer(watcher) }
        watcher = nil
        if !run.applied { run.model.showTheme(run.choice) }
    }

    func moved(_ frames: CrownFrames) {
        guard let run, run.frames === frames, let card = frames.value["card"] else { return }
        let was = run.card
        if abs(card.minX - was.minX) > 0.5 || abs(card.minY - was.minY) > 0.5 || abs(card.width - was.width) > 0.5 {
            cut()
        }
    }

    private func touched(_ point: CGPoint) {
        guard let run, run.frames.value["tap"]?.insetBy(dx: -3, dy: -3).contains(point) != true else { return }
        run.rush(at: CrownPlayer.now())
    }

    static func keyWindow() -> UIWindow? {
        let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
        return windows.first(where: \.isKeyWindow) ?? windows.first
    }

    /// Whether the device itself is dark, whatever the app's theme makes its window.
    static func deviceDark(_ window: UIWindow?) -> Bool {
        let traits = window?.windowScene?.screen.traitCollection ?? UIScreen.main.traitCollection
        return traits.userInterfaceStyle == .dark
    }
}

/// Watches the window's touches without taking them: a touch anywhere but the crown runs the
/// play out, and goes on to what it touched.
private final class CrownTouches: UIGestureRecognizer, UIGestureRecognizerDelegate {
    private let began: (CGPoint) -> Void

    init(_ began: @escaping (CGPoint) -> Void) {
        self.began = began
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
        delaysTouchesBegan = false
        delaysTouchesEnded = false
        delegate = self
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        if let touch = touches.first { began(touch.location(in: view)) }
        state = .failed
    }

    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }
}

/// The two permanent materials of an element. Only their weights change. Adding their
/// premultiplied colours keeps a solid surface opaque and the edge of an arch clean.
struct CrownBlend<Day: View, Night: View>: View {
    let run: CrownRun
    let day: Day
    let night: Night

    var body: some View {
        let daylight = Double(run.sample.light.daylight)
        ZStack {
            day.opacity(daylight)
            night.opacity(1 - daylight).blendMode(.plusLighter)
        }
        .compositingGroup()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// Fixed rules, washes and gilding take the same light as the wall. The two paintings
/// stay in place while CrownBlend changes their weights independently of the lettering.
struct CrownPaint<Paint: View>: View {
    private let draw: (Palette, Ornament) -> Paint
    @ObservedObject private var player = CrownPlayer.shared
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o

    init(@ViewBuilder _ draw: @escaping (Palette, Ornament) -> Paint) {
        self.draw = draw
    }

    var body: some View {
        if let run = player.run {
            CrownBlend(run: run, day: draw(.nave, .of(.nave, season: run.head.season)),
                       night: draw(.apse, run.scene.ornament))
        } else {
            draw(p, o)
        }
    }
}

/// Keep the painted cross in the same layout slot and let its leaf catch the first or last star.
struct CrownCross: View {
    let run: CrownRun
    private let day: Crown
    private let night: Crown
    private let highlight: Crown
    private let gold: Color

    init(run: CrownRun) {
        self.run = run
        let head = run.head
        let size = head.crownSize
        day = crownMark(dark: false, season: head.season, first: head.first, black: false, size: size)
        night = crownMark(dark: true, season: head.season, first: head.first, black: false, size: size)
        let ink = mix(run.scene.ornament.hi, .white, 0.72)
        gold = ink
        highlight = Crown(size: size, ink: ink, shading: .color(ink))
    }

    var body: some View {
        let light = run.sample.light
        ZStack {
            CrownBlend(run: run, day: day, night: night)
            highlight
                .shadow(color: gold, radius: 4)
                .opacity(Double(light.glint))
        }
        .scaleEffect(CGFloat(light.press))
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

private extension CrownRgb {
    var color: Color { Color(rgb: Double(r), Double(g), Double(b), 1) }
}

/// Draw the sky directly behind the day's live words. Its upper edge follows the existing
/// lining and its bottom ends at the inscription. The glow starts just below that horizon.
struct CrownSky<Night: View>: View {
    let run: CrownRun
    let night: Night

    var body: some View {
        ZStack {
            night.opacity(1 - Double(run.sample.light.daylight))
            twilight
        }
    }

    private var twilight: some View {
        let sample = run.sample
        let scene = run.scene
        return Canvas { ctx, size in
            let light = sample.light
            ctx.clip(to: scene.clip)
            var sky = ctx
            sky.opacity = Double(light.opacity)
            sky.fill(scene.clip, with: .linearGradient(
                Gradient(colors: light.sky.map(\.color)), startPoint: .zero, endPoint: CGPoint(x: 0, y: size.height)
            ))
            if light.glow > 0 {
                let rx = 0.72 * size.width
                let ry = 0.4 * size.height
                var horizon = ctx
                horizon.translateBy(x: size.width / 2, y: 1.04 * size.height)
                horizon.scaleBy(x: 1, y: ry / rx)
                horizon.opacity = Double(light.glow)
                let sun = light.sun.color
                horizon.fill(Path(ellipseIn: CGRect(x: -rx, y: -rx, width: 2 * rx, height: 2 * rx)),
                             with: .radialGradient(Gradient(colors: [sun, sun.opacity(0)]), center: .zero, startRadius: 0, endRadius: rx))
            }
            for star in scene.stars {
                let opacity = sample.visibility(of: star) * star.mark.leaf * scene.lit
                if opacity <= 0 { continue }
                var point = ctx
                point.opacity = opacity
                point.fill(star.mark.path, with: scene.leaf)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// The gold follows the inner hairline, over both linings and the stars.
struct CrownGilding: View {
    let run: CrownRun

    var body: some View {
        let scene = run.scene
        let light = run.sample.light
        Canvas { ctx, _ in
            if light.gild > 0 {
                var gild = ctx
                gild.opacity = Double(light.gild)
                let gold = scene.ornament
                func stroke(_ width: CGFloat, _ color: Color) {
                    gild.stroke(scene.line, with: .color(color), style: StrokeStyle(lineWidth: width, lineJoin: .miter, miterLimit: 2))
                }
                stroke(6, gold.flat.opacity(0.07))
                stroke(3, gold.hi.opacity(0.17))
                stroke(1, gold.hi.opacity(0.86))
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
