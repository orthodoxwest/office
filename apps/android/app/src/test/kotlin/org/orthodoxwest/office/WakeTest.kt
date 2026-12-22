package org.orthodoxwest.office

import android.app.Application
import android.view.View
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performScrollToKey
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
 * scroll anywhere; three minutes after the closing cross came wholly into view while it stays
 * there; a return to the app or the next scroll takes it again and restarts the clock.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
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

    @Test
    fun theScreenSleepsThreeMinutesAfterTheEndCameWhollyIntoView() {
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
}
