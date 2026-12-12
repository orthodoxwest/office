import Observation
import SwiftUI

/// The civil date selected on home determines the season of the light. The shared core samples
/// it once per display frame. All the views of the page read that same sample.
struct CrownSample {
    let ms: Double
    let light: TwilightFrame

    init(dusk: Bool, date: CivilDate, ms: Double) {
        self.ms = ms
        light = twilightFrame(toDark: dusk, month: date.month, day: date.day, ms: Float(ms))
    }

    /// Sample a vertical strip of the sky at a fraction of the head's height.
    private func at<T>(_ strip: [T], _ y: Double, _ value: (T) -> Double) -> Double {
        let f = min(1, max(0, y)) * Double(strip.count - 1)
        let i = min(Int(f), strip.count - 2)
        let a = value(strip[i])
        return a + (f - Double(i)) * (value(strip[i + 1]) - a)
    }

    func visibility(of star: CrownStar) -> Double {
        if star.single { return Double(light.star) }
        let local = at(light.stars, star.y) { Double($0) }
        let alpha = pow(local, 1.35 - 0.7 * star.brightness)
        guard star.brightness >= 0.5 else { return alpha }
        let wave = 0.5 + 0.5 * sin(ms * 0.002 + star.phase)
        return alpha * (1 - Double(light.shimmer) * wave)
    }

    /// Within the arch the top can already be dark while the horizon is still bright.
    /// Turn the ink through a short range of local brightness, keeping the tint fully
    /// opaque as the underlying palette changes.
    func ink(at height: Double?, night: Bool) -> (color: Color, strength: Double) {
        let day = Double(light.daylight)
        let darkInk: Double
        if let height {
            let luma = at(light.sky, height) { rgb in
                0.2126 * Double(rgb.r) + 0.7152 * Double(rgb.g) + 0.0722 * Double(rgb.b)
            }
            let ground = 40 + 200 * day
            let brightness = ground + (luma - ground) * Double(light.opacity)
            darkInk = min(1, max(0, (brightness - 114) / 12))
        } else {
            darkInk = Double(light.ink)
        }
        let middle = 1 - abs(2 * day - 1)
        let sameInk = night ? darkInk == 0 : darkInk == 1
        let strength = sameInk ? min(1, max(height == nil ? 0 : Double(light.opacity), middle * 1.6)) : 1
        // From #fff9ea to #1a1120 in sRGB, without resolving dynamic colours for each line.
        let tint = Color(rgb: 255 - 229 * darkInk, 249 - 232 * darkInk, 234 - 202 * darkInk, 1)
        return (tint, strength)
    }
}

/// Each star keeps its own painted path. Its magnitude and height control when it comes into
/// view, with the brightest alone as the evening or morning star.
struct CrownStar {
    let mark: PlacedStar
    let y: Double
    let brightness: Double
    let phase: Double
    let single: Bool

    static func field(_ placed: [PlacedStar], height: CGFloat) -> [CrownStar] {
        guard let brightest = placed.indices.min(by: { i, j in
            let a = placed[i], b = placed[j]
            if a.size != b.size { return a.size > b.size }
            if a.center.y != b.center.y { return a.center.y < b.center.y }
            return a.center.x < b.center.x
        }), let faintest = placed.map(\.size).min() else { return [] }
        let single = placed.firstIndex { $0.epiphany } ?? brightest
        let range = max(0.001, placed[brightest].size - faintest)
        return placed.enumerated().map { i, star in
            CrownStar(mark: star, y: Double(star.center.y / height), brightness: Double((star.size - faintest) / range),
                      phase: Double(i) * 2.4, single: i == single)
        }
    }
}

/// Positions and paths stay fixed for a play. Only the light changes.
struct CrownScene {
    let clip: Path
    let line: Path
    let stars: [CrownStar]
    let leaf: GraphicsContext.Shading
    let ornament: Ornament
    let lit: Double
    let heights: [String: Double]

    init(head: CrownHead, box: CGRect, frames: [String: CGRect]) {
        let w = box.width, h = box.height
        clip = archPath(head.arch, width: w, outset: -5, foot: h + 2)
        line = archPath(head.arch, width: w, outset: -11.5, foot: h, open: true)
        let reserve = Sky.starReserve(head.reserve, width: w, crown: head.crownSize, top: head.crownTop)
        let epiphany = epiphanyStar(month: head.date.month, day: head.date.day)
        let centre = CGPoint(x: w / 2, y: head.crownTop + head.crownSize / 2)
        let placed = SkyStar.placed(head.arch, width: w, band: h, first: head.first, reserve: reserve,
                                    epiphanyCentre: epiphany ? centre : nil)
        stars = CrownStar.field(placed, height: h)
        let gold = Ornament.of(.apse, season: head.season)
        ornament = gold
        leaf = Sky.starLight(Leaf(gold), width: w, band: h)
        lit = Double(leafCatch(head.season))
        heights = frames.filter { $0.key.hasPrefix("w-") }.mapValues { Double(($0.midY - box.minY) / h) }
    }
}

/// The display link advances this value from its monotonic timestamp. SwiftUI observes the
/// sample only where it paints the sky, surfaces, cross and ink. Layout stays at rest.
@Observable
final class CrownRun {
    let model: AppModel
    let choice: ThemeChoice
    var applied = false
    let frames: CrownFrames
    let head: CrownHead
    let card: CGRect
    let screen: CGSize
    let scene: CrownScene
    let deviceDark: Bool
    let dusk: Bool
    let duration: Double
    private(set) var sample: CrownSample
    var again = false
    var ticked = false
    private var start: Double
    private var rushFrom: Double?
    var rushing: Bool { rushFrom != nil }

    init?(model: AppModel, choice: ThemeChoice, head: CrownHead, frames: CrownFrames, screen: CGSize, deviceDark: Bool, dusk: Bool, now: Double) {
        guard let card = frames.value["card"], let box = frames.value["head"], box.width > 0, box.height > 0 else { return nil }
        self.model = model
        self.choice = choice
        self.head = head
        self.frames = frames
        self.card = card
        self.screen = screen
        self.deviceDark = deviceDark
        self.dusk = dusk
        scene = CrownScene(head: head, box: box, frames: frames.value)
        let first = CrownSample(dusk: dusk, date: head.date, ms: 0)
        duration = Double(first.light.duration)
        sample = first
        start = now
    }

    func rush(at now: Double) {
        guard !rushing else { return }
        rushFrom = sample.ms
        start = now
        again = false
    }

    func advance(to now: Double) {
        let elapsed = max(0, now - start)
        let ms: Double
        if let rushFrom {
            ms = elapsed >= 300 ? duration : rushFrom + elapsed * max(1, (duration - rushFrom) / 300)
        } else {
            ms = elapsed
        }
        sample = CrownSample(dusk: dusk, date: head.date, ms: max(sample.ms, min(ms, duration)))
    }
}
