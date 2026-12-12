package org.orthodoxwest.office

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import java.time.LocalDate
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.hourNames
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Google Play candidates in build/screenshots/store/. Each scene is captured independently in
 * 9:16 portrait on the phone (1080×1920), 7-inch tablet (1224×2176) and 10-inch tablet (1800×3200).
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = PHONE)
class StoreScreenshotTest {
    @get:Rule
    val compose = createComposeRule()

    private val lent = LocalDate.of(2026, 3, 15)

    private val easter = LocalDate.of(2026, 4, 12)

    private fun capture(
        device: String,
        scene: String,
        page: Page,
        theme: ThemeChoice = ThemeChoice.NAVE,
        clockHour: Int = 18,
        chant: Boolean = false,
        heading: SemanticsMatcher? = null,
    ) {
        val core = Office.core
        val today = when (page) {
            is Page.Home -> page.date
            is Page.Hour -> page.date
            else -> lent
        }
        val home = (page as? Page.Home)?.let { core.home(it.date.toCivil(), today.toCivil(), clockHour) }
        val hour = (page as? Page.Hour)?.let {
            core.compose(it.hour, it.date.year, it.date.monthValue, it.date.dayOfMonth, "private", false, chant)
        }
        val ordo = (page as? Page.Ordo)?.let { core.ordoMonth(it.year, it.month) }
        val course = if (page is Page.About) core.ordoCourse(2026) else (page as? Page.Year)?.let { core.ordoCourse(it.year) }
        val feast = (page as? Page.Feast)?.let { core.feastPage(it.id, today.toCivil()) }
        val reminders = ReminderStore(ApplicationProvider.getApplicationContext()).load().copy(on = true)
        compose.setContent {
            OfficeTheme(choice = theme, season = home?.ornament ?: hour?.ornament ?: "") {
                OfficeApp(
                    page, today, hourNames(), home, hour, ordo, null, "private", theme, TextSize.DEFAULT, PaddingValues(),
                    onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                    reminders = reminders, reminderStatus = ReminderStatus(notificationsAllowed = true, exactAllowed = true),
                    onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                    course = course,
                    feast = feast,
                    clockHour = clockHour,
                )
            }
        }
        compose.waitForIdle()
        if (heading != null) bringHeadingIntoView(heading)
        compose.onRoot().captureRoboImage("build/screenshots/store/$device-$scene.png")
    }

    /** Start the chant or psalm just below the top of the reader, with a little space above it. */
    private fun bringHeadingIntoView(heading: SemanticsMatcher) {
        val list = compose.onNode(hasScrollToIndexAction())
        list.performScrollToNode(heading)
        compose.waitForIdle()
        val top = compose.onNode(heading).fetchSemanticsNode().boundsInRoot.top
        val margin = compose.onRoot().fetchSemanticsNode().size.height * 0.025f
        list.performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, top - margin) }
        compose.waitForIdle()
    }

    private fun homeDawn(device: String) = capture(device, "home-dawn", Page.Home(easter), clockHour = 6)
    private fun homeVespers(device: String) = capture(device, "home-vespers", Page.Home(lent))
    private fun homeApse(device: String) = capture(device, "home-apse", Page.Home(lent), ThemeChoice.APSE, clockHour = 21)
    private fun laudsEaster(device: String) = capture(device, "lauds-easter", Page.Hour(easter, "lauds"), clockHour = 6)
    private fun vespers(device: String) = capture(device, "vespers", Page.Hour(lent, "vespers"))
    private fun chant(device: String) = capture(device, "chant", Page.Hour(lent, "vespers"), chant = true, heading = hasContentDescription("Hymn"))
    private fun complineApse(device: String) = capture(device, "compline-apse", Page.Hour(lent, "compline"), ThemeChoice.APSE, clockHour = 21)
    private fun about(device: String) = capture(device, "about", Page.About, clockHour = 9)
    private fun march(device: String) = capture(device, "march", Page.Ordo(2026, 3, 15))
    private fun ordo(device: String) = capture(device, "ordo", Page.Ordo(2026, 3))
    private fun feast(device: String) = capture(device, "feast", Page.Feast("st-benedict"))
    private fun year(device: String) = capture(device, "year", Page.Year(2026))
    private fun reminders(device: String) = capture(device, "reminders", Page.Reminders)
    private fun psalm(device: String) = capture(
        device, "psalm", Page.Hour(lent, "compline"), ThemeChoice.APSE, clockHour = 21,
        heading = hasContentDescription("Qui habitat in adjutorio", substring = true),
    )

    @Test fun phoneHomeDawn() = homeDawn("phone")
    @Test fun phoneHomeVespers() = homeVespers("phone")
    @Test fun phoneHomeApse() = homeApse("phone")
    @Test fun phoneLaudsEaster() = laudsEaster("phone")
    @Test fun phoneVespers() = vespers("phone")
    @Test fun phoneChant() = chant("phone")
    @Test fun phoneComplineApse() = complineApse("phone")
    @Test fun phoneOrdo() = ordo("phone")
    @Test fun phoneAbout() = about("phone")
    @Test fun phoneMarch() = march("phone")
    @Test fun phoneFeast() = feast("phone")
    @Test fun phoneYear() = year("phone")
    @Test fun phoneReminders() = reminders("phone")
    @Test fun phonePsalm() = psalm("phone")

    @Test @Config(qualifiers = TABLET7) fun tablet7HomeDawn() = homeDawn("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7HomeVespers() = homeVespers("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7HomeApse() = homeApse("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7LaudsEaster() = laudsEaster("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7Vespers() = vespers("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7Chant() = chant("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7ComplineApse() = complineApse("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7Ordo() = ordo("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7About() = about("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7March() = march("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7Feast() = feast("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7Year() = year("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7Reminders() = reminders("tablet7")
    @Test @Config(qualifiers = TABLET7) fun tablet7Psalm() = psalm("tablet7")

    @Test @Config(qualifiers = TABLET10) fun tablet10HomeDawn() = homeDawn("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10HomeVespers() = homeVespers("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10HomeApse() = homeApse("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10LaudsEaster() = laudsEaster("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10Vespers() = vespers("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10Chant() = chant("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10ComplineApse() = complineApse("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10Ordo() = ordo("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10About() = about("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10March() = march("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10Feast() = feast("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10Year() = year("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10Reminders() = reminders("tablet10")
    @Test @Config(qualifiers = TABLET10) fun tablet10Psalm() = psalm("tablet10")
}

private const val PHONE = "w432dp-h768dp-400dpi"
private const val TABLET7 = "w612dp-h1088dp-xhdpi"
private const val TABLET10 = "w900dp-h1600dp-xhdpi"
