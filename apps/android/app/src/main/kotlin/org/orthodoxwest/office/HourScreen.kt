package org.orthodoxwest.office

import android.animation.ValueAnimator
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.view.RoundedCorner
import android.view.View
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.annotation.RequiresApi
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListItemInfo
import androidx.compose.foundation.lazy.LazyListLayoutInfo
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.snapshots.SnapshotStateMap
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.first
import java.time.LocalDate
import java.util.WeakHashMap
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.sqrt
import org.orthodoxwest.office.core.BlockKind
import org.orthodoxwest.office.core.BlockView
import org.orthodoxwest.office.core.EndLeaf
import org.orthodoxwest.office.core.Space
import org.orthodoxwest.office.core.HourView
import org.orthodoxwest.office.core.PrayedReading
import org.orthodoxwest.office.core.ReadingKeyView
import org.orthodoxwest.office.core.blockWords
import org.orthodoxwest.office.core.dayNameGloss
import org.orthodoxwest.office.core.prayedReadingKept
import org.orthodoxwest.office.core.readingKey
import org.orthodoxwest.office.core.reopensAtPlace
import org.orthodoxwest.office.core.seasonGloss

/** How many hours hold each window awake. */
private val hoursAwake = WeakHashMap<View, Int>()

/**
 * How long the screen stays on with the closing cross wholly in view, from when it came into view
 * or the last scroll if later, and after the last scroll anywhere (app.js's WAKE_END_MS, WAKE_IDLE_MS).
 */
private const val WAKE_END_MS = 180_000L
private const val WAKE_IDLE_MS = 600_000L

/** An hour, as the web's hour page: colour band, header, title, controls, the office, its epilogue. */
@Composable
fun HourScreen(
    view: HourView,
    date: LocalDate,
    today: LocalDate,
    hours: List<String>,
    form: String,
    chrome: @Composable () -> Unit,
    insets: PaddingValues,
    onDate: (LocalDate) -> Unit,
    onForm: (String) -> Unit,
    onHour: (LocalDate, String) -> Unit,
    onAllHours: () -> Unit,
    onFeast: (String) -> Unit = {},
    onAbout: () -> Unit = {},
) {
    val p = LocalPalette.current
    val context = LocalContext.current
    // Saved with the scroll position: an opened section moves everything below it.
    val sections = remember(view) { hourSections(view) }
    val open = rememberSaveable(view.hour, view.dateLabel, saver = OpenHourSections) {
        mutableStateMapOf<String, Boolean>().apply {
            sections.forEach { if (it.collapsible) put(it.key, SessionPrayers.opens(context, view.hour, it.label)) }
        }
    }
    val rows = remember(sections, open.toMap()) {
        HourRows(sections) { key, label ->
            open[key] ?: SessionPrayers.opens(context, view.hour, label)
        }
    }
    // The ribbon (the core's reopensAtPlace, as the web's office-place and the iOS app's scene
    // storage): the visit's place is saved with it, for Back and for a return after Android has
    // closed the app. Saved while the app went into the background (not in front, and not being
    // recreated for a rotation or a theme), it is the place the reader was taken away from, and
    // the hour opens there only within the core's limit and before it is prayed; after that, at
    // its top. A visit the reader left by the app's own ways keeps its place for Back, as before.
    val activity = LocalActivity.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    // How far it has been prayed goes with the place, so a reopened hour can still earn its mark.
    val progress = remember(date, view.hour) { PrayedProgress() }
    val stroke = remember(date, view.hour) { PlaceStroke() }
    val ribbon = remember(date, view.hour, rows) {
        placeSaver(
            keys = rows.keys,
            leftAt = {
                val away = activity?.isChangingConfigurations != true && !lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)
                if (away) System.currentTimeMillis() else 0L
            },
            reopens = { at ->
                reopensAtPlace(Prayed.hours(context, date).contains(view.hour), (System.currentTimeMillis() - at) / 1000.0)
            },
            reading = { progress.reading },
            carry = { progress.reading = it },
            mark = { key -> if (key in rows.spans || key.startsWith("toggle ")) stroke.restore(key) },
        )
    }
    val listState = rememberSaveable(view.hour, view.dateLabel, saver = ribbon) { LazyListState() }
    // Like the web's wake lock: the screen stays on while an hour is open, and sleeps once the
    // reader is done: three minutes after the closing cross came wholly into view (or the last
    // scroll/interaction, if later) while it stays there, a phone set down on Compline's end at
    // night; or ten minutes after the last activity anywhere. Any scroll, tap or key counts,
    // TalkBack's too, and so do a return to the app, a section opened and a form chosen (a new
    // `rows` or `view`). Pausing (e.g. split-screen multi-window) releases it until resumed.
    val host = LocalView.current
    // The cross under the last Amen: its place in the epilogue, for the wake rule and its leaf.
    val crossAt = with(LocalDensity.current) { EndCrossTop.roundToPx() to EndCrossSize.roundToPx() }
    var resumed by remember { mutableStateOf(lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) }
    var awake by remember(view.hour, view.dateLabel) { mutableStateOf(resumed) }
    var returns by remember { mutableIntStateOf(0) }
    var interaction by remember { mutableIntStateOf(0) }
    LifecycleResumeEffect(Unit) {
        resumed = true
        returns++
        onPauseOrDispose {
            resumed = false
            awake = false
        }
    }
    LaunchedEffect(resumed, returns, interaction, listState, rows, view, crossAt) {
        if (!resumed) {
            awake = false
            return@LaunchedEffect
        }
        snapshotFlow {
            Triple(
                listState.firstVisibleItemIndex,
                listState.firstVisibleItemScrollOffset,
                endCrossShown(listState.layoutInfo, "epilogue", crossAt.first, crossAt.second),
            )
        }.collectLatest { (_, _, endShown) ->
            awake = true
            delay(if (endShown) WAKE_END_MS else WAKE_IDLE_MS)
            awake = false
        }
    }
    // Counted, as one hour can still be leaving while the next comes in.
    DisposableEffect(host, awake) {
        if (!awake) return@DisposableEffect onDispose {}
        hoursAwake[host] = (hoursAwake[host] ?: 0) + 1
        host.keepScreenOn = true
        onDispose {
            val left = (hoursAwake[host] ?: 1) - 1
            hoursAwake[host] = left
            if (left == 0) host.keepScreenOn = false
        }
    }
    LaunchedEffect(listState) { stroke.follow(listState) }
    // The new composition has arrived (including a choice made in HourTitle). Before the
    // next measure the visible items still name the old rows, even if their indices moved.
    DisposableEffect(view) {
        val index = listState.firstVisibleItemIndex
        val key = listState.layoutInfo.visibleItemsInfo.firstOrNull { it.index == index }?.key as? String
        if (key != null && rows.keys.getOrNull(index) != key) {
            val (target, offset) = readingPlace(rows.keys, key, index, listState.firstVisibleItemScrollOffset)
            listState.requestScrollToItem(target, offset)
        }
        onDispose {}
    }
    FirstLightOnOpening { !view.bare && listState.firstVisibleItemIndex == 0 && listState.firstVisibleItemScrollOffset == 0 }
    // The office below a section moves to make room only while the section opens or closes,
    // not when a new text size or prayer form sets it again.
    var unfolding by remember { mutableStateOf(false) }
    // Which way the section last turned: it opens over unfoldIn and closes over unfoldOut, on the
    // standard curve, as Unfold, iOS's unfolding and folding and the web's session prayers.
    var opening by remember { mutableStateOf(true) }
    LaunchedEffect(unfolding) {
        if (unfolding) {
            delay(600)
            unfolding = false
        }
    }
    val placement = if (unfolding) (if (opening) Tempo.unfoldIn else Tempo.unfoldOut).spec<IntOffset>() else null
    val index = hours.indexOf(view.hour)
    PrayedWatch(date, view.hour, listState, rows.spans, rows.total, end = "epilogue", state = progress)
    // The cross under the last Amen takes its gold once the hour is marked and the cross stands
    // wholly on the screen; an hour ending bare (the core's `endBare`) takes none.
    val leaf = rememberEndLeaf(
        date, view.hour, listState,
        bare = view.endBare,
        end = "epilogue", top = crossAt.first, size = crossAt.second,
    )
    // A bare hour (the Triduum, the Office of the Dead) takes off its leaf, as the web's
    // `hour-bare`: its capitals are set in the muted ink, as lettering the painter left ungilt.
    val gilding = LocalOrnament.current
    // A bare section in a gilt hour (Vespers of the Dead after Vespers of the day, the eve of All
    // Souls) sets its capitals in the same muted ink, as the web's `section-bare`.
    val bareGilding = gilding.copy(cap = p.muted)
    CompositionLocalProvider(LocalOrnament provides if (view.bare) bareGilding else gilding) {
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .pointerInput(Unit) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        if (event.type == PointerEventType.Press) interaction++
                    }
                }
            }
            .onPreviewKeyEvent {
                if (it.type == KeyEventType.KeyDown) interaction++
                false
            },
    ) {
        // A first-class day's frame takes a little of a phone's measure (the web's 12px side
        // columns under 920px); where the lines stand outside the measure, the text keeps it.
        val inset = if (view.firstClass && maxWidth < FrameClear) FrameInset else 0.dp
        // From 920dp the prayer's text is a step larger, 21px for 20 (the web's `.elements` from
        // 920px, where it read a touch small on a laptop); the header, the title and the epilogue
        // keep their type. sp carries the step, and the hour's rhythm, set in body lines, grows with it
        // (the web's `--line: 1.6em`).
        val base = LocalDensity.current
        val wide = maxWidth >= WidePrayerFrom
        val prayer = remember(base, wide) { if (wide) Density(base.density, base.fontScale * WidePrayerStep) else base }
        val columns = hymnColumns(view.sections, prayer)
        // The unit of the office's rhythm: the body line at the prayer's size.
        val line = prayer.bodyLine()
        LazyColumn(
            Modifier.fillMaxSize().firstClassFrame(view.firstClass, listState, p.lining),
            state = listState,
            contentPadding = PaddingValues(top = insets.calculateTopPadding(), bottom = insets.calculateBottomPadding()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            // The day's colour band lies across the header's top, as the web's fixed `.color-band`
            // does at the page's top, rather than above it; it scrolls away with the header.
            item(key = "chrome") {
                Box {
                    chrome()
                    Box(Modifier.fillMaxWidth().height(3.dp).background(bandColor(view.color, p)))
                }
            }
            item(key = "title") { Box(Modifier.padding(horizontal = inset)) { HourTitle(view, date, today, form, onDate, onForm, onFeast, onAbout) } }
            // Each block's space depends on the one before it, across sections.
            var prev: BlockView? = null
            var afterClosed = false
            var afterOpen = false
            // Whether anything of the office stands above: its first part takes no cross.
            var begun = false
            view.sections.forEachIndexed { i, section ->
                val sectionRows = sections[i]
                if (section.collapsible) {
                    val expanded = sectionRows.key in rows.expanded
                    // A section's label stands as a part's heading does: a section's space above
                    // it, unless it opens the hour, and a bind's below.
                    val atTop = !begun
                    item(key = sectionRows.toggle) {
                        CompositionLocalProvider(LocalDensity provides prayer) { Row(
                            Modifier.animateItem(placementSpec = placement).measure().padding(horizontal = inset)
                                .padding(top = if (atTop) 0.dp else Space.SECTION.of(line), bottom = if (expanded) Space.BIND.of(line) else 0.dp)
                                .placeStroke(stroke, sectionRows.toggle, listState, p.rubric, 22.dp)
                                .heightIn(min = 44.dp)
                                .semantics { heading() }.tap {
                                    unfolding = true
                                    opening = !expanded
                                    open[sectionRows.key] = !expanded
                                    SessionPrayers.choose(context, view.hour, section.label, !expanded)
                                }.disclosed(expanded),
                            horizontalArrangement = Arrangement.Center,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(section.label, style = Type.heading.copy(color = p.titulus))
                            HeadingCaret(expanded, p.titulus)
                        } }
                    }
                    prev = null
                    afterClosed = !expanded
                    afterOpen = expanded
                    begun = true
                    if (!expanded) return@forEachIndexed
                }
                section.blocks.forEachIndexed { j, block ->
                    val heading = block.kind == BlockKind.HEADING
                    val gap = when {
                        prev != null -> block.space.of(line)
                        // Under a closed section's label: its own space, at most a group's.
                        afterClosed -> minOf(block.space.of(line), Space.GROUP.of(line))
                        // An open section's label holds the space below itself.
                        afterOpen -> 0.dp
                        // The hour's first block stands at the top of the office, under the title's gap.
                        else -> 0.dp
                    }
                    // A small painted cross before each of the office's parts after the first, as the
                    // web's `.elements > .section-heading`: a section's heading, or a heading standing
                    // as an element of its own, the hymn's and the chapter's included; none in the
                    // preparation.
                    val part = (heading || block.kind == BlockKind.COMMEMORATION_HEADING) && !section.collapsible
                    val cross = part && begun
                    begun = true
                    afterClosed = false
                    afterOpen = false
                    item(key = sectionRows.blocks[j]) {
                        val sectionGilding = if (view.bare || section.bare) bareGilding else gilding
                        CompositionLocalProvider(LocalDensity provides prayer, LocalOrnament provides sectionGilding) {
                            // "All:" can hang into the gutter. Keep the stroke above its ink.
                            val centre = when {
                                block.kind == BlockKind.ALL -> 2.dp
                                cross -> 9.92.dp + Space.BIND.of(line) + line / 2
                                else -> line / 2
                            }
                            val modifier = Modifier.animateItem(fadeInSpec = UNFOLD_FADE, placementSpec = placement, fadeOutSpec = FOLD_FADE)
                                .measure().padding(horizontal = inset).padding(top = gap)
                                .placeStroke(stroke, sectionRows.blocks[j], listState, p.rubric, centre)
                            Block(block, modifier, column = columns[i to j], cross = cross)
                        }
                    }
                    prev = block
                }
            }
            item(key = "epilogue") {
                // Compline's next is the morrow's Lauds, as on the web.
                val morrow = index >= 0 && index + 1 == hours.size
                val next = if (morrow) hours.firstOrNull() else hours.getOrNull(index + 1)
                val nextDate = if (morrow) date.plusDays(1) else date
                Epilogue(
                    leaf = leaf,
                    endsWithAlleluia = view.endsWithAlleluia,
                    previous = hours.getOrNull(index - 1),
                    next = next,
                    nextLabel = if (morrow) "Tomorrow" else "Next hour",
                    reportUrl = view.reportUrl,
                    // Under the veil a bare hour's vault goes dark (the Triduum; All Souls keeps its stars).
                    lit = !(view.bare && view.ornament == "passiontide"),
                    onPrevious = { onHour(date, it) },
                    onNext = { onHour(nextDate, it) },
                    onAllHours = onAllHours,
                )
            }
        }
        ProgressHairline(listState)
    }
    }
}

/**
 * The frame of a first-class day's hour, as the web's `.rank-first-class`: a thin double line in
 * the lining down each side, from the hour's title to 20dp above the epilogue, where the
 * consecration cross closes the hour. On a phone the lines stand 5dp from the screen's edges and
 * the text gives them [FrameInset]; on a wide screen they stand 40dp outside the measure, as the
 * web's from 920px. Drawn from the list's layout, so the frame scrolls with the page and runs
 * the whole screen while the title is above it and the epilogue below.
 */
private fun Modifier.firstClassFrame(on: Boolean, state: LazyListState, lining: Color): Modifier {
    if (!on) return this
    return drawBehind {
        val info = state.layoutInfo
        val items = info.visibleItemsInfo
        if (items.isEmpty()) return@drawBehind
        fun y(item: LazyListItemInfo) = (item.offset - info.viewportStartOffset).toFloat()
        val title = items.firstOrNull { it.key == "title" }
        val top = when {
            title != null -> y(title)
            // The title has scrolled past: the frame runs in from the top of the screen.
            items.first().key != "chrome" -> 0f
            else -> return@drawBehind
        }
        val epilogue = items.firstOrNull { it.key == "epilogue" }
        val bottom = if (epilogue != null) y(epilogue) - 20.dp.toPx() else size.height
        if (bottom <= top) return@drawBehind
        val side = if (size.width < FrameClear.toPx()) 5.dp.toPx() else (size.width - Measure.toPx()) / 2f - 24.dp.toPx()
        val px = 1.dp.toPx()
        val ink = lining.copy(alpha = 0.6f)
        for (x in listOf(side, size.width - side - 3 * px)) {
            drawRect(ink, Offset(x, top), Size(px, bottom - top))
            drawRect(ink, Offset(x + 2 * px, top), Size(px, bottom - top))
        }
    }
}

/** Where the prayer's text steps up to 21px, and by how much (the web's `.elements` from 920px). */
private val WidePrayerFrom: Dp = 920.dp
private const val WidePrayerStep = 1.05f

/** What the office's text gives a first-class frame on a phone, each side (the web's 12px side columns). */
private val FrameInset = 12.dp

/** The width from which a first-class frame stands clear of the measure: room for 40dp outside the text each side. */
private val FrameClear = Measure + 80.dp

/** The items above the office: the header (the colour band across its top) and the title. */
private const val BEFORE_OFFICE = 2

/**
 * The gold hairline across the top, as the web's `.hour-scroll-progress`: how far through the
 * prayer itself. It stays empty through the band, header and title, starts as the office reaches
 * the top of the screen, and is full once the office's end reaches the bottom; the hour's ending
 * keeps it full. The band scrolls away with the page here, so the line runs along the screen's top
 * edge, above the status bar's icons: just below them it would strike through the text passing
 * under the bar. Rows not yet laid out are taken at the average height of those that have been.
 * On a screen with rounded corners the line runs between them, so its first and last stretches
 * are not lost behind the curve: from the edges it read as starting only in the first psalm.
 */
@Composable
private fun ProgressHairline(list: LazyListState, modifier: Modifier = Modifier) {
    val color = LocalOrnament.current.flat
    val view = LocalView.current
    // Each row's height as last laid out, by index; begun again when the rows change in number
    // (a section opened or closed) or in width.
    val heights = remember { HashMap<Int, Int>() }
    val shape = remember { IntArray(2) }
    var ratio by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(list) {
        snapshotFlow { list.layoutInfo }.collect { info ->
            if (info.totalItemsCount != shape[0] || info.viewportSize.width != shape[1]) {
                heights.clear()
                shape[0] = info.totalItemsCount
                shape[1] = info.viewportSize.width
            }
            info.visibleItemsInfo.forEach { heights[it.index] = it.size }
            ratio = officeRead(info, heights)
        }
    }
    Box(
        modifier.fillMaxWidth().height(2.dp)
            .semantics {
                progressBarRangeInfo = ProgressBarRangeInfo(ratio, 0f..1f)
                contentDescription = "Progress through the prayer text"
            }
            .drawBehind {
                val (left, right) = clearOfCorners(view, size.width, size.height / 2)
                drawRect(color, Offset(left, 0f), Size((right - left) * ratio, size.height))
            },
    )
}

/**
 * Where a line `y` px below the window's top edge, `width` px wide, leaves the screen's top
 * rounded corners, from its left and from its right; the whole width where the screen tells
 * of none (before Android 12, or square corners).
 */
private fun clearOfCorners(view: View, width: Float, y: Float): Pair<Float, Float> {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return 0f to width
    val insets = view.rootWindowInsets ?: return 0f to width
    val left = reach(insets.getRoundedCorner(RoundedCorner.POSITION_TOP_LEFT), y)
    val right = reach(insets.getRoundedCorner(RoundedCorner.POSITION_TOP_RIGHT), y)
    return if (left + right >= width) 0f to width else left to width - right
}

/** How far a top corner's arc reaches in from its edge, `y` px below the top. */
@RequiresApi(Build.VERSION_CODES.S)
private fun reach(corner: RoundedCorner?, y: Float): Float {
    corner ?: return 0f
    val above = corner.center.y - y
    if (above <= 0f) return 0f
    val r = corner.radius.toFloat()
    return r - sqrt(max(0f, r * r - above * above))
}

/** How much of the office has passed the screen, from 0 to 1. */
private fun officeRead(info: LazyListLayoutInfo, heights: Map<Int, Int>): Float {
    val start = BEFORE_OFFICE
    // The hour's ending, the last row.
    val end = info.totalItemsCount - 1
    if (end <= start) return 0f
    val items = info.visibleItemsInfo
    // Offsets run from the top of the screen below the status bar.
    val bottom = info.viewportEndOffset - info.afterContentPadding
    val ending = items.firstOrNull { it.index == end }
    if (ending != null && ending.offset <= bottom) return 1f
    val top = items.lastOrNull { it.offset <= 0 } ?: return 0f
    if (top.index < start) return 0f
    val known = (start until end).mapNotNull { heights[it] }
    val average = if (known.isEmpty()) 1f else known.average().toFloat()
    fun height(i: Int) = heights[i]?.toFloat() ?: average
    val passed = (start until top.index).sumOf { height(it).toDouble() }.toFloat() - top.offset
    // Once the ending is in sight its distance is known exactly.
    val left = if (ending != null) {
        (ending.offset - bottom).toFloat()
    } else {
        (start until end).sumOf { height(it).toDouble() }.toFloat() - bottom - passed
    }
    return if (passed + left <= 0f) 1f else (passed / (passed + left)).coerceIn(0f, 1f)
}

@Composable
private fun HourTitle(
    view: HourView,
    date: LocalDate,
    today: LocalDate,
    form: String,
    onDate: (LocalDate) -> Unit,
    onForm: (String) -> Unit,
    onFeast: (String) -> Unit,
    onAbout: () -> Unit,
) {
    val p = LocalPalette.current
    val welcome = LocalFirstLight.current?.frame
    val key = remember { readingKey() }
    var picking by remember { mutableStateOf(false) }
    var choosing by remember { mutableStateOf(false) }
    var reading by remember { mutableStateOf(false) }
    // Back first folds an open date picker, Prayer form or How to read, as home's Back closes its
    // calendar; only then does it leave the hour.
    BackHandler(enabled = LocalPageFront.current && (picking || choosing || reading)) {
        picking = false
        choosing = false
        reading = false
    }
    // What a screen reader hears when the form changes (the web's `#leader-status`).
    var status by remember { mutableStateOf("") }
    // Once said, the words are taken down, so a later swipe does not find them lingering.
    LaunchedEffect(status) {
        if (status.isNotEmpty()) {
            delay(5_000)
            status = ""
        }
    }
    Column(Modifier.measure().padding(top = 17.6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        // Painted double rules frame the title. The hour's sign is set alone into the upper rule,
        // broken only for it; the day's colour reaches the lower one's lozenge. The rules take
        // the title's width, at least 24rem (the measure, on a phone), as the web's h1.
        Column(Modifier.widthIn(min = 384.dp).width(IntrinsicSize.Max), horizontalAlignment = Alignment.CenterHorizontally) {
            // One height whatever the sign (the web's 1.05rem headpiece), so the title stands at
            // the same place on every hour. The cross's line is taller than the box, so the sign is
            // measured whole and centred over it, as the iOS frame does: held to the box's
            // height, the Text clipped the cross's lower half.
            // A bare hour's headpiece carries no sun or moon, and the rule closes over the place
            // where it stood; the little hours keep their cross, the one sign that is not an image.
            val signless = view.bare && view.hour in setOf("lauds", "vespers", "compline")
            Box(Modifier.fillMaxWidth().height(16.8.dp), contentAlignment = Alignment.Center) {
                DoubleRule(gap = if (signless) 0.dp else 40.dp, color = p.lining, heavy = true, welcome = if (signless) null else welcome)
                if (!signless) Box(Modifier.wrapContentHeight(unbounded = true)) { HourSign(view.hour) }
            }
            val titlePad = if (LocalDensity.current.fontScale >= 1.5f && LocalConfiguration.current.screenWidthDp < 400) 6.dp else 20.8.dp
            Text(
                view.title.uppercase(),
                Modifier.padding(horizontal = titlePad).semantics { heading(); contentDescription = view.title },
                style = Type.hourTitle.copy(color = p.text),
            )
            DoubleRule(lozenge = railColor(view.color, p), color = p.lining)
        }
        // The date and the season share one muted line; the day's name stands under them in the
        // text's ink, a size up, as home titles the day (the web's `.hour-meta-line` and
        // `.hour-meta-feast`). The dot is tied to the date by a no-break space.
        // The date opens the date picker (the web's `button.hour-meta-date`), so the header carries
        // no "Change date" label: it stays set as the line's text, dims under the finger and takes
        // the accent while the picker is open, and a screen reader hears a button that changes
        // the date. The season and the day's name are read after it, as the web reads them.
        Column(Modifier.padding(top = 2.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            // Each part whole; at the reader's largest sizes the season goes under the date, and
            // the dot between them is dropped rather than left at a line's end.
            val parts = listOf(view.dateLabel, view.seasonLabel).filter { it.isNotEmpty() }
            MetaLine {
                parts.forEachIndexed { j, part ->
                    if (j > 0) Text("\u00A0·", Modifier.clearAndSetSemantics {}, style = Type.meta.copy(color = p.muted))
                    // One box to a part, as MetaLine lays out three children (a gloss's note is a sibling node).
                    Box {
                        if (part == view.dateLabel && j == 0) {
                            Text(
                                unbroken(part),
                                Modifier
                                    .heightIn(min = 44.dp)
                                    .tap(label = part, action = "change date") { picking = !picking; choosing = false; reading = false }
                                    .disclosed(picking)
                                    .wrapContentHeight(Alignment.CenterVertically),
                                style = Type.meta.copy(color = if (picking) p.accent else p.muted, textAlign = TextAlign.Center),
                            )
                        } else {
                            val sg = seasonGloss(part)
                            if (sg != null) {
                                GlossMark(sg, part, reaches = false) { Text(part, style = Type.meta.copy(color = p.muted, textAlign = TextAlign.Center)) }
                            } else {
                                Text(part, Modifier.semantics { contentDescription = part }, style = Type.meta.copy(color = p.muted, textAlign = TextAlign.Center))
                            }
                        }
                    }
                }
            }
            if (view.feast.isNotEmpty()) {
                val dg = if (view.feastId.isEmpty()) dayNameGloss(view.feast) else null
                if (dg != null) {
                    GlossMark(dg, view.feast, Modifier.padding(top = 1.9.dp), reaches = false) {
                        Text(view.feast, style = Type.dayName.copy(color = p.text))
                    }
                } else {
                    val feastMod = Modifier.padding(top = 1.9.dp).then(
                        if (view.feastId.isNotEmpty()) Modifier.tap(label = view.feast, action = "about this feast") { onFeast(view.feastId) } else Modifier,
                    )
                    Text(view.feast, feastMod, style = Type.dayName.copy(color = p.text))
                }
            }
        }
        if (date != today) {
            Text(
                "Go to today",
                Modifier.padding(top = 5.6.dp).heightIn(min = 44.dp).tap { onDate(today) }.padding(vertical = 12.dp).goldUnderline(true, p.goldLine),
                style = Type.label(16f, 0.08f).copy(color = p.accent, fontFeatureSettings = ALL_SMALL_CAPS),
            )
        }
        // In home's foot letter, kept to one line each: Prayer form and How to read sit side by side
        // and stack cleanly when a narrow screen or large text leaves no room.
        FlowRow(
            Modifier.padding(top = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
        ) {
            Disclosure("Prayer form:", choosing, { choosing = !choosing; picking = false; reading = false }, value = PRAYER_FORMS.first { it.first == form }.second, style = Type.smallCapsControl.copy(textAlign = TextAlign.Center), upper = false)
            Disclosure(key.label, reading, { reading = !reading; choosing = false; picking = false }, style = Type.smallCapsControl.copy(textAlign = TextAlign.Center), upper = false)
        }
        // Previous · Next keep to the edges up to 540dp, and gather in the middle above it; the header's
        // Go to today stands above, so the picker does not offer Today again.
        Unfold(picking) { DatePicker(date, today, centred = LocalConfiguration.current.screenWidthDp > 540, offersToday = false) { picking = false; onDate(it) } }
        Unfold(choosing) {
            FormChooser(form) {
                choosing = false
                if (it != form) status = "Prayers updated. ${PRAYER_FORMS.first { f -> f.first == it }.third}."
                onForm(it)
            }
        }
        Unfold(reading) { ReadingKeyPanel(key) { reading = false; onAbout() } }
        Spacer(Modifier.fillMaxWidth().height(7.2.dp).semantics { liveRegion = LiveRegionMode.Polite; if (status.isNotEmpty()) contentDescription = status })
        Hairline(p.lining.copy(alpha = 0.3f))
        // The office stands clear of the rule, as the web's: the header's 0.6rem margin and the
        // page grid's 1.25rem gap before `.elements`.
        Spacer(Modifier.height(29.6.dp))
    }
}

/**
 * The hour's date line: its parts (the date, then a dot and the season) on one centred line when
 * they fit, the dot tied to the date by a no-break space and a word space after it; else each part
 * centred on its own line, without the dot, which would be stranded at a line's end (the web's
 * `.hour-meta-line`).
 */
@Composable
private fun MetaLine(content: @Composable () -> Unit) {
    val gap = 3.6.dp
    val stackGap = 4.dp
    Layout(content) { items, constraints ->
        val loose = constraints.copy(minWidth = 0, minHeight = 0)
        val placeables = items.map { it.measure(loose) }
        if (placeables.size < 3) {
            val only = placeables.firstOrNull()
            return@Layout layout(only?.width ?: 0, only?.height ?: 0) { only?.place(0, 0) }
        }
        val (first, dot, second) = placeables
        val space = gap.roundToPx()
        val together = first.width + dot.width + space + second.width
        if (together <= constraints.maxWidth) {
            val height = maxOf(first.height, dot.height, second.height)
            layout(together, height) {
                first.place(0, (height - first.height) / 2)
                dot.place(first.width, (height - dot.height) / 2)
                second.place(first.width + dot.width + space, (height - second.height) / 2)
            }
        } else {
            val width = minOf(maxOf(first.width, second.width), constraints.maxWidth)
            val verticalGap = stackGap.roundToPx()
            layout(width, first.height + verticalGap + second.height) {
                first.place((width - first.width) / 2, 0)
                second.place((width - second.width) / 2, first.height + verticalGap)
            }
        }
    }
}

/** In-hour "How to read" legend panel (matches web's `.reading-key-panel`). */
@Composable
private fun ReadingKeyPanel(key: ReadingKeyView, onAbout: () -> Unit) {
    val p = LocalPalette.current
    val stacked = LocalDensity.current.fontScale > 1.3f
    Column(Modifier.padding(top = 10.dp, bottom = 8.dp).widthIn(max = 384.dp).fillMaxWidth()) {
        Text(
            key.title.uppercase(),
            Modifier.padding(bottom = 8.8.dp).semantics { heading(); contentDescription = key.title },
            style = Type.label(11.2f, 0.1f).copy(color = p.muted),
        )
        Hairline(p.border)
        key.items.forEachIndexed { i, item ->
            if (i > 0) Hairline(p.surfaceEdge)
            val mark: @Composable (Modifier) -> Unit = { markMod ->
                when (item.style) {
                    "rubric" -> Text(item.mark, markMod, style = Type.small.copy(fontSize = 14.1.sp, lineHeight = 20.4.sp, color = p.rubric, fontStyle = FontStyle.Italic), softWrap = stacked)
                    "titulus" -> Text(item.mark, markMod, style = Type.small.copy(fontSize = 14.1.sp, lineHeight = 20.4.sp, color = p.titulus, fontFeatureSettings = ALL_SMALL_CAPS, letterSpacing = 1.1.sp), softWrap = stacked)
                    "unsaid" -> Text(item.mark, markMod, style = Type.small.copy(fontSize = 14.1.sp, lineHeight = 20.4.sp, color = p.unsaid), softWrap = stacked)
                    "psalm" -> {
                        val parts = item.mark.split(" ", limit = 2)
                        Text(
                            buildAnnotatedString {
                                withStyle(SpanStyle(color = p.titulus)) { append(parts[0]) }
                                if (parts.size == 2) {
                                    append(" ")
                                    withStyle(SpanStyle(color = p.muted, fontSize = 11.8.sp)) { append(parts[1]) }
                                }
                            },
                            markMod,
                            style = Type.small.copy(fontSize = 14.1.sp, lineHeight = 20.4.sp, fontFeatureSettings = "lnum"),
                            softWrap = stacked,
                        )
                    }
                    else -> Text(item.mark, markMod, style = Type.small.copy(fontSize = 14.1.sp, lineHeight = 20.4.sp, color = p.text), softWrap = stacked)
                }
            }
            val rowMod = Modifier.fillMaxWidth().padding(vertical = 8.3.dp, horizontal = 3.2.dp)
                .clearAndSetSemantics { contentDescription = "${item.spoken}: ${item.text}" }
            if (stacked) {
                Column(rowMod) {
                    mark(Modifier.padding(bottom = 2.dp))
                    Text(item.text, style = Type.small.copy(fontSize = 14.1.sp, lineHeight = 20.4.sp, color = p.text))
                }
            } else {
                Row(rowMod, verticalAlignment = Alignment.Top) {
                    mark(Modifier.width(82.dp).padding(end = 12.dp))
                    Text(item.text, Modifier.weight(1f), style = Type.small.copy(fontSize = 14.1.sp, lineHeight = 20.4.sp, color = p.text))
                }
            }
        }
        Hairline(p.border)
        Text(
            buildAnnotatedString {
                append(key.footBefore)
                withStyle(SpanStyle(color = p.accent, textDecoration = TextDecoration.Underline)) { append(key.footLink) }
                append(key.footAfter)
            },
            Modifier.padding(top = 10.4.dp).heightIn(min = 44.dp).tap(label = "${key.footBefore}${key.footLink}${key.footAfter}", action = "open About the Office", onClick = onAbout),
            style = Type.small.copy(fontSize = 12.8.sp, lineHeight = 19.2.sp, color = p.muted),
        )
    }
}

/**
 * After the prayer: the consecration cross that ends the hour, the other hours, and the foot, with
 * the report line under its colophon. The wall's field shows only below the hour navigation: the
 * Apse vault by night, the Nave's powdering by day.
 */
@Composable
private fun Epilogue(
    leaf: EndLeaf,
    endsWithAlleluia: Boolean,
    previous: String?,
    next: String?,
    nextLabel: String,
    reportUrl: String,
    lit: Boolean,
    onPrevious: (String) -> Unit,
    onNext: (String) -> Unit,
    onAllHours: () -> Unit,
) {
    val p = LocalPalette.current
    val context = LocalContext.current
    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
        EndCross(leaf, endsWithAlleluia, Modifier.padding(top = EndCrossTop))
        Continuation(
            previousLabel = "Previous hour",
            previous = previous?.let(::hourLabel),
            onPrevious = { previous?.let(onPrevious) },
            middle = "All hours",
            onMiddle = onAllHours,
            nextLabel = nextLabel,
            next = next?.let(::hourLabel),
            onNext = { next?.let(onNext) },
            modifier = Modifier.measure().padding(top = 83.2.dp),
            ruled = true,
        )
        Box(Modifier.fillMaxWidth()) {
            // The field is phased from the seam where the ending's air (3.25rem) meets the
            // footer. By night it fades in over the first rem and thins down the footer.
            WallField(Modifier.matchParentSize(), seam = EndingAir, lit = lit, sky = true) { dark ->
                val seam = EndingAir.toPx() / size.height
                if (dark) {
                    listOf(0f to 0f, 16.dp.toPx() / size.height to 1f, seam + 0.45f * (1f - seam) to 1f, seam + 0.8f * (1f - seam) to 0.5f, 1f to 0.25f)
                } else {
                    listOf(0f to 1f, 1f to 1f)
                }
            }
            Footer(Modifier.padding(top = EndingAir), reserve = true) {
                Text(
                    buildAnnotatedString {
                        append("Spotted an error on this page? ")
                        withStyle(SpanStyle(color = p.accent, textDecoration = TextDecoration.Underline)) { append("Report a problem") }
                    },
                    Modifier.measure().padding(top = 4.8.dp).reserve(p.bg).tap(action = "report a problem") { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(reportUrl))) }
                        // A thumb's height on a phone, the line centred in it, as the web's link.
                        .heightIn(min = if (LocalWide.current) 0.dp else 44.dp).wrapContentHeight(),
                    style = Type.small.copy(fontSize = 11.84.sp, lineHeight = 18.9.sp, color = p.muted, textAlign = TextAlign.Center),
                )
            }
        }
    }
}

/** Where the cross that ends the hour stands in the epilogue, and its size. */
private val EndCrossTop = 26.4.dp
private val EndCrossSize = 40.dp

/**
 * The consecration cross that ends the hour, in the lining, and its leaf over it ([rememberEndLeaf]):
 * gilt from the first paint, or coming up evenly by its alpha alone over [Tempo.gild] in the visit
 * that marks the hour prayed, and laid at once when the system removes animations. By day the leaf
 * is [leafBrush] in the season's gilding, by night flat gilt.
 */
@Composable
private fun EndCross(leaf: EndLeaf, endsWithAlleluia: Boolean, modifier: Modifier) {
    val p = LocalPalette.current
    val o = LocalOrnament.current
    val context = LocalContext.current
    // A cross laid out again (scrolled away and back) after it has gilded stands gilt.
    val gold = remember { Animatable(if (leaf == EndLeaf.PAINT) 0f else 1f) }
    LaunchedEffect(leaf) {
        when (leaf) {
            EndLeaf.GILDING -> {
                val animates = android.provider.Settings.Global.getFloat(context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) > 0f
                if (animates) gold.animateTo(1f, Tempo.gild.spec()) else gold.snapTo(1f)
            }
            EndLeaf.GILT -> gold.snapTo(1f)
            EndLeaf.PAINT -> gold.snapTo(0f)
        }
    }
    val brush = if (p.dark) null else leafBrush(o)
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        if (endsWithAlleluia) GiltPoint()
        Canvas(Modifier.size(EndCrossSize)) {
            consecrationCross(p.lining)
            val a = gold.value
            if (a > 0f) consecrationCross(o.flat, brush = brush, alpha = a)
        }
        if (endsWithAlleluia) GiltPoint()
    }
}

/** Air below the hour navigation (`.hour-epilogue`'s bottom padding), where the wall's field begins. */
private val EndingAir = 52.dp

/**
 * A section's blocks fade in as it opens, the office below moving down to make room, and out as it
 * closes: Unfold's fades, so a section turns as every other disclosure does.
 */
private val UNFOLD_FADE = Tempo.contentIn.spec<Float>()
private val FOLD_FADE = Tempo.contentOut.spec<Float>()

internal class HourSection(val key: String, val label: String, val collapsible: Boolean, val blocks: List<String>, val words: List<Double>) {
    val toggle = "toggle $key"
}

/** Count like-labelled sections and identical blocks separately, as on iOS. Do the core's
 * word counts once for each composition, even as the reader opens and closes sections. */
internal fun hourSections(view: HourView): List<HourSection> {
    fun MutableMap<String, Int>.unique(make: String): String {
        val n = getOrDefault(make, 0)
        put(make, n + 1)
        return "$make#$n"
    }
    val labels = mutableMapOf<String, Int>()
    return view.sections.map { section ->
        val key = labels.unique(section.label)
        val made = mutableMapOf<String, Int>()
        val blocks = section.blocks.map { block ->
            made.unique("$key|${block.kind}|${block.marker}|${block.runs.joinToString("") { it.text }}")
        }
        HourSection(key, section.label, section.collapsible, blocks, section.blocks.map { blockWords(it).toDouble() })
    }
}

/** One order for the LazyColumn, the saved place and the prayed watch. */
internal class HourRows(val sections: List<HourSection>, isOpen: (String, String) -> Boolean) {
    val expanded = sections.filter { !it.collapsible || isOpen(it.key, it.label) }.mapTo(mutableSetOf()) { it.key }
    val spans = mutableMapOf<Any, Pair<Double, Double>>()
    var total = 0.0
        private set
    val keys = buildList {
        add("chrome")
        add("title")
        sections.forEach { section ->
            if (section.collapsible) add(section.toggle)
            if (section.key !in expanded) return@forEach
            section.blocks.forEachIndexed { i, id ->
                add(id)
                val start = total
                total += section.words[i]
                spans[id] = start to total
            }
        }
        add("epilogue")
    }
}

/** Hold the reader's place like officeHoldPlace in leader.js. Only an exact row keeps its
 * offset. Try the same words, then the nearest line in the section or its closed heading. */
internal fun readingPlace(keys: List<String>, key: String?, index: Int, offset: Int): Pair<Int, Int> {
    val nearest = index.coerceIn(0, maxOf(0, keys.lastIndex))
    if (key == null) return nearest to offset // An older visit saved only the index.
    val exact = keys.indexOf(key)
    if (exact >= 0) return exact to offset
    val section = key.removePrefix("toggle ").substringBefore('|')
    val lines = keys.indices.filter { keys[it].startsWith("$section|") }
    if (lines.isEmpty()) {
        val heading = keys.indexOf("toggle $section")
        return (if (heading >= 0) heading else nearest) to 0
    }
    val spaces = Regex("\\s+")
    fun words(id: String) = id.split('|', limit = 4).getOrNull(3)?.substringBeforeLast('#')?.trim()?.replace(spaces, " ")
    val said = words(key)
    val same = if (said.isNullOrEmpty()) emptyList() else lines.filter { words(keys[it]) == said }
    val nth = key.substringAfterLast('#').toIntOrNull() ?: 0
    return (if (same.isEmpty()) lines.minBy { abs(it - index) } else same[nth.coerceIn(0, same.lastIndex)]) to 0
}

/** Draw outside the words, inside the existing gutter, with no layout or TalkBack node.
 * A long prayer can begin above the viewport. Mark the first visible line in that case. */
private fun Modifier.placeStroke(stroke: PlaceStroke, key: String, state: LazyListState, ink: Color, centre: Dp): Modifier {
    if (stroke.row != key) return this
    return drawBehind {
        val item = state.layoutInfo.visibleItemsInfo.firstOrNull { it.key == key } ?: return@drawBehind
        val top = item.offset + item.size - size.height
        val y = ((-top).coerceAtLeast(0f) + centre.toPx()).coerceAtMost(size.height - 2.dp.toPx())
        drawRect(ink, Offset(-(Gutter / 2 + 4.dp).toPx(), y - 1.dp.toPx()), Size(8.dp.toPx(), 2.dp.toPx()), alpha = stroke.opacity.value)
    }
}

/** A restore seeds LazyListState with the saved offset. Wait for its first idle layout
 * before showing the stroke and listening for the reader's first scroll. */
internal class PlaceStroke {
    private var pending: String? = null
    var row by mutableStateOf<String?>(null)
        private set
    val opacity = Animatable(1f)

    fun restore(key: String) {
        pending = key
    }

    suspend fun follow(state: LazyListState) {
        val key = pending ?: return
        pending = null
        snapshotFlow { state.layoutInfo.visibleItemsInfo.isNotEmpty() && !state.isScrollInProgress }.first { it }
        if (state.layoutInfo.visibleItemsInfo.none { it.key == key }) return
        row = key
        snapshotFlow { state.isScrollInProgress }.first { it }
        if (ValueAnimator.areAnimatorsEnabled()) opacity.animateTo(0f, Tempo.settleOut.spec())
        row = null
    }
}

/**
 * An hour's list state as its visit saves it: the place, when the app went into the background
 * with it (`leftAt`, 0 while in front), and the prayed watch's `reading` then. Restored from the
 * background, it opens at the place only if `reopens` says so, and hands the reading on to
 * `carry`; otherwise at the top, with nothing moving, and the reading begins again. A state saved
 * before the reading was carried restores as before.
 */
internal fun placeSaver(
    leftAt: () -> Long,
    reopens: (Long) -> Boolean,
    keys: List<String>,
    reading: () -> PrayedReading = { PrayedReading(emptyList(), 0.0) },
    carry: (PrayedReading) -> Unit = {},
    mark: (String) -> Unit = {},
) = listSaver<LazyListState, Any>(
    save = {
        val r = reading()
        val index = it.firstVisibleItemIndex
        listOfNotNull(index.toLong(), it.firstVisibleItemScrollOffset.toLong(), leftAt(), r.spans.toDoubleArray(), keys.getOrNull(index))
    },
    restore = { saved ->
        fun number(i: Int) = (saved.getOrNull(i) as? Number)?.toLong() ?: 0L
        val at = number(2)
        if (at == 0L || reopens(at)) {
            // The stretches read, taken up only when whole (the core's prayedReadingKept).
            (saved.getOrNull(3) as? DoubleArray)?.let { carry(prayedReadingKept(it.toList())) }
            val (index, offset) = readingPlace(keys, saved.getOrNull(4) as? String, number(0).toInt(), number(1).toInt())
            if (at != 0L) keys.getOrNull(index)?.let(mark)
            LazyListState(index, offset)
        } else {
            LazyListState()
        }
    },
)

// Old visits stored section indices. For those, read the choices by label from SessionPrayers.
internal val OpenHourSections = listSaver<SnapshotStateMap<String, Boolean>, Any>(
    save = { m -> m.flatMap { (key, open) -> listOf(key, open) } },
    restore = { saved ->
        mutableStateMapOf<String, Boolean>().apply {
            saved.chunked(2).forEach { (key, open) -> if (key is String && open is Boolean) put(key, open) }
        }
    },
)

/** Which hymns on a feast page are open. */
internal val OpenSections = listSaver<SnapshotStateMap<Int, Boolean>, Int>(
    save = { m -> m.flatMap { (i, open) -> listOf(i, if (open) 1 else 0) } },
    restore = { l -> mutableStateMapOf<Int, Boolean>().apply { l.chunked(2).forEach { (i, open) -> put(i, open == 1) } } },
)
