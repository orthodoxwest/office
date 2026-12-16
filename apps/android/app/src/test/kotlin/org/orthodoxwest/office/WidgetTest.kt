package org.orthodoxwest.office

import android.app.AlarmManager
import android.app.Application
import android.appwidget.AppWidgetManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.util.SizeF
import android.view.LayoutInflater
import android.view.View
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import androidx.test.core.app.ApplicationProvider
import java.io.File
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The Hybrid Diurnal Leaf widget's text, ornaments, footprints, refreshes, TalkBack labels, and renders (build/screenshots/widget-*.png). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w390dp-h844dp-xxhdpi")
class WidgetTest {
    private val app: Application = ApplicationProvider.getApplicationContext()

    @Before
    fun resetPrefs() {
        app.getSharedPreferences("office", Context.MODE_PRIVATE).edit().clear().commit()
        app.getSharedPreferences("reminders", Context.MODE_PRIVATE).edit().clear().commit()
        app.getSharedPreferences("widget_preview", Context.MODE_PRIVATE).edit().clear().commit()
    }

    private fun choose(theme: ThemeChoice) =
        app.getSharedPreferences("office", Context.MODE_PRIVATE).edit().putString("theme", theme.name).commit()

    /** Inflates the widget RemoteViews as a launcher would, at `widthDp`×`heightDp`, and writes a PNG for visual review. */
    private fun renderWidget(
        now: LocalDateTime,
        theme: ThemeChoice,
        name: String,
        widthDp: Int,
        heightDp: Int,
    ): Pair<WidgetData, View> {
        choose(theme)
        val data = Widgets.buildData(app, now)
        val views = Widgets.buildViewsForSize(app, data, widthDp.toFloat(), heightDp.toFloat(), theme)
        val view = views.apply(app, FrameLayout(app))
        snapshot(view, widthDp, heightDp, darkBackdrop = theme == ThemeChoice.APSE, name = name)
        return data to view
    }

    private fun snapshot(view: View, widthDp: Int, heightDp: Int, darkBackdrop: Boolean, name: String) {
        val d = app.resources.displayMetrics.density
        val w = (widthDp * d).toInt()
        val h = (heightDp * d).toInt()
        view.measure(View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(h, View.MeasureSpec.EXACTLY))
        view.layout(0, 0, w, h)
        val pad = (16 * d).toInt()
        val bitmap = Bitmap.createBitmap(w + pad * 2, h + pad * 2, Bitmap.Config.ARGB_8888)
        Canvas(bitmap).apply {
            drawColor(if (darkBackdrop) 0xFF1A2029.toInt() else 0xFFD9D3C7.toInt())
            translate(pad.toFloat(), pad.toFloat())
            view.draw(this)
        }
        File("build/screenshots").mkdirs()
        File("build/screenshots/$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun rendersHybridDiurnalLeafAcrossAllFootprintsAndStressDays() {
        // Wed, Jan 14, 2026: St Hilary + commemoration of St Felix of Nola (Nave & Apse, 4×2, 2×2, 4×1).
        val jan14 = LocalDateTime.of(2026, 1, 14, 17, 30)
        val (d14, v14) = renderWidget(jan14, ThemeChoice.NAVE, "widget-4x2-nave", 328, 160)
        assertEquals("WED · JAN 14", v14.findViewById<TextView>(R.id.widget_date).text.toString())
        assertTrue(v14.findViewById<TextView>(R.id.widget_feast).text.toString().contains("Hilary"))
        assertTrue(v14.findViewById<TextView>(R.id.widget_comm).text.toString().contains("Felix"))
        assertEquals("Pray Vespers", v14.findViewById<TextView>(R.id.widget_pray_label).text.toString())
        assertEquals(View.VISIBLE, v14.findViewById<TextView>(R.id.widget_pray_label).visibility)
        assertEquals(View.GONE, v14.findViewById<TextView>(R.id.widget_pray_kept).visibility)
        assertEquals(View.GONE, v14.findViewById<ImageView>(R.id.widget_kept_cross).visibility)
        assertEquals(View.VISIBLE, v14.findViewById<ImageView>(R.id.widget_image_day).visibility)
        assertEquals(View.GONE, v14.findViewById<ImageView>(R.id.widget_image_night).visibility)
        assertTrue(v14.findViewById<View>(R.id.widget_day).contentDescription.toString().contains("Also"))
        assertTrue(v14.findViewById<View>(R.id.widget_pray).contentDescription.toString().contains("Pray Vespers"))
        assertTrue(d14.commemorations.any { it.contains("Felix") })

        val (_, v14Apse) = renderWidget(jan14, ThemeChoice.APSE, "widget-4x2-apse", 328, 160)
        assertEquals(View.GONE, v14Apse.findViewById<ImageView>(R.id.widget_image_day).visibility)
        assertEquals(View.VISIBLE, v14Apse.findViewById<ImageView>(R.id.widget_image_night).visibility)

        val (_, v2x2) = renderWidget(jan14, ThemeChoice.APSE, "widget-2x2-apse", 156, 156)
        assertEquals("Vespers", v2x2.findViewById<TextView>(R.id.widget_pray_label).text.toString())
        assertTrue(v2x2.findViewById<TextView>(R.id.widget_comm).text.toString().startsWith("Also "))

        val (_, v4x1) = renderWidget(jan14, ThemeChoice.NAVE, "widget-4x1-nave", 328, 64)
        assertEquals("Vespers", v4x1.findViewById<TextView>(R.id.widget_pray_label).text.toString())
        assertEquals(View.VISIBLE, v4x1.findViewById<TextView>(R.id.widget_comm).visibility)

        // Fri, Jan 16, 2026: Feria + Abstinence + commemoration of St Marcellus I.
        val jan16 = LocalDateTime.of(2026, 1, 16, 9, 30)
        val (d16, v16) = renderWidget(jan16, ThemeChoice.NAVE, "widget-4x2-feria-fast", 328, 160)
        assertTrue(d16.penitential.isNotEmpty())
        assertEquals(View.VISIBLE, v16.findViewById<TextView>(R.id.widget_fast).visibility)
        assertEquals(View.VISIBLE, v16.findViewById<TextView>(R.id.widget_comm).visibility)
        assertEquals("terce", d16.hour)

        // Sun, Jan 18, 2026: Heavy Sunday with 3 commemorations.
        val jan18 = LocalDateTime.of(2026, 1, 18, 6, 30)
        val (d18, v18) = renderWidget(jan18, ThemeChoice.NAVE, "widget-4x2-three-comms", 328, 160)
        assertEquals(3, d18.commemorations.size)
        assertTrue(v18.findViewById<TextView>(R.id.widget_comm).text.toString().contains(" and "))

        // Mon, Nov 2, 2026: All Souls' Day (longest name, italic alias, commemoration, bare black).
        val nov2 = LocalDateTime.of(2026, 11, 2, 17, 30)
        val (dNov2, vNov2) = renderWidget(nov2, ThemeChoice.APSE, "widget-4x2-allsouls-black", 328, 160)
        assertEquals("black", dNov2.color)
        assertTrue(dNov2.feastAlias.isNotEmpty())
        assertTrue(vNov2.findViewById<TextView>(R.id.widget_feast).text.toString().contains(dNov2.feastAlias))

        // Thu, Dec 24, 2026: Vigil of the Nativity + Fasting & Abstinence + First Vespers eve.
        val dec24 = LocalDateTime.of(2026, 12, 24, 17, 30)
        val (dDec24, vDec24) = renderWidget(dec24, ThemeChoice.APSE, "widget-4x2-eve-vigil", 328, 160)
        assertTrue(dDec24.prayGloss.contains("First Vespers"))
        assertTrue(vDec24.findViewById<TextView>(R.id.widget_pray_gloss).text.toString().contains("First Vespers"))
        assertEquals(2, dDec24.penitential.size)

        // Sun, Mar 22, 2026: IV Sunday in Lent (Laetare — Rose Sunday under the Orthodox Paschalion).
        val mar22 = LocalDateTime.of(2026, 3, 22, 17, 30)
        val (dMar22, _) = renderWidget(mar22, ThemeChoice.NAVE, "widget-4x2-rose-sunday", 328, 160)
        assertEquals("rose", dMar22.color)

        // Fri, Dec 25, 2026: Christmas Day 1st Class (2×2 Nave unprayed, then 4×2 & 4×1 Apse kept with Prime reminder).
        val dec25 = LocalDateTime.of(2026, 12, 25, 6, 30)
        renderWidget(dec25, ThemeChoice.NAVE, "widget-2x2-nave", 156, 156)

        Prayed.mark(app, LocalDate.of(2026, 12, 25), "lauds")
        Widgets.worker.submit {}.get()
        ReminderStore(app).save(
            ReminderSettings(
                on = true,
                hours = listOf(
                    HourReminder("lauds", "Lauds", true, LocalTime.of(6, 0)),
                    HourReminder("prime", "Prime", true, LocalTime.of(7, 0)),
                    HourReminder("vespers", "Vespers", true, LocalTime.of(18, 0)),
                ),
                days = DayOfWeek.entries.toSet(),
                lead = 10,
            ),
        )
        val (dDec25Kept, vDec25) = renderWidget(dec25, ThemeChoice.APSE, "widget-4x2-christmas-kept", 328, 160)
        assertTrue(dDec25Kept.firstClass)
        assertTrue(dDec25Kept.prayed)
        assertTrue("expected Prime with time, got: ${dDec25Kept.nextNote}", dDec25Kept.nextNote.startsWith("Prime · "))
        assertEquals(View.GONE, vDec25.findViewById<TextView>(R.id.widget_pray_label).visibility)
        assertEquals(View.VISIBLE, vDec25.findViewById<TextView>(R.id.widget_pray_kept).visibility)
        assertEquals("Lauds kept", vDec25.findViewById<TextView>(R.id.widget_pray_kept).text.toString())
        assertEquals(View.VISIBLE, vDec25.findViewById<ImageView>(R.id.widget_kept_cross).visibility)
        assertTrue(vDec25.findViewById<View>(R.id.widget_pray).contentDescription.toString().contains("Lauds kept"))
        renderWidget(dec25, ThemeChoice.APSE, "widget-4x1-apse-kept", 328, 64)

        // Fallback XML picker preview (Android 8–14).
        val preview = LayoutInflater.from(app).inflate(R.layout.widget_preview, FrameLayout(app), false)
        snapshot(preview, 328, 160, darkBackdrop = false, name = "widget-preview-xml")
    }

    @Test
    fun keptHourWithoutRemindersNamesOnlyTheNextHour() {
        val morning = LocalDateTime.of(2026, 1, 14, 6, 15)
        Prayed.mark(app, morning.toLocalDate(), "lauds")
        Widgets.worker.submit {}.get()
        val data = Widgets.buildData(app, morning)
        assertTrue(data.prayed)
        assertEquals("Next: Prime", data.nextNote)

        val night = LocalDateTime.of(2026, 1, 14, 21, 30)
        Prayed.mark(app, night.toLocalDate(), "compline")
        Widgets.worker.submit {}.get()
        val nightData = Widgets.buildData(app, night)
        assertTrue(nightData.prayed)
        assertTrue(nightData.settled)
        assertEquals("Next: Lauds", nightData.nextNote)
    }

    @Test
    fun defaultThemePopulatesBothDayAndNightGroundsWithinMemoryBudget() {
        val jan14 = LocalDateTime.of(2026, 1, 14, 17, 30)
        val data = Widgets.buildData(app, jan14)
        val sizes = listOf(SizeF(156f, 156f), SizeF(328f, 64f), SizeF(328f, 160f))
        val scale = Widgets.renderScale(app, sizes, ThemeChoice.DEFAULT)
        val totalBytes = sizes.sumOf { s ->
            val day = WidgetLeaf.renderGround(app, data, s.width, s.height, dark = false, scale = scale)
            val night = WidgetLeaf.renderGround(app, data, s.width, s.height, dark = true, scale = scale)
            assertEquals(Bitmap.Config.ARGB_8888, day.config)
            assertEquals(Bitmap.Config.ARGB_8888, night.config)
            day.allocationByteCount.toLong() + night.allocationByteCount.toLong()
        }
        assertTrue("total ARGB_8888 bytes ($totalBytes) should stay comfortably under 1.5 MB", totalBytes <= 1_500_000L)

        val views = Widgets.buildViewsForSize(app, data, 328f, 160f, ThemeChoice.DEFAULT)
        val inflated = views.apply(app, FrameLayout(app))
        assertNotNull(inflated.findViewById<ImageView>(R.id.widget_image_day).drawable)
        assertNotNull(inflated.findViewById<ImageView>(R.id.widget_image_night).drawable)
    }

    @Test
    fun choosesCorrectFootprintForEachSize() {
        assertEquals(WidgetShape.LEAF_4X2, WidgetLeaf.shapeFor(328f, 160f))
        assertEquals(WidgetShape.LEAF_4X2, WidgetLeaf.shapeFor(250f, 110f))
        assertEquals(WidgetShape.COMPACT_2X2, WidgetLeaf.shapeFor(156f, 156f))
        assertEquals(WidgetShape.COMPACT_2X2, WidgetLeaf.shapeFor(180f, 120f))
        assertEquals(WidgetShape.STRIP_4X1, WidgetLeaf.shapeFor(328f, 64f))
        assertEquals(WidgetShape.STRIP_4X1, WidgetLeaf.shapeFor(180f, 60f))
    }

    @Test
    fun refreshesAtEachChangeOfHourAndAtMidnight() {
        val at = { h: Int, m: Int -> LocalDateTime.of(2026, 3, 15, h, m) }
        assertEquals(at(17, 0), Widgets.nextChange(at(13, 40)))
        assertEquals(at(20, 0), Widgets.nextChange(at(17, 0)))
        assertEquals(at(0, 0).plusDays(1), Widgets.nextChange(at(21, 15)))
        assertEquals(at(2, 0), Widgets.nextChange(at(0, 5)))
    }

    @Test
    fun onlyAPlacedWidgetSetsItsNextRefresh() {
        val alarms = shadowOf(app.getSystemService(AlarmManager::class.java))
        Widgets.refresh(app, LocalDateTime.of(2026, 3, 15, 13, 40))
        assertEquals(0, alarms.scheduledAlarms.size)
        shadowOf(AppWidgetManager.getInstance(app)).createWidget(OfficeWidget::class.java, R.layout.widget_leaf_4x2)
        // Placing it refreshes in the background; let that finish so it cannot re-set the alarm after stop.
        Widgets.worker.submit {}.get()
        Widgets.refresh(app, LocalDateTime.of(2026, 3, 15, 13, 40))
        // Never waking the phone for it.
        assertEquals(AlarmManager.RTC, alarms.scheduledAlarms.single().getType())
        Widgets.stop(app)
        assertEquals(0, alarms.scheduledAlarms.size)
        assertFalse(alarms.scheduledAlarms.isNotEmpty())
    }
}
