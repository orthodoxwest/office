package org.orthodoxwest.office

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.HomeView
import org.orthodoxwest.office.core.crownPlan
import org.orthodoxwest.office.core.hourNames
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Home's crown: the tap rule from the core, the play landing on the right look and leaving the
 * plain themed screen, the tap back kept for the settle, a touch elsewhere passing through, and
 * the plain path for a black day. Renders the play's middle into build/screenshots/ for review
 * beside the web's strips.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w390dp-h844dp-xxhdpi")
class CrownTest {
    @get:Rule
    val compose = createComposeRule()

    private val lent = LocalDate.of(2026, 3, 15)

    private inner class Stage(start: ThemeChoice, val deviceDark: Boolean = false) {
        var theme by mutableStateOf(start)
        var saved: ThemeChoice? = null
        var plain = 0
        lateinit var crown: Crown
        lateinit var view: HomeView
    }

    private fun show(stage: Stage, date: LocalDate = lent) {
        val view = Office.core.home(date.toCivil(), lent.toCivil(), 18)
        stage.view = view
        compose.setContent {
            val crown = rememberCrown()
            stage.crown = crown
            crown.choice = { stage.theme }
            crown.deviceDark = stage.deviceDark
            crown.animationScale = { 1f }
            crown.save = { stage.saved = it }
            crown.apply = { stage.theme = it }
            crown.plain = { stage.plain++; stage.theme = it }
            Box(Modifier.fillMaxSize().crowning(crown)) {
                OfficeTheme(choice = stage.theme, season = view.ornament) {
                    CompositionLocalProvider(LocalCrown provides crown) {
                        OfficeApp(
                            Page.Home(date), lent, hourNames(), view, null, null, null, "private", stage.theme, TextSize.DEFAULT, PaddingValues(),
                            onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                            reminders = ReminderStore(ApplicationProvider.getApplicationContext()).load(),
                            reminderStatus = ReminderStatus(notificationsAllowed = true, exactAllowed = true),
                            onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                        )
                    }
                }
            }
        }
        compose.waitForIdle()
        // Robolectric draws only when asked for a picture, and the play needs the screen as last
        // drawn (on a phone, every frame draws it).
        compose.onRoot().captureToImage()
        compose.mainClock.autoAdvance = false
    }

    private fun advance(ms: Long) = compose.mainClock.advanceTimeBy(ms)

    /**
     * A stretch of the play's own timetable, `ms` on from moment `from`, as the clock runs it: the
     * plan's pace times longer, and longer still through the linger.
     */
    private fun played(ms: Long, from: Long = 0, dark: Boolean = true) =
        crownPlan(dark).let { (it.performed(from.toFloat(), (from + ms).toFloat()) * it.pace).toLong() }

    private fun shoot(name: String) = compose.onRoot().captureRoboImage("build/screenshots/$name.png")

    @Test
    fun theTapRuleIsTheCoresWithTheTapBackKept() {
        val stage = Stage(ThemeChoice.APSE, deviceDark = true)
        show(stage)
        val crown = stage.crown
        // An Apse chosen on a dark phone: the look turns light, saved as Nave, and the tap back
        // brings Apse back, not Default.
        assertEquals(ThemeChoice.NAVE, crown.next())
        stage.theme = ThemeChoice.NAVE
        assertEquals(ThemeChoice.APSE, crown.next())
        stage.theme = ThemeChoice.APSE
        // Default on a light phone turns dark as Apse; a look matching the device is Default.
        val light = Stage(ThemeChoice.DEFAULT)
        crown.choice = { light.theme }
        crown.deviceDark = false
        assertEquals(ThemeChoice.APSE, crown.next())
        light.theme = ThemeChoice.APSE
        assertEquals(ThemeChoice.DEFAULT, crown.next())
    }

    /** The clock's linger, against figures worked by presentation::crown's own (crown.rs). */
    @Test
    fun theClockLingersAsTheSharedRuleDoes() {
        val dusk = crownPlan(true)
        val dawn = crownPlan(false)
        assertEquals(970.8204f, dusk.advance(0f, 1000f), 0.01f)
        assertEquals(4670f, dusk.performed(0f, dusk.end.toFloat()), 0.01f)
        assertEquals(4230f, dawn.performed(0f, dawn.end.toFloat()), 0.01f)
        assertEquals(3030f, dawn.advance(500f, 3000f), 0.01f)
        assertEquals(300f, dawn.advance(300f, -5f), 0.01f)
        for (t in listOf(0f, 350f, 900f, 1700f, 2600f)) {
            assertEquals(t, dusk.advance(0f, dusk.performed(0f, t)), 0.01f)
        }
    }

    @Test
    fun duskPlaysAndSettlesOnTheApse() {
        val stage = Stage(ThemeChoice.NAVE)
        show(stage)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        advance(played(200))
        // Saved at the tap, shown at the turn.
        assertTrue(stage.crown.playing)
        assertEquals(ThemeChoice.APSE, stage.saved)
        assertEquals(ThemeChoice.NAVE, stage.theme)
        advance(played(1000, 200))
        assertEquals(ThemeChoice.APSE, stage.theme)
        assertEquals("took the plain change: ${stage.crown.plainBecause}", 0, stage.plain)
        // The play's frames at the web strip's moments (ms of the timetable from the tap), the
        // last after the ending beat's last star.
        val end = stage.crown.play!!.sums.end
        var at = 1200L
        shoot("crown-dusk-1200")
        for (next in listOf(1700L, 2200L, 2700L, 3200L, 3700L, 4150L)) {
            advance(played(next - at, at))
            at = next
            shoot("crown-dusk-$next")
        }
        advance(played(end.toLong() - at, at) + 1500)
        compose.waitForIdle()
        assertFalse(stage.crown.playing)
        assertTrue(stage.crown.lifted.isEmpty())
        assertEquals(ThemeChoice.APSE, stage.theme)
        // The button names what it will do now.
        compose.onNodeWithContentDescription("Switch to Nave").assertExists()
        shoot("crown-dusk-settled")
    }

    @Test
    fun dawnPlaysAndSettlesOnTheNave() {
        val stage = Stage(ThemeChoice.APSE)
        show(stage)
        compose.onNodeWithContentDescription("Switch to Nave").performClick()
        advance(played(1000, dark = false))
        assertEquals("took the plain change: ${stage.crown.plainBecause}", 0, stage.plain)
        // Nave on a light phone is the device's look: shown as Default from the turn.
        assertEquals(ThemeChoice.DEFAULT, stage.theme)
        val end = stage.crown.play!!.sums.end
        var at = 1000L
        shoot("crown-dawn-1000")
        for (next in listOf(1500L, 2000L, 2500L, 3000L, 3500L, 3750L)) {
            advance(played(next - at, at, dark = false))
            at = next
            shoot("crown-dawn-$next")
        }
        advance(played(end.toLong() - at, at, dark = false) + 1500)
        compose.waitForIdle()
        assertFalse(stage.crown.playing)
        // Nave on a light phone is the device's look: saved as Default.
        assertEquals(ThemeChoice.DEFAULT, stage.theme)
        assertEquals("took the plain change: ${stage.crown.plainBecause}", 0, stage.plain)
    }

    /**
     * The stars are always someone's: the sky's, or from the change of look the play's. The
     * sky once left them out from the start of that change and the play drew them only from its
     * end, and on a phone every star blinked out for the frames between.
     */
    private fun starsThroughTheChange(dark: Boolean) {
        val stage = Stage(if (dark) ThemeChoice.NAVE else ThemeChoice.APSE)
        show(stage)
        compose.onNodeWithContentDescription(if (dark) "Switch to Apse" else "Switch to Nave").performClick()
        val turn = played(crownPlan(dark).turn.toLong(), dark = dark)
        advance(turn - 64)
        var at = turn - 64
        val sums = stage.crown.play!!.sums
        fun radius(share: Float) = sums.frontRadius(sums.frontAt0 + share * sums.frontLen)
        // No pause at 95% followed by a quick jump to the far edge.
        assertTrue(radius(1f) - radius(0.95f) < radius(0.95f) - radius(0.9f))
        var changing = 0
        while (at < turn + 200) {
            val before = stage.crown.t
            val clearing = stage.crown.play?.let { it.capturing && !it.turned } == true
            advance(16)
            if (clearing) assertTrue("clock held at $at ms during capture", stage.crown.t > before)
            at += 16
            val crown = stage.crown
            val p = crown.play ?: break
            if (p.capturing && !p.turned) changing++
            // The sky leaves them out only when the play draws them.
            assertTrue("at $at ms the stars were nobody's", crown.starAlpha() > 0f || crown.playDrawsStars())
            assertEquals("at $at ms", p.capturing || p.turned, crown.playDrawsStars())
        }
        assertTrue("the frames of the change were seen", changing > 0)
        assertTrue("the play reached its turn", stage.crown.play?.turned == true)
    }

    @Test
    fun theStarsAreDrawnInEveryFrameOfDawnsChange() = starsThroughTheChange(dark = false)

    @Test
    fun theStarsAreDrawnInEveryFrameOfDusksChange() = starsThroughTheChange(dark = true)

    @Test
    fun aSecondTapDuringThePlayPlaysTheWayBackAtTheSettle() {
        val stage = Stage(ThemeChoice.NAVE)
        show(stage)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        advance(played(crownPlan(true).turn.toLong()) + 300)
        compose.onNodeWithContentDescription("Switch to Nave").performClick()
        advance(played(crownPlan(true).end.toLong()) + 500)
        // The way back is under way, or done.
        advance(played(crownPlan(false).end.toLong(), dark = false) + 1500)
        compose.waitForIdle()
        assertFalse(stage.crown.playing)
        assertEquals(ThemeChoice.NAVE, stage.theme)
        assertEquals(ThemeChoice.NAVE, stage.saved)
    }

    @Test
    fun aTouchElsewhereRunsThePlayOutAndPassesThrough() {
        val stage = Stage(ThemeChoice.NAVE)
        show(stage)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        // Past the turn (and into the linger): a touch now rushes the rest, not the plain change.
        advance(played(crownPlan(true).turn.toLong() + 300))
        assertTrue("not playing: ${stage.crown.plainBecause}", stage.crown.playing)
        compose.onNodeWithText(stage.view.prayNowLabel).performClick()
        advance(crownPlan(true).rush.toLong() + 200)
        compose.waitForIdle()
        assertFalse(stage.crown.playing)
        assertEquals(0, stage.plain)
        assertEquals(ThemeChoice.APSE, stage.theme)
    }

    @Test
    fun aTouchBeforeTheTurnTakesTheMenusChange() {
        val stage = Stage(ThemeChoice.NAVE)
        show(stage)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        advance(200)
        compose.onNodeWithText(stage.view.prayNowLabel).performClick()
        advance(100)
        assertFalse(stage.crown.playing)
        assertEquals(1, stage.plain)
        assertEquals(ThemeChoice.APSE, stage.theme)
    }

    @Test
    fun aBlackDayTakesTheMenusChange() {
        val stage = Stage(ThemeChoice.NAVE)
        // All Souls.
        show(stage, LocalDate.of(2026, 11, 2))
        assertEquals("black", stage.view.color)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        advance(100)
        assertFalse(stage.crown.playing)
        assertEquals(1, stage.plain)
        assertEquals(ThemeChoice.APSE, stage.theme)
        assertNull(stage.crown.play)
    }
}
