import SwiftUI
import UIKit
import XCTest
@testable import Office

/**
 * Renders every review screenshot in-process inside the hosted `OfficeTests` run:
 * - `testRenderPhoneSnapshots` renders the 28 iPhone shots (402×874 @3x) on the iPhone simulator.
 * - `testRenderIPadSnapshots` renders the 10 iPad shots (834×1210 @2x) on the iPad simulator.
 *
 * Rendering the app's own `UIHostingController` inside `XCTest` on each native simulator avoids
 * 38 cold `simctl launch` cycles, CoreSimulator screenshot crashes (#996), launch stalls (#878),
 * and separate macOS runner builds while keeping genuine hardware safe areas, `displayScale`, and
 * size-class traits.
 *
 * In CI (ios.yml, `apps/ios/screenshots.sh test`) the shots go straight to the runner's folder
 * named by SNAPSHOT_DIR, and SNAPSHOT_NOTES gets the shots expected (`expected.txt`) and, once the
 * whole bundle has run, its result (`finished.txt`, by `TestsFinishedNote`), so the job need not
 * wait on xcodebuild or simctl after the tests are done. Without them the shots go to the app's
 * temporary directory, as before.
 */
@MainActor
final class SnapshotTests: XCTestCase {
    private struct Shot {
        let name: String
        let date: CivilDate
        let page: Page
        let theme: ThemeChoice
        let chant: Bool
        let overlay: Overlay
        let anchor: String?

        init(
            _ name: String,
            date: CivilDate = CivilDate(year: 2026, month: 3, day: 15),
            page: Page,
            theme: ThemeChoice,
            chant: Bool = false,
            overlay: Overlay = .none,
            anchor: String? = nil
        ) {
            self.name = name
            self.date = date
            self.page = page
            self.theme = theme
            self.chant = chant
            self.overlay = overlay
            self.anchor = anchor
        }
    }

    private final class SnapshotContainerController: UIViewController {
        override var prefersStatusBarHidden: Bool { true }

        override func viewDidLoad() {
            super.viewDidLoad()
            view.backgroundColor = .clear
        }
    }

    private static var phoneShots: [Shot] {
        let base = CivilDate(year: 2026, month: 3, day: 15)
        let easter = CivilDate(year: 2026, month: 4, day: 12)
        let christmas = CivilDate(year: 2026, month: 12, day: 25)
        var shots: [Shot] = []

        for theme in [ThemeChoice.nave, .apse] {
            let t = theme.rawValue
            shots.append(Shot("home-\(t)", page: .home(base), theme: theme))
            for hour in ["lauds", "vespers", "compline"] {
                shots.append(Shot("\(hour)-\(t)", page: .hour(base, hour), theme: theme))
            }
            shots.append(Shot("psalm-\(t)", page: .hour(base, "vespers"), theme: theme, anchor: "psalm"))
            shots.append(Shot("hymn-\(t)", page: .hour(base, "vespers"), theme: theme, anchor: "hymn"))
            shots.append(Shot("ordo-\(t)", page: .ordo(year: 2026, month: 3, day: 0), theme: theme))
            shots.append(Shot("year-\(t)", page: .year(2026), theme: theme))
            shots.append(Shot("reminders-\(t)", page: .reminders, theme: theme))
            shots.append(Shot("about-\(t)", page: .about, theme: theme))
            shots.append(Shot("menu-\(t)", page: .hour(base, "compline"), theme: theme, overlay: .menu))
        }
        shots.append(Shot("ordo-day-nave", page: .ordo(year: 2026, month: 3, day: 15), theme: .nave))
        shots.append(Shot("feast-nave", page: .feast("st-benedict"), theme: .nave))
        shots.append(Shot("chant-nave", page: .hour(base, "vespers"), theme: .nave, chant: true, anchor: "score"))
        shots.append(Shot("easter-nave", date: easter, page: .hour(easter, "lauds"), theme: .nave))
        for theme in [ThemeChoice.nave, .apse] {
            shots.append(Shot("christmas-\(theme.rawValue)", date: christmas, page: .hour(christmas, "lauds"), theme: theme))
        }

        return shots
    }

    private static var ipadShots: [Shot] {
        let base = CivilDate(year: 2026, month: 3, day: 15)
        var shots: [Shot] = []

        for theme in [ThemeChoice.nave, .apse] {
            let t = theme.rawValue
            shots.append(Shot("ipad-home-\(t)", page: .home(base), theme: theme))
            shots.append(Shot("ipad-vespers-\(t)", page: .hour(base, "vespers"), theme: theme))
            shots.append(Shot("ipad-ordo-\(t)", page: .ordo(year: 2026, month: 3, day: 0), theme: theme))
        }
        shots.append(Shot("ipad-year-nave", page: .year(2026), theme: .nave))
        shots.append(Shot("ipad-feast-nave", page: .feast("st-benedict"), theme: .nave))
        shots.append(Shot("ipad-chant-nave", page: .hour(base, "vespers"), theme: .nave, chant: true, anchor: "score"))
        shots.append(Shot("ipad-settings-nave", page: .home(base), theme: .nave, overlay: .settings))

        return shots
    }

    func testRenderPhoneSnapshots() throws {
        TestsFinishedNote.register()
        try XCTSkipIf(UIDevice.current.userInterfaceIdiom != .phone, "Phone snapshots require an iPhone simulator")
        let shots = Self.phoneShots
        XCTAssertEqual(shots.count, 28)
        try render(shots)
    }

    func testRenderIPadSnapshots() throws {
        TestsFinishedNote.register()
        try XCTSkipIf(UIDevice.current.userInterfaceIdiom != .pad, "iPad snapshots require an iPad simulator")
        let shots = Self.ipadShots
        XCTAssertEqual(shots.count, 10)
        try render(shots)
    }

    private func render(_ shots: [Shot]) throws {
        let outDir: URL
        if let dir = ProcessInfo.processInfo.environment["SNAPSHOT_DIR"], !dir.isEmpty {
            // The runner's own folder, which the job empties before the run.
            outDir = URL(fileURLWithPath: dir, isDirectory: true)
        } else {
            outDir = FileManager.default.temporaryDirectory.appendingPathComponent("review", isDirectory: true)
            try? FileManager.default.removeItem(at: outDir)
        }
        try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)
        try TestsFinishedNote.expect(shots.map(\.name))

        let scene = try XCTUnwrap(
            UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first,
            "Hosted XCTest requires an active UIWindowScene"
        )

        // Hide the host OfficeApp window so its live RootView never paints over or emits
        // ScreenshotGeometry/ScreenshotReady events during snapshot captures.
        let hostWindows = scene.windows.map { ($0, $0.isHidden) }
        for (window, _) in hostWindows {
            window.isHidden = true
        }

        // Isolate UserDefaults.standard keys read directly by HomeScreen, HourScreen,
        // RemindersScreen, and AboutScreen (Usage, ReminderStore, SessionPrayers, anchor).
        let standard = UserDefaults.standard
        let fixedKeys = ["about-first", "usage-first", "usage-day", "anchor"]
        let dynamicKeys = standard.dictionaryRepresentation().keys.filter {
            $0.hasPrefix("reminders.") || $0.hasPrefix("prayers-open.")
        }
        var savedStandard: [String: Any] = [:]
        for key in fixedKeys + dynamicKeys {
            if let value = standard.object(forKey: key) {
                savedStandard[key] = value
            }
            standard.removeObject(forKey: key)
        }

        let suiteName = "org.orthodoxwest.office.snapshot-tests"
        let prevAnimations = UIView.areAnimationsEnabled
        let prevGeometryOn = ScreenshotGeometry.on
        let prevOnReady = ScreenshotReady.onReady
        UIView.setAnimationsEnabled(false)
        ScreenshotGeometry.on = true
        defer {
            UIView.setAnimationsEnabled(prevAnimations)
            ScreenshotGeometry.on = prevGeometryOn
            ScreenshotReady.onReady = prevOnReady
            UserDefaults().removePersistentDomain(forName: suiteName)
            for key in fixedKeys + standard.dictionaryRepresentation().keys.filter({
                $0.hasPrefix("reminders.") || $0.hasPrefix("prayers-open.")
            }) {
                standard.removeObject(forKey: key)
            }
            for (key, value) in savedStandard {
                standard.set(value, forKey: key)
            }
            for (window, wasHidden) in hostWindows {
                window.isHidden = wasHidden
            }
        }

        let screenSize = scene.coordinateSpace.bounds.size
        let screenScale = scene.screen.scale

        for shot in shots {
            try autoreleasepool {
                try renderShot(
                    shot,
                    in: scene,
                    screenSize: screenSize,
                    screenScale: screenScale,
                    suiteName: suiteName,
                    outDir: outDir
                )
            }
        }
    }

    private func renderShot(
        _ shot: Shot,
        in scene: UIWindowScene,
        screenSize: CGSize,
        screenScale: CGFloat,
        suiteName: String,
        outDir: URL
    ) throws {
        let started = Date()
        UserDefaults().removePersistentDomain(forName: suiteName)
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suiteName))
        ScreenshotGeometry.reset()

        let model = AppModel(
            snapshotToday: shot.date,
            date: shot.date,
            clockHour: 9,
            page: shot.page,
            theme: shot.theme,
            chant: shot.chant,
            overlay: shot.overlay,
            anchor: shot.anchor,
            defaults: defaults
        )

        var isReady = false
        ScreenshotReady.onReady = { readyPage, readyModel in
            if readyModel === model && readyPage == shot.page {
                isReady = true
            }
        }

        // Pin both appearance and Dynamic Type in-process (UIKit and SwiftUI) so snapshot runs
        // do not need external `xcrun simctl ui` calls, which stall for minutes on Xcode 27 CI.
        let window = UIWindow(windowScene: scene)
        window.overrideUserInterfaceStyle = shot.theme == .apse ? .dark : .light
        window.traitOverrides.preferredContentSizeCategory = .large
        let container = SnapshotContainerController()
        window.rootViewController = container
        window.makeKeyAndVisible()

        let rootView = RootView()
            .environmentObject(model)
            .environment(\.dynamicTypeSize, .large)
            .statusBarHidden()
        let hosting = UIHostingController(rootView: rootView)
        hosting.overrideUserInterfaceStyle = shot.theme == .apse ? .dark : .light
        hosting.traitOverrides.preferredContentSizeCategory = .large

        container.addChild(hosting)
        hosting.view.translatesAutoresizingMaskIntoConstraints = true
        hosting.view.autoresizingMask = []
        hosting.view.frame = window.bounds
        container.view.addSubview(hosting.view)
        hosting.didMove(toParent: container)
        defer {
            // Keep onReady non-nil while tearing down and draining async .onDisappear geometry
            // callbacks so ScreenshotGeometry.note never writes temp files during teardown.
            hosting.willMove(toParent: nil)
            hosting.view.removeFromSuperview()
            hosting.removeFromParent()
            window.isHidden = true
            window.rootViewController = nil
            window.windowScene = nil
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
            ScreenshotReady.onReady = nil
        }

        hosting.view.setNeedsLayout()
        hosting.view.layoutIfNeeded()

        // Wait for the page's ScreenshotReady hook (composed, laid out, and scrolled to anchor).
        // Both waits are long because the simulator has taken 27 s to build one GPU pipeline.
        let deadline = Date().addingTimeInterval(90)
        while !isReady && Date() < deadline {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        XCTAssertTrue(isReady, "\(shot.name): page did not signal ScreenshotReady within 90s")

        // Let any queued main-thread geometry/layout updates settle, then render the view tree.
        RunLoop.main.run(until: Date().addingTimeInterval(0.25))
        hosting.view.frame = window.bounds
        hosting.view.setNeedsLayout()
        hosting.view.layoutIfNeeded()

        let format = UIGraphicsImageRendererFormat()
        format.scale = screenScale
        format.opaque = true
        // Pin 8-bit sRGB instead of .automatic so wide-gamut simulators (iPad Pro Display P3)
        // never switch backing color space between runs (#1052).
        format.preferredRange = .standard
        let renderer = UIGraphicsImageRenderer(size: screenSize, format: format)
        func draw() throws -> (image: UIImage, pixels: Data)? {
            var drawn = false
            let image = renderer.image { _ in
                drawn = hosting.view.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
            }
            guard drawn else {
                XCTFail("\(shot.name): drawHierarchy returned false")
                return nil
            }
            let pixels = try XCTUnwrap(image.cgImage?.dataProvider?.data as Data?, "\(shot.name): no pixels")
            return (image, pixels)
        }
        enum DrawStep {
            case aborted
            case retry(Data)
            case settled(UIImage)
        }
        // The page's words can reach the screen some frames after it says it is ready (a slow
        // simulator drew six of 38 pages as the bare wall), so it is drawn until something is on
        // the wall and two drawings in a row are the same, not once after a fixed wait.
        guard var pixels = try autoreleasepool(invoking: { try draw()?.pixels }) else { return }
        var settledImage: UIImage?
        var drawings = 1
        let drawnBy = Date().addingTimeInterval(90)
        while settledImage == nil && Date() < drawnBy {
            let pause: TimeInterval = drawings < 20 ? 0.1 : (drawings < 60 ? 0.25 : 0.5)
            RunLoop.main.run(until: Date().addingTimeInterval(pause))
            let step: DrawStep = try autoreleasepool {
                guard let next = try draw() else { return .aborted }
                if next.pixels == pixels && !Self.isBareWall(next.image) {
                    return .settled(next.image)
                }
                return .retry(next.pixels)
            }
            drawings += 1
            switch step {
            case .aborted:
                return
            case .retry(let nextPixels):
                pixels = nextPixels
            case .settled(let finalImage):
                settledImage = finalImage
            }
        }
        guard let image = settledImage else {
            XCTFail("\(shot.name): the page was not drawn, or kept changing, for 90s")
            return
        }

        let png = try XCTUnwrap(image.pngData(), "\(shot.name): failed to encode PNG")
        let outFile = outDir.appendingPathComponent("\(shot.name).png")
        try png.write(to: outFile, options: .atomic)

        let expectedW = Int((screenSize.width * screenScale).rounded())
        let expectedH = Int((screenSize.height * screenScale).rounded())
        XCTAssertEqual(image.cgImage?.width, expectedW, "\(shot.name) width")
        XCTAssertEqual(image.cgImage?.height, expectedH, "\(shot.name) height")

        let geom = ScreenshotGeometry.formatted()
        if !geom.isEmpty {
            try geom.write(to: outDir.appendingPathComponent("\(shot.name).geometry.txt"), atomically: true, encoding: .utf8)
        }

        let elapsed = String(format: "%.2f", Date().timeIntervalSince(started))
        print("snapshot \(shot.name): \(expectedW)x\(expectedH) in \(elapsed)s, \(drawings) drawings")
    }

    /// Whether nearly every pixel below the status bar and header chrome is one grey: a page not
    /// yet drawn, by the measure scripts/ios-snapshots.py fails a blank shot with (`is_blank`),
    /// skipping the top chrome band (~125pt on iPhone, ~63pt on iPad) so SiteHeader alone over a
    /// bare wall never passes as a drawn page.
    private static func isBareWall(_ image: UIImage) -> Bool {
        guard let cg = image.cgImage else { return true }
        let width = Int(image.size.width), height = Int(image.size.height)
        guard width > 0, height > 1 else { return true }
        let bodyTop = min(130, height - 1)
        guard height > bodyTop + 1 else { return true }
        var grey = [UInt8](repeating: 0, count: width * height)
        let drawn = grey.withUnsafeMutableBytes { bytes -> Bool in
            guard let context = CGContext(
                data: bytes.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width,
                space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue
            ) else { return false }
            context.draw(cg, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard drawn else { return true }
        var histogram = [Int](repeating: 0, count: 256)
        for value in grey[(bodyTop * width)...] { histogram[Int(value)] += 1 }
        let common = histogram.indices.max { histogram[$0] < histogram[$1] } ?? 0
        let near = histogram[max(0, common - 8)...min(255, common + 8)].reduce(0, +)
        let total = width * (height - bodyTop)
        return Double(total - near) / Double(total) < 0.005
    }
}

/// The tests' own word that the bundle has finished, for the job's watchdog (screenshots.sh test):
/// on the runners xcodebuild has gone on for minutes after tests that took seconds, so the job
/// stops waiting on it once every shot is written and this note says how the tests went. It
/// writes nothing unless SNAPSHOT_NOTES names a folder.
final class TestsFinishedNote: NSObject, XCTestObservation {
    private static let shared = TestsFinishedNote()
    @MainActor private static var registered = false
    private var lastSuite: XCTestRun?
    private var issues: [String] = []

    private static var folder: URL? {
        guard let dir = ProcessInfo.processInfo.environment["SNAPSHOT_NOTES"], !dir.isEmpty else { return nil }
        return URL(fileURLWithPath: dir, isDirectory: true)
    }

    /// Watches the rest of the bundle. The last suite to finish is the bundle's whole run, whose
    /// counts hold every test, those that ran before this was registered too.
    @MainActor
    static func register() {
        guard folder != nil, !registered else { return }
        registered = true
        XCTestObservationCenter.shared.addTestObserver(shared)
    }

    /// Names the shots this run will write, before it writes any.
    static func expect(_ names: [String]) throws {
        guard let folder else { return }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try (names.joined(separator: "\n") + "\n")
            .write(to: folder.appendingPathComponent("expected.txt"), atomically: true, encoding: .utf8)
    }

    func testCase(_ testCase: XCTestCase, didRecord issue: XCTIssue) {
        issues.append("\(testCase.name): \(issue.compactDescription)")
    }

    func testSuiteDidFinish(_ testSuite: XCTestSuite) {
        lastSuite = testSuite.testRun
    }

    func testBundleDidFinish(_ testBundle: Bundle) {
        guard let folder = Self.folder, let run = lastSuite else { return }
        var lines = [
            "tests=\(run.executionCount)",
            "failures=\(run.totalFailureCount)",
            "skipped=\(run.skipCount)",
        ]
        lines += issues.map { "issue: " + $0.replacingOccurrences(of: "\n", with: " ") }
        try? (lines.joined(separator: "\n") + "\n")
            .write(to: folder.appendingPathComponent("finished.txt"), atomically: true, encoding: .utf8)
    }
}
