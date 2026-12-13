import Observation
import SwiftUI

/// The civil date selected on home determines the season of the light. The shared core samples
/// it once per display frame. All the views of the page read that same sample.
struct CrownSample {
    let ms: Double
    let light: TwilightFrame
    let dusk: Bool

    var rise: CGFloat { CGFloat(light.rise) }
    var x: CGFloat { CGFloat(light.origin) + (dusk ? -1 : 1) * (rise - 0.5) * 0.1 }

    init(dusk: Bool, date: CivilDate, ms: Double) {
        self.dusk = dusk
        self.ms = ms
        light = twilightFrame(toDark: dusk, month: date.month, day: date.day, ms: Float(ms))
    }

    func visibility(of star: CrownStar) -> Double {
        let ordinary = star.single ? Double(light.star) : fieldVisibility(of: star)
        return star.mark.epiphany ? max(ordinary, Double(light.epiphany)) : ordinary
    }

    private func fieldVisibility(of star: CrownStar) -> Double {
        // Only the stars follow a vertical strip of light at their individual heights.
        let strip = light.stars
        let f = min(1, max(0, star.y)) * Double(strip.count - 1)
        let i = min(Int(f), strip.count - 2)
        let a = Double(strip[i])
        let local = a + (f - Double(i)) * (Double(strip[i + 1]) - a)
        var alpha = pow(local, 1.35 - 0.7 * star.brightness)
        if star.brightness >= 0.5 {
            let wave = 0.5 + 0.5 * sin(Double(light.skyMs) * 0.002 + star.phase)
            alpha *= 1 - Double(light.shimmer) * wave
        }
        let dx = star.x - Double(light.origin)
        return alpha * (1 - 0.43 * exp(-4 * dx * dx) * 4 * alpha * (1 - alpha))
    }

    /// All the words under the arch change together. The rest of the page follows the wall.
    /// Keep the tint fully opaque as the underlying palette changes.
    func ink(inArch: Bool, night: Bool) -> (color: Color, strength: Double, shadow: Double) {
        let day = Double(light.daylight)
        let darkInk = Double(inArch ? light.archInk : light.ink)
        let middle = 1 - abs(2 * day - 1)
        let sameInk = night ? darkInk == 0 : darkInk == 1
        let strength = sameInk ? min(1, max(inArch ? Double(light.opacity) : 0, middle * 1.6)) : 1
        // Warm the ink through #edbd78 as its contrast changes polarity.
        let gold = 0.41 * 4 * darkInk * (1 - darkInk)
        func channel(_ start: Double, _ delta: Double, _ warm: Double) -> Double {
            (start - delta * darkInk) * (1 - gold) + warm * gold
        }
        let tint = Color(rgb: channel(255, 229, 237), channel(249, 232, 189), channel(234, 202, 120), 1)
        let contrast = 2 * darkInk - 1
        return (tint, strength, 0.77 * (1 - contrast * contrast * contrast * contrast))
    }
}

/// Each star keeps its own painted path. Its magnitude and height control when it comes into
/// view, with the brightest alone as the evening or morning star.
struct CrownStar {
    let mark: PlacedStar
    let x: Double
    let y: Double
    let brightness: Double
    let phase: Double
    let single: Bool

    static func field(_ placed: [PlacedStar], width: CGFloat, height: CGFloat) -> [CrownStar] {
        guard let brightest = placed.indices.min(by: { i, j in
            let a = placed[i], b = placed[j]
            if a.size != b.size { return a.size > b.size }
            if a.center.y != b.center.y { return a.center.y < b.center.y }
            return a.center.x < b.center.x
        }), let faintest = placed.map(\.size).min() else { return [] }
        let range = max(0.001, placed[brightest].size - faintest)
        return placed.enumerated().map { i, star in
            CrownStar(mark: star, x: Double(star.center.x / width), y: Double(star.center.y / height), brightness: Double((star.size - faintest) / range),
                      phase: Double(i) * 2.4, single: i == brightest)
        }
    }
}

/// Serialize requests off the main actor so even a quick tap back shares one image.
actor CrownCloudCache {
    private var current: (seed: UInt32, image: CGImage)?

    func image(for seed: UInt32) -> CGImage? {
        if let current, current.seed == seed { return current.image }
        // The provider retains the bytes after the binding's temporary buffer goes away.
        let map = twilightClouds(seed: seed)
        let width = Int(map.width)
        guard let provider = CGDataProvider(data: map.rgba as CFData),
              let space = CGColorSpace(name: CGColorSpace.sRGB),
              let image = CGImage(width: width, height: Int(map.height), bitsPerComponent: 8, bitsPerPixel: 32,
                                  bytesPerRow: width * 4, space: space,
                                  bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
                                  provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        else { return nil }
        current = (seed, image)
        return image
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

    init(head: CrownHead, size: CGSize) {
        let w = size.width, h = size.height
        clip = archPath(head.arch, width: w, outset: -5, foot: h + 2)
        line = archPath(head.arch, width: w, outset: -11.5, foot: h, open: true)
        let reserve = Sky.starReserve(head.reserve, width: w, crown: head.crownSize, top: head.crownTop)
        let epiphany = epiphanyStar(month: head.date.month, day: head.date.day)
        let centre = CGPoint(x: w / 2, y: head.crownTop + head.crownSize / 2)
        let placed = SkyStar.placed(head.arch, width: w, band: h, first: head.first, reserve: reserve,
                                    epiphanyCentre: epiphany ? centre : nil)
        stars = CrownStar.field(placed, width: w, height: h)
        let gold = Ornament.of(.apse, season: head.season)
        ornament = gold
        leaf = Sky.starLight(Leaf(gold), width: w, band: h)
        lit = Double(leafCatch(head.season))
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
    private(set) var clouds: Image?
    private var cloudAt: Double?
    var again = false
    var ticked = false
    private var start: Double
    private var rushFrom: Double?
    var rushing: Bool { rushFrom != nil }

    init?(model: AppModel, choice: ThemeChoice, head: CrownHead, frames: CrownFrames, screen: CGSize, deviceDark: Bool, dusk: Bool, now: Double? = nil) {
        guard let card = frames.value["card"], let box = frames.value["head"], box.width > 0, box.height > 0 else { return nil }
        self.model = model
        self.choice = choice
        self.head = head
        self.frames = frames
        self.card = card
        self.screen = screen
        self.deviceDark = deviceDark
        self.dusk = dusk
        let first = CrownSample(dusk: dusk, date: head.date, ms: 0)
        scene = CrownScene(head: head, size: box.size)
        duration = Double(first.light.duration)
        sample = first
        start = now ?? CrownPlayer.now()
    }

    @discardableResult
    func prepareClouds(from cache: CrownCloudCache) -> Task<Void, Never> {
        let seed = sample.light.seed
        return Task { @MainActor [weak self] in
            guard let image = await cache.image(for: seed), let self else { return }
            // A late result can arrive at the end of a stalled frame. Start on the next tick.
            cloudAt = sample.ms == 0 ? 0 : nil
            clouds = Image(decorative: image, scale: 1)
        }
    }

    // Normally ready during the clear opening. A rush mustn't accelerate a late fade.
    var cloudOpacity: Double {
        guard let cloudAt else { return 0 }
        let ready = min(1, max(0, ((rushFrom ?? sample.ms) - cloudAt) / 400))
        return Double(sample.light.clouds) * ready * ready * (3 - 2 * ready)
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
        if cloudAt == nil, clouds != nil { cloudAt = sample.ms }
    }
}
