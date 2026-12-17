package org.orthodoxwest.office

import android.app.AlarmManager
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.appwidget.AppWidgetProviderInfo
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Typeface
import android.os.Build
import android.os.Bundle
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.format.DateFormat
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.text.style.StyleSpan
import android.util.SizeF
import android.util.TypedValue
import android.view.View
import android.widget.RemoteViews
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import kotlin.math.abs
import kotlin.math.sqrt
import org.orthodoxwest.office.core.ReminderChoice
import org.orthodoxwest.office.core.currentOffice
import org.orthodoxwest.office.core.hourNames

/**
 * The home-screen widget: today's liturgical day (with its commemorations) and one tap to the
 * hour now. Adapts to 4×2, 2×2 and 4×1 footprints using a hybrid Diurnal Leaf: painted Nave
 * plaster or Apse sky ground beneath native RemoteViews TextViews and vector ornaments.
 */
class OfficeWidget : AppWidgetProvider() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Widgets.REFRESH) return dispatch(context) { Widgets.refresh(it) }
        super.onReceive(context, intent)
    }

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) =
        dispatch(context) { Widgets.refresh(it) }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) {
        val copy = Bundle(options)
        dispatch(context) { Widgets.refreshOne(it, id, copy) }
    }

    /** Serialized onto Widgets.worker so stop() always runs after any in-flight refresh. */
    override fun onDisabled(context: Context) = dispatch(context) { Widgets.stop(it) }

    /** Composing the day reads the corpus the first time in a process; keep it off the main thread. */
    private fun dispatch(context: Context, block: (Context) -> Unit) {
        val app = context.applicationContext
        val pending = goAsync()
        Widgets.worker.execute {
            try {
                runCatching { block(app) }
            } finally {
                pending?.finish()
            }
        }
    }
}

/**
 * Keeps the widgets current. All refreshes, single-widget resize updates, picker previews and
 * cancellations are serialized onto [worker], preventing out-of-order overwrites and phantom
 * alarms. Each refresh sets a non-waking alarm for the next change of hour (or midnight), so a
 * sleeping phone is never woken for it: the widget catches up as the screen comes on.
 */
object Widgets {
    const val REFRESH = "org.orthodoxwest.office.WIDGET_REFRESH"

    /** Opens home for today, as the brand link does. */
    const val HOME = "org.orthodoxwest.office.HOME"

    /** One thread for all widget work, so updates run in order (and tests can wait them out). */
    internal val worker: ExecutorService = Executors.newSingleThreadExecutor()

    private const val PREVIEW_PREFS = "widget_preview"
    private const val PREVIEW_KEY = "key"
    private const val PREVIEW_THEME = "theme"
    private const val PREVIEW_AT = "at"
    private const val PREVIEW_MIN_INTERVAL_MS = 30L * 60L * 1000L

    private val SHORT_DATE = DateTimeFormatter.ofPattern("EEE · MMM d", Locale.US)
    private val SHORT_WEEKDAY = DateTimeFormatter.ofPattern("EEE", Locale.US)
    private val SPOKEN_DATE = DateTimeFormatter.ofPattern("EEEE, MMMM d", Locale.US)

    /** Refreshes placed widgets (and optionally the Android 15+ picker preview) on the serialized worker. */
    fun refreshAsync(context: Context, includePreview: Boolean = false) {
        val app = context.applicationContext
        worker.execute {
            runCatching { refresh(app) }
            if (includePreview) runCatching { updatePreview(app) }
        }
    }

    /** Runs [refresh] on the serialized [worker] and waits for it (for headless broadcasts holding goAsync()). */
    fun refreshSync(context: Context) {
        val app = context.applicationContext
        runCatching { worker.submit { runCatching { refresh(app) } }.get() }
    }

    fun refresh(context: Context, now: LocalDateTime = LocalDateTime.now()) {
        val manager = AppWidgetManager.getInstance(context) ?: return
        val ids = manager.getAppWidgetIds(ComponentName(context, OfficeWidget::class.java))
        if (ids.isEmpty()) return stop(context)
        val data = buildData(context, now)
        val theme = ThemeChoice.saved(context)
        for (id in ids) {
            val options = runCatching { manager.getAppWidgetOptions(id) }.getOrNull()
            manager.updateAppWidget(id, viewsForWidget(context, data, options, theme))
        }
        scheduleNext(context, now)
    }

    /** Updates one resized widget without re-rendering unrelated instances during resize bursts. */
    fun refreshOne(context: Context, id: Int, options: Bundle, now: LocalDateTime = LocalDateTime.now()) {
        val manager = AppWidgetManager.getInstance(context) ?: return
        val ids = manager.getAppWidgetIds(ComponentName(context, OfficeWidget::class.java))
        if (id !in ids) {
            if (ids.isEmpty()) stop(context)
            return
        }
        val data = buildData(context, now)
        val theme = ThemeChoice.saved(context)
        manager.updateAppWidget(id, viewsForWidget(context, data, options, theme))
        scheduleNext(context, now)
    }

    private fun scheduleNext(context: Context, now: LocalDateTime) {
        val alarms = context.getSystemService(AlarmManager::class.java) ?: return
        val at = nextChange(now).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        // Within a minute of the change, and only when the phone is awake anyway.
        alarms.setWindow(AlarmManager.RTC, at, 60_000, alarm(context))
    }

    /**
     * Publishes a live Diurnal Leaf preview for the Android 15+ widget picker, skipping unchanged
     * states and throttling routine hour rollovers so repeated app visits stay inside preview quota.
     */
    fun updatePreview(context: Context, now: LocalDateTime = LocalDateTime.now()) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.VANILLA_ICE_CREAM) return
        val manager = AppWidgetManager.getInstance(context) ?: return
        val data = buildData(context, now)
        val theme = ThemeChoice.saved(context)
        val key = "${now.toLocalDate()}|${data.hour}|${data.prayed}|$theme"
        val prefs = context.getSharedPreferences(PREVIEW_PREFS, Context.MODE_PRIVATE)
        if (prefs.getString(PREVIEW_KEY, null) == key) return
        val nowMs = System.currentTimeMillis()
        val lastMs = prefs.getLong(PREVIEW_AT, 0L)
        val lastTheme = prefs.getString(PREVIEW_THEME, null)
        // Theme switches refresh the preview immediately; routine rollovers respect the cooldown.
        if (lastMs != 0L && lastTheme == theme.name && abs(nowMs - lastMs) < PREVIEW_MIN_INTERVAL_MS) return
        val scale = renderScale(context, listOf(SizeF(328f, 160f)), theme)
        val views = buildViewsForSize(context, data, 328f, 160f, theme, scale)
        val published = runCatching {
            manager.setWidgetPreview(
                ComponentName(context, OfficeWidget::class.java),
                AppWidgetProviderInfo.WIDGET_CATEGORY_HOME_SCREEN,
                views,
            )
        }.getOrDefault(false)
        if (published) {
            prefs.edit()
                .putString(PREVIEW_KEY, key)
                .putString(PREVIEW_THEME, theme.name)
                .putLong(PREVIEW_AT, nowMs)
                .apply()
        }
    }

    fun stop(context: Context) {
        val alarms = context.getSystemService(AlarmManager::class.java) ?: return
        PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, OfficeWidget::class.java).setAction(REFRESH),
            PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE,
        )?.let {
            alarms.cancel(it)
            it.cancel()
        }
    }

    /** The next clock hour at which the hour now or the day changes. */
    fun nextChange(now: LocalDateTime): LocalDateTime {
        val current = currentOffice(now.hour)
        var t = now.truncatedTo(ChronoUnit.HOURS).plusHours(1)
        while (t.hour != 0 && currentOffice(t.hour) == current) t = t.plusHours(1)
        return t
    }

    /** Composes today's liturgical facts and prayer state for the widget. */
    fun buildData(context: Context, now: LocalDateTime = LocalDateTime.now()): WidgetData {
        val today = now.toLocalDate()
        val home = Office.core.home(today.toCivil(), today.toCivil(), now.hour)
        val prayDate = home.prayNowDate.toLocalDate()
        val prayed = home.prayNowHour in Prayed.hours(context, prayDate)
        val settled = home.complineNightDate?.let { "compline" in Prayed.hours(context, it.toLocalDate()) } == true
        return WidgetData(
            dateShort = today.format(SHORT_DATE).uppercase(Locale.US),
            dateSpoken = today.format(SPOKEN_DATE),
            feastName = home.feastName,
            feastAlias = home.feastAlias,
            commemorations = home.commemorations,
            penitential = home.penitential,
            octaveNote = home.octaveNote,
            season = home.season,
            color = home.color,
            ornament = home.ornament,
            firstClass = home.firstClass,
            hour = home.prayNowHour,
            hourName = hourLabel(home.prayNowHour),
            prayLabel = home.prayNowLabel,
            prayGloss = home.prayNowGloss,
            prayDateIso = prayDate.toString(),
            period = WidgetLeaf.periodFor(home.prayNowHour),
            prayed = prayed,
            settled = settled,
            nextNote = if (prayed) nextHourNote(context, now, home.prayNowHour, prayDate) else "",
        )
    }

    /**
     * What follows a kept hour in the 4×2 footer: the next scheduled reminder with its clock time
     * when reminders are on (following the sun if enabled), or simply the next canonical hour name.
     */
    internal fun nextHourNote(context: Context, now: LocalDateTime, currentHour: String, prayDate: LocalDate): String {
        val settings = runCatching { ReminderStore(context).load() }.getOrNull()
        if (settings != null && settings.on) {
            val chosen = settings.hours.filter { it.chosen }.map { ReminderChoice(it.hour, it.time.hour, it.time.minute) }
            if (chosen.isNotEmpty() && settings.days.isNotEmpty()) {
                val from = now.toLocalDate()
                val zone = ZoneId.systemDefault()
                val upcoming = runCatching {
                    Office.core.reminders(
                        from.toCivil(),
                        ReminderScheduler.HORIZON_DAYS,
                        chosen,
                        settings.weekdays,
                        settings.sunPlace(from, ReminderScheduler.HORIZON_DAYS, zone),
                    )
                }.getOrNull().orEmpty().firstOrNull { r ->
                    val d = r.date.toLocalDate()
                    val dt = LocalDateTime.of(d, LocalTime.of(r.hourOfDay, r.minute))
                    dt.isAfter(now) && !(r.hour == currentHour && d == prayDate)
                }
                if (upcoming != null) {
                    val d = upcoming.date.toLocalDate()
                    val clock = DateTimeFormatter.ofPattern(if (DateFormat.is24HourFormat(context)) "HH:mm" else "h:mm a", Locale.US)
                    val time = LocalTime.of(upcoming.hourOfDay, upcoming.minute).format(clock)
                    val needsDay = d.isAfter(from.plusDays(1)) || (d.isAfter(from) && upcoming.hour == currentHour)
                    return if (needsDay) "${upcoming.title} · ${d.format(SHORT_WEEKDAY)} $time" else "${upcoming.title} · $time"
                }
            }
        }
        val names = hourNames()
        val idx = names.indexOf(currentHour)
        val next = names[(if (idx < 0) 0 else idx + 1) % names.size]
        return "Next: ${hourLabel(next)}"
    }

    /** Builds the RemoteViews for one placed widget from its launcher-reported size options. */
    fun viewsForWidget(context: Context, data: WidgetData, options: Bundle?, theme: ThemeChoice): RemoteViews {
        val sizes = targetSizes(context, options)
        val scale = renderScale(context, sizes, theme)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && sizes.size > 1) {
            return RemoteViews(sizes.associateWith { s -> buildViewsForSize(context, data, s.width, s.height, theme, scale) })
        }
        val only = sizes.first()
        return buildViewsForSize(context, data, only.width, only.height, theme, scale)
    }

    /** Renders the painted ground and binds native TextViews and vector ornaments for `widthDp`×`heightDp`. */
    fun buildViewsForSize(
        context: Context,
        data: WidgetData,
        widthDp: Float,
        heightDp: Float,
        theme: ThemeChoice,
        scale: Float = renderScale(context, listOf(SizeF(widthDp, heightDp)), theme),
    ): RemoteViews {
        val shape = WidgetLeaf.shapeFor(widthDp, heightDp)
        val layout = when (shape) {
            WidgetShape.LEAF_4X2 -> R.layout.widget_leaf_4x2
            WidgetShape.COMPACT_2X2 -> R.layout.widget_leaf_2x2
            WidgetShape.STRIP_4X1 -> R.layout.widget_leaf_4x1
        }
        val explicitDark: Boolean? = when (theme) {
            ThemeChoice.DEFAULT -> null
            ThemeChoice.NAVE -> false
            ThemeChoice.APSE -> true
        }
        // Clamp system font scaling so accessibility text stays legible without clipping lines or
        // pushing kept crosses and chevrons off fixed-height widget footprints.
        val rawFontScale = context.resources.configuration.fontScale.takeIf { it.isFinite() && it > 0f } ?: 1f
        val textScale = if (shape == WidgetShape.LEAF_4X2) rawFontScale.coerceIn(0.85f, 1.24f) else rawFontScale.coerceIn(0.85f, 1.10f)

        return RemoteViews(context.packageName, layout).apply {
            // 1. Ground bitmaps and border overlay.
            when (theme) {
                // Default populates both day and night grounds and leaves visibility and base colors
                // to night-qualified XML resources so dark mode swaps instantly without waking the app.
                ThemeChoice.DEFAULT -> {
                    setImageViewBitmap(R.id.widget_image_day, WidgetLeaf.renderGround(context, data, widthDp, heightDp, dark = false, scale = scale))
                    setImageViewBitmap(R.id.widget_image_night, WidgetLeaf.renderGround(context, data, widthDp, heightDp, dark = true, scale = scale))
                }
                ThemeChoice.NAVE -> {
                    setImageViewBitmap(R.id.widget_image_day, WidgetLeaf.renderGround(context, data, widthDp, heightDp, dark = false, scale = scale))
                    setViewVisibility(R.id.widget_image_day, View.VISIBLE)
                    setViewVisibility(R.id.widget_image_night, View.GONE)
                    setImageViewResource(R.id.widget_border, R.drawable.widget_border_nave)
                }
                ThemeChoice.APSE -> {
                    setImageViewBitmap(R.id.widget_image_night, WidgetLeaf.renderGround(context, data, widthDp, heightDp, dark = true, scale = scale))
                    setViewVisibility(R.id.widget_image_day, View.GONE)
                    setViewVisibility(R.id.widget_image_night, View.VISIBLE)
                    setImageViewResource(R.id.widget_border, R.drawable.widget_border_apse)
                }
            }

            // 2. Shape-specific content and clamped dp text sizes.
            val mutedSpanInk = explicitDark?.let { if (it) Color(0xFFB0BAC4).toArgb() else Nave.muted.toArgb() }
            when (shape) {
                WidgetShape.LEAF_4X2 -> bind4x2(data, textScale, mutedSpanInk)
                WidgetShape.COMPACT_2X2 -> bind2x2(data, widthDp, textScale, mutedSpanInk)
                WidgetShape.STRIP_4X1 -> bind4x1(context, data, widthDp, textScale, mutedSpanInk)
            }

            // 3. Explicit Nave/Apse colors, or API 31+ night-aware seasonal ornament colors for Default.
            if (explicitDark != null) {
                applyExplicitTheme(shape, data, explicitDark)
            } else {
                applyDefaultSeasonalTheme(shape, data)
            }

            // 4. Tap targets and full spoken TalkBack descriptions.
            setContentDescription(R.id.widget_day, dayDescription(data))
            setContentDescription(R.id.widget_pray, prayDescription(data))
            setOnClickPendingIntent(R.id.widget_day, homeToday(context))
            setOnClickPendingIntent(R.id.widget_pray, pray(context, data))
        }
    }

    private fun RemoteViews.setDpSize(viewId: Int, baseDp: Float, scale: Float) =
        setTextViewTextSize(viewId, TypedValue.COMPLEX_UNIT_DIP, baseDp * scale)

    private fun RemoteViews.bind4x2(data: WidgetData, textScale: Float, mutedSpanInk: Int?) {
        setTextViewText(R.id.widget_date, data.dateShort)
        setDpSize(R.id.widget_date, 9.2f, textScale)
        val fastText = data.penitential.joinToString(" & ").uppercase(Locale.US)
        if (fastText.isNotEmpty()) {
            setTextViewText(R.id.widget_fast, " · $fastText")
            setDpSize(R.id.widget_fast, 9.2f, textScale)
            setViewVisibility(R.id.widget_fast, View.VISIBLE)
            setViewVisibility(R.id.widget_octave, View.GONE)
        } else {
            setViewVisibility(R.id.widget_fast, View.GONE)
            val meta = (data.octaveNote.ifEmpty { data.season }).uppercase(Locale.US)
            if (meta.isNotEmpty()) {
                setTextViewText(R.id.widget_octave, " · $meta")
                setDpSize(R.id.widget_octave, 9.2f, textScale)
                setViewVisibility(R.id.widget_octave, View.VISIBLE)
            } else {
                setViewVisibility(R.id.widget_octave, View.GONE)
            }
        }

        val fullLen = data.feastName.length + if (data.feastAlias.isEmpty()) 0 else data.feastAlias.length + 1
        setTextViewText(R.id.widget_feast, feastSpan(data))
        setDpSize(R.id.widget_feast, if (fullLen > 34) 14.6f else 16.6f, textScale)

        if (data.commemorations.isNotEmpty()) {
            setTextViewText(R.id.widget_comm, commSpan(data.commemorations, wideAlso = true, mutedInk = mutedSpanInk))
            setDpSize(R.id.widget_comm, 11.2f, textScale)
            setViewVisibility(R.id.widget_comm, View.VISIBLE)
        } else {
            setViewVisibility(R.id.widget_comm, View.GONE)
        }

        bindFooter(
            data = data,
            label = if (data.prayed) "${data.hourName} kept" else data.prayLabel,
            labelDp = 13.8f,
            gloss = if (data.prayed) data.nextNote else data.prayGloss,
            glossDp = 10.9f,
            textScale = textScale,
        )
    }

    private fun RemoteViews.bind2x2(data: WidgetData, widthDp: Float, textScale: Float, mutedSpanInk: Int?) {
        setTextViewText(R.id.widget_date, data.dateShort)
        setDpSize(R.id.widget_date, 8.2f, textScale)
        val fullLen = data.feastName.length + if (data.feastAlias.isEmpty()) 0 else data.feastAlias.length + 1
        setTextViewText(R.id.widget_feast, feastSpan(data))
        setDpSize(R.id.widget_feast, if (fullLen > 32) 12.2f else 13.4f, textScale)

        if (data.penitential.isNotEmpty()) {
            setTextViewText(R.id.widget_fast, data.penitential.joinToString(" & ").uppercase(Locale.US))
            setDpSize(R.id.widget_fast, 8.4f, textScale)
            setViewVisibility(R.id.widget_fast, View.VISIBLE)
        } else {
            setViewVisibility(R.id.widget_fast, View.GONE)
        }

        if (data.commemorations.isNotEmpty()) {
            setTextViewText(R.id.widget_comm, commSpan(data.commemorations, wideAlso = false, mutedInk = mutedSpanInk))
            setDpSize(R.id.widget_comm, 10.2f, textScale)
            setViewVisibility(R.id.widget_comm, View.VISIBLE)
        } else {
            setViewVisibility(R.id.widget_comm, View.GONE)
        }

        bindFooter(
            data = data,
            label = data.hourName,
            labelDp = if (widthDp < 152f) 11.4f else 12.8f,
            gloss = null,
            glossDp = 0f,
            textScale = textScale,
        )
    }

    private fun RemoteViews.bind4x1(
        context: Context,
        data: WidgetData,
        widthDp: Float,
        textScale: Float,
        mutedSpanInk: Int?,
    ) {
        val narrow = widthDp < 220f
        setTextViewText(R.id.widget_feast, feastSpan(data))
        setDpSize(R.id.widget_feast, if (narrow) 12.4f else 13.6f, textScale)
        when {
            data.commemorations.isNotEmpty() -> {
                setTextViewText(R.id.widget_comm, commSpan(data.commemorations, wideAlso = false, mutedInk = mutedSpanInk))
                setDpSize(R.id.widget_comm, if (narrow) 9.6f else 10.4f, textScale)
                setViewVisibility(R.id.widget_comm, View.VISIBLE)
                setViewVisibility(R.id.widget_fast, View.GONE)
                setViewVisibility(R.id.widget_date, View.GONE)
            }
            data.penitential.isNotEmpty() -> {
                setViewVisibility(R.id.widget_comm, View.GONE)
                setTextViewText(R.id.widget_fast, data.penitential.joinToString(" & ").uppercase(Locale.US))
                setDpSize(R.id.widget_fast, 8.6f, textScale)
                setViewVisibility(R.id.widget_fast, View.VISIBLE)
                setViewVisibility(R.id.widget_date, View.GONE)
            }
            else -> {
                setViewVisibility(R.id.widget_comm, View.GONE)
                setViewVisibility(R.id.widget_fast, View.GONE)
                setTextViewText(R.id.widget_date, data.dateShort)
                setDpSize(R.id.widget_date, 8.6f, textScale)
                setViewVisibility(R.id.widget_date, View.VISIBLE)
            }
        }

        bindFooter(
            data = data,
            label = data.hourName,
            labelDp = when {
                widthDp < 180f -> 10.2f
                narrow -> 11.4f
                else -> 13.0f
            },
            gloss = null,
            glossDp = 0f,
            textScale = textScale,
            showPeriod = !narrow,
        )

        // Bound the strip hour TextView to the remaining width of the 35% pray column so even at
        // minResizeWidth (140dp) with Compline kept and 200% fontScale, the kept cross never clips.
        val density = context.resources.displayMetrics.density.takeIf { it.isFinite() && it > 0f } ?: 1f
        val prayColDp = widthDp.coerceIn(110f, 560f) * (1f - WidgetLeaf.STRIP_DAY_SHARE)
        val reservedDp = 10f + (if (narrow) 0f else 17.5f) + (if (data.prayed) 9f else 0f)
        val maxLabelPx = ((prayColDp - reservedDp).coerceAtLeast(24f) * density).toInt()
        setInt(R.id.widget_pray_label, "setMaxWidth", maxLabelPx)
        setInt(R.id.widget_pray_kept, "setMaxWidth", maxLabelPx)
    }

    private fun RemoteViews.bindFooter(
        data: WidgetData,
        label: String,
        labelDp: Float,
        gloss: String?,
        glossDp: Float,
        textScale: Float,
        showPeriod: Boolean = true,
    ) {
        setImageViewResource(R.id.widget_period, periodDrawable(data.period))
        setViewVisibility(R.id.widget_period, if (showPeriod) View.VISIBLE else View.GONE)
        // Control period glyph opacity independently of color tinting (works across all themes and API 26+).
        setInt(R.id.widget_period, "setImageAlpha", if (data.prayed) 184 else 230)
        if (data.prayed) {
            setViewVisibility(R.id.widget_pray_label, View.GONE)
            setTextViewText(R.id.widget_pray_kept, label)
            setDpSize(R.id.widget_pray_kept, labelDp, textScale)
            setViewVisibility(R.id.widget_pray_kept, View.VISIBLE)
            setViewVisibility(R.id.widget_kept_cross, View.VISIBLE)
        } else {
            setTextViewText(R.id.widget_pray_label, label)
            setDpSize(R.id.widget_pray_label, labelDp, textScale)
            setViewVisibility(R.id.widget_pray_label, View.VISIBLE)
            setViewVisibility(R.id.widget_pray_kept, View.GONE)
            setViewVisibility(R.id.widget_kept_cross, View.GONE)
        }
        if (gloss != null) {
            setTextViewText(R.id.widget_pray_gloss, if (gloss.isNotEmpty()) "· $gloss" else "")
            setDpSize(R.id.widget_pray_gloss, glossDp, textScale)
            setViewVisibility(R.id.widget_pray_gloss, View.VISIBLE)
        }
    }

    /** Applies night-aware seasonal ornament tints on Android 12+ so Default matches seasonal grounds across dark-mode flips. */
    private fun RemoteViews.applyDefaultSeasonalTheme(shape: WidgetShape, data: WidgetData) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || data.ornament.isEmpty()) return
        val dayOrn = ornament(Nave, data.ornament)
        val nightOrn = ornament(Apse, data.ornament)
        setColorInt(R.id.widget_period, "setColorFilter", dayOrn.flat.toArgb(), nightOrn.flat.toArgb())
        setColorInt(R.id.widget_kept_cross, "setColorFilter", dayOrn.flat.toArgb(), nightOrn.flat.toArgb())
        if (shape != WidgetShape.STRIP_4X1) {
            setColorInt(R.id.widget_date, "setTextColor", Nave.titulus.toArgb(), nightOrn.flat.toArgb())
            setColorInt(
                R.id.widget_chevron,
                "setTextColor",
                dayOrn.flat.copy(alpha = 0.75f).toArgb(),
                nightOrn.flat.copy(alpha = 0.75f).toArgb(),
            )
        }
    }

    private fun RemoteViews.applyExplicitTheme(shape: WidgetShape, data: WidgetData, dark: Boolean) {
        val base = if (dark) Apse else Nave
        val orn = ornament(base, data.ornament)
        val home = homeInk(base, rose = data.color == "rose", settled = data.settled)
        val textInk = (if (dark) Color(0xFFECE5D4) else base.text).toArgb()
        val commInk = (if (dark) Color(0xFFD8D2C2) else Color(0xFF3A2F28)).toArgb()
        val titulusInk = (if (dark) orn.flat else base.titulus).toArgb()
        val rubricInk = (if (dark) home.skyRubric else base.rubric).toArgb()
        val mutedInk = (if (dark) Color(0xFFB0BAC4) else base.muted).toArgb()
        val keptInk = (if (dark) Color(0xFFA4AEBA) else base.muted).toArgb()
        val nowInk = (if (dark) home.liningLifted else base.titulus).toArgb()
        val goldInk = orn.flat.toArgb()
        val chevronInk = orn.flat.copy(alpha = 0.75f).toArgb()

        setTextColor(R.id.widget_feast, textInk)
        setTextColor(R.id.widget_fast, rubricInk)
        setTextColor(R.id.widget_comm, if (shape == WidgetShape.LEAF_4X2) commInk else mutedInk)
        setTextColor(R.id.widget_date, if (shape == WidgetShape.STRIP_4X1) mutedInk else titulusInk)
        if (shape == WidgetShape.LEAF_4X2) {
            setTextColor(R.id.widget_octave, mutedInk)
            setTextColor(R.id.widget_pray_gloss, mutedInk)
        }
        if (shape != WidgetShape.STRIP_4X1) {
            setTextColor(R.id.widget_chevron, chevronInk)
        }
        setTextColor(R.id.widget_pray_label, nowInk)
        setTextColor(R.id.widget_pray_kept, keptInk)
        // Pass opaque color to setColorFilter (SRC_ATOP) so system @color/widget_gold never bleeds through.
        setInt(R.id.widget_period, "setColorFilter", goldInk)
        setInt(R.id.widget_kept_cross, "setColorFilter", goldInk)
    }

    private fun periodDrawable(period: Period): Int = when (period) {
        Period.MORNING -> R.drawable.widget_period_morning
        Period.DAY -> R.drawable.widget_period_day
        Period.EVENING -> R.drawable.widget_period_evening
        Period.NIGHT -> R.drawable.widget_period_night
    }

    private fun feastSpan(data: WidgetData): CharSequence {
        if (data.feastAlias.isEmpty()) return data.feastName
        return SpannableStringBuilder(data.feastName).apply {
            append(" ")
            val start = length
            append(data.feastAlias)
            setSpan(StyleSpan(Typeface.ITALIC), start, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
    }

    /** Formats commemorations with RemoteViews-safe ParcelableSpans (no color spans baked in under Default). */
    private fun commSpan(commemorations: List<String>, wideAlso: Boolean, mutedInk: Int?): CharSequence =
        SpannableStringBuilder().apply {
            val prefixStart = length
            if (wideAlso) {
                append("ALSO")
                setSpan(RelativeSizeSpan(0.79f), prefixStart, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                if (mutedInk != null) setSpan(ForegroundColorSpan(mutedInk), prefixStart, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                append("  ")
            } else {
                append("Also")
                setSpan(StyleSpan(Typeface.ITALIC), prefixStart, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                if (mutedInk != null) setSpan(ForegroundColorSpan(mutedInk), prefixStart, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                append(" ")
            }
            commemorations.forEachIndexed { index, name ->
                when {
                    index == 0 -> append(name)
                    index == commemorations.lastIndex -> {
                        append(" ")
                        val s = length
                        append("and")
                        setSpan(StyleSpan(Typeface.ITALIC), s, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                        if (mutedInk != null) setSpan(ForegroundColorSpan(mutedInk), s, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                        append(" ")
                        append(name)
                    }
                    else -> append(", $name")
                }
            }
        }

    internal fun targetSizes(context: Context, options: Bundle?): List<SizeF> {
        if (options != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val raw: List<SizeF>? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                options.getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES, SizeF::class.java)
            } else {
                @Suppress("DEPRECATION")
                options.getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES)
            }
            val cleaned = deduplicateSizes(
                raw.orEmpty()
                    .filter { it.width.isFinite() && it.height.isFinite() && it.width > 0f && it.height > 0f }
                    .map { SizeF(it.width.coerceIn(110f, 560f), it.height.coerceIn(44f, 260f)) },
            )
            if (cleaned.isNotEmpty()) return cleaned
        }
        val minW = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 0) ?: 0
        val maxW = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH, 0) ?: 0
        val minH = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 0) ?: 0
        val maxH = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 0) ?: 0
        if (minW > 0 && maxH > 0) {
            val portrait = SizeF(minW.toFloat().coerceIn(110f, 560f), maxH.toFloat().coerceIn(44f, 260f))
            val landscape = if (maxW > 0 && minH > 0) SizeF(maxW.toFloat().coerceIn(110f, 560f), minH.toFloat().coerceIn(44f, 260f)) else null
            return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                deduplicateSizes(listOfNotNull(portrait, landscape))
            } else if (landscape != null && context.resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE) {
                listOf(landscape)
            } else {
                listOf(portrait)
            }
        }
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            listOf(SizeF(156f, 156f), SizeF(328f, 64f), SizeF(328f, 160f))
        } else {
            listOf(SizeF(328f, 160f))
        }
    }

    private fun deduplicateSizes(sizes: List<SizeF>): List<SizeF> {
        val kept = ArrayList<SizeF>(4)
        for (s in sizes) {
            if (kept.none { abs(it.width - s.width) < 10f && abs(it.height - s.height) < 10f }) {
                kept.add(s)
                if (kept.size == 4) break
            }
        }
        return kept
    }

    /**
     * Picks a render scale (px/dp) for the ARGB_8888 painted ground bitmaps. Because all typography
     * and inline glyphs are native launcher views/vectors, scaling down to 0.5–2.0× keeps plaster,
     * sky gradients, and rounded corners clean while enforcing RemoteViews/Binder memory limits
     * even on API 26–27 and large multi-size updates.
     */
    internal fun renderScale(
        context: Context,
        sizes: List<SizeF>,
        theme: ThemeChoice,
        sdkInt: Int = Build.VERSION.SDK_INT,
    ): Float {
        val density = context.resources.displayMetrics.density.coerceAtLeast(1f)
        val copies = if (theme == ThemeChoice.DEFAULT) 2 else 1
        val maxBytes = if (sdkInt >= Build.VERSION_CODES.P) 1_400_000.0 else 450_000.0
        val areaDp = sizes.sumOf { it.width.coerceIn(110f, 560f).toDouble() * it.height.coerceIn(44f, 260f).toDouble() }.coerceAtLeast(1.0)
        val budgetScale = sqrt(maxBytes / (4.0 * copies * areaDp)).toFloat()
        return minOf(density, 2.0f, budgetScale).coerceIn(0.5f, 2.0f)
    }

    internal fun dayDescription(data: WidgetData): String = buildList {
        add(data.dateSpoken)
        add(if (data.feastAlias.isEmpty()) data.feastName else "${data.feastName} ${data.feastAlias}")
        when {
            data.penitential.isNotEmpty() -> add(data.penitential.joinToString(" and "))
            data.octaveNote.isNotEmpty() -> add(data.octaveNote)
            data.season.isNotEmpty() -> add(data.season)
        }
        if (data.commemorations.isNotEmpty()) {
            val comms = when (data.commemorations.size) {
                1 -> data.commemorations.first()
                else -> data.commemorations.dropLast(1).joinToString(", ") + " and " + data.commemorations.last()
            }
            add("Also $comms")
        }
        add("Open today in Daily Office")
    }.joinToString(". ")

    private val SPOKEN_DAYS = mapOf(
        "Mon " to "Monday",
        "Tue " to "Tuesday",
        "Wed " to "Wednesday",
        "Thu " to "Thursday",
        "Fri " to "Friday",
        "Sat " to "Saturday",
        "Sun " to "Sunday",
    )

    private fun spokenNextNote(note: String): String {
        val sep = note.indexOf(" · ")
        if (sep < 0) return note
        val hour = note.substring(0, sep)
        val tail = note.substring(sep + 3)
        val day = SPOKEN_DAYS.entries.firstOrNull { tail.startsWith(it.key) }
        return if (day != null) "$hour on ${day.value} at ${tail.removePrefix(day.key)}" else "$hour at $tail"
    }

    internal fun prayDescription(data: WidgetData): String = if (data.prayed) {
        buildList {
            add("${data.hourName} kept")
            if (data.nextNote.isNotEmpty()) add(spokenNextNote(data.nextNote))
            add("Open ${data.hourName}")
        }.joinToString(". ")
    } else {
        if (data.prayGloss.isNotEmpty()) "${data.prayLabel}, ${data.prayGloss}" else data.prayLabel
    }

    /** "Pray Vespers": that hour, of the day it belongs to (yesterday's Compline after midnight). */
    private fun pray(context: Context, data: WidgetData): PendingIntent {
        val open = Intent(context, MainActivity::class.java)
            .putExtra(EXTRA_HOUR, data.hour)
            .putExtra(EXTRA_DATE, data.prayDateIso)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        return PendingIntent.getActivity(context, 1, open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    private fun homeToday(context: Context): PendingIntent {
        val open = Intent(context, MainActivity::class.java)
            .setAction(HOME)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        return PendingIntent.getActivity(context, 2, open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    private fun alarm(context: Context): PendingIntent =
        PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, OfficeWidget::class.java).setAction(REFRESH),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
}
