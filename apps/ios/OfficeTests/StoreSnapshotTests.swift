import SwiftUI
import UIKit
import XCTest
@testable import Office

/**
 * Renders the 9 raw App Store listing captures in-process inside the hosted `OfficeTests` run
 * when `OFFICE_STORE_SHOTS=1` is set (manual `ios.yml` runs with `store: true`):
 * - `testRenderPhoneStoreSnapshots` renders on native 6.3" (`iPhone 17`, 1206×2622) and 6.9"
 *   (`iPhone 18/17 Pro Max`, 1320×2868) simulators.
 * - `testRenderIPadStoreSnapshots` renders on the native 13" iPad (`iPad Pro 13`, 2064×2752).
 *
 * Writes opaque 8-bit sRGB PNGs to `tmp/store/` (isolated from `SnapshotTests`'s `tmp/review/`)
 * so normal PR test runs skip immediately and never alter the 38 baseline review snapshots.
 * Dates, seasons, clock hours, and screens stay in step with Android's `StoreScreenshotTest.kt`,
 * and `tools/genstoremedia.py ios` composes the final App Store Connect packages.
 */
@MainActor
final class StoreSnapshotTests: XCTestCase {
    private struct Shot {
        let name: String
        let today: CivilDate
        let date: CivilDate
        let clockHour: Int
        let page: Page
        let theme: ThemeChoice
        let chant: Bool
        let anchor: String?
        let sunReminders: Bool

        init(
            _ name: String,
            today: CivilDate,
            date: CivilDate? = nil,
            clockHour: Int = 9,
            page: Page,
            theme: ThemeChoice,
            chant: Bool = false,
            anchor: String? = nil,
            sunReminders: Bool = false
        ) {
            self.name = name
            self.today = today
            self.date = date ?? today
            self.clockHour = clockHour
            self.page = page
            self.theme = theme
            self.chant = chant
            self.anchor = anchor
            self.sunReminders = sunReminders
        }
    }

    private final class StoreContainerController: UIViewController {
        override var prefersStatusBarHidden: Bool { true }

        override func viewDidLoad() {
            super.viewDidLoad()
            view.backgroundColor = .clear
        }
    }

    private static let easter = CivilDate(year: 2026, month: 4, day: 12)
    private static let pentecost = CivilDate(year: 2026, month: 5, day: 31)
    private static let nativity = CivilDate(year: 2026, month: 12, day: 25)
    private static let mayOrdo = CivilDate(year: 2026, month: 5, day: 3)
    private static let feastToday = CivilDate(year: 2026, month: 4, day: 1)
    private static let ordinary = CivilDate(year: 2026, month: 9, day: 6)
    private static let midsummer = CivilDate(year: 2026, month: 6, day: 21)

    private static func shots(scrollAboutToHorologium: Bool) -> [Shot] {
        [
            Shot("home-nave", today: easter, clockHour: 6, page: .home(easter), theme: .nave),
            Shot("hour-nave", today: pentecost, clockHour: 12, page: .hour(pentecost, "sext"), theme: .nave),
            Shot("home-apse", today: nativity, clockHour: 20, page: .home(nativity), theme: .apse),
            Shot(
                "chant-nave",
                today: pentecost,
                clockHour: 17,
                page: .hour(pentecost, "vespers"),
                theme: .nave,
                chant: true,
                anchor: "score-store"
            ),
            Shot("ordo-nave", today: mayOrdo, clockHour: 9, page: .ordo(year: 2026, month: 5, day: 0), theme: .nave),
            Shot("feast-nave", today: feastToday, clockHour: 9, page: .feast("st-tikhon-moscow"), theme: .nave),
            Shot("compline-apse", today: ordinary, clockHour: 21, page: .hour(ordinary, "compline"), theme: .apse),
            Shot("reminders-nave", today: midsummer, clockHour: 9, page: .reminders, theme: .nave, sunReminders: true),
            Shot(
                "horologium-apse",
                today: ordinary,
                clockHour: 18,
                page: .about,
                theme: .apse,
                anchor: scrollAboutToHorologium ? "horologium" : nil
            ),
        ]
    }

    func testRenderPhoneStoreSnapshots() throws {
        try XCTSkipUnless(
            ProcessInfo.processInfo.environment["OFFICE_STORE_SHOTS"] == "1",
            "Set OFFICE_STORE_SHOTS=1 to render App Store screenshots"
        )
        try XCTSkipIf(UIDevice.current.userInterfaceIdiom != .phone, "Phone store snapshots require an iPhone simulator")
        let shots = Self.shots(scrollAboutToHorologium: true)
        XCTAssertEqual(shots.count, 9)
        try render(shots)
    }

    func testRenderIPadStoreSnapshots() throws {
        try XCTSkipUnless(
            ProcessInfo.processInfo.environment["OFFICE_STORE_SHOTS"] == "1",
            "Set OFFICE_STORE_SHOTS=1 to render App Store screenshots"
        )
        try XCTSkipIf(UIDevice.current.userInterfaceIdiom != .pad, "iPad store snapshots require an iPad simulator")
        let shots = Self.shots(scrollAboutToHorologium: false)
        XCTAssertEqual(shots.count, 9)
        try render(shots)
    }

    private func render(_ shots: [Shot]) throws {
        let outDir = FileManager.default.temporaryDirectory.appendingPathComponent("store", isDirectory: true)
        try? FileManager.default.removeItem(at: outDir)
        try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

        let scene = try XCTUnwrap(
            UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first,
            "Hosted XCTest requires an active UIWindowScene"
        )

        let hostWindows = scene.windows.map { ($0, $0.isHidden) }
        for (window, _) in hostWindows {
            window.isHidden = true
        }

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

        let suiteName = "org.orthodoxwest.office.store-snapshot-tests"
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

    private func configureStandardDefaults(for shot: Shot) {
        let standard = UserDefaults.standard
        for key in standard.dictionaryRepresentation().keys where key.hasPrefix("reminders.") || key.hasPrefix("prayers-open.") {
            standard.removeObject(forKey: key)
        }
        standard.removeObject(forKey: "anchor")
        // Mark as a returning reader so Home displays the seasonal caption beside "Change date"
        // (matching Android's store captures rather than the first-week "Introduction" banner).
        standard.set("before", forKey: "about-first")

        if shot.sunReminders {
            var s = ReminderStore.load()
            let chosen: Set<String> = ["lauds", "sext", "vespers", "compline"]
            s.on = true
            s.hours = s.hours.map { h in
                var copy = h
                copy.chosen = chosen.contains(h.hour)
                return copy
            }
            s.followSun = true
            s.place = StoredPlace(
                latitude: 39.9526,
                longitude: -75.1652,
                readAt: Date(timeIntervalSince1970: 1_782_057_600)
            )
            ReminderStore.save(s)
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
        configureStandardDefaults(for: shot)
        ScreenshotGeometry.reset()

        let model = AppModel(
            snapshotToday: shot.today,
            date: shot.date,
            clockHour: shot.clockHour,
            page: shot.page,
            theme: shot.theme,
            chant: shot.chant,
            overlay: .none,
            anchor: shot.anchor,
            defaults: defaults
        )

        var isReady = false
        ScreenshotReady.onReady = { readyPage, readyModel in
            if readyModel === model && readyPage == shot.page {
                isReady = true
            }
        }

        let window = UIWindow(windowScene: scene)
        window.overrideUserInterfaceStyle = shot.theme == .apse ? .dark : .light
        window.traitOverrides.preferredContentSizeCategory = .large
        let container = StoreContainerController()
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

        let deadline = Date().addingTimeInterval(30)
        while !isReady && Date() < deadline {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        XCTAssertTrue(isReady, "\(shot.name): page did not signal ScreenshotReady within 30s")

        // Give async reminder-next / geometry updates a brief beat to settle before capture.
        RunLoop.main.run(until: Date().addingTimeInterval(shot.sunReminders ? 0.45 : 0.25))
        hosting.view.frame = window.bounds
        hosting.view.setNeedsLayout()
        hosting.view.layoutIfNeeded()

        let format = UIGraphicsImageRendererFormat()
        format.scale = screenScale
        format.opaque = true
        format.preferredRange = .standard
        let renderer = UIGraphicsImageRenderer(size: screenSize, format: format)
        var drawn = false
        let image = renderer.image { _ in
            drawn = hosting.view.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
        }
        XCTAssertTrue(drawn, "\(shot.name): drawHierarchy returned false")

        let png = try XCTUnwrap(image.pngData(), "\(shot.name): failed to encode PNG")
        let outFile = outDir.appendingPathComponent("\(shot.name).png")
        try png.write(to: outFile, options: .atomic)

        let expectedW = Int((screenSize.width * screenScale).rounded())
        let expectedH = Int((screenSize.height * screenScale).rounded())
        XCTAssertEqual(image.cgImage?.width, expectedW, "\(shot.name) width")
        XCTAssertEqual(image.cgImage?.height, expectedH, "\(shot.name) height")

        let elapsed = String(format: "%.2f", Date().timeIntervalSince(started))
        print("store snapshot \(shot.name): \(expectedW)x\(expectedH) in \(elapsed)s")
    }
}
