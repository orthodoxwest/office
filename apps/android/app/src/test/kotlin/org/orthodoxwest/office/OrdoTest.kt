package org.orthodoxwest.office

import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import java.time.LocalDate
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Ordo focus scrolling (FIRST_DAY_ITEM) and phone rank-key Back handling. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "w390dp-h844dp-xxhdpi")
class OrdoTest {
    @get:Rule
    val compose = createComposeRule()

    private val today = LocalDate.of(2026, 3, 15)
    private val march = Office.core.ordoMonth(2026, 3)

    private fun state(s: String) = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, s)

    private fun showOrdo(focusDay: Int, wide: Boolean = false, front: Boolean = true): () -> Unit {
        lateinit var dispatchBack: () -> Unit
        compose.setContent {
            val backOwner = LocalOnBackPressedDispatcherOwner.current!!
            dispatchBack = { backOwner.onBackPressedDispatcher.onBackPressed() }
            OfficeTheme(choice = ThemeChoice.NAVE) {
                CompositionLocalProvider(LocalWide provides wide, LocalPageFront provides front) {
                    OrdoScreen(
                        month = march,
                        year = 2026,
                        monthNumber = 3,
                        today = today,
                        chrome = {},
                        insets = PaddingValues(),
                        onMonth = { _, _ -> },
                        onToday = {},
                        onYear = {},
                        onDay = {},
                        focusDay = focusDay,
                    )
                }
            }
        }
        compose.waitForIdle()
        return dispatchBack
    }

    @Test
    fun focusDayOneKeepsDayOneVisibleOnPhone() {
        showOrdo(focusDay = 1, wide = false)
        compose.onNode(hasContentDescription("Sunday, March 1.", substring = true)).assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "w1024dp-h1366dp-xhdpi")
    fun focusDayOneKeepsDayOneVisibleOnWideScreen() {
        showOrdo(focusDay = 1, wide = true)
        compose.onNode(hasContentDescription("Sunday, March 1.", substring = true)).assertIsDisplayed()
    }

    @Test
    fun focusDayFifteenLandsOnDayFourteenOnPhone() {
        showOrdo(focusDay = 15, wide = false)
        val day14 = compose.onNode(hasContentDescription("Saturday, March 14.", substring = true)).assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        val day15 = compose.onNode(hasContentDescription("Sunday, March 15, today.", substring = true)).assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        assertTrue("expected day 14 above day 15", day14.top < day15.top)
        // Day 13 is scrolled above day 14 (off screen or hidden behind the pinned heading).
        val heading = compose.onNodeWithText("March").fetchSemanticsNode().boundsInRoot
        val day13Nodes = compose.onAllNodesWithContentDescription("Friday, March 13.", substring = true).fetchSemanticsNodes()
        assertTrue(
            "expected day 13 above pinned month heading",
            day13Nodes.isEmpty() || day13Nodes.single().boundsInRoot.bottom <= heading.bottom + 2f,
        )
    }

    @Test
    @Config(qualifiers = "w1024dp-h600dp-xhdpi")
    fun focusDayFifteenLandsOnDayFourteenOnWideScreen() {
        showOrdo(focusDay = 15, wide = true)
        val day14 = compose.onNode(hasContentDescription("Saturday, March 14.", substring = true)).assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        val day15 = compose.onNode(hasContentDescription("Sunday, March 15, today.", substring = true)).assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        assertTrue("expected day 14 above day 15", day14.top < day15.top)
        val heading = compose.onNodeWithText("March").fetchSemanticsNode().boundsInRoot
        val day13Nodes = compose.onAllNodesWithContentDescription("Friday, March 13.", substring = true).fetchSemanticsNodes()
        assertTrue(
            "expected day 13 above pinned month heading",
            day13Nodes.isEmpty() || day13Nodes.single().boundsInRoot.bottom <= heading.bottom + 2f,
        )
    }

    @Test
    fun backClosesPhoneRankKeyDisclosureOnlyWhenFront() {
        val back = showOrdo(focusDay = 0, wide = false, front = true)
        val toggle = compose.onNodeWithText("Rank key")
        toggle.assert(state("Collapsed"))
        toggle.performClick()
        compose.waitForIdle()
        toggle.assert(state("Expanded"))
        compose.runOnIdle { back() }
        compose.waitForIdle()
        toggle.assert(state("Collapsed"))
    }

    @Test
    fun exitingOrdoDoesNotInterceptBackForRankKey() {
        val back = showOrdo(focusDay = 0, wide = false, front = false)
        val toggle = compose.onNodeWithText("Rank key")
        toggle.performClick()
        compose.waitForIdle()
        toggle.assert(state("Expanded"))
        compose.runOnIdle { back() }
        compose.waitForIdle()
        // Not front, so its BackHandler stayed disabled and did not consume Back.
        toggle.assert(state("Expanded"))
    }
}
