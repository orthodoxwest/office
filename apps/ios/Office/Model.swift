import SwiftUI
import UIKit

/// The engine, loaded once per process: the app, its reminders and their background refresh share it.
enum Office {
    static let core: Result<OfficeCore, Error> = Result { try OfficeCore() }
}

/// The prayer forms: value, the control's label, and the chooser's phrase, as the web's.
let prayerForms: [(value: String, label: String, phrase: String)] =
    prayerFormChoices().map { (value: $0.value, label: $0.label, phrase: $0.phrase) }

/// Capitalizes an hour's name: "lauds" → "Lauds".
func hourLabel(_ hour: String) -> String { hour.prefix(1).uppercased() + hour.dropFirst() }

/// The civil calendar the Office counts in: Gregorian, in the phone's time zone, named in English.
let civil: Calendar = {
    var c = Calendar(identifier: .gregorian)
    c.locale = Locale(identifier: "en_US_POSIX")
    return c
}()

extension CivilDate {
    static func of(_ date: Date) -> CivilDate {
        let parts = civil.dateComponents([.year, .month, .day], from: date)
        return CivilDate(year: Int32(parts.year ?? 2026), month: Int32(parts.month ?? 1), day: Int32(parts.day ?? 1))
    }

    /// "2026-03-15".
    static func parse(_ s: String) -> CivilDate? {
        let f = s.split(separator: "-").compactMap { Int32($0) }
        guard f.count == 3, (1...12).contains(f[1]), (1...31).contains(f[2]) else { return nil }
        return CivilDate(year: f[0], month: f[1], day: f[2])
    }

    /// Noon on this day, clear of any time-zone edge.
    var date: Date {
        civil.date(from: DateComponents(year: Int(year), month: Int(month), day: Int(day), hour: 12)) ?? Date()
    }

    func adding(days: Int) -> CivilDate { .of(civil.date(byAdding: .day, value: days, to: date) ?? date) }

    /// 1 for Sunday through 7 for Saturday.
    var weekday: Int { civil.component(.weekday, from: date) }

    var iso: String { String(format: "%04d-%02d-%02d", year, month, day) }
}

/// The month's name: 3 → "March".
func monthName(_ month: Int) -> String { DateFormatter.english.monthSymbols[(month - 1 + 12) % 12] }
func monthShort(_ month: Int) -> String { DateFormatter.english.shortMonthSymbols[(month - 1 + 12) % 12] }

extension DateFormatter {
    static let english: DateFormatter = {
        let f = DateFormatter()
        f.calendar = civil
        f.locale = Locale(identifier: "en_US")
        return f
    }()
}

/// A day as VoiceOver says it in the picker and the ordo: "Sunday, March 15, today".
func spokenDay(_ day: CivilDate, today: CivilDate) -> String {
    let f = DateFormatter()
    f.calendar = civil
    f.locale = Locale(identifier: "en_US")
    f.dateFormat = "EEEE, MMMM d"
    return f.string(from: day.date) + (day == today ? ", today" : "")
}

/**
 * The app's pages, as the web's routes: home for a day, an hour of a day, a month of the ordo
 * (brought to `day` when one is asked for, as the web's #d-date), a year's frontispiece, the
 * reminders, About the Office, the search for a feast, and a feast's page.
 */
enum Page: Hashable {
    case home(CivilDate)
    case hour(CivilDate, String)
    case ordo(year: Int, month: Int, day: Int)
    case year(Int)
    case reminders
    case about
    case find(String)
    case feast(String)

    /// Pages of one kind replace each other, as following a link does; another kind goes on top.
    var kind: Int {
        switch self {
        case .home: return 0
        case .hour: return 1
        case .ordo: return 2
        case .year: return 3
        case .reminders: return 4
        case .about: return 5
        case .find: return 6
        case .feast: return 7
        }
    }

    /// Where `next`, of the same kind, stands after this page in time: later, earlier, or neither.
    func step(to next: Page) -> Motion {
        let way: Int
        switch (self, next) {
        case let (.hour(a, h), .hour(b, k)):
            let hours = hourNames()
            way = a == b ? order(hours.firstIndex(of: h) ?? 0, hours.firstIndex(of: k) ?? 0) : a.compare(b)
        case let (.home(a), .home(b)): way = a.compare(b)
        case let (.ordo(y, m, _), .ordo(z, n, _)): way = order(y * 12 + m, z * 12 + n)
        case let (.year(a), .year(b)): way = order(a, b)
        default: way = 0
        }
        return way < 0 ? .next : way > 0 ? .previous : .fade
    }

    /// A page as saved state writes it: "hour 2026-03-15 vespers".
    var encoded: String {
        switch self {
        case let .home(d): return "home \(d.iso)"
        case let .hour(d, h): return "hour \(d.iso) \(h)"
        case let .ordo(y, m, d): return "ordo \(y) \(m) \(d)"
        case let .year(y): return "year \(y)"
        case .reminders: return "reminders"
        case .about: return "about"
        case let .find(q): return "find \(q)"
        case let .feast(id): return "feast \(id)"
        }
    }

    static func decode(_ s: String) -> Page? {
        // A query keeps its own spaces.
        if s.hasPrefix("find ") { return .find(String(s.dropFirst(5))) }
        let f = s.split(separator: " ").map(String.init)
        switch f.first {
        case "home": return f.count > 1 ? CivilDate.parse(f[1]).map(Page.home) : nil
        case "hour":
            guard f.count > 2, let d = CivilDate.parse(f[1]), hourNames().contains(f[2]) else { return nil }
            return .hour(d, f[2])
        case "ordo":
            guard f.count > 2, let y = Int(f[1]), let m = Int(f[2]), (1...12).contains(m) else { return nil }
            return .ordo(year: y, month: m, day: f.count > 3 ? Int(f[3]) ?? 0 : 0)
        case "year": return f.count > 1 ? Int(f[1]).map(Page.year) : nil
        case "reminders": return .reminders
        case "about": return .about
        case "feast": return f.count > 1 ? .feast(f[1]) : nil
        default: return nil
        }
    }
}

/// -1, 0 or 1 as `a` comes before, with or after `b`.
private func order<T: Comparable>(_ a: T, _ b: T) -> Int { a < b ? -1 : a > b ? 1 : 0 }

extension CivilDate {
    /// -1, 0 or 1 as this day falls before, on or after `other`.
    func compare(_ other: CivilDate) -> Int {
        self == other ? 0 : (year, month, day) < (other.year, other.month, other.day) ? -1 : 1
    }
}

/**
 * How a page replaced in place moves: to the next or previous of its kind (an hour, a day, a
 * month), or with no order between them, a fade. Going deeper and back are the navigation
 * stack's own slide.
 */
enum Motion { case next, previous, fade }

/**
 * The header's overlay, at most one open at a time: the menu on a narrow screen, the wide
 * header's Settings on a wide one. A tap outside, the escape scrub, any move to another page
 * and crossing the breakpoint all close it. The web holds the same three states (app.js) and
 * so does Android (Chrome.kt).
 */
enum Overlay { case none, menu, settings }

/**
 * One place on the way back. While a page of the same kind replaces its page it stays the same
 * visit to the navigation stack, so the screen changes in place rather than pushing.
 */
struct Entry: Hashable {
    let id: Int
    var page: Page

    static func == (a: Entry, b: Entry) -> Bool { a.id == b.id }
    func hash(into h: inout Hasher) { h.combine(id) }
}

/**
 * What is shown and the reader's remembered choices. The way back is a navigation stack over
 * home, so the edge swipe and the pages' own links both walk it.
 */
final class AppModel: ObservableObject {
    static let shared = AppModel()

    /// Home comes into the light once a launch, on the wall the launch screen showed (`Loaded`).
    let homeArrival = Arrival()

    /// Home's day; another one ends the crown's play, if one is under way.
    @Published var root: CivilDate {
        didSet {
            if root != oldValue { CrownPlayer.shared.cut() }
        }
    }
    /// Every move to another visit, the edge swipe's included, puts the header's overlay away; a
    /// page changed in place (the search's words) does not, as on Android. Any move ends the
    /// crown's play.
    @Published var path: [Entry] = [] {
        didSet {
            if path.last?.id != oldValue.last?.id {
                overlay = .none
                headerFoot = nil
            }
            if path.map(\.id) != oldValue.map(\.id) || path.map(\.page) != oldValue.map(\.page) { CrownPlayer.shared.cut() }
        }
    }
    /// How the page replaced in place last moves, and the page it moved to.
    @Published private(set) var step: (to: Page, motion: Motion)?
    /// Opening an overlay settles the page so the menu shows the saved theme immediately.
    @Published private(set) var overlay = Overlay.none {
        didSet {
            if overlay != .none { CrownPlayer.shared.cut() }
        }
    }
    /// The foot of the header beam the menu or Settings hangs from, in the window's space: the
    /// page's own header, measured, wherever the band above it or the page's scroll leaves it.
    @Published private(set) var headerFoot: CGFloat?
    /// Whether a frontispiece has laid the year's course in yet: once a launch, as the web's once
    /// a session. Not published: it only answers whether the next stroke runs.
    var courseLaid = false
    @Published private(set) var form: String
    @Published private(set) var theme: ThemeChoice
    @Published private(set) var textSize: TextSize
    /// Whether Prime reads the next day's Martyrology; off by default.
    @Published private(set) var martyrology: Bool
    /// Whether a scored hymn or Marian antiphon shows its score in place of its words; off by default.
    @Published private(set) var chant: Bool
    /// Whether any text has a score, so the menu offers the Chant setting (as the web's `chant` global).
    let offersChant: Bool = (try? Office.core.get().offersChant()) ?? false
    /// What each hour composed on the way back shows, for the usage beacon: whether its Martyrology
    /// was shown and whether its scores were (nil: it had none to show).
    @Published private(set) var hourShows: [Page: HourShows] = [:]
    /// The ornament season of each home or hour composed on the way back, which retints the
    /// gilding of the chrome over it (the menu's painted line), as the page's own.
    @Published private(set) var seasons: [Page: String] = [:]
    /// Today, read again whenever the app comes forward; a screenshot run can fix it.
    @Published private(set) var today: CivilDate
    /// The hour of the clock, which chooses home's invitation; a screenshot run can fix it (`-clock 9`).
    @Published private(set) var clockHour: Int
    /// The hours prayed, for home's marks, as the web's `office-prayed`: "2026-10-07/lauds", kept
    /// on this device a week.
    @Published private(set) var prayed: Set<String>
    /// Optional hour anchor ("psalm", "hymn", "score") for in-process `SnapshotTests`.
    var snapshotAnchor: String?

    private let defaults: UserDefaults
    private let pinnedToday: CivilDate?
    /// The hour `-clock` or an in-process snapshot fixes, so screenshots show a fixed invitation.
    private let pinnedClock: Int?
    private var nextEntry = 1

    let hours: [String] = hourNames()

    init() {
        let d = UserDefaults.standard
        defaults = d
        pinnedToday = d.string(forKey: "today").flatMap(CivilDate.parse)
        pinnedClock = d.object(forKey: "clock") == nil ? nil : min(max(d.integer(forKey: "clock"), 0), 23)
        let now = pinnedToday ?? .of(Date())
        today = now
        root = now
        clockHour = pinnedClock ?? civil.component(.hour, from: Date())
        form = d.string(forKey: "form").flatMap { f in prayerForms.contains { $0.value == f } ? f : nil } ?? "private"
        theme = d.string(forKey: "theme").flatMap(ThemeChoice.init(rawValue:)) ?? .system
        textSize = d.string(forKey: "text-size").flatMap(TextSize.init(rawValue:)) ?? .standard
        martyrology = d.bool(forKey: "martyrology")
        chant = d.bool(forKey: "chant")
        prayed = Set(d.stringArray(forKey: "prayed") ?? [])
    }

    /// Isolated model for in-process `SnapshotTests`: fixed day/clock/page with no UserDefaults bleed.
    init(
        snapshotToday: CivilDate,
        date: CivilDate,
        clockHour: Int,
        page: Page,
        theme: ThemeChoice,
        chant: Bool = false,
        overlay: Overlay = .none,
        anchor: String? = nil,
        defaults: UserDefaults
    ) {
        self.defaults = defaults
        pinnedToday = snapshotToday
        pinnedClock = clockHour
        today = snapshotToday
        root = date
        self.clockHour = clockHour
        form = "private"
        self.theme = theme
        textSize = .standard
        martyrology = false
        self.chant = chant
        prayed = []
        snapshotAnchor = anchor
        // Skip first-launch fade and year-course intro animation during deterministic captures.
        _ = homeArrival.take()
        courseLaid = true
        if case let .home(d) = page {
            root = d
            path = []
        } else {
            path = [Entry(id: 1, page: page)]
            nextEntry = 2
        }
        self.overlay = overlay
        launchPage = page
    }

    /// The hours prayed on `date`.
    func hoursPrayed(on date: CivilDate) -> Set<String> {
        Set(prayed.filter { $0.hasPrefix(date.iso + "/") }.map { String($0.dropFirst(date.iso.count + 1)) })
    }

    /// Marks `hour` of `date` prayed, letting marks older than a week go.
    func markPrayed(_ date: CivilDate, _ hour: String) {
        let oldest = CivilDate.of(Date()).adding(days: -7)
        var kept = prayed.filter { CivilDate.parse(String($0.prefix(10))).map { $0.compare(oldest) >= 0 } ?? false }
        kept.insert("\(date.iso)/\(hour)")
        prayed = kept
        defaults.set(Array(kept).sorted(), forKey: "prayed")
    }

    /// The page shown.
    var page: Page { path.last?.page ?? .home(root) }

    /// The pages over home, on the way back.
    var pages: [Page] { path.map(\.page) }

    /// The page a visit on the way back shows now.
    func page(of entry: Int) -> Page? { path.first { $0.id == entry }?.page }

    /// How a page coming in place moves: as it was opened, or after any other change, a fade.
    func motion(to page: Page) -> Motion { step.flatMap { $0.to == page ? $0.motion : nil } ?? .fade }

    private func visits(_ pages: [Page]) -> [Entry] {
        pages.map { page in
            defer { nextEntry += 1 }
            return Entry(id: nextEntry, page: page)
        }
    }

    /// Opens `shown` if another overlay or none is open, and closes it if it is.
    func toggle(_ shown: Overlay) {
        overlay = overlay == shown ? .none : shown
        if overlay == .none { headerFoot = nil }
    }

    /// Hangs the header's overlay from a header whose beam ends at `y` in the window.
    func hang(from y: CGFloat) {
        if headerFoot != y { headerFoot = y }
    }

    /// Closes the header's overlay.
    func closeOverlay() {
        overlay = .none
        headerFoot = nil
    }

    /// Opens `next` over the current page; a page of the same kind replaces it, as a link would.
    func open(_ next: Page) {
        // Also when `next` is the page shown, which leaves `path` as it is.
        overlay = .none
        headerFoot = nil
        if next == page { return }
        if next.kind == page.kind {
            // Replaced in place, as a link is followed: the same visit, so no push; the page
            // itself moves to the next or previous of its kind once composed.
            step = (next, page.step(to: next))
            if path.isEmpty, case let .home(d) = next { root = d } else { path[path.count - 1].page = next }
        } else {
            path += visits([next])
        }
    }

    /**
     * A day chosen in the ordo's month: its visit is brought to that day, so a return to it (Back,
     * or the way back after iOS has closed the app) opens at the day chosen, as the web's Back and
     * its menu's Ordo do. The month stays the same page: nothing is composed or moved.
     */
    func choseInOrdo(_ date: CivilDate) {
        guard case let .ordo(y, m, _)? = path.last?.page, y == Int(date.year), m == Int(date.month) else { return }
        path[path.count - 1].page = .ordo(year: y, month: m, day: Int(date.day))
    }

    /// The search's words changed: the search page takes them in place, with no move between pages.
    func search(_ query: String) {
        guard case let .find(q)? = path.last?.page, q != query else { return }
        step = nil
        path[path.count - 1].page = .find(query)
    }

    /**
     * The way from a feast page to the search: back to the search the reader came from, with its
     * words and results, or else a new one.
     */
    func findAgain() {
        if path.count > 1, case .find = path[path.count - 2].page {
            path.removeLast()
        } else {
            open(.find(""))
        }
    }

    /**
     * The name of a feast page's way back to the page under its visit `entry` (the web's
     * `back_link`): "Today" or "November 10" for a day's page, "Lauds" or "Lauds, November 10"
     * for an hour's, "Ordo, November 2026" for the ordo's month, or nil for the search or
     * anything else, whose way back is the search.
     */
    func feastBack(_ entry: Int) -> String? {
        guard let at = path.firstIndex(where: { $0.id == entry }) else { return nil }
        let under: Page = at == 0 ? .home(root) : path[at - 1].page
        switch under {
        case let .home(d): return feastBackToDay(date: d, today: today)
        case let .ordo(y, m, _): return feastBackToOrdo(date: CivilDate(year: Int32(y), month: Int32(m), day: 1))
        case let .year(y): return feastBackToOrdoYear(year: Int32(y))
        case let .hour(d, h): return feastBackToHour(hour: h, date: d, today: today)
        default: return nil
        }
    }

    /// Back from the visit `entry` to the page under it, as the edge swipe goes.
    func back(from entry: Int) {
        guard path.last?.id == entry else { return }
        headerFoot = nil
        path.removeLast()
    }

    /// Home for today, clearing the way back, as the brand link does.
    func goHome() {
        step = nil
        // Also from home itself, where `path` stays empty.
        overlay = .none
        headerFoot = nil
        root = today
        path = []
    }

    func chooseForm(_ value: String) {
        step = nil
        form = value
        defaults.set(value, forKey: "form")
    }

    /// The menu's Theme row: the later word, so the crown's play, if one is under way, ends first.
    func chooseTheme(_ value: ThemeChoice) {
        CrownPlayer.shared.cut()
        turnTheme(value)
    }

    /// The menu saves and shows the choice together. The crown saves it at the tap and
    /// changes the system bars and text as the light passes through twilight.
    func turnTheme(_ value: ThemeChoice) {
        saveTheme(value)
        showTheme(value)
    }

    func saveTheme(_ value: ThemeChoice) {
        defaults.set(value.rawValue, forKey: "theme")
    }

    func showTheme(_ value: ThemeChoice) {
        theme = value
    }

    func chooseTextSize(_ value: TextSize) {
        textSize = value
        defaults.set(value.rawValue, forKey: "text-size")
    }

    func chooseMartyrology(_ value: Bool) {
        step = nil
        martyrology = value
        defaults.set(value, forKey: "martyrology")
    }

    func chooseChant(_ value: Bool) {
        step = nil
        chant = value
        defaults.set(value, forKey: "chant")
    }

    /// Notes what an hour page shows, once composed: at Prime, whether its Martyrology was shown,
    /// and whether its scores were.
    func composed(_ view: HourView, page: Page) {
        let kept = Set(pages)
        var now = hourShows.filter { kept.contains($0.key) }
        now[page] = HourShows(martyrology: view.martyrology, chant: view.chant)
        if now != hourShows { hourShows = now }
    }

    /// The ornament season of the page shown: its own once composed, else none.
    var season: String { seasons[page] ?? "" }

    /// Notes a composed page's ornament season, letting go of pages no longer on the way back.
    func composed(season: String, page: Page) {
        let kept = Set([Page.home(root)] + pages)
        var now = seasons.filter { kept.contains($0.key) }
        now[page] = season
        if now != seasons { seasons = now }
    }

    /// Whether `page` showed its Martyrology: nil unless it is a Prime composed, with a reading.
    func martyrologyShown(on page: Page) -> Bool? { hourShows[page]?.martyrology }

    /// Whether `page` showed its scores: nil unless it is an hour composed, with a score.
    func chantShown(on page: Page) -> Bool? { hourShows[page]?.chant }

    /// Whether the clock's last turn of the hour was seen happening, on a minute's tick while the
    /// app was in front with home (the stack's root) showing, rather than found on coming forward
    /// or on going back to home: home's light moves only for a turn seen (`HourLightPass`), and a
    /// return is simply drawn as it now is. Home under another page composes again only when it
    /// shows again, so a turn seen on that page must not count.
    private(set) var hourSeenTurning = false

    /// Called when the app comes forward, and every minute while it is in front (`seen`): the hour
    /// or the date may have turned since home was composed.
    func refreshToday(seen: Bool = false) {
        let date = Date()
        let hour = pinnedClock ?? civil.component(.hour, from: date)
        if hour != clockHour {
            step = nil
            // A tick a minute apart finds the turn within its first minute; one later (a timer
            // catching up as the app comes forward) found it, rather than saw it.
            hourSeenTurning = seen && path.isEmpty && civil.component(.minute, from: date) == 0
            clockHour = hour
        }
        let now = pinnedToday ?? .of(Date())
        guard now != today else { return }
        step = nil
        // Home that was showing today moves on with it.
        if root == today && path.isEmpty { root = now }
        today = now
    }

    /// The way back as saved state writes it, one page a line, for a return after iOS has closed the app.
    var saved: String {
        ([Page.home(root)] + pages).map(\.encoded).joined(separator: "\n")
    }

    /// A reminder or an icon shortcut opened a page: a launch then leaves the way back unrestored,
    /// so the page is not replaced by it, as Android's intent is not.
    var openedExternally = false

    func restore(_ saved: String) {
        let pages = saved.split(separator: "\n").compactMap { Page.decode(String($0)) }
        guard case let .home(d)? = pages.first else { return }
        root = d
        path = visits(Array(pages.dropFirst()))
    }

    /// The page a launch's `-page` opened, which marks itself drawn for the screenshots (`ScreenshotReady`).
    @Published private(set) var launchPage: Page?

    /**
     * What the launch asked for, for the simulator screenshots: `-page hour -hour lauds
     * -date 2026-03-15` (or home, ordo, year, reminders, about; find with `-query`, feast with
     * `-feast`), with `-today` fixing today and `-clock 9` the hour of the clock.
     */
    func openFromLaunch() -> Bool {
        let d = UserDefaults.standard
        guard let name = d.string(forKey: "page") else { return false }
        let date = d.string(forKey: "date").flatMap(CivilDate.parse) ?? today
        root = date
        switch name {
        case "hour": path = visits([.hour(date, d.string(forKey: "hour") ?? currentOffice(clockHour: 9).hour)])
        // `-day YES` brings the date's day under the pinned month heading, as a link to a day does.
        case "ordo": path = visits([.ordo(year: Int(date.year), month: Int(date.month), day: d.bool(forKey: "day") ? Int(date.day) : 0)])
        case "year": path = visits([.year(Int(date.year))])
        case "reminders": path = visits([.reminders])
        case "about": path = visits([.about])
        case "find": path = visits([.find(d.string(forKey: "query") ?? "")])
        case "feast": path = visits([.feast(d.string(forKey: "feast") ?? "st-benedict")])
        default: path = []
        }
        // `-settings YES` opens the wide header's Settings, and `-menu YES` the phone's menu, for their screenshots.
        overlay = d.bool(forKey: "settings") ? .settings : d.bool(forKey: "menu") ? .menu : .none
        launchPage = page
        return true
    }
}

/// What a composed hour shows that the usage beacon reports (nil: nothing of the kind to show).
struct HourShows: Equatable {
    let martyrology: Bool?
    let chant: Bool?
}
