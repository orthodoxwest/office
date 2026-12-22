package org.orthodoxwest.office

import android.app.Application
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import java.time.LocalDate
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.hourNames
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** What a screen reader finds on each page: headings, named controls, and their states. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w390dp-h844dp-xxhdpi")
class AccessibilityTest {
    @get:Rule
    val compose = createComposeRule()

    private val app: Application = ApplicationProvider.getApplicationContext()
    private val lent = LocalDate.of(2026, 3, 15)

    private fun show(page: Page, reminders: ReminderSettings = ReminderStore(app).load(), newcomer: Boolean = false) {
        val core = Office.core
        val home = (page as? Page.Home)?.let { core.home(it.date.toCivil(), lent.toCivil(), 18) }
        val hour = (page as? Page.Hour)?.let { core.compose(it.hour, it.date.year, it.date.monthValue, it.date.dayOfMonth, "private") }
        val ordo = (page as? Page.Ordo)?.let { core.ordoMonth(it.year, it.month) }
        compose.setContent {
            OfficeTheme(choice = ThemeChoice.NAVE) {
                OfficeApp(
                    page, lent, hourNames(), home, hour, ordo, null, "private", ThemeChoice.NAVE, TextSize.DEFAULT, PaddingValues(),
                    onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                    reminders = reminders, reminderStatus = ReminderStatus(notificationsAllowed = true, exactAllowed = true),
                    onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                    newcomer = newcomer,
                )
            }
        }
    }

    private fun role(r: Role) = SemanticsMatcher.expectValue(SemanticsProperties.Role, r)
    private fun state(s: String) = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, s)
    private val changesDate = SemanticsMatcher("clicks to change date") { it.config.getOrNull(SemanticsActions.OnClick)?.label == "change date" }

    @Test
    @Config(qualifiers = "w390dp-h2400dp-xxhdpi")
    fun anHourHasHeadingsAndSpeaksItsSigils() {
        show(Page.Hour(lent, "vespers"))
        compose.onNodeWithContentDescription("Vespers").assert(isHeading())
        compose.onNodeWithContentDescription("Opening Versicles").assert(isHeading())
        compose.onNodeWithContentDescription("Versicle. O God, sign of the cross, make speed to save me.").assertExists()
        compose.onNodeWithContentDescription("Menu").assert(role(Role.Button)).assert(state("Collapsed"))
        compose.onNodeWithContentDescription("Daily Office, home").assert(role(Role.Button))
    }

    @Test
    fun theDatePickerNamesEachDay() {
        show(Page.Hour(lent, "vespers"))
        // The header's date is the way in: no "Change date" label, but a button that says so.
        assertTrue(compose.onAllNodesWithText("Change date", substring = true).fetchSemanticsNodes().isEmpty())
        compose.onNode(changesDate).assert(role(Role.Button)).assert(state("Collapsed")).performClick()
        compose.onNode(changesDate).assert(state("Expanded"))
        compose.onNodeWithContentDescription("Sunday, March 15, today").assertIsSelected()
        compose.onNodeWithContentDescription("Previous month").assert(role(Role.Button))
        // The prayer form's legend is set in capitals, as the web's `.leader-selector legend`.
        compose.onAllNodesWithText("HOW ARE YOU PRAYING?").fetchSemanticsNodes().let { assertTrue(it.isEmpty()) }
    }

    @Test
    fun remindersAreCheckboxes() {
        show(Page.Reminders)
        compose.onNodeWithText("Vespers").assert(role(Role.Checkbox)).assertIsOn()
        compose.onNodeWithText("Prime").assertIsOff()
        compose.onNodeWithContentDescription("Sunday").assert(role(Role.Checkbox)).assertIsOn()
        compose.onNodeWithText("Set prayer reminders").assert(isHeading())
        // The rule, written out under the choices (presentation::reminders).
        compose.onNodeWithText("Lauds at 6:45 AM, Vespers at 6:00 PM, and Compline at 9:00 PM, every day, ten minutes before.").assertExists()
    }

    @Test
    fun anOrdoDayIsOneStop() {
        show(Page.Ordo(2026, 3))
        compose.onNode(hasContentDescription("Sunday, March 1. I Sunday in Lent. liturgical color: violet", substring = true)).assert(role(Role.Button))
    }

    /** An ordo mark names itself in the note a glossed word opens, as the web's `.month-table abbr`. */
    @Test
    fun anOrdoMarkOpensItsNote() {
        show(Page.Ordo(2026, 3))
        val rank = compose.onAllNodesWithContentDescription("Double of the 1st Class").onFirst()
        rank.assert(role(Role.Button)).assert(state("Collapsed"))
        rank.performClick()
        compose.waitForIdle()
        rank.assert(state("Expanded"))
        compose.onNodeWithText("Double of the 1st Class").assertExists()
        compose.onAllNodesWithContentDescription("Fasting").onFirst().assert(role(Role.Button))
    }

    /** A monastic observance's rank is its own NoteMark, separate from the bracketed heading (#835). */
    @Test
    fun aMonasticLineRankOpensItsNote() {
        show(Page.Ordo(2026, 7, day = 11))
        compose.onNodeWithContentDescription("[Solemnity of St Benedict (Monastics & Oblates Only)]")
            .assert(role(Role.Button)).assert(state("Collapsed"))
        val rank = compose.onAllNodesWithContentDescription("Greater Double").onFirst()
        rank.assert(role(Role.Button)).assert(state("Collapsed"))
        rank.performClick()
        compose.waitForIdle()
        rank.assert(state("Expanded"))
        compose.onNodeWithText("Greater Double").assertExists()
    }

    @Test
    fun homeDateButtonSpeaksFullDateAndHeadpieceCrossIsSilent() {
        show(Page.Home(lent))
        compose.onNodeWithContentDescription("Sunday, March 15, 2026")
            .assert(role(Role.Button)).assert(isHeading()).assert(state("Liturgical color: violet"))
        assertTrue(compose.onAllNodesWithText("✠").fetchSemanticsNodes().isEmpty())
    }

    @Test
    @Config(qualifiers = "w390dp-h3200dp-xxhdpi")
    fun aboutHasHeadingsAndOpensEachHour() {
        show(Page.About)
        compose.onNodeWithText("About the Office").assert(isHeading())
        compose.onNodeWithText("The hours").assert(isHeading())
        compose.onNode(hasContentDescription("The Divine Office is the Church", substring = true)).assertExists()
        compose.onNodeWithText("Lauds").assert(role(Role.Button))
        compose.onNodeWithText("Compline").assert(role(Role.Button))
        // Matins is shown, coming soon, and opens nothing; its station on the figure is reached
        // like the others.
        compose.onNodeWithText("Matins").assert(SemanticsMatcher.keyNotDefined(SemanticsActions.OnClick))
        compose.onNodeWithContentDescription("Matins: The night office, before dawn, coming soon").assert(role(Role.Button))
    }

    /** Home's Night band: its heading, and Matins one stop that says it is coming and opens nothing. */
    @Test
    fun homesMatinsIsComingSoonAndNoLink() {
        show(Page.Home(lent))
        compose.onNodeWithText("Night").assert(isHeading())
        compose.onNode(hasContentDescription("Matins", substring = true)).assert(hasContentDescription("coming soon", substring = true))
            .assert(SemanticsMatcher.keyNotDefined(SemanticsActions.OnClick))
    }

    @Test
    fun aNewcomerIsOfferedTheIntroduction() {
        show(Page.Home(lent), newcomer = true)
        compose.onNodeWithText("Introduction").assert(role(Role.Button))
    }

    /** Android's largest font size (200%), for review beside the default captures. */
    @Test
    @Config(fontScale = 2.0f, qualifiers = "w390dp-h2400dp-xxhdpi")
    fun largestFontHour() {
        show(Page.Hour(lent, "compline"))
        compose.onRoot().captureRoboImage("build/screenshots/font-200-compline.png")
    }

    /**
     * The largest font on the commonest Android width and on a small phone: the header keeps MENU
     * and its caret whole, Prayer form wraps rather than clipping, and the date line drops its dot
     * when the season goes under the date.
     */
    @Test
    @Config(fontScale = 2.0f, qualifiers = "w360dp-h1600dp-xxhdpi")
    fun largestFontHourOnANarrowPhone() {
        show(Page.Hour(lent, "lauds"))
        compose.onRoot().captureRoboImage("build/screenshots/font-200-lauds-360.png")
        assertWhole("MENU", 360)
        assertInside("Prayer form: Private", 360)
    }

    @Test
    @Config(fontScale = 2.0f, qualifiers = "w320dp-h1600dp-xxhdpi")
    fun largestFontHourOnASmallPhone() {
        show(Page.Hour(lent, "lauds"))
        compose.onRoot().captureRoboImage("build/screenshots/font-200-lauds-320.png")
        assertWhole("MENU", 320)
        assertInside("Prayer form: Private", 320)
    }

    /** The ordo's month strip and tools at the largest font: no month name broken, the tools wrapped apart. */
    @Test
    @Config(fontScale = 2.0f, qualifiers = "w360dp-h1600dp-xxhdpi")
    fun largestFontOrdo() {
        show(Page.Ordo(2026, 3))
        compose.onRoot().captureRoboImage("build/screenshots/font-200-ordo-360.png")
        listOf("JAN", "MAR", "AUG", "NOV").forEach { assertOneLine(it) }
    }

    /** A text set whole on the screen: inside its width, on one line, its layout not cut short. */
    private fun assertWhole(text: String, width: Int) {
        assertInside(text, width)
        assertOneLine(text)
    }

    private fun assertInside(text: String, width: Int) {
        val node = compose.onNodeWithText(text, useUnmergedTree = true).fetchSemanticsNode()
        val d = app.resources.displayMetrics.density
        assertTrue("$text runs off the screen", node.boundsInRoot.right / d <= width + 0.5f)
    }

    private fun assertOneLine(text: String) {
        val node = compose.onNodeWithText(text, useUnmergedTree = true).fetchSemanticsNode()
        val layout = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
        node.config[SemanticsActions.GetTextLayoutResult].action?.invoke(layout)
        val l = layout.single()
        val needs = l.multiParagraph.intrinsics.maxIntrinsicWidth
        assertTrue("$text breaks or is cut: ${l.lineCount} lines, $needs px in ${node.size.width}", l.lineCount == 1 && needs <= node.size.width + 1)
    }

    @Test
    @Config(fontScale = 2.0f, qualifiers = "w390dp-h2400dp-xxhdpi")
    fun largestFontHome() {
        show(Page.Home(lent))
        // These three hours would otherwise share a single row at double text size.
        val hours = listOf("Terce", "Sext", "None").map {
            compose.onNodeWithText(it).assert(role(Role.Button)).fetchSemanticsNode().boundsInRoot
        }
        hours.zipWithNext().forEach { (a, b) -> assertTrue(a.height > 0 && a.bottom <= b.top) }
        compose.onRoot().captureRoboImage("build/screenshots/font-200-home.png")
    }

    @Test
    @Config(fontScale = 2.0f, qualifiers = "w320dp-h1600dp-xxhdpi")
    fun homePickerRetainsAllDayControlsAtLargeText() {
        show(Page.Home(lent.plusDays(1)))
        compose.onNodeWithText("Change date").performClick()
        val turns = listOf("Previous day", "Today", "Next day").map {
            compose.onNodeWithContentDescription(it).assert(role(Role.Button)).fetchSemanticsNode().boundsInRoot
        }
        assertTrue(turns.all { it.width > 0 && it.height > 0 })
        turns.zipWithNext().forEach { (a, b) -> assertTrue(a.bottom <= b.top) }
    }

    @Test
    @Config(fontScale = 2.0f, qualifiers = "w390dp-h4800dp-xxhdpi")
    fun largestFontAbout() {
        show(Page.About)
        compose.onRoot().captureRoboImage("build/screenshots/font-200-about.png")
    }

    @Test
    @Config(fontScale = 2.0f, qualifiers = "w390dp-h2400dp-xxhdpi")
    fun largestFontReminders() {
        show(Page.Reminders)
        compose.onRoot().captureRoboImage("build/screenshots/font-200-reminders.png")
    }
}
