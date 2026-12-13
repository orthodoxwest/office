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
        .shadow(color: Color(hex: 0x1B0B13).opacity((ink?.shadow ?? 0) * 0.65), radius: 0.78)
        .shadow(color: Color(hex: 0x140C19).opacity(ink?.shadow ?? 0), radius: 0.34, x: 0, y: 0.78)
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
    private let cloudCache = CrownCloudCache()
    private var lastTap = -Double.infinity
    private var link: CADisplayLink?
    private var watcher: CrownTouches?

    private override init() {
        super.init()
        let center = NotificationCenter.default
        for event in [UIApplication.didEnterBackgroundNotification,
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
        // This explicit tap requests the play even with Reduce Motion on.
        // Automatic lighting and the theme menu retain their own motion rules.
        let still = plain || UIAccessibility.isDarkerSystemColorsEnabled
            || UIAccessibility.isVoiceOverRunning || head.black || model.overlay != .none
        guard !still, let window,
              let run = CrownRun(model: model, choice: choice, head: head, frames: frames, screen: window.bounds.size,
                                 deviceDark: deviceDark, dusk: dusk)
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
        let seed = run.sample.light.seed
        Task { @MainActor [weak run, cloudCache] in
            if let image = await cloudCache.image(for: seed) { run?.showClouds(image) }
        }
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

    init(run: CrownRun) {
        self.run = run
        let head = run.head
        let size = head.crownSize
        day = crownMark(dark: false, season: head.season, first: head.first, black: false, size: size)
        night = crownMark(dark: true, season: head.season, first: head.first, black: false, size: size)
    }

    var body: some View {
        let sample = run.sample
        let light = sample.light
        let size = run.head.crownSize
        let centre = CGPoint(x: size * (light.origin > 0.5 ? 0.89 : 0.11), y: size * (1.21 - 1.31 * sample.rise))
        let gold = Color(hex: 0xFFDC88)
        let brush = GraphicsContext.Shading.radialGradient(
            Gradient(colors: [Color(hex: 0xFFFBE1), gold, Color(hex: 0xD0913E), Color(hex: 0xAD622C)]),
            center: centre, startRadius: 0, endRadius: size * 0.94
        )
        ZStack {
            CrownBlend(run: run, day: day, night: night)
            Crown(size: size, ink: gold, shading: brush).opacity(Double(light.glint))
        }
        .scaleEffect(CGFloat(light.press))
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

private extension CrownRgb {
    var color: Color { Color(rgb: Double(r), Double(g), Double(b), 1) }
}

private extension GraphicsContext {
    /// A radial wash expressed in fractions of its own painting surface.
    func pool(_ size: CGSize, x: CGFloat, y: CGFloat, rx: CGFloat, ry: CGFloat, color: Color, alpha: Double = 1, middle: Gradient.Stop? = nil) {
        let radius = size.width * rx
        guard radius > 0, size.height > 0, alpha > 0 else { return }
        var layer = self
        layer.opacity *= alpha
        layer.translateBy(x: size.width * x, y: size.height * y)
        layer.scaleBy(x: 1, y: size.height * ry / radius)
        let area = CGRect(x: -radius, y: -radius, width: 2 * radius, height: 2 * radius)
        var stops = [Gradient.Stop(color: color, location: 0)]
        if let middle { stops.append(middle) }
        stops.append(.init(color: color.opacity(0), location: 1))
        layer.fill(Path(ellipseIn: area), with: .radialGradient(Gradient(stops: stops), center: .zero, startRadius: 0, endRadius: radius))
    }
}

/// Reflected light on the inscription and the whole room, independent of scroll position.
struct CrownReflection: View {
    let run: CrownRun
    var band = false

    var body: some View {
        let sample = run.sample
        Canvas { ctx, size in
            if band {
                ctx.pool(size, x: sample.x, y: -0.2, rx: 0.42, ry: 2, color: Color(hex: 0xFFCE75))
            } else {
                let right = sample.light.origin > 0.5
                let shade = Gradient(stops: [
                    .init(color: .clear, location: 0.26),
                    .init(color: Color(hex: 0xFFE2A6).opacity(0.54), location: 0.43),
                    .init(color: .clear, location: 0.57),
                    .init(color: Color(hex: 0x1E264E).opacity(0.42), location: 0.74),
                    .init(color: .clear, location: 0.94)
                ])
                // Project the screen corners onto the web's fixed 122° / 238° axis.
                let dx: CGFloat = right ? -0.8480481 : 0.8480481
                let dy: CGFloat = 0.5299193
                let half = (abs(dx) * size.width + dy * size.height) / 2
                let a = CGPoint(x: size.width / 2 - dx * half, y: size.height / 2 - dy * half)
                let b = CGPoint(x: size.width / 2 + dx * half, y: size.height / 2 + dy * half)
                ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .linearGradient(shade, startPoint: a, endPoint: b))
                ctx.pool(size, x: 0.5 + (sample.x - 0.5) * 1.8, y: 0.55 + 0.42 * sample.rise,
                         rx: 0.58, ry: 0.47, color: Color(hex: 0xFFD994),
                         middle: .init(color: Color(hex: 0xF79E49).opacity(0.63), location: 0.45))
            }
        }
        .opacity(band ? Double(sample.light.gild) * (0.2 / 0.94) : Double(sample.light.reflection))
        .blendMode(band ? .screen : .softLight)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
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
        let image = run.clouds
        let cloudOpacity = run.cloudOpacity
        return Canvas { ctx, size in
            let light = sample.light
            ctx.clip(to: scene.clip)
            var sky = ctx
            sky.opacity = Double(light.opacity)
            sky.fill(scene.clip, with: .linearGradient(
                Gradient(colors: light.sky.map(\.color)), startPoint: .zero, endPoint: CGPoint(x: 0, y: size.height)
            ))
            let x = sample.x
            let dusk = sample.dusk
            let hot = Color(hex: dusk ? 0xFFDB84 : 0xFFE7AC)
            let warm = Color(hex: dusk ? 0xFA7741 : 0xFFAC79)
            let cold = Color(hex: dusk ? 0x2C2552 : 0x213871)
            let pearl = Color(hex: dusk ? 0xFFF9BF : 0xFFFDE4)
            let spread = CGFloat(light.halo)
            sky.pool(size, x: 1 - x, y: 0.23, rx: 0.87, ry: 1.15, color: cold, alpha: Double(light.glow) * 0.26)
            if let image, cloudOpacity > 0 {
                var clouds = ctx
                clouds.opacity = cloudOpacity
                let shift: CGFloat = (dusk ? -4 : 4) * (sample.rise - 0.5)
                clouds.draw(image, in: CGRect(x: shift - size.width * 0.01, y: 0, width: size.width * 1.02, height: size.height))
            }
            // Composite the nested washes before applying their common opacity.
            var glow = ctx
            glow.opacity = Double(light.glow) * (dusk ? 0.74 : 0.63)
            glow.drawLayer { layer in
                layer.pool(size, x: x, y: 1.06, rx: 0.76 * spread, ry: 0.6, color: warm)
                layer.pool(size, x: x, y: 1.17 - 0.33 * sample.rise, rx: 0.34 * spread, ry: 0.21, color: hot)
            }
            var sill = ctx
            sill.opacity = Double(light.horizon)
            sill.drawLayer { layer in
                layer.pool(size, x: x, y: 1.04, rx: 0.51, ry: 0.11, color: hot)
                layer.pool(size, x: x, y: 1.02, rx: 0.12 + 0.11 * sample.rise, ry: 0.065, color: pearl)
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
        let sample = run.sample
        let light = sample.light
        Canvas { ctx, size in
            if light.gild > 0 {
                var gild = ctx
                gild.opacity = Double(light.gild)
                let gold = scene.ornament
                func stroke(_ width: CGFloat, _ color: Color) {
                    gild.stroke(scene.line, with: .color(color), style: StrokeStyle(lineWidth: width, lineJoin: .miter, miterLimit: 2))
                }
                stroke(6, gold.flat.opacity(0.07))
                stroke(3, gold.hi.opacity(0.17))
                let centre = CGPoint(x: sample.x * size.width, y: (1.05 - 0.92 * sample.rise) * size.height)
                let highlight = Gradient(stops: [
                    .init(color: Color(hex: 0xFFFFDF), location: 0.05),
                    .init(color: Color(hex: 0xFFE696), location: 0.43),
                    .init(color: Color(hex: 0xE8A557), location: 0.76),
                    .init(color: Color(hex: 0xD48A41).opacity(0.28), location: 1)
                ])
                // Keep the stroke fixed while the highlight follows the aspect ratio of the arch.
                guard size.width > 0, size.height > 0 else { return }
                let stroke = StrokeStyle(lineWidth: 1, lineJoin: .miter, miterLimit: 2)
                gild.clip(to: scene.line.strokedPath(stroke))
                let radius = size.width * 0.67
                let scale = size.height * 0.45 / radius
                gild.scaleBy(x: 1, y: scale)
                let area = CGRect(x: 0, y: 0, width: size.width, height: size.height / scale)
                let focus = CGPoint(x: centre.x, y: centre.y / scale)
                gild.fill(Path(area), with: .radialGradient(highlight, center: focus, startRadius: 0, endRadius: radius))
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
