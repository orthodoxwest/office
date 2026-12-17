package org.orthodoxwest.office

import android.app.AlarmManager
import android.app.Application
import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.util.SizeF
import android.view.LayoutInflater
import android.view.View
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import androidx.compose.ui.graphics.toArgb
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
        Settings.System.putString(app.contentResolver, Settings.System.TIME_12_24, "12")
    }

    private fun choose(theme: ThemeChoice) =
        app.getSharedPreferences("office", Context.MODE_PRIVATE).edit().putString("theme", theme.name).commit()

    private fun saveReminders(
        on: Boolean,
        chosen: Map<String, LocalTime>,
        days: Set<DayOfWeek> = DayOfWeek.entries.toSet(),
        lead: Int = 10,
    ) {
        val base = ReminderStore(app).load().hours
        val hours = base.map { h ->
            val t = chosen[h.hour]
            if (t != null) h.copy(chosen = true, time = t) else h.copy(chosen = false)
        }
        ReminderStore(app).save(ReminderSettings(on = on, hours = hours, days = days, lead = lead))
    }

    private fun configuredContext(night: Boolean? = null, fontScale: Float? = null): Context {
        val cfg = Configuration(app.resources.configuration)
        if (night != null) {
            val mask = cfg.uiMode and Configuration.UI_MODE_NIGHT_MASK.inv()
            cfg.uiMode = mask or if (night) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO
        }
        if (fontScale != null) cfg.fontScale = fontScale
        return app.createConfigurationContext(cfg)
    }

    /** Inflates the widget RemoteViews as a launcher would, at `widthDp`×`heightDp`, and writes a PNG for visual review. */
    private fun renderWidget(
        now: LocalDateTime,
        theme: ThemeChoice,
        name: String,
        widthDp: Int,
        heightDp: Int,
        ctx: Context = app,
        darkBackdrop: Boolean = theme == ThemeChoice.APSE,
    ): Pair<WidgetData, View> {
        choose(theme)
        val data = Widgets.buildData(ctx, now)
        val views = Widgets.buildViewsForSize(ctx, data, widthDp.toFloat(), heightDp.toFloat(), theme)
        val view = views.apply(ctx, FrameLayout(ctx))
        snapshot(view, widthDp, heightDp, darkBackdrop = darkBackdrop, name = name, ctx = ctx)
        return data to view
    }

    private fun snapshot(
        view: View,
        widthDp: Int,
        heightDp: Int,
        darkBackdrop: Boolean,
        name: String,
        ctx: Context = app,
    ) {
        val d = ctx.resources.displayMetrics.density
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
        // Wed, Jan 14, 2026: St Hilary + commemoration of St Felix of Nola (Nave & Apse, 4×2, 2×2, 4×1, narrow 2×1).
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
        assertEquals(230, v14.findViewById<ImageView>(R.id.widget_period).imageAlpha)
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
        assertEquals(View.VISIBLE, v4x1.findViewById<ImageView>(R.id.widget_period).visibility)

        // Narrow 2×1 strip (minResizeWidth = 140dp, 1 row): hides period glyph so the hour label fits without ellipsis.
        val (_, v2x1) = renderWidget(jan14, ThemeChoice.NAVE, "widget-2x1-narrow", 156, 64)
        assertEquals(View.GONE, v2x1.findViewById<ImageView>(R.id.widget_period).visibility)
        val narrowPray = v2x1.findViewById<TextView>(R.id.widget_pray_label)
        assertEquals(View.VISIBLE, narrowPray.visibility)
        assertEquals(0, narrowPray.layout.getEllipsisCount(0))

        // Fri, Jan 16, 2026: Feria + Abstinence + commemoration of St Marcellus I (both fast & comm shown on 4×2 AND 2×2).
        val jan16 = LocalDateTime.of(2026, 1, 16, 9, 30)
        val (d16, v16) = renderWidget(jan16, ThemeChoice.NAVE, "widget-4x2-feria-fast", 328, 160)
        assertTrue(d16.penitential.isNotEmpty())
        assertEquals(View.VISIBLE, v16.findViewById<TextView>(R.id.widget_fast).visibility)
        assertEquals(View.VISIBLE, v16.findViewById<TextView>(R.id.widget_comm).visibility)
        assertEquals("terce", d16.hour)

        val (_, v16Compact) = renderWidget(jan16, ThemeChoice.NAVE, "widget-2x2-feria-fast", 156, 156)
        assertEquals(View.VISIBLE, v16Compact.findViewById<TextView>(R.id.widget_fast).visibility)
        assertEquals(View.VISIBLE, v16Compact.findViewById<TextView>(R.id.widget_comm).visibility)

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
        // 4×1 fasting-only fallback when commemorations are empty.
        if (dDec24.commemorations.isEmpty()) {
            val (_, vDec24Strip) = renderWidget(dec24, ThemeChoice.NAVE, "widget-4x1-fast-only", 328, 64)
            assertEquals(View.VISIBLE, vDec24Strip.findViewById<TextView>(R.id.widget_fast).visibility)
            assertEquals(View.GONE, vDec24Strip.findViewById<TextView>(R.id.widget_comm).visibility)
            assertEquals(View.GONE, vDec24Strip.findViewById<TextView>(R.id.widget_date).visibility)
        }

        // Sun, Mar 22, 2026: IV Sunday in Lent (Laetare — Rose Sunday under the Orthodox Paschalion).
        val mar22 = LocalDateTime.of(2026, 3, 22, 17, 30)
        val (dMar22, _) = renderWidget(mar22, ThemeChoice.NAVE, "widget-4x2-rose-sunday", 328, 160)
        assertEquals("rose", dMar22.color)

        // Sun, Mar 29, 2026: V Sunday in Lent (Passion Sunday — Passiontide bronze/terracotta ornaments).
        val mar29 = LocalDateTime.of(2026, 3, 29, 17, 30)
        val (dMar29, _) = renderWidget(mar29, ThemeChoice.APSE, "widget-4x2-passiontide-apse", 328, 160)
        assertEquals("passiontide", dMar29.ornament)

        // Octave day without fasting: verifies octaveNote displays in full on 4×2 (no 32-char cutoff).
        val dec28 = LocalDateTime.of(2026, 12, 28, 17, 30)
        val (dDec28, vDec28) = renderWidget(dec28, ThemeChoice.NAVE, "widget-4x2-octave", 328, 160)
        assertTrue("expected octave note on Dec 28, got: '${dDec28.octaveNote}'", dDec28.octaveNote.isNotEmpty())
        assertEquals(View.VISIBLE, vDec28.findViewById<TextView>(R.id.widget_octave).visibility)
        assertTrue(vDec28.findViewById<TextView>(R.id.widget_octave).text.toString().contains(dDec28.octaveNote.uppercase()))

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
        assertEquals(184, vDec25.findViewById<ImageView>(R.id.widget_period).imageAlpha)
        assertTrue(vDec25.findViewById<View>(R.id.widget_pray).contentDescription.toString().contains("Lauds kept"))
        assertFalse(vDec25.findViewById<View>(R.id.widget_pray).contentDescription.toString().contains("·"))

        // 4×1 plain-day fallback (Christmas has no commemorations and no fasting → shows date line).
        val (_, vDec25Strip) = renderWidget(dec25, ThemeChoice.APSE, "widget-4x1-apse-kept", 328, 64)
        assertEquals(View.VISIBLE, vDec25Strip.findViewById<TextView>(R.id.widget_date).visibility)
        assertEquals(View.GONE, vDec25Strip.findViewById<TextView>(R.id.widget_comm).visibility)
        assertEquals(View.GONE, vDec25Strip.findViewById<TextView>(R.id.widget_fast).visibility)

        // Fallback XML picker preview (Android 12–14).
        val preview = LayoutInflater.from(app).inflate(R.layout.widget_preview, FrameLayout(app), false)
        snapshot(preview, 328, 160, darkBackdrop = false, name = "widget-preview-xml")
    }

    @Test
    fun twoByTwoApseRendersVisibleStarsInOpenSky() {
        val scale = 2.0f
        val christmas = Widgets.buildData(app, LocalDateTime.of(2026, 12, 25, 6, 30))
        val black = christmas.copy(color = "black") // Same sky base, drawStars() returns immediately on black days.
        val withStars = WidgetLeaf.renderGround(app, christmas, 156f, 156f, dark = true, scale = scale)
        val withoutStars = WidgetLeaf.renderGround(app, black, 156f, 156f, dark = true, scale = scale)

        // Inspect open sky band above the 2×2 divider (y in 72..106dp, x in 24..144dp).
        var starPixels = 0
        for (y in (72 * scale).toInt() until (106 * scale).toInt()) {
            for (x in (24 * scale).toInt() until (144 * scale).toInt()) {
                val a = withStars.getPixel(x, y)
                val b = withoutStars.getPixel(x, y)
                val delta = (Color.red(a) - Color.red(b)) + (Color.green(a) - Color.green(b)) + (Color.blue(a) - Color.blue(b))
                if (delta > 30) starPixels++
            }
        }
        assertTrue("expected visible stars in 2×2 Apse open sky, found $starPixels brighter pixels", starPixels >= 12)
    }

    @Test
    fun complineAfterMidnightUsesYesterdaysDateAndMarksKept() {
        val afterMidnight = LocalDateTime.of(2026, 1, 15, 0, 30)
        val unprayed = Widgets.buildData(app, afterMidnight)
        assertEquals("compline", unprayed.hour)
        assertEquals("2026-01-14", unprayed.prayDateIso)
        assertFalse(unprayed.prayed)
        assertFalse(unprayed.settled)

        Prayed.mark(app, LocalDate.of(2026, 1, 14), "compline")
        Widgets.worker.submit {}.get()

        val keptNoReminders = Widgets.buildData(app, afterMidnight)
        assertTrue(keptNoReminders.prayed)
        assertTrue(keptNoReminders.settled)
        assertEquals("Next: Lauds", keptNoReminders.nextNote)

        saveReminders(on = true, chosen = mapOf("lauds" to LocalTime.of(6, 0)))
        val keptWithReminder = Widgets.buildData(app, afterMidnight)
        assertEquals("Lauds · 6:00 AM", keptWithReminder.nextNote)

        // Verify tap PendingIntents route Compline to yesterday's ISO date and day area to HOME.
        val views = Widgets.buildViewsForSize(app, keptWithReminder, 328f, 160f, ThemeChoice.APSE)
        val inflated = views.apply(app, FrameLayout(app))
        inflated.findViewById<View>(R.id.widget_pray).performClick()
        val prayIntent = shadowOf(app).nextStartedActivity
        assertNotNull(prayIntent)
        assertEquals("compline", prayIntent.getStringExtra(EXTRA_HOUR))
        assertEquals("2026-01-14", prayIntent.getStringExtra(EXTRA_DATE))

        inflated.findViewById<View>(R.id.widget_day).performClick()
        val dayIntent = shadowOf(app).nextStartedActivity
        assertNotNull(dayIntent)
        assertEquals(Widgets.HOME, dayIntent.action)
    }

    @Test
    fun keptHourNextNoteHandlesLeadWindowMultiDayGap24HourClockAndEmptyChoices() {
        val morning = LocalDateTime.of(2026, 1, 14, 6, 15)
        Prayed.mark(app, morning.toLocalDate(), "lauds")
        Widgets.worker.submit {}.get()
        val plain = Widgets.buildData(app, morning)
        assertTrue(plain.prayed)
        assertEquals("Next: Prime", plain.nextNote)

        // Reminders on with 0 chosen hours falls back cleanly to next canonical hour.
        saveReminders(on = true, chosen = emptyMap())
        assertEquals("Next: Prime", Widgets.nextHourNote(app, morning, "lauds", morning.toLocalDate()))

        // Inside the 10-minute lead window (6:55 AM for 7:00 AM Prime): still reports Prime · 7:00 AM.
        saveReminders(
            on = true,
            chosen = mapOf("lauds" to LocalTime.of(6, 0), "prime" to LocalTime.of(7, 0)),
        )
        val inLeadWindow = LocalDateTime.of(2026, 1, 14, 6, 55)
        assertEquals("Prime · 7:00 AM", Widgets.nextHourNote(app, inLeadWindow, "lauds", inLeadWindow.toLocalDate()))

        // 24-hour clock preference formats without AM/PM.
        Settings.System.putString(app.contentResolver, Settings.System.TIME_12_24, "24")
        assertEquals("Prime · 07:00", Widgets.nextHourNote(app, inLeadWindow, "lauds", inLeadWindow.toLocalDate()))
        Settings.System.putString(app.contentResolver, Settings.System.TIME_12_24, "12")

        // Same-hour tomorrow reminder includes tomorrow's weekday so it is not misread as today.
        saveReminders(on = true, chosen = mapOf("lauds" to LocalTime.of(6, 0)))
        assertEquals("Lauds · Thu 6:00 AM", Widgets.nextHourNote(app, morning, "lauds", morning.toLocalDate()))

        // Multi-day gap (Wednesday with Sunday-only reminder) includes short weekday.
        saveReminders(
            on = true,
            chosen = mapOf("vespers" to LocalTime.of(18, 0)),
            days = setOf(DayOfWeek.SUNDAY),
        )
        assertEquals("Vespers · Sun 6:00 PM", Widgets.nextHourNote(app, morning, "lauds", morning.toLocalDate()))
    }

    @Test
    fun defaultThemeHonorsDayAndNightConfigurationsWithSeasonalTints() {
        val mar29 = LocalDateTime.of(2026, 3, 29, 17, 30) // Passion Sunday ("passiontide")
        val dayCtx = configuredContext(night = false)
        val (dataDay, viewDay) = renderWidget(mar29, ThemeChoice.DEFAULT, "widget-4x2-default-passiontide-day", 328, 160, ctx = dayCtx, darkBackdrop = false)
        assertEquals("passiontide", dataDay.ornament)
        assertEquals(View.VISIBLE, viewDay.findViewById<ImageView>(R.id.widget_image_day).visibility)
        assertEquals(View.GONE, viewDay.findViewById<ImageView>(R.id.widget_image_night).visibility)
        assertEquals(
            ornament(Nave, "passiontide").flat.copy(alpha = 0.75f).toArgb(),
            viewDay.findViewById<TextView>(R.id.widget_chevron).currentTextColor,
        )

        val nightCtx = configuredContext(night = true)
        val (_, viewNight) = renderWidget(mar29, ThemeChoice.DEFAULT, "widget-4x2-default-passiontide-night", 328, 160, ctx = nightCtx, darkBackdrop = true)
        assertEquals(View.GONE, viewNight.findViewById<ImageView>(R.id.widget_image_day).visibility)
        assertEquals(View.VISIBLE, viewNight.findViewById<ImageView>(R.id.widget_image_night).visibility)
        assertEquals(
            ornament(Apse, "passiontide").flat.toArgb(),
            viewNight.findViewById<TextView>(R.id.widget_date).currentTextColor,
        )
        assertEquals(
            ornament(Apse, "passiontide").flat.copy(alpha = 0.75f).toArgb(),
            viewNight.findViewById<TextView>(R.id.widget_chevron).currentTextColor,
        )
    }

    @Test
    fun clampsLargeSystemFontScaleWithoutClipping() {
        val largeCtx = configuredContext(fontScale = 2.0f)
        val density = largeCtx.resources.displayMetrics.density
        val dec25 = LocalDateTime.of(2026, 12, 25, 21, 30)
        Prayed.mark(app, dec25.toLocalDate(), "compline")
        Widgets.worker.submit {}.get()

        val (_, v4x2) = renderWidget(dec25, ThemeChoice.NAVE, "widget-4x2-font200", 328, 160, ctx = largeCtx)
        val feastDp4x2 = v4x2.findViewById<TextView>(R.id.widget_feast).textSize / density
        assertTrue("4×2 feast should clamp well below 2.0× scale, got ${feastDp4x2}dp", feastDp4x2 <= 21.0f)
        assertTrue("4×2 chevron should remain laid out inside bounds", v4x2.findViewById<TextView>(R.id.widget_chevron).width > 0)

        // Minimum-width 2×2 (140×140dp) with longest hour name ("Compline") kept at 200% font scale.
        val (_, v2x2) = renderWidget(dec25, ThemeChoice.APSE, "widget-2x2-font200", 140, 140, ctx = largeCtx)
        val cross2x2 = v2x2.findViewById<ImageView>(R.id.widget_kept_cross)
        val crossParent2x2 = cross2x2.parent as View
        assertTrue("2×2 chevron should remain visible at 140dp width & 200% fontScale", v2x2.findViewById<TextView>(R.id.widget_chevron).width > 0)
        assertTrue("2×2 kept cross must not be clipped on right (${cross2x2.right} <= ${crossParent2x2.width})", cross2x2.right <= crossParent2x2.width)

        val (_, v4x1) = renderWidget(dec25, ThemeChoice.NAVE, "widget-4x1-font200", 328, 64, ctx = largeCtx)
        val prayDp4x1 = v4x1.findViewById<TextView>(R.id.widget_pray_kept).textSize / density
        val cross4x1 = v4x1.findViewById<ImageView>(R.id.widget_kept_cross)
        val prayCol4x1 = v4x1.findViewById<View>(R.id.widget_pray)
        assertTrue("4×1 pray label should clamp to 1.10× max, got ${prayDp4x1}dp", prayDp4x1 <= 14.5f)
        assertTrue("4×1 kept cross must not be clipped on right (${cross4x1.right} <= ${prayCol4x1.width})", cross4x1.right <= prayCol4x1.width)

        // Minimum-width 2×1 (140×64dp) with longest hour name ("Compline") kept at 200% font scale.
        val (_, v2x1Kept) = renderWidget(dec25, ThemeChoice.APSE, "widget-2x1-kept-font200", 140, 64, ctx = largeCtx)
        val cross2x1 = v2x1Kept.findViewById<ImageView>(R.id.widget_kept_cross)
        val prayCol2x1 = v2x1Kept.findViewById<View>(R.id.widget_pray)
        assertTrue("140×64 kept cross must remain laid out (${cross2x1.width} > 0)", cross2x1.width > 0)
        assertTrue("140×64 kept cross must not be clipped on right (${cross2x1.right} <= ${prayCol2x1.width})", cross2x1.right <= prayCol2x1.width)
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

        // Large 4-size foldable map under DEFAULT must scale below 1.0× to stay inside Binder budget.
        val largeSizes = listOf(SizeF(480f, 220f), SizeF(400f, 200f), SizeF(328f, 160f), SizeF(220f, 160f))
        val largeScale = Widgets.renderScale(app, largeSizes, ThemeChoice.DEFAULT)
        assertTrue("large multi-size scale ($largeScale) should scale below 1.0×", largeScale < 1.0f && largeScale >= 0.5f)
        val largeBytes = largeSizes.sumOf { s ->
            val day = WidgetLeaf.renderGround(app, data, s.width, s.height, dark = false, scale = largeScale)
            val night = WidgetLeaf.renderGround(app, data, s.width, s.height, dark = true, scale = largeScale)
            day.allocationByteCount.toLong() + night.allocationByteCount.toLong()
        }
        assertTrue("large 4-size DEFAULT map ($largeBytes bytes) should stay under 1.5 MB", largeBytes <= 1_500_000L)

        val views = Widgets.buildViewsForSize(app, data, 328f, 160f, ThemeChoice.DEFAULT)
        val inflated = views.apply(app, FrameLayout(app))
        assertNotNull(inflated.findViewById<ImageView>(R.id.widget_image_day).drawable)
        assertNotNull(inflated.findViewById<ImageView>(R.id.widget_image_night).drawable)
    }

    @Test
    fun prePieRenderScaleEnforcesStrict450KBBinderBudget() {
        val data = Widgets.buildData(app, LocalDateTime.of(2026, 3, 29, 17, 30))

        val standardScale = Widgets.renderScale(app, listOf(SizeF(328f, 160f)), ThemeChoice.DEFAULT, sdkInt = Build.VERSION_CODES.O)
        val standardBytes = WidgetLeaf.renderGround(app, data, 328f, 160f, dark = false, scale = standardScale).allocationByteCount.toLong() +
            WidgetLeaf.renderGround(app, data, 328f, 160f, dark = true, scale = standardScale).allocationByteCount.toLong()
        assertTrue("API 26 standard DEFAULT total ($standardBytes bytes) must stay <= 460 KB", standardBytes <= 460_000L)

        // Larger 400×200dp widget on API 26 must scale down below 1.0× to stay inside the 450 KB Binder limit.
        val wideScale = Widgets.renderScale(app, listOf(SizeF(400f, 200f)), ThemeChoice.DEFAULT, sdkInt = Build.VERSION_CODES.O)
        assertTrue("API 26 wide DEFAULT scale ($wideScale) must drop below 1.0×", wideScale < 1.0f && wideScale >= 0.5f)
        val wideBytes = WidgetLeaf.renderGround(app, data, 400f, 200f, dark = false, scale = wideScale).allocationByteCount.toLong() +
            WidgetLeaf.renderGround(app, data, 400f, 200f, dark = true, scale = wideScale).allocationByteCount.toLong()
        assertTrue("API 26 wide DEFAULT total ($wideBytes bytes) must stay <= 460 KB", wideBytes <= 460_000L)
    }

    @Test
    fun targetSizesValidatesDeduplicatesAndFallsBackCleanly() {
        val raw = arrayListOf(
            SizeF(0f, 160f),
            SizeF(-20f, 100f),
            SizeF(328f, 160f),
            SizeF(332f, 164f), // duplicate within 10dp
            SizeF(156f, 156f),
            SizeF(328f, 64f),
            SizeF(420f, 180f),
            SizeF(240f, 120f), // 5th distinct size — capped at 4
        )
        val opts = Bundle().apply { putParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES, raw) }
        val parsed = Widgets.targetSizes(app, opts)
        assertEquals(4, parsed.size)
        assertEquals(SizeF(328f, 160f), parsed[0])
        assertEquals(SizeF(156f, 156f), parsed[1])
        assertEquals(SizeF(328f, 64f), parsed[2])
        assertEquals(SizeF(420f, 180f), parsed[3])

        val minMax = Bundle().apply {
            putInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 156)
            putInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 160)
            putInt(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH, 328)
            putInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 64)
        }
        assertEquals(listOf(SizeF(156f, 160f), SizeF(328f, 64f)), Widgets.targetSizes(app, minMax))
        assertEquals(3, Widgets.targetSizes(app, null).size)
    }

    @Test
    fun talkBackDescriptionsAvoidMiddleDotsAndIncludeSeasonFallback() {
        val dec25 = Widgets.buildData(app, LocalDateTime.of(2026, 12, 25, 6, 30))
        val kept = dec25.copy(prayed = true, nextNote = "Prime · 7:00 AM")
        val spokenPray = Widgets.prayDescription(kept)
        assertTrue("expected natural phrasing, got: $spokenPray", spokenPray.contains("Prime at 7:00 AM"))
        assertFalse(spokenPray.contains("·"))

        val keptWeekday = dec25.copy(prayed = true, nextNote = "Vespers · Sun 6:00 PM")
        val spokenWeekday = Widgets.prayDescription(keptWeekday)
        assertTrue("expected full weekday phrasing, got: $spokenWeekday", spokenWeekday.contains("Vespers on Sunday at 6:00 PM"))
        assertFalse(spokenWeekday.contains("·"))

        val plainWithSeason = dec25.copy(penitential = emptyList(), octaveNote = "", season = "Christmastide", commemorations = emptyList())
        assertTrue(Widgets.dayDescription(plainWithSeason).contains("Christmastide"))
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
    fun onlyAPlacedWidgetSetsItsNextRefreshAndReceiverSerializesSafely() {
        val alarms = shadowOf(app.getSystemService(AlarmManager::class.java))
        val provider = OfficeWidget()
        // Dispatching REFRESH with no widgets placed (and null goAsync() in unit tests) must not throw or schedule alarms.
        provider.onReceive(app, Intent(Widgets.REFRESH))
        Widgets.worker.submit {}.get()
        assertEquals(0, alarms.scheduledAlarms.size)

        val widgetId = shadowOf(AppWidgetManager.getInstance(app)).createWidget(OfficeWidget::class.java, R.layout.widget_leaf_4x2)
        // Synchronous refresh helper (used by ReminderReceiver before goAsync().finish()) completes before returning.
        Widgets.refreshSync(app)
        // Never waking the phone for it.
        assertEquals(AlarmManager.RTC, alarms.scheduledAlarms.single().getType())

        // Single-widget resize callback updates cleanly on the serialized worker.
        val resizeOpts = Bundle().apply {
            putInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 156)
            putInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 156)
        }
        provider.onAppWidgetOptionsChanged(app, AppWidgetManager.getInstance(app), widgetId, resizeOpts)
        provider.onDisabled(app)
        Widgets.worker.submit {}.get()
        assertEquals(0, alarms.scheduledAlarms.size)
        assertFalse(alarms.scheduledAlarms.isNotEmpty())
    }
}
