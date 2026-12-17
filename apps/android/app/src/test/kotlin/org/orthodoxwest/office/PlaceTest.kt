package org.orthodoxwest.office

import android.app.Application
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.SaverScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.SavedStateHandle
import androidx.test.core.app.ApplicationProvider
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.HourView
import org.orthodoxwest.office.core.PrayedReading
import org.orthodoxwest.office.core.hourNames
import org.orthodoxwest.office.core.reopensAtPlace
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A return after Android has closed the app in the background lands where the reader was. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "w390dp-h844dp-xxhdpi")
class PlaceTest {
    @get:Rule
    val compose = createComposeRule()

    private val app: Application = ApplicationProvider.getApplicationContext()
    private val lent = LocalDate.of(2026, 3, 15)
    private val keys = List(20) { "row $it" }

    private fun rows(view: HourView) = HourRows(hourSections(view)) { _, _ -> true }

    private fun restored(before: HourRows, after: HourRows, key: String): Pair<String, Int> {
        val index = before.keys.indexOf(key)
        assertTrue(index >= 0)
        val saved = with(placeSaver({ 0L }, { true }, before.keys)) {
            SaverScope { true }.save(LazyListState(index, 40))
        }!!
        val state = placeSaver({ 0L }, { true }, after.keys).restore(saved)!!
        return after.keys[state.firstVisibleItemIndex] to state.firstVisibleItemScrollOffset
    }

    @Test
    fun returningAfterAFormChangeKeepsTheWordsThatMovedAndTheirOffset() {
        // The priest's longer confession moves the psalms at Compline.
        val before = rows(Office.core.compose("compline", 2026, 3, 15, "private"))
        val after = rows(Office.core.compose("compline", 2026, 3, 15, "priest"))
        val moved = before.keys.first { "|VERSE|" in it }
        assertTrue(before.keys.indexOf(moved) < after.keys.indexOf(moved))
        assertEquals(moved to 40, restored(before, after, moved))
        assertEquals(moved to 40, restored(after, before, moved))
    }

    @Test
    fun aFormChosenInPlaceFindsTheReplacementBeforeTheNextMeasure() {
        val original = Office.core.compose("vespers", 2026, 3, 15, "private")
        val priest = Office.core.compose("vespers", 2026, 3, 15, "priest")
        // The same passage with a different marker, and two extra lines before it.
        val passage = original.sections.first { it.blocks.size > 5 && !it.collapsible }
        val line = passage.blocks[4]
        val replacement = passage.copy(blocks = passage.blocks.take(2) + passage.blocks.toMutableList().apply {
            this[4] = line.copy(marker = "changed")
        })
        val before = original.copy(sections = listOf(passage) + original.sections)
        val after = priest.copy(sections = listOf(replacement) + priest.sections)
        var form by mutableStateOf("private")
        var hour by mutableStateOf(before)
        compose.setContent {
            OfficeTheme(choice = ThemeChoice.NAVE) {
                HourScreen(hour, lent, lent, hourNames(), form, {}, PaddingValues(), {}, { form = it }, { _, _ -> }, {})
            }
        }
        compose.onNodeWithText("Prayer form", substring = true).performClick()
        compose.onNodeWithText(PRAYER_FORMS.first { it.first == "priest" }.third).performClick()
        compose.waitForIdle()
        assertEquals("priest", form)
        val list = compose.onNode(hasScrollToIndexAction())
        fun position() = list.fetchSemanticsNode().config[SemanticsProperties.VerticalScrollAxisRange].value()
        // The core returns asynchronously. The reader has moved on while waiting.
        list.performScrollToIndex(7)
        val old = position()
        hour = after
        compose.waitForIdle()
        val moved = position()
        list.performScrollToIndex(9)
        assertTrue(moved > old)
        assertEquals(position(), moved)
    }

    @Test
    fun theMartyrologyMovesThePrayersAfterPrimeWithoutLosingThem() {
        val off = rows(Office.core.compose("prime", 2026, 9, 7, "private", "off", false))
        val on = rows(Office.core.compose("prime", 2026, 9, 7, "private", "on", false))
        val chapter = rows(Office.core.compose("prime", 2026, 9, 7, "private", "chapter", false))
        val after = off.keys.first { it.startsWith("toggle Prayers After") }
        assertTrue(on.keys.indexOf(after) > off.keys.indexOf(after))
        assertEquals(after to 40, restored(off, on, after))
        assertEquals(after to 40, restored(on, off, after))
        assertTrue(chapter.keys.indexOf(after) > on.keys.indexOf(after))
        assertEquals(after to 40, restored(on, chapter, after))
        assertEquals(after to 40, restored(chapter, off, after))
    }

    @Test
    fun chantStandsInForTheSameStanzaAndBack() {
        val said = rows(Office.core.compose("compline", 2026, 10, 7, "private", "off", false))
        val sung = rows(Office.core.compose("compline", 2026, 10, 7, "private", "off", true))
        val stanza = said.keys.first { "|STANZA|" in it && "To thee" in it }
        val score = sung.keys.first { "|SCORE|" in it && "To thee" in it }
        assertEquals(score to 0, restored(said, sung, stanza))
        assertEquals(stanza to 0, restored(sung, said, score))
    }

    @Test
    fun repeatedSectionsAndLinesHaveDistinctKeysAndWordSpans() {
        val view = Office.core.compose("prime", 2026, 9, 7, "private")
        val section = view.sections.first()
        val line = section.blocks.first()
        val twice = section.copy(blocks = listOf(line, line))
        val before = rows(view.copy(sections = listOf(twice, twice)))
        assertEquals(before.keys.size, before.keys.distinct().size)
        assertEquals(4, before.spans.size)
        val (first, second) = before.sections[1].blocks
        assertTrue(first.endsWith("#0") && second.endsWith("#1"))
        assertEquals(before.spans.getValue(first).second, before.spans.getValue(second).first, 0.0)
        val other = line.copy(marker = "changed")
        val after = rows(view.copy(sections = listOf(twice, twice.copy(blocks = listOf(other, other)))))
        assertEquals(after.sections[1].blocks[1] to 0, restored(before, after, second))
        val fewer = rows(view.copy(sections = listOf(twice, twice.copy(blocks = listOf(other)))))
        assertEquals(fewer.sections[1].blocks[0] to 0, restored(before, fewer, second))
    }

    @Test
    fun aPostureCueKeepsTheGloriaPatriOfTheSamePsalmAtSext() {
        val before = rows(Office.core.compose("sext", 2026, 1, 13, "private"))
        val after = rows(Office.core.compose("sext", 2026, 1, 13, "priest"))
        // The Gloria Patri after the second psalm gains a bow.
        fun gloria(rows: HourRows) = rows.keys.filter { "|GLORIA_PATRI|" in it }[1]
        val saved = gloria(before)
        val replacement = gloria(after)
        assertTrue("Bow." !in saved && "Bow." in replacement)
        assertEquals(replacement to 0, restored(before, after, saved))
    }

    @Test
    fun missingWordsStayInTheSectionAndAClosedSectionUsesItsHeading() {
        val view = Office.core.compose("prime", 2026, 9, 7, "private")
        val before = rows(view)
        val section = before.sections.first()
        val line = section.blocks.last()
        val trimmed = rows(view.copy(sections = listOf(view.sections.first().copy(blocks = view.sections.first().blocks.take(1)))))
        assertEquals(section.blocks.first() to 0, restored(before, trimmed, line))
        val saved = with(OpenHourSections) { SaverScope { true }.save(mutableStateMapOf(section.key to false)) }!!
        val open = OpenHourSections.restore(saved)!!
        val shifted = view.copy(sections = listOf(view.sections[1]) + view.sections)
        val closed = HourRows(hourSections(shifted)) { key, _ -> open[key] ?: true }
        assertEquals(section.toggle to 0, restored(before, closed, line))
        assertTrue(line !in closed.spans)
        assertTrue(OpenHourSections.restore(listOf(0, 1))!!.isEmpty())
    }

    @Test
    fun oldIndicesAreBoundedAndMissingSectionsUseTheNearestPosition() {
        val saver = placeSaver({ 0L }, { true }, keys)
        val old = saver.restore(listOf(12L, 40L, 0L, 0L, 0L))!!
        assertEquals(12, old.firstVisibleItemIndex)
        assertEquals(40, old.firstVisibleItemScrollOffset)
        assertEquals(keys.lastIndex, saver.restore(listOf(100L, 0L))!!.firstVisibleItemIndex)
        assertEquals(0 to 0, readingPlace(emptyList(), "gone#0|rubric||Words#0", 2, 10))
        assertEquals(10 to 0, readingPlace(keys, "gone#0|rubric||Words#0", 10, 40))
    }

    @Test
    fun theWayBackIsRestored() {
        val saved = SavedStateHandle()
        val before = OfficeViewModel(app, saved)
        before.open(Page.Ordo(2026, 3))
        before.open(Page.Hour(lent, "vespers"))
        // A new process, handed the saved state.
        val after = OfficeViewModel(app, saved)
        assertEquals(Page.Hour(lent, "vespers"), after.page)
        assertEquals(before.entries.toList(), after.entries.toList())
        after.back()
        assertEquals(Page.Ordo(2026, 3), after.page)
        // New visits never reuse a restored one's id, and so never its scroll position.
        after.open(Page.Hour(lent, "compline"))
        assertTrue(after.entry.id > before.entries.maxOf { it.id })
    }

    @Test
    fun eachVisitKeepsItsScrollPosition() {
        val hour = Office.core.compose("vespers", 2026, 3, 15, "private")
        var entry by mutableLongStateOf(1)
        val restoring = StateRestorationTester(compose)
        restoring.setContent {
            OfficeTheme(choice = ThemeChoice.NAVE) {
                OfficeApp(
                    Page.Hour(lent, "vespers"), lent, hourNames(), null, hour, null, null, "private", ThemeChoice.NAVE, TextSize.DEFAULT, PaddingValues(),
                    onOpen = {}, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                    reminders = ReminderStore(app).load(), reminderStatus = ReminderStatus(notificationsAllowed = true, exactAllowed = true),
                    onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                    entry = entry, entries = listOf(1L, 2L),
                )
            }
        }
        val list = compose.onNode(hasScrollToIndexAction())
        fun position() = list.fetchSemanticsNode().config[SemanticsProperties.VerticalScrollAxisRange].value()
        list.performScrollToIndex(12)
        val read = position()
        assertTrue(read > 0f)
        restoring.emulateSavedInstanceStateRestore()
        assertEquals(read, position())
        // Another visit to the same hour starts at the top, and the first keeps its place.
        entry = 2
        compose.waitForIdle()
        assertEquals(0f, position())
        entry = 1
        compose.waitForIdle()
        assertEquals(read, position())
    }

    /**
     * The ribbon: an hour Android closed in the background opens at the reader's place only
     * within the core's limit and before it is prayed; one left by the app's own ways (saved in
     * front) keeps its place for Back.
     */
    @Test
    fun anHourTakenAwayOpensAtItsPlaceOnlyWithinTheLimit() {
        val now = System.currentTimeMillis()
        fun reopened(leftAt: Long, prayed: Boolean = false): Pair<Int, String?> {
            var marked: String? = null
            val saver = placeSaver(
                leftAt = { leftAt },
                reopens = { at -> reopensAtPlace(prayed, (System.currentTimeMillis() - at) / 1000.0) },
                keys = keys,
                mark = { marked = it },
            )
            val saved = with(saver) { SaverScope { true }.save(LazyListState(12, 40)) }!!
            return saver.restore(saved)!!.firstVisibleItemIndex to marked
        }
        assertEquals(12 to null, reopened(0L))
        assertEquals(12 to keys[12], reopened(now - 10 * 60_000L))
        assertEquals(0 to null, reopened(now - 46 * 60_000L))
        assertEquals(0 to null, reopened(now - 60_000L, prayed = true))
    }

    @Test
    fun onlyTheRestoredRowIsMarkedUntilTheFirstSwipe() {
        val fresh = PlaceStroke()
        val stroke = PlaceStroke()
        val saver = placeSaver({ 1L }, { true }, keys, mark = stroke::restore)
        val saved = with(saver) { SaverScope { true }.save(LazyListState(5, 40)) }!!
        val state = saver.restore(saved)!!
        assertEquals(null, stroke.row)
        compose.setContent {
            LazyColumn(Modifier.height(300.dp), state = state) {
                items(keys.size, key = { keys[it] }) { Spacer(Modifier.fillMaxWidth().height(80.dp)) }
            }
            LaunchedEffect(state) { fresh.follow(state) }
            LaunchedEffect(state) { stroke.follow(state) }
        }
        compose.waitForIdle()
        assertEquals(null, fresh.row)
        assertEquals(keys[5], stroke.row)
        assertEquals(40, state.firstVisibleItemScrollOffset)
        compose.onNode(hasScrollToIndexAction()).performTouchInput { swipeUp() }
        compose.waitForIdle()
        assertEquals(null, stroke.row)
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(5)
        assertEquals(null, stroke.row)
    }

    /**
     * The visit's place carries the prayed watch's reading, so an hour reopened at the place can
     * still earn its mark; an hour reopened at its top begins the reading again, and a place
     * saved before the reading was carried still restores.
     */
    @Test
    fun theKeptPlaceCarriesTheReading() {
        val now = System.currentTimeMillis()
        fun carried(leftAt: Long): PrayedReading? {
            var got: PrayedReading? = null
            val saver = placeSaver(
                keys = keys,
                leftAt = { leftAt },
                reopens = { at -> reopensAtPlace(false, (System.currentTimeMillis() - at) / 1000.0) },
                reading = { PrayedReading(640.0, 512.0) },
                carry = { got = it },
            )
            val saved = with(saver) { SaverScope { true }.save(LazyListState(12, 40)) }!!
            saver.restore(saved)
            return got
        }
        assertEquals(PrayedReading(640.0, 512.0), carried(now - 10 * 60_000L))
        assertEquals(PrayedReading(640.0, 512.0), carried(0L))
        assertEquals(null, carried(now - 46 * 60_000L))
        val older = placeSaver({ 0L }, { true }, keys).restore(listOf(12L, 40L, now - 60_000L))!!
        assertEquals(12, older.firstVisibleItemIndex)
    }
}
