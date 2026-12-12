package org.orthodoxwest.office

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performCustomAccessibilityActionWithLabel
import androidx.compose.ui.test.performScrollToNode
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import com.github.takahirom.roborazzi.captureScreenRoboImage
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.hourNames
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * A rubric's "secretly" and "entirely in secret", as the web's `.gloss-term`: the term's
 * hairline, and its note opened over the word, for review beside the web in both themes.
 */
@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w390dp-h844dp-xxhdpi")
class GlossScreenshotTest {
    @get:Rule
    val compose = createComposeRule()

    private fun open(hour: String, rubric: String, title: String, theme: ThemeChoice, name: String) {
        val lent = LocalDate.of(2026, 3, 15)
        val view = Office.core.compose(hour, 2026, 3, 15, "private")
        val glossed = view.sections.flatMap { it.blocks }.flatMap { it.runs }.mapNotNull { it.gloss?.title }
        assert(glossed.isNotEmpty()) { "no glossed term in $hour" }
        compose.setContent {
            OfficeTheme(choice = theme) {
                OfficeApp(
                    Page.Hour(lent, hour), lent, hourNames(), null, view, null, null, "private", theme, TextSize.DEFAULT, PaddingValues(),
                    onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                    reminders = ReminderStore(ApplicationProvider.getApplicationContext()).load(), reminderStatus = ReminderStatus(true, true),
                    onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                )
            }
        }
        val node = hasContentDescription(rubric, substring = true)
        compose.onNode(hasScrollToIndexAction()).performScrollToNode(node)
        compose.waitForIdle()
        compose.onRoot().captureRoboImage("build/screenshots/gloss-$name-closed.png")
        compose.onNode(node).performCustomAccessibilityActionWithLabel("Explain “$title”")
        compose.waitForIdle()
        captureScreenRoboImage("build/screenshots/gloss-$name-open.png")
    }

    @Test fun terceNave() = open("terce", "is said secretly", "Secretly", ThemeChoice.NAVE, "terce-nave")
    @Test fun terceApse() = open("terce", "is said secretly", "Secretly", ThemeChoice.APSE, "terce-apse")
    @Test fun complineApse() = open("compline", "entirely in secret", "Entirely in secret", ThemeChoice.APSE, "compline-apse")

    /** The apps gloss the same words the web does. */
    @Test
    fun theNotesAreTheWebs() {
        val all = Office.core.compose("compline", 2026, 3, 15, "private").sections.flatMap { it.blocks }.flatMap { it.runs }.mapNotNull { it.gloss }
        val rubric = all.filter { !it.quiet }
        assertEquals(listOf("Entirely in secret", "Secretly"), rubric.map { it.title })
        assertEquals("The whole prayer, shown in grey, is said silently.", rubric[0].note)
        val quiet = all.filter { it.quiet }.map { it.title }
        assert(quiet.contains("Psalm numbering") && quiet.contains("Chapter")) { "missing quiet structural glosses: $quiet" }
    }

    /** Great O Antiphons illuminate O (17–23 Dec, commemorations included) and reveal ERO CRAS at O Emmanuel. */
    @Test
    fun greatOAntiphonsRevealLatinAndEroCras() {
        val dec23 = LocalDate.of(2026, 12, 23)
        val view = Office.core.compose("vespers", 2026, 12, 23, "private")
        val emmanuel = view.sections.flatMap { it.blocks }.flatMap { it.runs }
            .firstOrNull { it.style == org.orthodoxwest.office.core.RunStyle.ILLUMINATED_INITIAL }
        assert(emmanuel != null) { "missing illuminated O on 23 December" }
        val gloss = emmanuel!!.gloss!!
        assertEquals("O Emmanuel", gloss.title)
        val acrostic = gloss.acrostic!!
        assertEquals("Ero cras", acrostic.phrase)
        assert(acrostic.spoken.contains("E, R, O. C, R, A, S")) { "missing spelled acrostic: ${acrostic.spoken}" }

        // On 18 December 2026, O Virgin of Virgins is not a Great O Antiphon and stays plain.
        val dec18 = Office.core.compose("vespers", 2026, 12, 18, "private")
        val virgin = dec18.sections.flatMap { it.blocks }
            .first { b -> b.runs.joinToString("") { it.text }.contains("O Virgin of Virgins") }
        assert(virgin.runs.first().style == org.orthodoxwest.office.core.RunStyle.PLAIN)
        assert(virgin.runs.first().gloss == null)

        // Open O Emmanuel's note via TalkBack custom action and confirm spoken acrostic is exposed.
        compose.setContent {
            OfficeTheme(choice = ThemeChoice.APSE, season = view.ornament) {
                OfficeApp(
                    Page.Hour(dec23, "vespers"), dec23, hourNames(), null, view, null, null, "private", ThemeChoice.APSE, TextSize.DEFAULT, PaddingValues(),
                    onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                    reminders = ReminderStore(ApplicationProvider.getApplicationContext()).load(), reminderStatus = ReminderStatus(true, true),
                    onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                )
            }
        }
        val antiphon = hasContentDescription("O Emmanuel, our King and Lawgiver", substring = true)
        compose.onNode(hasScrollToIndexAction()).performScrollToNode(antiphon)
        compose.waitForIdle()
        compose.onNode(antiphon).performCustomAccessibilityActionWithLabel("Explain “O Emmanuel”")
        compose.waitForIdle()
        compose.onNode(hasContentDescription("${gloss.title}. ${gloss.note} ${acrostic.spoken}")).assertExists()
        captureScreenRoboImage("build/screenshots/gloss-o-emmanuel-apse-open.png")
    }
}
