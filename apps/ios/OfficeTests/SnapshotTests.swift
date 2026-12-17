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
        try XCTSkipIf(UIDevice.current.userInterfaceIdiom != .phone, "Phone snapshots require an iPhone simulator")
        let shots = Self.phoneShots
        XCTAssertEqual(shots.count, 28)
        try render(shots)
    }

    func testRenderIPadSnapshots() throws {
        try XCTSkipIf(UIDevice.current.userInterfaceIdiom != .pad, "iPad snapshots require an iPad simulator")
        let shots = Self.ipadShots
        XCTAssertEqual(shots.count, 10)
        try render(shots)
    }

    private func render(_ shots: [Shot]) throws {
        let outDir = FileManager.default.temporaryDirectory.appendingPathComponent("review", isDirectory: true)
        try? FileManager.default.removeItem(at: outDir)
        try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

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
        let deadline = Date().addingTimeInterval(30)
        while !isReady && Date() < deadline {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        guard isReady else {
            XCTFail("\(shot.name): page did not signal ScreenshotReady within 30s")
            return
        }

        let format = UIGraphicsImageRendererFormat()
        format.scale = screenScale
        format.opaque = true
        // Pin 8-bit sRGB instead of .automatic so wide-gamut simulators (iPad Pro Display P3)
        // never switch backing color space between runs (#1052).
        format.preferredRange = .standard
        let renderer = UIGraphicsImageRenderer(size: screenSize, format: format)
        // ScreenshotReady can precede both the first paint and the end of SwiftUI's
        // 320 ms fade, even with UIView animations disabled.
        let paintDeadline = Date().addingTimeInterval(20)
        var nextCapture = Date().addingTimeInterval(0.25)
        var previous: Data?
        var capture: UIImage?
        var drawn = false
        while nextCapture < paintDeadline {
            while Date() < nextCapture {
                RunLoop.main.run(until: nextCapture)
            }
            guard Date() < paintDeadline else { break }
            hosting.view.frame = window.bounds
            hosting.view.setNeedsLayout()
            hosting.view.setNeedsDisplay()
            hosting.view.layoutIfNeeded()
            capture = try autoreleasepool { () throws -> UIImage? in
                let frame = renderer.image { _ in
                    drawn = hosting.view.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
                }
                guard try isStable(drawn ? frame : nil, previous: &previous) else { return nil }
                return frame
            }
            if capture != nil { break }
            nextCapture = Date().addingTimeInterval(0.15)
        }

        guard let image = capture, Date() <= paintDeadline else {
            let reason: String
            if !drawn {
                reason = "drawHierarchy returned false"
            } else if previous == nil {
                reason = "still showing the bare wall"
            } else {
                reason = "no two consecutive painted frames matched in time"
            }
            XCTFail("\(shot.name): \(reason) within 20s of ScreenshotReady")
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
        print("snapshot \(shot.name): \(expectedW)x\(expectedH) in \(elapsed)s")
    }

    func testRequiresConsecutiveMatchingPaintedFrames() throws {
        let renderer = UIGraphicsImageRenderer(size: CGSize(width: 100, height: 200))
        let wall = renderer.image { context in
            UIColor.white.setFill()
            context.fill(CGRect(x: 0, y: 0, width: 100, height: 200))
            UIColor.black.setFill()
            context.fill(CGRect(x: 0, y: 0, width: 100, height: 30))
        }
        func page(_ ink: UIColor) -> UIImage {
            renderer.image { context in
                wall.draw(at: .zero)
                ink.setFill()
                context.fill(CGRect(x: 10, y: 100, width: 80, height: 2))
            }
        }
        var previous: Data?
        XCTAssertFalse(try isStable(wall, previous: &previous))
        XCTAssertFalse(try isStable(wall, previous: &previous))
        XCTAssertFalse(try isStable(page(.lightGray), previous: &previous))
        XCTAssertNotNil(previous)
        XCTAssertFalse(try isStable(page(.darkGray), previous: &previous))
        XCTAssertFalse(try isStable(page(.black), previous: &previous))
        XCTAssertFalse(try isStable(wall, previous: &previous))
        XCTAssertFalse(try isStable(page(.black), previous: &previous))
        XCTAssertFalse(try isStable(nil, previous: &previous))
        XCTAssertFalse(try isStable(page(.black), previous: &previous))
        XCTAssertTrue(try isStable(page(.black), previous: &previous))
    }

    // Compare tightly packed full-resolution RGBA, avoiding renderer row padding
    // and repeated PNG compression. A failed draw or blank breaks the pair.
    private func isStable(_ image: UIImage?, previous: inout Data?) throws -> Bool {
        guard let image, try !isBareWall(image) else {
            previous = nil
            return false
        }
        let frame = try XCTUnwrap(image.cgImage)
        let rowBytes = frame.width * 4
        var pixels = Data(count: rowBytes * frame.height)
        try pixels.withUnsafeMutableBytes { (buffer: UnsafeMutableRawBufferPointer) in
            let context = try XCTUnwrap(CGContext(
                data: buffer.baseAddress, width: frame.width, height: frame.height, bitsPerComponent: 8,
                bytesPerRow: rowBytes, space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ))
            context.draw(frame, in: CGRect(x: 0, y: 0, width: frame.width, height: frame.height))
        }
        let matches = previous == pixels
        previous = pixels
        return matches
    }

    // Match scripts/ios-snapshots.py at point resolution. Ignore the top 70 points
    // so the status bar alone cannot make a blank shot look like a drawn page.
    private func isBareWall(_ image: UIImage) throws -> Bool {
        let width = Int(image.size.width)
        let height = max(1, Int(image.size.height) - 70)
        var histogram = [Int](repeating: 0, count: 256)
        var pixels = [UInt8](repeating: 0, count: width * height)
        try pixels.withUnsafeMutableBytes { buffer in
            let context = try XCTUnwrap(CGContext(
                data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue
            ))
            // Core Graphics starts at bottom left, clipping the top of the image.
            context.draw(try XCTUnwrap(image.cgImage), in: CGRect(origin: .zero, size: image.size))
        }
        for pixel in pixels {
            histogram[Int(pixel)] += 1
        }
        let common = try XCTUnwrap(histogram.indices.max { histogram[$0] < histogram[$1] })
        let near = histogram[max(0, common - 8)...min(255, common + 8)].reduce(0, +)
        return Double(pixels.count - near) / Double(pixels.count) < 0.005
    }
}
