package org.orthodoxwest.office

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import java.time.Instant
import java.time.LocalDate
import java.util.TimeZone
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.hourNames
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Raw Google Play listing captures in `build/screenshots/store/` (carried by CI's
 * `android-screenshots` artifact and packaged by `tools/genstoremedia.py play`).
 *
 * - Phone: 1242×2208 (9:16 portrait, 414×736 dp @3x — above the 700dp short-phone tier so
 *   Home renders the full cloister arch and Easter versicle).
 * - 7-inch tablet: 2208×1242 (16:9 landscape, 1472×828 dp @1.5x hdpi — clears every wide
 *   breakpoint and fits the complete Home cloister arch from crown to sill).
 * - 10-inch tablet: 2400×1350 (16:9 landscape, 1600×900 dp @1.5x hdpi — full desktop/tablet
 *   spread with complete Home arch and wide two-column folios).
 *
 * Dates, seasons, clock hours, and screens stay in step with iOS's `StoreSnapshotTests.swift`.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = PHONE)
class StoreScreenshotTest {
    @get:Rule
    val compose = createComposeRule()

    private val easter = LocalDate.of(2026, 4, 12)
    private val pentecost = LocalDate.of(2026, 5, 31)
    private val nativity = LocalDate.of(2026, 12, 25)
    private val mayOrdo = LocalDate.of(2026, 5, 3)
    private val feastToday = LocalDate.of(2026, 4, 1)
    private val ordinary = LocalDate.of(2026, 9, 6)
    private val midsummer = LocalDate.of(2026, 6, 21)

    private fun show(
        page: Page,
        theme: ThemeChoice,
        today: LocalDate,
        clockHour: Int = 9,
        chant: Boolean = false,
        reminders: ReminderSettings = ReminderStore(ApplicationProvider.getApplicationContext()).load(),
        status: ReminderStatus = ReminderStatus(notificationsAllowed = true, exactAllowed = true, locationAllowed = true),
    ) {
        val core = Office.core
        val home = (page as? Page.Home)?.let { core.home(it.date.toCivil(), today.toCivil(), clockHour) }
        val hour = (page as? Page.Hour)?.let {
            core.compose(it.hour, it.date.year, it.date.monthValue, it.date.dayOfMonth, "private", false, chant)
        }
        val ordo = (page as? Page.Ordo)?.let { core.ordoMonth(it.year, it.month) }
        val course = when (page) {
            is Page.Year -> core.ordoCourse(page.year)
            Page.About -> core.ordoCourse(today.year)
            else -> null
        }
        val feast = (page as? Page.Feast)?.let { core.feastPage(it.id, today.toCivil(), chant) }
        compose.setContent {
            OfficeTheme(choice = theme, season = home?.ornament ?: hour?.ornament ?: "") {
                OfficeApp(
                    page, today, hourNames(), home, hour, ordo, null, "private", theme, TextSize.DEFAULT, PaddingValues(),
                    onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                    reminders = reminders, reminderStatus = status,
                    onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                    course = course,
                    feast = feast,
                    clockHour = clockHour,
                )
            }
        }
        compose.waitForIdle()
    }

    private fun shoot(name: String) = compose.onRoot().captureRoboImage("build/screenshots/store/$name.png")

    private fun inNewYork(block: () -> Unit) {
        val before = TimeZone.getDefault()
        TimeZone.setDefault(TimeZone.getTimeZone("America/New_York"))
        try { block() } finally { TimeZone.setDefault(before) }
    }

    private fun sunReminders(): ReminderSettings {
        val s = ReminderStore(ApplicationProvider.getApplicationContext()).load()
        val chosen = setOf("lauds", "sext", "vespers", "compline")
        return s.copy(
            on = true,
            hours = s.hours.map { it.copy(chosen = it.hour in chosen) },
            followSun = true,
            place = StoredPlace(39.9526, -75.1652, Instant.ofEpochSecond(1_782_057_600L)),
        )
    }

    private fun homeNave() = show(Page.Home(easter), ThemeChoice.NAVE, today = easter, clockHour = 6)
    private fun hourNave() = show(Page.Hour(pentecost, "sext"), ThemeChoice.NAVE, today = pentecost, clockHour = 12)
    private fun homeApse() = show(Page.Home(nativity), ThemeChoice.APSE, today = nativity, clockHour = 20)
    private fun ordoNave() = show(Page.Ordo(2026, 5), ThemeChoice.NAVE, today = mayOrdo, clockHour = 9)
    private fun feastNave() = show(Page.Feast("st-tikhon-moscow"), ThemeChoice.NAVE, today = feastToday, clockHour = 9)
    private fun complineApse() = show(Page.Hour(ordinary, "compline"), ThemeChoice.APSE, today = ordinary, clockHour = 21)

    /** Pentecost II Vespers hymn (Veni, Creator Spiritus) sung from its square-note chant score. */
    private fun chantNave() {
        show(Page.Hour(pentecost, "vespers"), ThemeChoice.NAVE, today = pentecost, clockHour = 17, chant = true)
        val list = compose.onNode(hasScrollToIndexAction())
        list.performScrollToNode(hasContentDescription("Hymn"))
        compose.waitForIdle()
        val top = compose.onNode(hasContentDescription("Hymn")).fetchSemanticsNode().boundsInRoot.top
        val margin = compose.onRoot().fetchSemanticsNode().size.height * 0.055f
        list.performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, top - margin) }
        compose.waitForIdle()
    }

    /** About the Office in Apse: scrolled cleanly to "The hours" on phones; full 2-col spread on tablets. */
    private fun horologiumApse(scrollToHours: Boolean) {
        show(Page.About, ThemeChoice.APSE, today = ordinary, clockHour = 18)
        if (scrollToHours) {
            val top = compose.onNodeWithText("The hours").fetchSemanticsNode().boundsInRoot.top
            val margin = compose.onRoot().fetchSemanticsNode().size.height * 0.016f
            compose.onNode(hasScrollAction()).performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, top - margin) }
            compose.waitForIdle()
        }
    }

    private fun remindersNave() = inNewYork {
        show(Page.Reminders, ThemeChoice.NAVE, today = midsummer, clockHour = 9, reminders = sunReminders())
    }

    // Phone (1242×2208, 9:16 portrait) — plated by tools/genstoremedia.py play.
    @Test fun phoneHomeNave() { homeNave(); shoot("phone-home-nave") }
    @Test fun phoneHourNave() { hourNave(); shoot("phone-hour-nave") }
    @Test fun phoneComplineApse() { complineApse(); shoot("phone-compline-apse") }
    @Test fun phoneChantNave() { chantNave(); shoot("phone-chant-nave") }
    @Test fun phoneOrdoNave() { ordoNave(); shoot("phone-ordo-nave") }
    @Test fun phoneFeastNave() { feastNave(); shoot("phone-feast-nave") }
    @Test fun phoneHorologiumApse() { horologiumApse(scrollToHours = true); shoot("phone-horologium-apse") }
    @Test fun phoneRemindersNave() { remindersNave(); shoot("phone-reminders-nave") }
    @Test fun phoneHomeApse() { homeApse(); shoot("phone-home-apse") }

    // 7-inch tablet (2208×1242, 16:9 landscape) — pure full-bleed wide architecture.
    @Test @Config(qualifiers = TABLET7) fun tablet7HomeNave() { homeNave(); shoot("tablet7-home-nave") }
    @Test @Config(qualifiers = TABLET7) fun tablet7HourNave() { hourNave(); shoot("tablet7-hour-nave") }
    @Test @Config(qualifiers = TABLET7) fun tablet7ComplineApse() { complineApse(); shoot("tablet7-compline-apse") }
    @Test @Config(qualifiers = TABLET7) fun tablet7ChantNave() { chantNave(); shoot("tablet7-chant-nave") }
    @Test @Config(qualifiers = TABLET7) fun tablet7OrdoNave() { ordoNave(); shoot("tablet7-ordo-nave") }
    @Test @Config(qualifiers = TABLET7) fun tablet7FeastNave() { feastNave(); shoot("tablet7-feast-nave") }
    @Test @Config(qualifiers = TABLET7) fun tablet7HorologiumApse() { horologiumApse(scrollToHours = false); shoot("tablet7-horologium-apse") }
    @Test @Config(qualifiers = TABLET7) fun tablet7RemindersNave() { remindersNave(); shoot("tablet7-reminders-nave") }
    @Test @Config(qualifiers = TABLET7) fun tablet7HomeApse() { homeApse(); shoot("tablet7-home-apse") }

    // 10-inch tablet (2400×1350, 16:9 landscape) — pure full-bleed desktop/tablet spread.
    @Test @Config(qualifiers = TABLET10) fun tablet10HomeNave() { homeNave(); shoot("tablet10-home-nave") }
    @Test @Config(qualifiers = TABLET10) fun tablet10HourNave() { hourNave(); shoot("tablet10-hour-nave") }
    @Test @Config(qualifiers = TABLET10) fun tablet10ComplineApse() { complineApse(); shoot("tablet10-compline-apse") }
    @Test @Config(qualifiers = TABLET10) fun tablet10ChantNave() { chantNave(); shoot("tablet10-chant-nave") }
    @Test @Config(qualifiers = TABLET10) fun tablet10OrdoNave() { ordoNave(); shoot("tablet10-ordo-nave") }
    @Test @Config(qualifiers = TABLET10) fun tablet10FeastNave() { feastNave(); shoot("tablet10-feast-nave") }
    @Test @Config(qualifiers = TABLET10) fun tablet10HorologiumApse() { horologiumApse(scrollToHours = false); shoot("tablet10-horologium-apse") }
    @Test @Config(qualifiers = TABLET10) fun tablet10RemindersNave() { remindersNave(); shoot("tablet10-reminders-nave") }
    @Test @Config(qualifiers = TABLET10) fun tablet10HomeApse() { homeApse(); shoot("tablet10-home-apse") }
}

private const val PHONE = "w414dp-h736dp-xxhdpi"
private const val TABLET7 = "w1472dp-h828dp-hdpi"
private const val TABLET10 = "w1600dp-h900dp-hdpi"
