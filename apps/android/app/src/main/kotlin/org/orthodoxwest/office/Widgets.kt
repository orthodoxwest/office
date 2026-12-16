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
        if (intent.action == Widgets.REFRESH) return refreshing(context)
        super.onReceive(context, intent)
    }

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = refreshing(context)

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) = refreshing(context)

    override fun onDisabled(context: Context) = Widgets.stop(context)

    /** Composing the day reads the corpus the first time in a process; keep it off the main thread. */
    private fun refreshing(context: Context) {
        val pending = goAsync()
        Widgets.worker.execute {
            try {
                Widgets.refresh(context)
            } finally {
                pending.finish()
            }
        }
    }
}

/**
 * Keeps the widgets current. Each refresh sets a non-waking alarm for the next change of hour
 * (or midnight), so a sleeping phone is never woken for it: the widget catches up as the
 * screen comes on.
 */
object Widgets {
    const val REFRESH = "org.orthodoxwest.office.WIDGET_REFRESH"

    /** Opens home for today, as the brand link does. */
    const val HOME = "org.orthodoxwest.office.HOME"

    /** One thread for the provider's refreshes, so they run in order (and tests can wait them out). */
    internal val worker: ExecutorService = Executors.newSingleThreadExecutor()

    private const val PREVIEW_PREFS = "widget_preview"
    private const val PREVIEW_KEY = "key"
    private const val PREVIEW_AT = "at"
    private const val PREVIEW_MIN_INTERVAL_MS = 30L * 60L * 1000L

    private val SHORT_DATE = DateTimeFormatter.ofPattern("EEE · MMM d", Locale.US)
    private val SPOKEN_DATE = DateTimeFormatter.ofPattern("EEEE, MMMM d", Locale.US)

    /** Refreshes placed widgets in the background, e.g. when an hour is marked prayed. */
    fun refreshAsync(context: Context) {
        val app = context.applicationContext
        worker.execute { runCatching { refresh(app) } }
    }

    fun refresh(context: Context, now: LocalDateTime = LocalDateTime.now()) {
        val manager = AppWidgetManager.getInstance(context)
        val ids = manager.getAppWidgetIds(ComponentName(context, OfficeWidget::class.java))
        if (ids.isEmpty()) return stop(context)
        val data = buildData(context, now)
        val theme = ThemeChoice.saved(context)
        for (id in ids) {
            val options = runCatching { manager.getAppWidgetOptions(id) }.getOrNull()
            manager.updateAppWidget(id, viewsForWidget(context, data, options, theme))
        }
        val at = nextChange(now).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        // Within a minute of the change, and only when the phone is awake anyway.
        context.getSystemService(AlarmManager::class.java).setWindow(AlarmManager.RTC, at, 60_000, alarm(context))
    }

    /**
     * Publishes a live Diurnal Leaf preview for the Android 15+ widget picker, rate-limited so
     * repeated app visits stay comfortably inside the system's preview quota.
     */
    fun updatePreview(context: Context, now: LocalDateTime = LocalDateTime.now()) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.VANILLA_ICE_CREAM) return
        val data = buildData(context, now)
        val theme = ThemeChoice.saved(context)
        val key = "${now.toLocalDate()}|${data.hour}|${data.prayed}|$theme"
        val prefs = context.getSharedPreferences(PREVIEW_PREFS, Context.MODE_PRIVATE)
        val nowMs = System.currentTimeMillis()
        val lastMs = prefs.getLong(PREVIEW_AT, 0L)
        if (prefs.getString(PREVIEW_KEY, null) == key && nowMs - lastMs < PREVIEW_MIN_INTERVAL_MS) return
        if (lastMs != 0L && nowMs - lastMs < PREVIEW_MIN_INTERVAL_MS) return
        val scale = renderScale(context, listOf(SizeF(328f, 160f)), theme)
        val views = buildViewsForSize(context, data, 328f, 160f, theme, scale)
        val published = runCatching {
            AppWidgetManager.getInstance(context).setWidgetPreview(
                ComponentName(context, OfficeWidget::class.java),
                AppWidgetProviderInfo.WIDGET_CATEGORY_HOME_SCREEN,
                views,
            )
        }.getOrDefault(false)
        if (published) prefs.edit().putString(PREVIEW_KEY, key).putLong(PREVIEW_AT, nowMs).apply()
    }

    fun stop(context: Context) = context.getSystemService(AlarmManager::class.java).cancel(alarm(context))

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
                    val clock = DateTimeFormatter.ofPattern(if (DateFormat.is24HourFormat(context)) "HH:mm" else "h:mm a", Locale.getDefault())
                    return "${upcoming.title} · ${LocalTime.of(upcoming.hourOfDay, upcoming.minute).format(clock)}"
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
        return RemoteViews(context.packageName, layout).apply {
            // 1. Ground bitmaps and border overlay.
            when (theme) {
                // Default populates both day and night grounds and leaves visibility, text colors,
                // and vector fills to night-qualified XML resources so dark mode swaps instantly.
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

            // 2. Shape-specific content binding.
            val mutedSpanInk = explicitDark?.let { if (it) Color(0xFFA7B3BE).toArgb() else Nave.muted.toArgb() }
            when (shape) {
                WidgetShape.LEAF_4X2 -> bind4x2(data, mutedSpanInk)
                WidgetShape.COMPACT_2X2 -> bind2x2(data, mutedSpanInk)
                WidgetShape.STRIP_4X1 -> bind4x1(data, mutedSpanInk)
            }

            // 3. Explicit Nave/Apse theme colors when the reader overrode Default.
            if (explicitDark != null) applyExplicitTheme(shape, data, explicitDark)

            // 4. Tap targets and full spoken TalkBack descriptions.
            setContentDescription(R.id.widget_day, dayDescription(data))
            setContentDescription(R.id.widget_pray, prayDescription(data))
            setOnClickPendingIntent(R.id.widget_day, homeToday(context))
            setOnClickPendingIntent(R.id.widget_pray, pray(context, data))
        }
    }

    private fun RemoteViews.bind4x2(data: WidgetData, mutedSpanInk: Int?) {
        setTextViewText(R.id.widget_date, data.dateShort)
        val fastText = data.penitential.joinToString(" & ").uppercase(Locale.US)
        if (fastText.isNotEmpty()) {
            setTextViewText(R.id.widget_fast, " · $fastText")
            setViewVisibility(R.id.widget_fast, View.VISIBLE)
            setViewVisibility(R.id.widget_octave, View.GONE)
        } else {
            setViewVisibility(R.id.widget_fast, View.GONE)
            val meta = (data.octaveNote.ifEmpty { data.season }).uppercase(Locale.US)
            if (meta.isNotEmpty() && data.dateShort.length + 3 + meta.length <= 32) {
                setTextViewText(R.id.widget_octave, " · $meta")
                setViewVisibility(R.id.widget_octave, View.VISIBLE)
            } else {
                setViewVisibility(R.id.widget_octave, View.GONE)
            }
        }

        val fullLen = data.feastName.length + if (data.feastAlias.isEmpty()) 0 else data.feastAlias.length + 1
        setTextViewText(R.id.widget_feast, feastSpan(data))
        setTextViewTextSize(R.id.widget_feast, TypedValue.COMPLEX_UNIT_SP, if (fullLen > 34) 14.6f else 16.6f)

        if (data.commemorations.isNotEmpty()) {
            setTextViewText(R.id.widget_comm, commSpan(data.commemorations, wideAlso = true, mutedInk = mutedSpanInk))
            setViewVisibility(R.id.widget_comm, View.VISIBLE)
        } else {
            setViewVisibility(R.id.widget_comm, View.GONE)
        }

        bindFooter(
            data = data,
            label = if (data.prayed) "${data.hourName} kept" else data.prayLabel,
            gloss = if (data.prayed) data.nextNote else data.prayGloss,
        )
    }

    private fun RemoteViews.bind2x2(data: WidgetData, mutedSpanInk: Int?) {
        setTextViewText(R.id.widget_date, data.dateShort)
        val fullLen = data.feastName.length + if (data.feastAlias.isEmpty()) 0 else data.feastAlias.length + 1
        setTextViewText(R.id.widget_feast, feastSpan(data))
        setTextViewTextSize(R.id.widget_feast, TypedValue.COMPLEX_UNIT_SP, if (fullLen > 32) 12.2f else 13.4f)

        when {
            data.commemorations.isNotEmpty() -> {
                setTextViewText(R.id.widget_comm, commSpan(data.commemorations, wideAlso = false, mutedInk = mutedSpanInk))
                setViewVisibility(R.id.widget_comm, View.VISIBLE)
                setViewVisibility(R.id.widget_fast, View.GONE)
            }
            data.penitential.isNotEmpty() -> {
                setViewVisibility(R.id.widget_comm, View.GONE)
                setTextViewText(R.id.widget_fast, data.penitential.joinToString(" & ").uppercase(Locale.US))
                setViewVisibility(R.id.widget_fast, View.VISIBLE)
            }
            else -> {
                setViewVisibility(R.id.widget_comm, View.GONE)
                setViewVisibility(R.id.widget_fast, View.GONE)
            }
        }

        bindFooter(data = data, label = data.hourName, gloss = null)
    }

    private fun RemoteViews.bind4x1(data: WidgetData, mutedSpanInk: Int?) {
        setTextViewText(R.id.widget_feast, feastSpan(data))
        when {
            data.commemorations.isNotEmpty() -> {
                setTextViewText(R.id.widget_comm, commSpan(data.commemorations, wideAlso = false, mutedInk = mutedSpanInk))
                setViewVisibility(R.id.widget_comm, View.VISIBLE)
                setViewVisibility(R.id.widget_fast, View.GONE)
                setViewVisibility(R.id.widget_date, View.GONE)
            }
            data.penitential.isNotEmpty() -> {
                setViewVisibility(R.id.widget_comm, View.GONE)
                setTextViewText(R.id.widget_fast, data.penitential.joinToString(" & ").uppercase(Locale.US))
                setViewVisibility(R.id.widget_fast, View.VISIBLE)
                setViewVisibility(R.id.widget_date, View.GONE)
            }
            else -> {
                setViewVisibility(R.id.widget_comm, View.GONE)
                setViewVisibility(R.id.widget_fast, View.GONE)
                setTextViewText(R.id.widget_date, data.dateShort)
                setViewVisibility(R.id.widget_date, View.VISIBLE)
            }
        }

        bindFooter(data = data, label = data.hourName, gloss = null)
    }

    private fun RemoteViews.bindFooter(data: WidgetData, label: String, gloss: String?) {
        setImageViewResource(R.id.widget_period, periodDrawable(data.period))
        if (data.prayed) {
            setViewVisibility(R.id.widget_pray_label, View.GONE)
            setTextViewText(R.id.widget_pray_kept, label)
            setViewVisibility(R.id.widget_pray_kept, View.VISIBLE)
            setViewVisibility(R.id.widget_kept_cross, View.VISIBLE)
        } else {
            setTextViewText(R.id.widget_pray_label, label)
            setViewVisibility(R.id.widget_pray_label, View.VISIBLE)
            setViewVisibility(R.id.widget_pray_kept, View.GONE)
            setViewVisibility(R.id.widget_kept_cross, View.GONE)
        }
        if (gloss != null) {
            setTextViewText(R.id.widget_pray_gloss, if (gloss.isNotEmpty()) "· $gloss" else "")
            setViewVisibility(R.id.widget_pray_gloss, View.VISIBLE)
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
        val periodTint = orn.flat.copy(alpha = if (data.prayed) 0.72f else 0.90f).toArgb()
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
        setInt(R.id.widget_period, "setColorFilter", periodTint)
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
            val cleaned = deduplicateSizes(raw.orEmpty().filter { it.width > 0f && it.height > 0f })
            if (cleaned.isNotEmpty()) return cleaned
        }
        val minW = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 0) ?: 0
        val maxW = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH, 0) ?: 0
        val minH = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 0) ?: 0
        val maxH = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 0) ?: 0
        if (minW > 0 && maxH > 0) {
            val portrait = SizeF(minW.toFloat(), maxH.toFloat())
            val landscape = if (maxW > 0 && minH > 0) SizeF(maxW.toFloat(), minH.toFloat()) else null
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
        val kept = ArrayList<SizeF>(3)
        for (s in sizes) {
            if (kept.none { abs(it.width - s.width) < 10f && abs(it.height - s.height) < 10f }) {
                kept.add(s)
                if (kept.size == 3) break
            }
        }
        return kept
    }

    /**
     * Picks a render scale (px/dp) for the ARGB_8888 painted ground bitmaps. Because all typography
     * and inline glyphs are native launcher views/vectors, 1.2–2.0× keeps plaster, sky gradients
     * (free of 16-bit banding), and rounded corners crisp while staying comfortably inside
     * RemoteViews/Binder memory limits on every API level.
     */
    internal fun renderScale(context: Context, sizes: List<SizeF>, theme: ThemeChoice): Float {
        val density = context.resources.displayMetrics.density.coerceAtLeast(1f)
        val copies = if (theme == ThemeChoice.DEFAULT) 2 else 1
        val maxBytes = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) 1_400_000.0 else 450_000.0
        val areaDp = sizes.sumOf { it.width.coerceAtLeast(110f).toDouble() * it.height.coerceAtLeast(44f).toDouble() }.coerceAtLeast(1.0)
        val budgetScale = sqrt(maxBytes / (4.0 * copies * areaDp)).toFloat()
        return minOf(density, 2.0f, budgetScale).coerceIn(1.0f, 2.0f)
    }

    internal fun dayDescription(data: WidgetData): String = buildList {
        add(data.dateSpoken)
        add(if (data.feastAlias.isEmpty()) data.feastName else "${data.feastName} ${data.feastAlias}")
        if (data.penitential.isNotEmpty()) add(data.penitential.joinToString(" and "))
        else if (data.octaveNote.isNotEmpty()) add(data.octaveNote)
        if (data.commemorations.isNotEmpty()) {
            val comms = when (data.commemorations.size) {
                1 -> data.commemorations.first()
                else -> data.commemorations.dropLast(1).joinToString(", ") + " and " + data.commemorations.last()
            }
            add("Also $comms")
        }
        add("Open today in Daily Office")
    }.joinToString(". ")

    internal fun prayDescription(data: WidgetData): String = if (data.prayed) {
        buildList {
            add("${data.hourName} kept")
            if (data.nextNote.isNotEmpty()) add(data.nextNote)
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
