import SwiftUI

// One local date, shared by Home and the hours. The clock is the reader's,
// never the day selected in the calendar or the season of a first Vespers.
enum EasterReturn {
    private static let key = "office-first-light"

    static func remember(_ today: CivilDate) {
        guard let visit = try? firstLightVisit(today: today, page: nil, hour: "", clock: 0), visit.remember else { return }
        guard UserDefaults.standard.string(forKey: key) != "seen:" + visit.easter else { return }
        UserDefaults.standard.set(visit.easter, forKey: key)
    }

    static func take(today: CivilDate, date: CivilDate, hour: String, clock: Int) -> Bool {
        guard let visit = try? firstLightVisit(today: today, page: date, hour: hour, clock: Int32(clock)),
              visit.welcome, UserDefaults.standard.string(forKey: key) == visit.easter else { return false }
        UserDefaults.standard.set("seen:" + visit.easter, forKey: key)
        return true
    }
}

/// Run only over a composed, visible head. Navigation, a change of look or
/// the crown's own play ends the light without putting the date back.
struct FirstLight<Content: View>: View {
    let date: CivilDate
    var hour = ""
    var enabled = true
    var atTop: () -> Bool = { true }
    @ViewBuilder var content: (FirstLightFrame?) -> Content
    @EnvironmentObject private var model: AppModel
    @Environment(\.scenePhase) private var phase
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.palette) private var palette
    @State private var start: Date?

    var body: some View {
        let active = enabled && phase == .active && model.page == (hour.isEmpty ? Page.home(date) : Page.hour(date, hour))
        TimelineView(.animation(paused: start == nil)) { tick in
            content(start.map { firstLightAt(ms: Float(tick.date.timeIntervalSince($0) * 1000)) })
        }
        .task(id: active) {
            start = nil
            let now = Date()
            guard active, model.overlay == .none, atTop(),
                  EasterReturn.take(today: .of(now), date: date, hour: hour, clock: civil.component(.hour, from: now)),
                  !reduced, contrast != .increased else { return }
            start = Date()
            try? await Task.sleep(for: .seconds(2))
            if !Task.isCancelled { start = nil }
        }
        .onChange(of: palette.dark) { start = nil }
        .onChange(of: reduced) { start = nil }
        .onChange(of: contrast) { start = nil }
    }
}

struct FirstLightArch: View {
    let frame: FirstLightFrame
    let arch: Arch
    let inset: CGFloat
    let centre: CGFloat
    let night: Bool
    let gold: Color

    var body: some View {
        Canvas { ctx, size in
            let point = CGPoint(x: size.width / 2, y: centre)
            let glow = Gradient(colors: [gold.opacity(0.44 * Double(frame.glow)), .clear])
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .radialGradient(glow, center: point, startRadius: 0, endRadius: 82))
            let end = size.height * 1.55 * CGFloat(frame.reach)
            let shine = Gradient(stops: [
                .init(color: .clear, location: 0), .init(color: gold, location: 0.64),
                .init(color: .white, location: 0.84), .init(color: .clear, location: 1),
            ])
            let brush = GraphicsContext.Shading.linearGradient(shine, startPoint: CGPoint(x: 0, y: end - size.height * 0.55), endPoint: CGPoint(x: 0, y: end))
            let outer: CGFloat = night ? 5 : inset
            ctx.opacity = Double(frame.light)
            for (d, weight) in [(outer, CGFloat(2)), (outer + (night ? 6 : 8), CGFloat(1))] {
                let path = archPath(arch, width: size.width, outset: -d - weight / 2, foot: size.height, open: true)
                ctx.stroke(path, with: brush, style: StrokeStyle(lineWidth: weight, miterLimit: 2))
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
