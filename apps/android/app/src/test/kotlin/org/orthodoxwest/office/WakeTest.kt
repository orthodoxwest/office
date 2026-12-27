package org.orthodoxwest.office

import android.app.Application
import android.view.View
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performScrollToKey
import androidx.compose.ui.test.performTouchInput
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.test.core.app.ApplicationProvider
import java.time.LocalDate
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.hourNames
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * The screen stays on as the web's wake lock keeps it (app.js, and iOS's
 * testTheScreenSleepsThreeMinutesAfterTheEndCameWhollyIntoView): ten minutes after the last
 * scroll or interaction anywhere; three minutes after the closing cross came wholly into view
 * while it stays there; pausing releases it, and a return to the app or the next scroll/tap
 * takes it again and restarts the clock.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "w390dp-h844dp-xxhdpi")
class WakeTest {
    @get:Rule
    val compose = createComposeRule()

    private val app: Application = ApplicationProvider.getApplicationContext()
    private val day = LocalDate.of(2026, 12, 23)

    /** A lifecycle the test moves by hand, for the app going away and coming back. */
    private class Owner : LifecycleOwner {
        val registry = LifecycleRegistry(this).apply { currentState = Lifecycle.State.RESUMED }
        override val lifecycle: Lifecycle get() = registry
    }

    private fun advance(ms: Long) = compose.mainClock.advanceTimeBy(ms)

    private fun openCompline(): Pair<Owner, View> {
        val compline = Office.core.compose("compline", day.year, day.monthValue, day.dayOfMonth, "private")
        val shown = Shown(Entry(1, Page.Hour(day, "compline")), Content.Hour(compline))
        val owner = Owner()
        lateinit var view: View
        compose.setContent {
            view = LocalView.current
            CompositionLocalProvider(LocalLifecycleOwner provides owner) {
                OfficeTheme(choice = ThemeChoice.NAVE) {
                    OfficeApp(
                        shown = shown, behind = null, motion = Motion.NEXT, onBack = null, today = day, hours = hourNames(),
                        form = "private", theme = ThemeChoice.NAVE, textSize = TextSize.DEFAULT, insets = PaddingValues(),
                        onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                        reminders = ReminderStore(app).load(), reminderStatus = ReminderStatus(notificationsAllowed = true, exactAllowed = true),
                        onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                        entries = listOf(shown.entry.id),
                    )
                }
            }
        }
        compose.waitForIdle()
        compose.mainClock.autoAdvance = false
        return owner to view
    }

    @Test
    fun theScreenSleepsThreeMinutesAfterTheEndCameWhollyIntoView() {
        val (owner, view) = openCompline()
        assertTrue(view.keepScreenOn)
        // Mid-hour, five minutes' stillness keeps it.
        advance(5 * 60_000L)
        assertTrue(view.keepScreenOn)
        // With the closing cross wholly in view, three minutes, then it lets go.
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("epilogue")
        advance(150_000L)
        assertTrue(view.keepScreenOn)
        advance(60_000L)
        assertFalse(view.keepScreenOn)
        // A return to the app takes it again and restarts the clock.
        owner.registry.currentState = Lifecycle.State.STARTED
        owner.registry.currentState = Lifecycle.State.RESUMED
        advance(1_000L)
        assertTrue(view.keepScreenOn)
        advance(150_000L)
        assertTrue(view.keepScreenOn)
        advance(60_000L)
        assertFalse(view.keepScreenOn)
        // So does the next scroll.
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(0)
        advance(1_000L)
        assertTrue(view.keepScreenOn)
    }

    @Test
    fun theScreenSleepsAfterTenMinutesIdleAndNonScrollTapRestartsClock() {
        val (_, view) = openCompline()
        assertTrue(view.keepScreenOn)
        // Still awake at 9 minutes, releases once 10 minutes pass.
        advance(9 * 60_000L)
        assertTrue(view.keepScreenOn)
        advance(2 * 60_000L)
        assertFalse(view.keepScreenOn)
        // A non-scroll interaction (tapping a disclosure) takes it again and restarts the 10-minute clock.
        compose.onNodeWithText("Prayer form", substring = true).performClick()
        advance(1_000L)
        assertTrue(view.keepScreenOn)
        advance(9 * 60_000L)
        assertTrue(view.keepScreenOn)
        advance(2 * 60_000L)
        assertFalse(view.keepScreenOn)
    }

    @Test
    fun pausingReleasesWakeLockAndResumingRestoresIt() {
        val (owner, view) = openCompline()
        assertTrue(view.keepScreenOn)
        // Multi-window / split-screen pause releases keepScreenOn immediately.
        owner.registry.currentState = Lifecycle.State.STARTED
        advance(1_000L)
        assertFalse(view.keepScreenOn)
        // Returning to RESUMED restores it cleanly.
        owner.registry.currentState = Lifecycle.State.RESUMED
        advance(1_000L)
        assertTrue(view.keepScreenOn)
    }

    @Test
    fun partiallyVisibleClosingCrossStaysOnTenMinuteTimer() {
        val (_, view) = openCompline()
        val list = compose.onNode(hasScrollToIndexAction())
        // Scroll to the epilogue so it sits at the bottom, then drag down enough that the epilogue
        // still peeks into the viewport while its closing cross (26.4dp..66.4dp down the item) is
        // cut off by the bottom edge.
        list.performScrollToKey("epilogue")
        advance(500L)
        val density = app.resources.displayMetrics.density
        val allHoursTop = compose.onNodeWithText("All hours").fetchSemanticsNode().boundsInRoot.top
        // Epilogue starts ~150dp above "All hours"; move content down so epilogue top lands ~40dp above bottom (844dp).
        val epilogueTop = allHoursTop - 150f * density
        val targetTop = (844f - 40f) * density
        val dragPx = (targetTop - epilogueTop).coerceAtLeast(100f)
        list.performTouchInput {
            down(Offset(centerX, 100f))
            moveBy(Offset(0f, dragPx))
            up()
        }
        advance(500L)
        // Epilogue's bottom links are off screen while epilogue itself peeks in with the cross not whole.
        assertTrue(compose.onAllNodesWithText("All hours").fetchSemanticsNodes().isEmpty())
        // Must stay on the 10-minute idle timer (still awake past 3 minutes).
        advance(4 * 60_000L)
        assertTrue(view.keepScreenOn)
        advance(7 * 60_000L)
        assertFalse(view.keepScreenOn)
    }

    @Test
    fun scrollingUpAwayFromClosingCrossRevertsThreeMinuteTimerToTenMinutes() {
        val (_, view) = openCompline()
        val list = compose.onNode(hasScrollToIndexAction())
        // Reach the closing cross (3-minute timer starts).
        list.performScrollToKey("epilogue")
        advance(120_000L)
        assertTrue(view.keepScreenOn)
        // Scroll back up away from the closing cross: timer reverts to 10 minutes.
        list.performScrollToIndex(0)
        advance(4 * 60_000L)
        assertTrue(view.keepScreenOn)
        advance(7 * 60_000L)
        assertFalse(view.keepScreenOn)
    }

    @Test
    fun navigatingAwayFromHourClearsWakeLock() {
        val compline = Office.core.compose("compline", day.year, day.monthValue, day.dayOfMonth, "private")
        val home = Office.core.home(day.toCivil(), day.toCivil(), 18)
        var shown by mutableStateOf<Shown>(Shown(Entry(1, Page.Hour(day, "compline")), Content.Hour(compline)))
        val owner = Owner()
        lateinit var view: View
        compose.setContent {
            view = LocalView.current
            CompositionLocalProvider(LocalLifecycleOwner provides owner) {
                OfficeTheme(choice = ThemeChoice.NAVE) {
                    OfficeApp(
                        shown = shown, behind = null, motion = Motion.BACK, onBack = null, today = day, hours = hourNames(),
                        form = "private", theme = ThemeChoice.NAVE, textSize = TextSize.DEFAULT, insets = PaddingValues(),
                        onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                        reminders = ReminderStore(app).load(), reminderStatus = ReminderStatus(notificationsAllowed = true, exactAllowed = true),
                        onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                        entries = listOf(shown.entry.id),
                    )
                }
            }
        }
        compose.waitForIdle()
        assertTrue(view.keepScreenOn)
        shown = Shown(Entry(2, Page.Home(day)), Content.Home(home))
        compose.waitForIdle()
        assertFalse(view.keepScreenOn)
    }
}
