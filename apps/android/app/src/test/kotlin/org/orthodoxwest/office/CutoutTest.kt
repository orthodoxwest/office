package org.orthodoxwest.office

import android.graphics.Rect
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Where the page begins under a camera cutout with the status bar put away (Cutout.kt). */
@RunWith(RobolectricTestRunner::class)
class CutoutTest {
    // A Pixel 11 upright, at 2.625px a dp: a 176px cutout band, the header's row 131px.
    private val width = 1080
    private val band = 176
    private val row = 131

    @Test
    fun centredHoleLetsTheHeaderRise() {
        val hole = Rect(510, 40, 570, 100)
        assertEquals(0, topClearance(0, band, listOf(hole), width, row))
    }

    @Test
    fun aDeepCentredHoleKeepsTheHeaderBelowIt() {
        val hole = Rect(500, 0, 580, 160)
        assertEquals(160 - row, topClearance(0, band, listOf(hole), width, row))
    }

    @Test
    fun aCornerHoleKeepsTheBand() {
        val hole = Rect(60, 40, 120, 100)
        assertEquals(band, topClearance(0, band, listOf(hole), width, row))
    }

    @Test
    fun aWideNotchKeepsTheBand() {
        val notch = Rect(300, 0, 780, 120)
        assertEquals(band, topClearance(0, band, listOf(notch), width, row))
    }

    @Test
    fun aShownStatusBarKeepsItsHeight() {
        val hole = Rect(510, 40, 570, 100)
        assertEquals(band, topClearance(band, band, listOf(hole), width, row))
    }

    @Test
    fun noCutoutNoBand() {
        assertEquals(0, topClearance(0, 0, emptyList(), width, row))
    }
}
