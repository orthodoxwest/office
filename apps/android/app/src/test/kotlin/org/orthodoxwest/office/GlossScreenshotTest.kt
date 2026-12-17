package org.orthodoxwest.office

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performCustomAccessibilityActionWithLabel
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import com.github.takahirom.roborazzi.captureScreenRoboImage
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.BlockKind
import org.orthodoxwest.office.core.RunStyle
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

    @Test
    fun theKyrieOpensThePostureNote() {
        val kyrie = Office.core.compose("compline", 2026, 3, 2, "deacon").sections.flatMap { it.blocks }
            .single { b -> b.kind == BlockKind.VERSICLE && b.runs.any { it.style == RunStyle.POSTURE && it.text == "Kneel." } }
        compose.setContent { OfficeTheme(choice = ThemeChoice.NAVE) { Block(kyrie) } }
        compose.onNode(hasContentDescription("Kyrie", substring = true))
            .performCustomAccessibilityActionWithLabel("Explain “Posture cue”")
        compose.onNodeWithText("Choir directions", substring = true).assertExists()
    }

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

    private fun openOEmmanuel(theme: ThemeChoice, name: String) {
        val dec23 = LocalDate.of(2026, 12, 23)
        val view = Office.core.compose("vespers", 2026, 12, 23, "private")
        val emmanuel = view.sections.flatMap { it.blocks }.flatMap { it.runs }
            .first { it.style == RunStyle.ILLUMINATED_INITIAL }
        val gloss = emmanuel.gloss!!
        val acrostic = gloss.acrostic!!
        compose.setContent {
            OfficeTheme(choice = theme, season = view.ornament) {
                OfficeApp(
                    Page.Hour(dec23, "vespers"), dec23, hourNames(), null, view, null, null, "private", theme, TextSize.DEFAULT, PaddingValues(),
                    onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                    reminders = ReminderStore(ApplicationProvider.getApplicationContext()).load(), reminderStatus = ReminderStatus(true, true),
                    onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                )
            }
        }
        val antiphon = hasContentDescription("O Emmanuel, our King and Lawgiver", substring = true)
        compose.onNode(hasScrollToIndexAction()).performScrollToNode(antiphon)
        compose.waitForIdle()
        compose.onAllNodes(antiphon).onFirst().performCustomAccessibilityActionWithLabel("Explain “O Emmanuel”")
        compose.waitForIdle()
        compose.onNode(hasContentDescription("${gloss.title}. ${gloss.note} ${acrostic.spoken}")).assertExists()
        captureScreenRoboImage("build/screenshots/gloss-o-emmanuel-$name-open.png")
    }

    /** Great O Antiphons illuminate both full repetitions, leave ordinary O antiphons plain, and disambiguate Ant. vs O taps. */
    @Test
    fun greatOAntiphonsRevealLatinAndEroCras() {
        val view = Office.core.compose("vespers", 2026, 12, 23, "private")
        val blocks = view.sections.flatMap { it.blocks }
        val illuminated = blocks.filter { it.runs.firstOrNull()?.style == RunStyle.ILLUMINATED_INITIAL }
        assertEquals(2, illuminated.size)
        for (block in illuminated) {
            assertEquals(BlockKind.ANTIPHON, block.kind)
            assertEquals("O Emmanuel", block.runs.first().gloss?.title)
            assert(block.runs.joinToString("") { it.text }.contains("our King and Lawgiver"))
        }
        val full = illuminated.last()
        val gloss = full.runs.first().gloss!!
        val acrostic = gloss.acrostic!!
        assertEquals("Ero cras", acrostic.phrase)
        assert(acrostic.spoken.contains("E, R, O. C, R, A, S")) { "missing spelled acrostic: ${acrostic.spoken}" }

        // On 17 December 2026, O holy Mary is not a Great O Antiphon and stays plain.
        val dec17 = Office.core.compose("vespers", 2026, 12, 17, "private")
        val virgin = dec17.sections.flatMap { it.blocks }
            .first { b -> b.runs.joinToString("") { it.text }.contains("O holy Mary") }
        assert(virgin.runs.first().style == RunStyle.PLAIN)
        assert(virgin.runs.first().gloss == null)

        // Adjacent Ant. and illuminated O must disambiguate taps cleanly to the nearest term.
        var antHit: String? = null
        var oHit: String? = null
        var oRightHit: String? = null
        compose.setContent {
            OfficeTheme(choice = ThemeChoice.APSE, season = view.ornament) {
                val p = LocalPalette.current
                val density = LocalDensity.current
                val measurer = rememberTextMeasurer()
                val antText = buildAnnotatedString {
                    pushStringAnnotation(GLOSS, "-1")
                    withStyle(SpanStyle(color = p.titulus, fontFeatureSettings = "smcp, c2sc", letterSpacing = 1.4.sp)) { append(full.marker) }
                    pop()
                    append(" ")
                    append(runs(full))
                }
                val terms = antText.getStringAnnotations(GLOSS, 0, antText.length)
                val layout = measurer.measure(antText, Type.body, constraints = Constraints(maxWidth = with(density) { 358.dp.roundToPx() }))
                val slop = with(density) { 10.dp.toPx() }
                val antTerm = terms.first { it.item == "-1" }
                val oTerm = terms.first { it.item == "0" }
                val antCenter = layout.getBoundingBox(antTerm.start).center
                val oBox = layout.getBoundingBox(oTerm.start)
                antHit = nearestTerm(terms, layout, antCenter, slop)?.item
                oHit = nearestTerm(terms, layout, oBox.center, slop)?.item
                oRightHit = nearestTerm(terms, layout, Offset(oBox.right + with(density) { 4.dp.toPx() }, oBox.center.y), slop)?.item
            }
        }
        compose.waitForIdle()
        assertEquals("-1", antHit)
        assertEquals("0", oHit)
        assertEquals("0", oRightHit)
    }

    @Test fun oEmmanuelApse() = openOEmmanuel(ThemeChoice.APSE, "apse")
    @Test fun oEmmanuelNave() = openOEmmanuel(ThemeChoice.NAVE, "nave")
}
