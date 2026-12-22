import Combine
import SwiftUI
import UIKit
import UserNotifications

/**
 * The Divine Office on the shared Rust core, set as the web sets it.
 *
 * Launch arguments open a page at a date, for the simulator screenshots:
 * `-page hour -hour lauds -date 2026-03-15`, or `-page home`, `ordo`, `year`, `reminders`,
 * `about`, `find` (`-query`), `feast` (`-feast`);
 * `-today 2026-03-15` fixes today, and `-theme apse` or `-text-size large` choose the look.
 */
@main
struct OfficeApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @StateObject private var model = AppModel.shared

    var body: some Scene {
        WindowGroup {
            // The clock and notifications put away while the app is open, as Books does for reading.
            RootView().environmentObject(model).statusBarHidden()
        }
    }
}

/// Reminders: how a tapped one opens its hour, and how "Remind me in 10 min" puts one off; and the icon's shortcuts.
final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        let center = UNUserNotificationCenter.current()
        center.delegate = self
        ReminderScheduler.register(center)
        ReminderScheduler.registerRefresh()
        // A new zone or a clock set moves the sun's times and the day: the reminders follow at
        // once, as Android's do on TIMEZONE_CHANGED and TIME_SET.
        let changes: [Notification.Name] = [UIApplication.significantTimeChangeNotification, .NSSystemTimeZoneDidChange]
        for name in changes {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { _ in ReminderScheduler.sync() }
        }
        return true
    }

    /// The scene's delegate takes the icon's shortcuts (Shortcuts.swift); SwiftUI keeps the window.
    func application(_ application: UIApplication, configurationForConnecting session: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
        configuration.delegateClass = SceneDelegate.self
        return configuration
    }

    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse, withCompletionHandler completionHandler: @escaping () -> Void) {
        let info = response.notification.request.content.userInfo
        // Each reminder answered moves the schedule on, so one prayed from its notifications
        // without opening the app keeps ringing (Android refills from each reminder as it fires).
        if response.actionIdentifier == ReminderScheduler.snoozeAction {
            // The app may be suspended once the handler is called: the snooze is added first.
            ReminderScheduler.snooze(response.notification) { ReminderScheduler.sync(done: completionHandler) }
            return
        }
        if response.actionIdentifier == UNNotificationDefaultActionIdentifier,
           let hour = info["hour"] as? String,
           let date = (info["date"] as? String).flatMap(CivilDate.parse) {
            AppModel.shared.openedExternally = true
            DispatchQueue.main.async { AppModel.shared.open(.hour(date, hour)) }
        }
        ReminderScheduler.sync(done: completionHandler)
    }

    // A reminder that comes while the app is open still rings and shows.
    func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification, withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        completionHandler([.banner, .list, .sound])
        ReminderScheduler.sync()
    }
}

/// The app on its plaster wall: whichever page is open, under the shared header and menu.
struct RootView: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.colorScheme) private var system
    @Environment(\.dynamicTypeSize) private var dynamicType
    @Environment(\.scenePhase) private var phase
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The way back, kept for a return after iOS has closed the app in the background.
    @SceneStorage("way-back") private var wayBack = ""
    @State private var started = false
    /// The clock, read every minute while the app is in front: a timer to the next hour stops
    /// counting while the phone sleeps, so home could still highlight Sext at Vespers.
    private let minute = Timer.publish(every: 60, on: .main, in: .common).autoconnect()

    /// Where the page's header beam ends, from the top of the space the panels are laid out in.
    private func hung(_ geo: GeometryProxy) -> CGFloat? {
        model.headerFoot.map { $0 - geo.frame(in: .global).minY }
    }

    /// The menu and Settings panels drop a little as they fade in; under Reduce Motion they only
    /// fade, as the web's and Android's lose their travel.
    private var panel: AnyTransition { reduceMotion ? .opacity : .opacity.combined(with: .offset(y: -8)) }

    var body: some View {
        let palette = model.theme.dark(system) ? Palette.apse : Palette.nave
        let visit = Visit(
            page: model.page, form: model.form, dark: palette.dark, today: model.today, active: phase == .active,
            martyrology: model.martyrologyShown(on: model.page), chant: model.chantShown(on: model.page),
            prayed: model.page.prayed(in: model)
        )
        // The header's measures scale with the reader's text, so the panels under it do too.
        let m = Metrics(textSize: model.textSize, dynamicType: dynamicType)
        GeometryReader { geo in
            NavigationStack(path: $model.path) {
                HomePage(date: model.root)
                    .navigationDestination(for: Entry.self) { entry in EntryPage(entry: entry.id) }
            }
            .overlay(alignment: .topTrailing) {
                if model.overlay == .menu && geo.size.width < wideFrom {
                    ZStack(alignment: .topTrailing) {
                        // A tap anywhere else closes the menu; exposed to VoiceOver as a Close
                        // button inside the modal so users are never trapped without Z-scrub.
                        Color.black.opacity(0.001).ignoresSafeArea()
                            .onTapGesture { model.closeOverlay() }
                            .accessibilityElement(children: .ignore)
                            .accessibilityLabel("Close menu")
                            .accessibilityAddTraits(.isButton)
                            .accessibilitySortPriority(0)
                        // Its gilt edge over the beam, as the web's `.site-menu-panel` (its header's
                        // foot less the 4px beam).
                        MenuPanel()
                            .padding(.top, max(0, hung(geo).map { $0 - 4 } ?? m.px(52)))
                            .padding(.horizontal, m.px(gutter))
                            .accessibilitySortPriority(1)
                    }
                    .accessibilityElement(children: .contain)
                    .accessibilityAddTraits(.isModal)
                    .accessibilityAction(.escape) { model.closeOverlay() }
                    .transition(panel)
                }
                if model.overlay == .settings && geo.size.width >= wideFrom {
                    ZStack(alignment: .topTrailing) {
                        Color.black.opacity(0.001).ignoresSafeArea()
                            .onTapGesture { model.closeOverlay() }
                            .accessibilityElement(children: .ignore)
                            .accessibilityLabel("Close settings")
                            .accessibilityAddTraits(.isButton)
                            .accessibilitySortPriority(0)
                        // Under the header's end: the nav shell is held to 68rem and centred.
                        // A little under the beam, as the web's `.settings-prefs` (0.1rem below the header).
                        MenuPanel(prefsOnly: true)
                            .padding(.top, max(0, hung(geo).map { $0 + m.px(1.6) } ?? m.px(52)))
                            .padding(.trailing, max(0, (geo.size.width - m.px(1088)) / 2) + m.px(gutter))
                            .accessibilitySortPriority(1)
                    }
                    .accessibilityElement(children: .contain)
                    .accessibilityAddTraits(.isModal)
                    .accessibilityAction(.escape) { model.closeOverlay() }
                    .transition(panel)
                }
            }
            // Tempo's settle: a panel comes in 160ms and leaves faster, in 120.
            .animation(model.overlay == .none ? Tempo.settleOut.animation : Tempo.settleIn.animation, value: model.overlay)
            // The menu belongs to the narrow screen and Settings to the wide one: neither survives
            // a rotation or resize across the breakpoint, to come back later unasked.
            // (A width of zero is the geometry before its first layout, not a side.)
            .onChange(of: geo.size.width > 0 ? geo.size.width >= wideFrom : nil) { was, _ in
                if was != nil { model.closeOverlay() }
            }
            .environment(\.wide, geo.size.width >= wideFrom)
        }
        .environment(\.palette, palette)
        // The page's season for the chrome over it (the menu); a home or an hour sets its own within.
        .environment(\.ornament, Ornament.of(palette, season: model.season))
        .environment(\.metrics, m)
        .background(palette.bg.ignoresSafeArea())
        .tint(palette.accent)
        .preferredColorScheme(model.theme.scheme)
        .onAppear {
            guard !started else { return }
            started = true
            if model.launchPage == nil && !model.openFromLaunch() && !model.openedExternally && !wayBack.isEmpty { model.restore(wayBack) }
        }
        .onChange(of: model.saved) { _, saved in wayBack = saved }
        .onChange(of: phase, initial: true) { _, now in
            if now == .active { EasterReturn.remember(.of(Date())) }
        }
        // The page shown counts in the day's usage whenever it, how it is read (Prime's
        // Martyrology and an hour's chant notation included), or the day changes while the app is in front; each once a day
        // (Usage.swift).
        .onChange(of: visit, initial: true) { _, v in
            guard v.active, let event = v.page.usageEvent else { return }
            Usage.shared.record(
                event, dark: v.dark, form: v.form, martyrology: v.martyrology, chant: v.chant, prayed: v.prayed,
                reminders: ReminderStore.load().on
            )
        }
        .onReceive(minute) { _ in
            if phase == .active { model.refreshToday(seen: true) }
        }
        .onChange(of: phase) { _, now in
            guard now == .active else { return }
            model.refreshToday()
            // Every visit keeps the reminders running ahead; following the sun, the place is read
            // again and the reminders rescheduled from it once it comes.
            ReminderScheduler.sync()
            ReminderScheduler.scheduleRefresh()
            PhoneLocation.shared.refresh()
        }
    }
}

/**
 * A visit's page, read from the way back as it is now: a page of the same kind replacing it
 * changes it here, in place.
 */
private struct EntryPage: View {
    let entry: Int
    @EnvironmentObject private var model: AppModel

    var body: some View {
        Group {
            switch model.page(of: entry) {
            case let .home(d)?: HomePage(date: d)
            case let .hour(d, h)?: HourPage(date: d, hour: h)
            case let .ordo(y, m, d)?: OrdoPage(year: y, month: m, day: d)
            case let .year(y)?: YearPage(year: y)
            case .reminders?: RemindersPage()
            case .about?: AboutPage()
            case let .find(q)?: FindPage(query: q)
            case let .feast(id)?: FeastPage(id: id, entry: entry)
            // Gone from the way back, while the stack lets it go.
            case nil: Color.clear
            }
        }
        .accessibilityAction(.escape) {
            if !model.path.isEmpty { model.path.removeLast() }
        }
    }
}

/// What the day's usage count reads: the page, how it is read, the day, and whether the app is in front.
private struct Visit: Equatable {
    let page: Page
    let form: String
    let dark: Bool
    let today: CivilDate
    let active: Bool
    /// At Prime, whether its Martyrology was shown, once composed.
    let martyrology: Bool?
    /// On an hour with a score, whether its notation was shown, once composed.
    let chant: Bool?
    /// On an hour, whether it is marked prayed: the mark says so in the day's usage.
    let prayed: Bool
}

private extension Page {
    func prayed(in model: AppModel) -> Bool {
        if case let .hour(date, hour) = self { return model.hoursPrayed(on: date).contains(hour) }
        return false
    }
}

/// The pages hide the navigation bar, as the web has none; the edge swipe back stays.
extension UINavigationController: @retroactive UIGestureRecognizerDelegate {
    override open func viewDidLoad() {
        super.viewDidLoad()
        interactivePopGestureRecognizer?.delegate = self
    }

    public func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
        viewControllers.count > 1
    }
}
