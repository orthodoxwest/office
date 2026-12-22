package org.orthodoxwest.office

import android.app.Application
import android.app.AlarmManager
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.viewModelScope
import java.time.LocalDate
import java.time.LocalDateTime
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.orthodoxwest.office.core.CivilDate
import org.orthodoxwest.office.core.CourseMonthView
import org.orthodoxwest.office.core.FeastPageView
import org.orthodoxwest.office.core.FindView
import org.orthodoxwest.office.core.HomeView
import org.orthodoxwest.office.core.HourView
import org.orthodoxwest.office.core.OrdoMonthView
import org.orthodoxwest.office.core.UsageEvent
import org.orthodoxwest.office.core.aboutNewcomer
import org.orthodoxwest.office.core.failureWords
import org.orthodoxwest.office.core.hourNames
import org.orthodoxwest.office.core.prayerFormChoices

/** The prayer forms: value, the control's label, and the chooser's phrase, as the web's. */
val PRAYER_FORMS: List<Triple<String, String, String>> by lazy {
    prayerFormChoices().map { Triple(it.value, it.label, it.phrase) }
}

/** Capitalizes an hour's name: "lauds" → "Lauds". */
fun hourLabel(hour: String): String = hour.replaceFirstChar { it.titlecase() }

fun CivilDate.toLocalDate(): LocalDate = LocalDate.of(year, month, day)
fun LocalDate.toCivil(): CivilDate = CivilDate(year, monthValue, dayOfMonth)

/**
 * The app's pages, as the web's routes: home for a day, an hour of a day, a month of the ordo
 * (brought to `day` when one is asked for, as the web's #d-date), a year's frontispiece, the
 * reminders, About the Office, the search for a feast, and a feast's page.
 */
sealed interface Page {
    data class Home(val date: LocalDate) : Page
    data class Hour(val date: LocalDate, val hour: String) : Page
    data class Ordo(val year: Int, val month: Int, val day: Int = 0) : Page
    data class Year(val year: Int) : Page
    data object Reminders : Page
    data object About : Page
    data class Find(val query: String) : Page
    data class Feast(val id: String) : Page
}

/** A page as saved state writes it: "hour 2026-03-15 vespers". */
fun Page.encode(): String = when (this) {
    is Page.Home -> "home $date"
    is Page.Hour -> "hour $date $hour"
    is Page.Ordo -> "ordo $year $month $day"
    is Page.Year -> "year $year"
    Page.Reminders -> "reminders"
    Page.About -> "about"
    is Page.Find -> "find $query"
    is Page.Feast -> "feast $id"
}

fun decodePage(s: String): Page? = runCatching {
    // A query keeps its own spaces.
    if (s.startsWith("find ")) return@runCatching Page.Find(s.removePrefix("find "))
    val f = s.split(" ")
    when (f[0]) {
        "home" -> Page.Home(LocalDate.parse(f[1]))
        "hour" -> Page.Hour(LocalDate.parse(f[1]), f[2]).takeIf { it.hour in hourNames() }
        "ordo" -> Page.Ordo(f[1].toInt(), f[2].toInt(), f.getOrNull(3)?.toInt() ?: 0)
        "year" -> Page.Year(f[1].toInt())
        "reminders" -> Page.Reminders
        "about" -> Page.About
        "feast" -> Page.Feast(f[1])
        else -> null
    }
}.getOrNull()

/** One place on the way back: its page, and an id no other visit shares, which keys its scroll position. */
data class Entry(val id: Long, val page: Page)

/** A page's composed content, ready to draw. */
sealed interface Content {
    /** `seen`: composed for a turn of the hour seen while home was in front, so its light moves. */
    data class Home(val view: HomeView, val seen: Boolean = false) : Content
    data class Hour(val view: HourView) : Content
    data class Ordo(val view: OrdoMonthView) : Content
    data class Find(val view: FindView) : Content
    data class Feast(val view: FeastPageView) : Content

    /** The year's frontispiece: the year's course under its month strip; the rest is arithmetic. */
    data class Year(val course: List<CourseMonthView>) : Content

    /** The reminders and About, drawn from the page itself. */
    data object Drawn : Content
    /**
     * A page that could not be shown, in the reader's words (`failureWords`): its [title], and
     * what failed. The engine's own words go to the log. An empty [title] is a plain message.
     */
    data class Failed(val message: String, val title: String = "") : Content
}

/** A feast's page asked for an id the engine does not know. */
private class MissingFeast(id: String) : Exception("no feast $id")

/** A visit with its content ready: what the screen shows. */
data class Shown(val entry: Entry, val content: Content)

/**
 * How the screen moves to the page shown: deeper, or back; to the next or previous of the same
 * kind (an hour, a day, a month); or, with no order between them, a fade.
 */
enum class Motion { FORWARD, BACK, NEXT, PREVIOUS, FADE }

/** Where `next` stands after `page` of the same kind, in time: later, earlier, or neither. */
fun stepBetween(page: Page, next: Page): Motion {
    val order = when {
        page is Page.Hour && next is Page.Hour ->
            compareValuesBy(page, next, { it.date }, { hourNames().indexOf(it.hour) })
        page is Page.Home && next is Page.Home -> page.date.compareTo(next.date)
        page is Page.Ordo && next is Page.Ordo -> compareValuesBy(page, next, { it.year }, { it.month })
        page is Page.Year && next is Page.Year -> page.year.compareTo(next.year)
        else -> 0
    }
    return when {
        order < 0 -> Motion.NEXT
        order > 0 -> Motion.PREVIOUS
        else -> Motion.FADE
    }
}

/** What is shown, the reader's remembered choices, and the composed content once ready. */
class OfficeViewModel(app: Application, private val saved: SavedStateHandle) : AndroidViewModel(app) {
    private val prefs = app.getSharedPreferences("office", Context.MODE_PRIVATE)

    // Parsing the corpus takes a moment; it starts at once, off the main thread. The alarms share it.
    private val core = viewModelScope.async(Dispatchers.Default) { Office.core }
    private val reminderStore = ReminderStore(app)
    private val usage = Usage(prefs, enabled = Usage.counts(app), installed = Usage.installedAt(app))
    private var loading: Job? = null

    val hours: List<String> = hourNames()

    /**
     * The pages behind the current one, for Back. Kept in saved state, so a return after Android
     * has closed the app in the background lands where the reader was.
     */
    private val stack = mutableStateListOf<Entry>().apply {
        saved.get<ArrayList<String>>(STACK)?.forEach { line ->
            val id = line.substringBefore('|').toLongOrNull() ?: return@forEach
            decodePage(line.substringAfter('|'))?.let { add(Entry(id, it)) }
        }
        if (isEmpty()) add(Entry(0, Page.Home(LocalDate.now())))
    }
    private var nextId = stack.maxOf { it.id } + 1
    val entry: Entry get() = stack.last()
    val entries: List<Entry> get() = stack
    val page: Page get() = entry.page
    val canGoBack: Boolean get() = stack.size > 1

    var form: String by mutableStateOf(prefs.getString("form", "private") ?: "private")
        private set
    var theme: ThemeChoice by mutableStateOf(ThemeChoice.saved(app))
        private set
    var textSize: TextSize by mutableStateOf(enumValueOrDefault(prefs.getString("text-size", null), TextSize.DEFAULT))
        private set
    /** Whether Prime reads the next day's Martyrology; off by default. */
    var martyrology: Boolean by mutableStateOf(prefs.getBoolean("martyrology", false))
        private set
    /** Whether a scored hymn or Marian antiphon shows its score in place of its words; off by default. */
    var chant: Boolean by mutableStateOf(prefs.getBoolean("chant", false))
        private set
    /** Whether any text has a score, so the menu offers the Chant setting (as the web's `chant` global). */
    var offersChant: Boolean by mutableStateOf(false)
        private set

    /**
     * Each visit on the way back with its content, once composed: the page shown keeps the
     * screen until the next is ready, and Back has the page behind at hand to reveal.
     */
    private val contents = mutableStateMapOf<Long, Content>()

    /** The visit on screen: the current one once its content is ready, until then the one before. */
    var shown: Shown? by mutableStateOf(null)
        private set

    /** How the screen moves to the next page shown. */
    var motion: Motion by mutableStateOf(Motion.FADE)
        private set

    /** The page behind the current one, ready to draw, for the back gesture to reveal. */
    val behind: Shown?
        get() = stack.getOrNull(stack.lastIndex - 1)?.let { e -> contents[e.id]?.let { Shown(e, it) } }

    var reminders: ReminderSettings by mutableStateOf(reminderStore.load())
        private set
    var reminderStatus: ReminderStatus by mutableStateOf(ReminderStatus(notificationsAllowed = true, exactAllowed = true))
        private set

    val today: LocalDate get() = LocalDate.now()

    /**
     * Whether home offers the introduction: the reader's first week, counted from the day Usage
     * keeps as the app's first. Asked again each time home is composed, so it ends on its day.
     */
    var newcomer: Boolean by mutableStateOf(false)
        private set

    /** The day and clock hour home was last composed at: its highlighted hour and invitation are theirs. */
    private var homeClock: Pair<LocalDate, Int>? = null

    /** Whether the app is in front (MainActivity's resume to its pause). */
    var inFront by mutableStateOf(false)

    /** Whether the home being composed is for a turn of the hour seen happening (`Content.Home.seen`). */
    private var hourSeenTurning = false

    /**
     * The clock hour (0–23) at the last minute's check: About's table lights it and its foot invites
     * to it, as home does, and both move on when it turns.
     */
    var clockHour: Int by mutableStateOf(LocalDateTime.now().hour)
        private set

    /** The day the search or a feast page was last made on: their years and next keeping follow it. */
    private var feastDay: LocalDate? = null

    init {
        load()
        // An hour marked prayed says so in the day's usage.
        viewModelScope.launch { snapshotFlow { Prayed.version }.drop(1).collect { countVisit() } }
        // Checked in steps of a minute rather than awaited as one delay to the next hour: a delay
        // stops counting while the phone sleeps, and a return is not always announced.
        viewModelScope.launch {
            while (true) {
                delay(60_000)
                refreshClock(seen = inFront)
            }
        }
    }

    /**
     * Home composed again once the clock has passed into another hour or day, so a home opened at
     * Sext doesn't still highlight Sext at Vespers; today's home moves on to the new day. The search
     * and a feast page are made again on a new day, whose years and next keeping follow it. About
     * follows [clockHour]. Called every minute (`seen` while the app is in front, when home's light
     * may move with the hour) and on every return to the app, which shows the new hour at once.
     */
    fun refreshClock(seen: Boolean = false) {
        LocalDateTime.now().hour.let { if (it != clockHour) clockHour = it }
        feastDay?.let { if (it != today) return load() }
        val shownAt = homeClock ?: return
        val home = page as? Page.Home ?: return
        val now = LocalDateTime.now()
        if (shownAt == now.toLocalDate() to now.hour) return
        if (home.date == shownAt.first && now.toLocalDate() != shownAt.first) {
            stack[stack.lastIndex] = Entry(entry.id, Page.Home(now.toLocalDate()))
            saved[STACK] = ArrayList(stack.map { "${it.id}|${it.page.encode()}" })
        }
        // A home moved on to a new day is a new page, not the same one's light moving.
        // A tick a minute apart finds the turn within its first minute; a later one found it.
        hourSeenTurning = seen && now.toLocalDate() == shownAt.first && now.minute == 0
        load()
    }

    /** Opens `page` over the current one; a page of the same kind replaces it, as a link would. */
    fun open(next: Page) {
        if (next == page) return load()
        val e = Entry(nextId++, next)
        if (page::class == next::class) {
            motion = stepBetween(page, next)
            stack[stack.lastIndex] = e
        } else {
            motion = Motion.FORWARD
            stack.add(e)
        }
        moved()
    }

    /** Back: the previous page, or false when home is all that is left. */
    fun back(): Boolean {
        if (stack.size <= 1) return false
        motion = Motion.BACK
        stack.removeAt(stack.lastIndex)
        moved()
        return true
    }

    /**
     * The search's words changed: the search page takes them in place, with no move between
     * pages, and finds again.
     */
    fun search(query: String) {
        val find = page as? Page.Find ?: return
        if (find.query == query) return
        stack[stack.lastIndex] = Entry(entry.id, Page.Find(query))
        saved[STACK] = ArrayList(stack.map { "${it.id}|${it.page.encode()}" })
        load()
    }

    /**
     * The way from a feast page to the search: back to the search the reader came from, with its
     * words and results, or else a new one.
     */
    fun findAgain() {
        if (stack.size > 1 && stack[stack.lastIndex - 1].page is Page.Find) back() else open(Page.Find(""))
    }

    /** The page under the visit `id` on the way back, which a feast page names as its way back. */
    fun pageUnder(id: Long): Page? = stack.getOrNull(stack.indexOfFirst { it.id == id } - 1)?.page

    /** Home for today, clearing the way back, as the brand link does. */
    fun goHome() {
        val home = Page.Home(today)
        // A tap on today's brand keeps both the page and its place. A failed load can retry.
        if (stack.size == 1 && page == home && shown?.content !is Content.Failed) return refreshClock()
        motion = if (stack.size > 1) Motion.BACK else stepBetween(page, home)
        stack.clear()
        stack.add(Entry(nextId++, home))
        moved()
    }

    private fun moved() {
        saved[STACK] = ArrayList(stack.map { "${it.id}|${it.page.encode()}" })
        // Content leaves with its visit; a page already composed is shown at once.
        val kept = stack.map { it.id }.toSet()
        contents.keys.retainAll(kept)
        contents[entry.id]?.let { shown = Shown(entry, it) }
        load()
    }

    fun chooseForm(value: String) {
        form = value
        prefs.edit().putString("form", value).apply()
        // Hours composed in the old form are composed again when next shown.
        contents.keys.retainAll(setOf(entry.id))
        load()
    }

    fun chooseMartyrology(value: Boolean) {
        martyrology = value
        prefs.edit().putBoolean("martyrology", value).apply()
        // Prime composed with the old setting is composed again when next shown.
        contents.keys.retainAll(setOf(entry.id))
        load()
    }

    fun chooseChant(value: Boolean) {
        chant = value
        prefs.edit().putBoolean("chant", value).apply()
        // Hours and feast pages composed with the old setting are composed again when next shown.
        contents.keys.retainAll(setOf(entry.id))
        load()
    }

    /**
     * Saves a choice without showing it yet: home's crown writes the choice at the tap and turns
     * the look later, under its play ([chooseTheme] then).
     */
    fun keepTheme(value: ThemeChoice) {
        prefs.edit().putString("theme", value.name).apply()
        refreshWidgets()
    }

    fun chooseTheme(value: ThemeChoice) {
        theme = value
        prefs.edit().putString("theme", value.name).apply()
        refreshWidgets()
        countVisit()
    }

    fun refreshWidgets() {
        Widgets.refreshAsync(getApplication(), includePreview = true)
    }

    fun chooseTextSize(value: TextSize) {
        textSize = value
        prefs.edit().putString("text-size", value.name).apply()
    }

    /** Saves the reminder page's choices and, when reminders are on, reschedules at once. */
    fun changeReminders(value: ReminderSettings) {
        // Turning reminders on counts as the web counts a generated feed link.
        if (value.on && !reminders.on) usage.record(UsageEvent.RemindersOn, dark(), form)
        reminders = value
        reminderStore.save(value)
        syncReminders()
        refreshWidgets()
    }

    fun setRemindersOn(on: Boolean) = changeReminders(reminders.copy(on = on))

    /** Whether the phone lets notifications through, and on the minute; read again on every return to the app. */
    fun refreshReminderStatus() {
        val app = getApplication<Application>()
        val alarms = app.getSystemService(AlarmManager::class.java)
        reminderStatus = ReminderStatus(
            notificationsAllowed = Notifications.allowed(app),
            exactAllowed = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms(),
            locationAllowed = PhoneLocation.allowed(app),
        )
    }

    /**
     * Turns following the sun on or off. Off forgets the place; on reads it (once the activity
     * has asked for the permission) and reschedules when it comes.
     */
    fun setFollowSun(on: Boolean) {
        changeReminders(reminders.copy(followSun = on, place = if (on) reminders.place else null))
        if (on) refreshPlace()
    }

    /**
     * Reads the phone's place again when the hours follow the sun, then reschedules from it.
     * Called on every return to the app; the place is never read in the background.
     */
    fun refreshPlace() {
        if (!reminders.followSun) return
        PhoneLocation.read(getApplication()) { place ->
            if (reminders.followSun) changeReminders(reminders.copy(place = place))
        }
    }

    fun syncReminders() {
        val app = getApplication<Application>()
        viewModelScope.launch(Dispatchers.Default) { runCatching { ReminderScheduler.sync(app) } }
    }

    /**
     * Counts the page shown in the day's usage (Usage.kt): whenever it, its theme, its prayer
     * form, the Martyrology or the Chant setting changes, and on every return to the app. Each is counted
     * once a day.
     */
    fun countVisit() {
        // The search and the feast pages are not counted, as on the web.
        val event = when (val shown = page) {
            is Page.Find, is Page.Feast -> return
            is Page.Home -> UsageEvent.Home(shown.date.toCivil())
            is Page.Hour -> UsageEvent.Hour(shown.date.toCivil(), shown.hour)
            is Page.Ordo -> UsageEvent.Ordo(shown.year)
            is Page.Year -> UsageEvent.Ordo(shown.year)
            Page.Reminders -> UsageEvent.RemindersPage
            // The web counts no beacon for its about page.
            Page.About -> return
        }
        // Prime reports whether its Martyrology was shown, and an hour with a score whether its
        // notation was, once the hour on screen is this page's.
        val hour = shown?.takeIf { it.entry.id == entry.id }?.content as? Content.Hour
        val prayed = (page as? Page.Hour)?.let { Prayed.hours(getApplication(), it.date).contains(it.hour) } ?: false
        usage.record(event, dark(), form, hour?.view?.martyrology, hour?.view?.chant, prayed, reminders.on)
    }

    /** Whether the Apse is on screen: the reader's choice, or the phone's own dark mode under Default. */
    private fun dark(): Boolean {
        val night = getApplication<Application>().resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
        return theme.dark(night == Configuration.UI_MODE_NIGHT_YES)
    }

    private fun load() {
        val visit = entry
        val now = LocalDateTime.now()
        homeClock = if (visit.page is Page.Home) now.toLocalDate() to now.hour else null
        val seen = hourSeenTurning
        hourSeenTurning = false
        if (visit.page is Page.Home) newcomer = aboutNewcomer(usage.daysSinceFirst())
        feastDay = if (visit.page is Page.Find || visit.page is Page.Feast) now.toLocalDate() else null
        loading?.cancel()
        loading = viewModelScope.launch {
            val content = try {
                val office = core.await()
                offersChant = office.offersChant()
                when (val page = visit.page) {
                    is Page.Home -> Content.Home(
                        withContext(Dispatchers.Default) {
                            office.home(page.date.toCivil(), now.toLocalDate().toCivil(), now.hour)
                        },
                        seen,
                    )
                    is Page.Hour -> Content.Hour(
                        withContext(Dispatchers.Default) {
                            office.compose(page.hour, page.date.year, page.date.monthValue, page.date.dayOfMonth, form, martyrology, chant)
                        },
                    )
                    is Page.Ordo -> Content.Ordo(withContext(Dispatchers.Default) { office.ordoMonth(page.year, page.month) })
                    is Page.Find -> Content.Find(withContext(Dispatchers.Default) { office.findFeasts(page.query, now.year) })
                    is Page.Feast -> Content.Feast(
                        withContext(Dispatchers.Default) { office.feastPage(page.id, now.toLocalDate().toCivil(), chant) }
                            ?: throw MissingFeast(page.id),
                    )
                    // The frontispiece is arithmetic but for the year's course, which the engine
                    // keeps per year once built.
                    is Page.Year -> Content.Year(withContext(Dispatchers.Default) { office.ordoCourse(page.year) })
                    Page.Reminders -> {
                        refreshReminderStatus()
                        Content.Drawn
                    }
                    // About's words are fixed: should the year's colors fail, it shows without its ribbon.
                    Page.About -> Content.Year(
                        withContext(Dispatchers.Default) { runCatching { office.ordoCourse(now.year) }.getOrDefault(emptyList()) },
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                val page = visit.page
                Log.w("Office", "could not show $page", e)
                // Without the core itself there are no shared words to say it in.
                val words = runCatching { failureWords() }.getOrNull()
                when {
                    words == null -> Content.Failed(e.message ?: e.toString())
                    e is MissingFeast -> Content.Failed("", words.feastMissing)
                    page is Page.Hour -> Content.Failed(words.hour, words.title)
                    else -> Content.Failed(words.page, words.title)
                }
            }
            contents[visit.id] = content
            shown = Shown(visit, content)
            if (content !is Content.Failed) countVisit()
        }
    }
}

private const val STACK = "stack"

private inline fun <reified T : Enum<T>> enumValueOrDefault(name: String?, default: T): T =
    enumValues<T>().firstOrNull { it.name == name } ?: default
