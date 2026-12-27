package org.orthodoxwest.office

import android.content.Context
import android.content.res.Configuration
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToKey
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import com.github.takahirom.roborazzi.captureScreenRoboImage
import java.time.Instant
import java.time.LocalDate
import java.util.TimeZone
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.OfficeCore
import org.orthodoxwest.office.core.hourNames
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Renders real pages from the Rust core into build/screenshots/, for review beside the web's
 * visual snapshots (.web-tools/tests/visual.spec.js-snapshots). Tall captures show most of a page.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w390dp-h844dp-xxhdpi")
class ScreenshotTest {
    @get:Rule
    val compose = createComposeRule()

    private val lent = LocalDate.of(2026, 3, 15)

    private fun show(
        page: Page,
        theme: ThemeChoice,
        today: LocalDate = lent,
        form: String = "private",
        reminders: ReminderSettings = ReminderStore(ApplicationProvider.getApplicationContext()).load(),
        status: ReminderStatus = ReminderStatus(notificationsAllowed = true, exactAllowed = true),
        newcomer: Boolean = false,
        insets: PaddingValues = PaddingValues(),
        clockHour: Int = 18,
    ) {
        val home = (page as? Page.Home)?.let { core.home(it.date.toCivil(), today.toCivil(), clockHour) }
        val hour = (page as? Page.Hour)?.let { core.compose(it.hour, it.date.year, it.date.monthValue, it.date.dayOfMonth, form) }
        val ordo = (page as? Page.Ordo)?.let { core.ordoMonth(it.year, it.month) }
        val course = (page as? Page.Year)?.let { core.ordoCourse(it.year) }
        compose.setContent {
            OfficeTheme(choice = theme, season = home?.ornament ?: hour?.ornament ?: "") {
                OfficeApp(
                    page, today, hourNames(), home, hour, ordo, null, form, theme, TextSize.DEFAULT, insets,
                    onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                    reminders = reminders, reminderStatus = status,
                    onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                    course = course,
                    newcomer = newcomer,
                )
            }
        }
    }

    private fun shoot(name: String) = compose.onRoot().captureRoboImage("build/screenshots/$name.png")

    @Test
    fun homeNave() { show(Page.Home(lent), ThemeChoice.NAVE); shoot("home-nave") }

    @Test
    fun homeApse() { show(Page.Home(lent), ThemeChoice.APSE); shoot("home-apse") }

    /** A reader's first week: the introduction before Change date, in the season's place. */
    @Test
    fun homeNewcomer() { show(Page.Home(lent), ThemeChoice.NAVE, newcomer = true); shoot("home-newcomer-nave") }

    /** Terce's gloss, the widest among the day's three, takes a second line rather than being cut off. */
    @Test
    fun homeTerce() { show(Page.Home(lent), ThemeChoice.NAVE, clockHour = 10); shoot("home-terce") }

    /** A phone up to 760 high sets Matins and "coming soon" on one line, its band only the line's height. */
    @Test
    @Config(qualifiers = "w375dp-h667dp-xxhdpi")
    fun homeShortPhone() { show(Page.Home(lent), ThemeChoice.NAVE, clockHour = 10); shoot("home-short-nave") }

    @Test
    @Config(qualifiers = "w375dp-h667dp-xxhdpi")
    fun homeShortPhoneApse() { show(Page.Home(lent), ThemeChoice.APSE, clockHour = 10); shoot("home-short-apse") }

    @Test
    fun homeAnotherDay() { show(Page.Home(LocalDate.of(2026, 12, 25)), ThemeChoice.NAVE); shoot("home-christmas") }

    @Test
    fun menuOnAnHour() {
        show(Page.Hour(lent, "lauds"), ThemeChoice.APSE)
        compose.onNodeWithText("MENU").performClick()
        compose.waitForIdle()
        captureScreenRoboImage("build/screenshots/menu-hour-apse.png")
    }

    @Test
    fun laudsNave() { show(Page.Hour(lent, "lauds"), ThemeChoice.NAVE, today = lent.plusDays(3)); shoot("lauds-nave") }

    @Test
    fun laudsApse() { show(Page.Hour(lent, "lauds"), ThemeChoice.APSE, today = lent.plusDays(3)); shoot("lauds-apse") }

    // A little hour: the cross, not the sun or moon, set into the title's upper rule.
    @Test
    fun noneApse() { show(Page.Hour(lent, "none"), ThemeChoice.APSE); shoot("none-apse") }

    /** A first-class day's hour stands in its frame. */
    @Test
    fun laudsChristmasNave() { show(Page.Hour(LocalDate.of(2026, 12, 25), "lauds"), ThemeChoice.NAVE); shoot("lauds-christmas-nave") }

    @Test
    fun laudsChristmasApse() { show(Page.Hour(LocalDate.of(2026, 12, 25), "lauds"), ThemeChoice.APSE); shoot("lauds-christmas-apse") }

    // The head's type is fitted to the panel: a small system font scale leaves it as it is.
    @Test
    @Config(fontScale = 0.85f)
    fun homeSmallSystemText() { show(Page.Home(lent), ThemeChoice.NAVE); shoot("home-small-system-text") }

    // A tablet: the prayer a step larger from 920dp, and the ordo's days one line each.
    @Test
    @Config(qualifiers = "w1024dp-h3000dp-xhdpi")
    fun vespersTablet() { show(Page.Hour(lent, "vespers"), ThemeChoice.NAVE); shoot("vespers-tablet") }

    @Test
    @Config(qualifiers = "w1024dp-h1366dp-xhdpi")
    fun ordoTablet() { show(Page.Ordo(2026, 3), ThemeChoice.NAVE); shoot("ordo-tablet") }

    @Test
    @Config(qualifiers = "w390dp-h6000dp-xxhdpi")
    fun laudsTall() { show(Page.Hour(lent, "lauds"), ThemeChoice.NAVE); shoot("lauds-tall") }

    @Test
    @Config(qualifiers = "w390dp-h6000dp-xxhdpi")
    fun complinePriestTall() { show(Page.Hour(LocalDate.of(2026, 9, 30), "compline"), ThemeChoice.APSE, form = "priest"); shoot("compline-priest-tall") }

    @Test
    @Config(qualifiers = "w390dp-h6000dp-xxhdpi")
    fun vespersEastertideTall() { show(Page.Hour(LocalDate.of(2026, 4, 12), "vespers"), ThemeChoice.NAVE); shoot("vespers-eastertide-tall") }

    @Test
    fun farewellNave() {
        show(Page.Hour(LocalDate.of(2026, 2, 7), "vespers"), ThemeChoice.NAVE)
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("epilogue")
        shoot("alleluia-farewell-nave")
    }

    @Test
    fun easterApse() {
        show(Page.Hour(LocalDate.of(2026, 4, 12), "lauds"), ThemeChoice.APSE)
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("epilogue")
        shoot("alleluia-easter-apse")
    }

    /** The hymn into the psalmody, where the rhythm's steps were first measured against the Diurnal. */
    @Test
    @Config(qualifiers = "w411dp-h4000dp-xxhdpi")
    fun sextApseTall() { show(Page.Hour(LocalDate.of(2026, 10, 29), "sext"), ThemeChoice.APSE); shoot("sext-apse-tall") }

    @Test
    @Config(qualifiers = "w390dp-h2400dp-xxhdpi")
    fun ordoNave() { show(Page.Ordo(2026, 3), ThemeChoice.NAVE); shoot("ordo-nave") }

    @Test
    fun ordoApse() { show(Page.Ordo(2026, 3), ThemeChoice.APSE); shoot("ordo-apse") }

    /**
     * Android's Bold text setting (and Samsung's font weight) adds 300 to every weight. The page
     * must keep Garamond's small caps and ℣/℟ with a heavier stroke, not fall to a partial face.
     */
    @Test
    @Config(qualifiers = "w390dp-h1400dp-xxhdpi")
    fun boldTextSetting() {
        val res = ApplicationProvider.getApplicationContext<Context>().resources
        val bold = Configuration(res.configuration).apply { fontWeightAdjustment = 300 }
        @Suppress("DEPRECATION")
        res.updateConfiguration(bold, res.displayMetrics)
        show(Page.Hour(LocalDate.of(2026, 9, 30), "terce"), ThemeChoice.APSE)
        shoot("bold-text-terce")
    }

    /** The launcher shortcuts' icons, masked to the circle most launchers draw. */
    @Test
    @Config(qualifiers = "w390dp-h140dp-xxhdpi")
    fun shortcutIcons() {
        compose.setContent {
            Row(Modifier.fillMaxSize().background(Color(0xFF3C3C3C)), horizontalArrangement = Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
                listOf(R.drawable.shortcut_lauds_glyph, R.drawable.shortcut_vespers_glyph, R.drawable.shortcut_compline_glyph, R.drawable.shortcut_ordo_glyph).forEach {
                    // A 108dp layer, of which a launcher shows the middle 72dp.
                    Box(Modifier.size(72.dp).clip(CircleShape).background(Color(0xFF121C28)), contentAlignment = Alignment.Center) {
                        Image(painterResource(it), null, Modifier.requiredSize(108.dp))
                    }
                }
            }
        }
        shoot("shortcut-icons")
    }

    @Test
    @Config(qualifiers = "w390dp-h1400dp-xxhdpi")
    fun ordoYearNave() { show(Page.Year(2026), ThemeChoice.NAVE); shoot("ordo-year-nave") }

    /** The hour header's date, which opens the date picker. */
    private val changesDate = SemanticsMatcher("clicks to change date") { it.config.getOrNull(SemanticsActions.OnClick)?.label == "change date" }

    @Test
    fun datePicker() {
        show(Page.Hour(lent, "lauds"), ThemeChoice.NAVE, today = LocalDate.of(2026, 3, 18))
        // The header's date opens the picker.
        compose.onNode(changesDate).performClick()
        compose.waitForIdle()
        shoot("date-picker-nave")
    }

    /** Home's "Change date": the calendar in the hours' place under the band. */
    @Test
    fun homeCalendar() {
        show(Page.Home(lent), ThemeChoice.NAVE, today = LocalDate.of(2026, 3, 18))
        compose.onNodeWithText("Change date", substring = true).performClick()
        compose.waitForIdle()
        shoot("home-calendar-nave")
    }

    @Test
    fun datePickerMonths() {
        show(Page.Hour(lent, "lauds"), ThemeChoice.NAVE, today = LocalDate.of(2026, 3, 18))
        // The header's date opens the picker.
        compose.onNode(changesDate).performClick()
        compose.onNodeWithText("MARCH 2026").performClick()
        compose.waitForIdle()
        shoot("date-picker-months-nave")
    }

    /** The prayer form's chooser open, for review beside the web's `.leader-selector` fieldset. */
    @Test
    fun prayerForm() {
        show(Page.Hour(lent, "lauds"), ThemeChoice.NAVE)
        compose.onNodeWithText("Prayer form", substring = true).performClick()
        compose.waitForIdle()
        shoot("prayer-form-nave")
    }

    /**
     * A day's office details open, the month's heading pinned above it, as the web's
     * `ordo-details` snapshot: the day's commemorations are in its one disclosure.
     */
    @Test
    fun ordoDetails() {
        val epiphanytide = LocalDate.of(2026, 1, 4)
        show(Page.Ordo(2026, 1, 4), ThemeChoice.NAVE, today = epiphanytide)
        compose.waitForIdle()
        val all = compose.onAllNodesWithText("Office details")
        val nodes = all.fetchSemanticsNodes()
        // The 4th's disclosure is the one beside its "Today".
        val today = compose.onNodeWithText("Today").fetchSemanticsNode().boundsInRoot.top
        val first = nodes.indices.minBy { kotlin.math.abs(nodes[it].boundsInRoot.top - today) }
        all[first].performClick()
        compose.waitForIdle()
        shoot("ordo-details-nave")
    }

    /** Under a status bar the month's heading pins below it, clear of the bar, its days passing beneath. */
    @Test
    fun ordoPinnedUnderStatusBar() {
        show(Page.Ordo(2026, 3, 20), ThemeChoice.APSE, insets = PaddingValues(top = 32.dp))
        compose.waitForIdle()
        shoot("ordo-pinned-apse")
    }

    @Test
    @Config(qualifiers = "w390dp-h1500dp-xxhdpi")
    fun remindersNave() { show(Page.Reminders, ThemeChoice.NAVE); shoot("reminders-nave") }

    @Test
    @Config(qualifiers = "w390dp-h1500dp-xxhdpi")
    fun remindersOnApse() {
        val on = ReminderStore(ApplicationProvider.getApplicationContext()).load().copy(on = true)
        show(Page.Reminders, ThemeChoice.APSE, reminders = on, status = ReminderStatus(notificationsAllowed = true, exactAllowed = false))
        shoot("reminders-on-apse")
    }

    /** A reminder's time on Material's dial, in the app's type and colours, on the commonest phone width. */
    @Test
    @Config(qualifiers = "w360dp-h800dp-xxhdpi")
    fun timeDialogApse() {
        show(Page.Reminders, ThemeChoice.APSE)
        compose.onAllNodesWithText("6:45", substring = true)[0].performClick()
        compose.waitForIdle()
        captureScreenRoboImage("build/screenshots/time-dialog-apse.png")
    }

    @Test
    @Config(qualifiers = "w360dp-h800dp-xxhdpi")
    fun timeDialogNave() {
        show(Page.Reminders, ThemeChoice.NAVE)
        compose.onAllNodesWithText("6:45", substring = true)[0].performClick()
        compose.waitForIdle()
        captureScreenRoboImage("build/screenshots/time-dialog-nave.png")
    }

    @Test
    @Config(qualifiers = "w390dp-h3200dp-xxhdpi")
    fun aboutNave() { show(Page.About, ThemeChoice.NAVE); shoot("about-nave") }

    @Test
    @Config(qualifiers = "w390dp-h3200dp-xxhdpi")
    fun aboutApse() { show(Page.About, ThemeChoice.APSE); shoot("about-apse") }

    /** Matins chosen on the Horologium: the star under the horizon, the day's gilt put out. */
    @Test
    @Config(qualifiers = "w390dp-h3200dp-xxhdpi")
    fun aboutMatinsNave() {
        show(Page.About, ThemeChoice.NAVE)
        compose.onNodeWithContentDescription("Matins: The night office, before dawn, coming soon").performClick()
        compose.waitForIdle()
        shoot("about-matins-nave")
    }

    @Test
    @Config(qualifiers = "w390dp-h3200dp-xxhdpi")
    fun aboutMatinsApse() {
        show(Page.About, ThemeChoice.APSE)
        compose.onNodeWithContentDescription("Matins: The night office, before dawn, coming soon").performClick()
        compose.waitForIdle()
        shoot("about-matins-apse")
    }

    /** About closes the phone's menu on every page, an hour's included. */
    @Test
    fun menuOnAbout() {
        show(Page.About, ThemeChoice.NAVE)
        compose.onNodeWithText("MENU").performClick()
        compose.waitForIdle()
        captureScreenRoboImage("build/screenshots/menu-about-nave.png")
    }

    /** Lauds, Sext, Vespers and Compline chosen, reminders on, following the sun at a place read today. */
    private fun bySun(latitude: Double, longitude: Double): ReminderSettings {
        val s = ReminderStore(ApplicationProvider.getApplicationContext()).load()
        val chosen = setOf("lauds", "sext", "vespers", "compline")
        return s.copy(
            on = true,
            hours = s.hours.map { it.copy(chosen = it.hour in chosen) },
            followSun = true,
            place = StoredPlace(latitude, longitude, Instant.now()),
        )
    }

    /** The sun's times are the phone's zone's; these places keep their own. */
    private fun inZone(id: String, block: () -> Unit) {
        val before = TimeZone.getDefault()
        TimeZone.setDefault(TimeZone.getTimeZone(id))
        try { block() } finally { TimeZone.setDefault(before) }
    }

    @Test
    @Config(qualifiers = "w390dp-h1700dp-xxhdpi")
    fun remindersBySunNave() = inZone("America/New_York") {
        show(Page.Reminders, ThemeChoice.NAVE, today = midsummer, reminders = bySun(39.9526, -75.1652))
        shoot("reminders-sun-nave")
    }

    @Test
    @Config(qualifiers = "w390dp-h1700dp-xxhdpi")
    fun remindersBySunApse() = inZone("America/New_York") {
        show(Page.Reminders, ThemeChoice.APSE, today = midsummer, reminders = bySun(39.9526, -75.1652))
        shoot("reminders-sun-apse")
    }

    @Test
    @Config(qualifiers = "w390dp-h1700dp-xxhdpi")
    fun remindersBySunFarNorth() = inZone("America/Anchorage") {
        show(Page.Reminders, ThemeChoice.NAVE, today = midsummer, reminders = bySun(64.84, -147.72))
        shoot("reminders-sun-fairbanks")
    }

    @Test
    @Config(qualifiers = "w390dp-h1700dp-xxhdpi")
    fun remindersBySunWithoutLocation() = inZone("America/New_York") {
        show(
            Page.Reminders,
            ThemeChoice.NAVE,
            today = midsummer,
            reminders = bySun(39.9526, -75.1652).copy(place = null),
            status = ReminderStatus(notificationsAllowed = true, exactAllowed = true, locationAllowed = false),
        )
        shoot("reminders-sun-no-location")
    }

    companion object {
        private val midsummer = LocalDate.of(2026, 6, 21)
        private val core by lazy { OfficeCore() }
    }
}
