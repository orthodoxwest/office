package org.orthodoxwest.office

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.isSpecified
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import org.orthodoxwest.office.core.AcrosticView
import org.orthodoxwest.office.core.BlockView
import org.orthodoxwest.office.core.GlossView
import org.orthodoxwest.office.core.RunStyle
import org.orthodoxwest.office.core.illuminatedInitialSize
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Marks a glossed term's run in a block's styled text; the item is the run's index in the block (or -1 for `markerGloss`). */
internal const val GLOSS = "gloss"

/** Marks an inline action (such as a feast link) inside [AnnotatedGlossText]. */
internal const val LINK = "link"

/** A note's action, as TalkBack and VoiceOver name it alike: `Explain “Benedictus antiphon”`. */
internal fun explain(gloss: GlossView): String = "Explain “${gloss.title}”"

/** A block's glossed rubric terms and structural markers, by index (-1 for `markerGloss`). */
fun glosses(block: BlockView): List<Pair<Int, GlossView>> = buildList {
    block.markerGloss?.let { add(-1 to it) }
    block.runs.forEachIndexed { i, run -> run.gloss?.let { add(i to it) } }
}

private fun glossAt(block: BlockView, index: Int): GlossView? =
    if (index < 0) block.markerGloss else block.runs.getOrNull(index)?.gloss

/** The web's `.gloss-note`: 19rem wide, set in 0.95rem, its heading 0.95em of that. */
private val NoteWidth = 304.dp
private val NoteMargin = 12.dp
private val NoteGap = 10.dp
private val Arrow = 6.dp
/** Room about the card in the popup's window for its shadow. */
private val ShadowRoom = 24.dp
private val NoteText = TextStyle(fontFamily = Garamond, fontSize = 15.2.sp, lineHeight = 22.04.sp)
private val NoteTitle = NoteText.copy(fontSize = 14.44.sp, lineHeight = 20.sp, fontFeatureSettings = "smcp", letterSpacing = 0.72.sp)

/**
 * A block whose terms open a note on tap, as the web's `.gloss-term` and `.gloss-quiet`: rubric
 * terms carry a hairline in the rubric's red at 40% (solid while open), while quiet structural
 * marks (`Ant.`, `(63)`, `Chapter`, `Preces`, `Suffrage`) carry no underline at rest so repeating
 * readers see pure typography. A tap opens the note above the word, or below where the top of the
 * window leaves no room. A tap elsewhere or Back closes it. `open` is the open term's index.
 */
@Composable
fun GlossedText(text: AnnotatedString, block: BlockView, open: Int?, onOpen: (Int?) -> Unit, modifier: Modifier, style: TextStyle) {
    val p = LocalPalette.current
    val density = LocalDensity.current
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    // The live coordinates, read as the popup places itself: they follow the page as it scrolls.
    val coordinates = remember { arrayOfNulls<LayoutCoordinates>(1) }
    val terms = text.getStringAnnotations(GLOSS, 0, text.length)
    // Read as a tap lands: the tap handler lives across opens and closes.
    val currentOpen by rememberUpdatedState(open)
    // Enlarge only the ink, keeping the ordinary O's line breaks and tap box.
    val initial = if (block.runs.firstOrNull()?.style == RunStyle.ILLUMINATED_INITIAL) {
        rememberTextMeasurer().measure(
            "O",
            style.copy(fontSize = style.fontSize * illuminatedInitialSize(), textAlign = TextAlign.Start, textIndent = null),
        )
    } else null
    val rise = with(density) { style.fontSize.toPx() * 0.24f }
    Box(modifier) {
        Text(
            text,
            Modifier
                .fillMaxWidth()
                .onGloballyPositioned { coordinates[0] = it }
                .drawBehind {
                    val l = layout ?: return@drawBehind
                    for (term in terms) {
                        val index = term.item.toInt()
                        val g = glossAt(block, index) ?: continue
                        if (index == 0 && initial != null) {
                            val x = l.getBoundingBox(term.start).center.x - initial.size.width / 2f
                            val y = l.getLineBaseline(l.getLineForOffset(term.start)) - initial.firstBaseline
                            drawText(initial, color = p.gold.copy(alpha = 0.3f), topLeft = Offset(x, y + 1.dp.toPx()))
                            drawText(initial, color = p.gold, topLeft = Offset(x, y))
                        }
                        if (g.quiet) continue
                        val ink = p.rubric.copy(alpha = if (index == open) 1f else 0.4f)
                        for (r in termRects(l, term.start, term.end)) {
                            val y = l.getLineBaseline(l.getLineForVerticalPosition(r.center.y)) + rise
                            drawLine(ink, Offset(r.left, y), Offset(r.right, y), strokeWidth = 1.dp.toPx())
                        }
                    }
                }
                .pointerInput(text) {
                    // A finger needs more than one word of rubric type. When two terms sit side
                    // by side (e.g. `Ant.` and a Great Antiphon's illuminated `O`), pick the
                    // term whose uninflated box is nearest the tap.
                    val slop = 10.dp.toPx()
                    detectTapGestures { at ->
                        val l = layout ?: return@detectTapGestures
                        val hit = nearestTerm(terms, l, at, slop)
                        if (hit != null) onOpen(hit.item.toInt().takeIf { it != currentOpen })
                    }
                },
            style = style,
            onTextLayout = { layout = it },
        )
        val gloss = open?.let { glossAt(block, it) }
        val term = open?.let { i -> terms.firstOrNull { it.item.toInt() == i } }
        val words = if (gloss != null && term != null) NoteWords(gloss.title, gloss.note, gloss.acrostic) else null
        val rects = term?.let {
            {
                val l = layout
                val at = coordinates[0]
                if (l == null || at == null || !at.isAttached) {
                    emptyList()
                } else {
                    termRects(l, it.start, it.end).map { r -> Rect(at.localToWindow(r.topLeft), at.localToWindow(r.bottomRight)) }
                }
            }
        }
        Note(words, rects ?: { emptyList() }, onDismiss = { onOpen(null) })
    }
}

/**
 * A labelled term with a plaster note (Tabula figures, "Ember days"): underlined in the muted
 * hairline at 40% (solid while open) unless `underline` is false, opening its titled note
 * above. Its touch target reaches 48dp each way round the mark without moving it ([reach]), and
 * speaks as `label`; `isHeading` makes it the heading it stands for. A parent that speaks for the
 * whole (a Tabula figure, its value with its label) passes `open` and clears the mark's semantics.
 */
@Composable
fun GlossMark(
    gloss: GlossView,
    label: String,
    modifier: Modifier = Modifier,
    underline: Boolean = !gloss.quiet,
    isHeading: Boolean = false,
    // False where the mark sits close under a link or another control: the target then keeps to the
    // mark's own bounds, as the iOS app's `reaches: false`, so it never takes a tap meant for its neighbour.
    reaches: Boolean = true,
    open: MutableState<Boolean> = remember { mutableStateOf(false) },
    mark: @Composable () -> Unit,
) {
    val p = LocalPalette.current
    var isOpen by open
    val coordinates = remember { arrayOfNulls<LayoutCoordinates>(1) }
    // The target over the mark presses; the mark dims, as a control's words do ([Dim]).
    val press = remember { MutableInteractionSource() }
    Box(
        modifier
            .onGloballyPositioned { coordinates[0] = it }
            .indication(press, Dim)
            .then(
                if (!underline) Modifier else Modifier.drawBehind {
                    val line = p.muted.copy(alpha = if (isOpen) 1f else 0.4f)
                    val w = 1.dp.toPx()
                    drawLine(line, Offset(0f, size.height - w / 2f), Offset(size.width, size.height - w / 2f), strokeWidth = w)
                },
            ),
    ) {
        // The target speaks for the mark.
        Box(Modifier.clearAndSetSemantics {}) { mark() }
        Box(
            Modifier
                .matchParentSize()
                .then(if (reaches) Modifier.reach() else Modifier)
                .tap(label = label, action = "explain", source = press) { isOpen = !isOpen }
                .semantics {
                    stateDescription = if (isOpen) "Expanded" else "Collapsed"
                    if (isHeading) heading()
                },
        )
    }
    Note(
        if (isOpen) NoteWords(gloss.title, gloss.note, gloss.acrostic) else null,
        rects = { coordinates[0]?.takeIf { it.isAttached }?.let { listOf(it.boundsInWindow()) } ?: emptyList() },
        onDismiss = { isOpen = false },
    )
}

/** The platform's minimum touch target (48dp), as Material's controls keep. */
private val Reach = 48.dp

/**
 * A touch target at least [Reach] each way, centred on a small mark, that leaves the mark's place
 * in the layout as it was: the target stands out over the room about it, as the iOS app's
 * `contentShape` does.
 */
private fun Modifier.reach(): Modifier = this.layout { measurable, constraints ->
    val w = max(constraints.maxWidth, Reach.roundToPx())
    val h = max(constraints.maxHeight, Reach.roundToPx())
    val target = measurable.measure(Constraints.fixed(w, h))
    layout(constraints.maxWidth, constraints.maxHeight) {
        target.place((constraints.maxWidth - w) / 2, (constraints.maxHeight - h) / 2)
    }
}

/**
 * Inline prose containing tappable gloss terms ([GLOSS] annotations keyed into `glossMap`) and
 * optional inline links ([LINK] annotations passed to `onLink`). Used in Ordo office details so
 * abbreviations ("Ben.", "Mag.", "Com.", "Preces", "Suffrage") open notes without breaking flow.
 */
@Composable
fun AnnotatedGlossText(
    text: AnnotatedString,
    glossMap: Map<String, GlossView>,
    style: TextStyle,
    modifier: Modifier = Modifier,
    onLink: ((String) -> Unit)? = null,
) {
    val density = LocalDensity.current
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    var openKey by remember { mutableStateOf<String?>(null) }
    val coordinates = remember { arrayOfNulls<LayoutCoordinates>(1) }
    val terms = text.getStringAnnotations(GLOSS, 0, text.length)
    val links = text.getStringAnnotations(LINK, 0, text.length)
    val currentOpen by rememberUpdatedState(openKey)
    val rise = with(density) { style.fontSize.toPx() * 0.24f }
    val a11yActions = buildList {
        terms.forEach { t ->
            val g = glossMap[t.item] ?: return@forEach
            add(CustomAccessibilityAction(explain(g)) { openKey = t.item; true })
        }
        if (onLink != null) {
            links.forEach { l ->
                val name = text.substring(l.start, l.end)
                add(CustomAccessibilityAction("Open $name") { onLink(l.item); true })
            }
        }
    }
    // Each term's hairline in its own ink at 40%, solid while open (the web's `.gloss-term`):
    // the line's muted for "Ben.", the rubric's red for "Preces".
    fun inkAt(i: Int): Color =
        text.spanStyles.lastOrNull { it.start <= i && i < it.end && it.item.color.isSpecified }?.item?.color ?: style.color
    // One stop for TalkBack, the line read whole: its notes and its feast are its actions, and a
    // line's one feast opens on a double tap, as a tap on its name does.
    val link = links.singleOrNull()?.takeIf { onLink != null }
    Box(
        modifier.semantics(mergeDescendants = true) {
            if (a11yActions.isNotEmpty()) customActions = a11yActions
            if (link != null && onLink != null) onClick(label = "open the feast's page") { onLink(link.item); true }
        },
    ) {
        Text(
            text,
            Modifier
                .onGloballyPositioned { coordinates[0] = it }
                .drawBehind {
                    val l = layout ?: return@drawBehind
                    for (term in terms) {
                        val ink = inkAt(term.start).copy(alpha = if (term.item == openKey) 1f else 0.4f)
                        for (r in termRects(l, term.start, term.end)) {
                            val y = l.getLineBaseline(l.getLineForVerticalPosition(r.center.y)) + rise
                            drawLine(ink, Offset(r.left, y), Offset(r.right, y), strokeWidth = 1.dp.toPx())
                        }
                    }
                }
                .pointerInput(text, onLink) {
                    val slop = 8.dp.toPx()
                    detectTapGestures { at ->
                        val l = layout ?: return@detectTapGestures
                        val hitTerm = nearestTerm(terms, l, at, slop)
                        if (hitTerm != null) {
                            openKey = hitTerm.item.takeIf { it != currentOpen }
                            return@detectTapGestures
                        }
                        if (onLink != null) {
                            val hitLink = links.firstOrNull { t -> termRects(l, t.start, t.end).any { it.inflate(slop).contains(at) } }
                            if (hitLink != null) onLink(hitLink.item)
                        }
                    }
                },
            style = style,
            onTextLayout = { layout = it },
        )
        val gloss = openKey?.let { glossMap[it] }
        val term = openKey?.let { k -> terms.firstOrNull { it.item == k } }
        val words = if (gloss != null && term != null) NoteWords(gloss.title, gloss.note, gloss.acrostic) else null
        val rects = term?.let {
            {
                val l = layout
                val at = coordinates[0]
                if (l == null || at == null || !at.isAttached) {
                    emptyList()
                } else {
                    termRects(l, it.start, it.end).map { r -> Rect(at.localToWindow(r.topLeft), at.localToWindow(r.bottomRight)) }
                }
            }
        }
        Note(words, rects ?: { emptyList() }, onDismiss = { openKey = null })
    }
}

/**
 * A mark whose meaning is not on its face (the ordo's rank letters, its § and fish), as the web's
 * `.month-table abbr`: a tap on it opens its `name` in the note a glossed word opens, above the
 * mark, so the note never covers it. A second tap, a tap elsewhere or Back closes it. Compose
 * answers a touch over the platform's whole minimum target round so small a mark. `label` is what
 * a screen reader calls the mark; the note's words are read as they appear.
 */
@Composable
fun NoteMark(name: String, label: String, modifier: Modifier = Modifier, mark: @Composable () -> Unit) {
    var open by remember { mutableStateOf(false) }
    val coordinates = remember { arrayOfNulls<LayoutCoordinates>(1) }
    Box(
        modifier
            .onGloballyPositioned { coordinates[0] = it }
            .tap(label = label) { open = !open }
            .semantics { stateDescription = if (open) "Expanded" else "Collapsed" },
    ) {
        // The label speaks for the mark: a § or a fish read aloud says nothing.
        Box(Modifier.clearAndSetSemantics {}) { mark() }
    }
    Note(
        if (open) NoteWords("", name) else null,
        rects = { coordinates[0]?.takeIf { it.isAttached }?.let { listOf(it.boundsInWindow()) } ?: emptyList() },
        onDismiss = { open = false },
    )
}

/** Squared distance from `point` to the nearest edge of `rect` (0 when `point` lies inside). */
private fun distanceSquared(rect: Rect, point: Offset): Float {
    val dx = when {
        point.x < rect.left -> rect.left - point.x
        point.x > rect.right -> point.x - rect.right
        else -> 0f
    }
    val dy = when {
        point.y < rect.top -> rect.top - point.y
        point.y > rect.bottom -> point.y - rect.bottom
        else -> 0f
    }
    return dx * dx + dy * dy
}

/** The gloss term within `slop` whose uninflated box is nearest `at`. */
internal fun nearestTerm(
    terms: List<AnnotatedString.Range<String>>,
    l: TextLayoutResult,
    at: Offset,
    slop: Float,
): AnnotatedString.Range<String>? = terms
    .mapNotNull { t ->
        val dist = termRects(l, t.start, t.end)
            .filter { it.inflate(slop).contains(at) }
            .minOfOrNull { distanceSquared(it, at) }
        dist?.let { t to it }
    }
    .minByOrNull { it.second }
    ?.first

/** A term's box on each line it runs over, in the text's coordinates. */
private fun termRects(l: TextLayoutResult, start: Int, end: Int): List<Rect> {
    val out = mutableListOf<Rect>()
    var i = start
    while (i < end) {
        val line = l.getLineForOffset(i)
        val stop = min(end, l.getLineEnd(line, visibleEnd = true))
        if (stop > i) {
            val left = l.getBoundingBox(i).left
            val right = l.getBoundingBox(stop - 1).right
            out += Rect(min(left, right), l.getLineTop(line), max(left, right), l.getLineBottom(line))
        }
        val next = l.getLineEnd(line)
        if (next <= i) break
        i = next
    }
    return out
}

/**
 * Places the note above its term's first line, or below its last where the window's top (below
 * the status bar, `top`) is too near; when neither side fits the full card (e.g. O Emmanuel at
 * 2× font scale), chooses the side with more room and clamps inside the safe window bounds.
 */
private class NotePosition(
    val rects: () -> List<Rect>,
    val room: Int,
    val top: Int,
    val bottom: Int,
    val margin: Int,
    val gap: Int,
    val arrowInset: Float,
) : PopupPositionProvider {
    var arrow by mutableFloatStateOf(0f)
    var below by mutableStateOf(false)

    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val rs = rects()
        if (rs.isEmpty()) return IntOffset(anchorBounds.left, anchorBounds.top)
        val w = popupContentSize.width - 2 * room
        val h = popupContentSize.height - 2 * room
        val minTop = (top + margin).toFloat()
        val maxBottom = (windowSize.height - bottom - margin).toFloat()
        val roomAbove = rs.first().top - gap - minTop
        val roomBelow = maxBottom - (rs.last().bottom + gap)
        val isBelow = when {
            h <= roomAbove -> false
            h <= roomBelow -> true
            else -> roomBelow > roomAbove
        }
        val r = if (isBelow) rs.last() else rs.first()
        val mid = r.center.x
        val left = (mid - w / 2f).coerceIn(margin.toFloat(), max(margin, windowSize.width - margin - w).toFloat())
        val rawTop = if (isBelow) r.bottom + gap else r.top - h - gap
        val cardTop = rawTop.coerceIn(minTop, max(minTop, maxBottom - h))
        below = isBelow
        arrow = (mid - left).coerceIn(arrowInset, w - arrowInset)
        return IntOffset((left - room).roundToInt(), (cardTop - room).roundToInt())
    }
}

/** What a note says: a glossed term's heading and note, optional acrostic, or a mark's name alone (no heading). */
data class NoteWords(val title: String, val note: String, val acrostic: AcrosticView? = null)

/**
 * The app's one answer to "what does this mean?" (the web's `.gloss-note`), for a rubric's term
 * and an ordo's mark alike: a card of the surface ruled in gold, pointing at what it explains from
 * above (`rects`, in the window). Open while `words` is given; it fades in and out on Tempo's
 * settle, by its ink alone (words are faded, never slid), and holds its last words and place
 * while it goes. With the system's animations off, it comes and goes at once.
 */
@Composable
fun Note(words: NoteWords?, rects: () -> List<Rect>, onDismiss: () -> Unit) {
    val shown = remember { MutableTransitionState(false) }
    shown.targetState = words != null
    // Kept while the card fades out, so it does not empty or lose its place as it goes.
    val kept = remember { arrayOfNulls<Pair<NoteWords, () -> List<Rect>>>(1) }
    if (words != null) kept[0] = words to rects
    val (said, at) = kept[0] ?: return
    if (!shown.currentState && !shown.targetState) return
    val p = LocalPalette.current
    val density = LocalDensity.current
    val current by rememberUpdatedState(at)
    // The page runs under the status and navigation bars; the note stays clear of them.
    val topInset = WindowInsets.safeDrawing.getTop(density)
    val bottomInset = WindowInsets.safeDrawing.getBottom(density)
    val screenHeight = LocalConfiguration.current.screenHeightDp.dp
    val maxCardHeight = with(density) {
        (screenHeight - topInset.toDp() - bottomInset.toDp() - NoteMargin * 2).coerceAtLeast(160.dp)
    }
    val position = with(density) {
        remember(said, topInset, bottomInset) {
            NotePosition({ current() }, ShadowRoom.roundToPx(), topInset, bottomInset, NoteMargin.roundToPx(), NoteGap.roundToPx(), 14.dp.toPx())
        }
    }
    // The web's shadows: plaster `0 .4rem 1.1rem` at 16%; on the night sky a deeper black.
    val shadow = if (p.dark) {
        Shadow(radius = 22.4.dp, color = Color.Black.copy(alpha = 0.45f), offset = DpOffset(0.dp, 8.dp))
    } else {
        Shadow(radius = 17.6.dp, color = Color(36, 28, 23).copy(alpha = 0.16f), offset = DpOffset(0.dp, 6.4.dp))
    }
    val shape = RoundedCornerShape(3.dp)
    // Going, it no longer holds the window's touches or Back.
    Popup(popupPositionProvider = position, onDismissRequest = onDismiss, properties = PopupProperties(focusable = words != null)) {
        AnimatedVisibility(shown, enter = fadeIn(Tempo.settleIn.spec()), exit = fadeOut(Tempo.settleOut.spec())) {
            Box(
                Modifier
                    .padding(ShadowRoom)
                    // A mark's name is a word or two: the card is as wide as its words.
                    .then(if (said.title.isEmpty()) Modifier.widthIn(max = NoteWidth).width(IntrinsicSize.Max) else Modifier.width(NoteWidth))
                    .drawWithContent {
                        drawContent()
                        pointer(position.arrow, position.below, p.surface, p.goldLine)
                    },
            ) {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .heightIn(max = maxCardHeight)
                        .dropShadow(shape, shadow)
                        .background(p.surface, shape)
                        .border(1.dp, p.goldLine, shape)
                        // The surface's edge catching the light just inside the top (`inset 0 1px 0`).
                        .drawBehind { drawRect(p.surfaceEdge, Offset(1.dp.toPx(), 1.dp.toPx()), size.copy(width = size.width - 2.dp.toPx(), height = 1.dp.toPx())) }
                        .then(
                            if (said.acrostic == null) {
                                Modifier
                                    .padding(start = 14.4.dp, end = 14.4.dp, top = 11.2.dp, bottom = 12.8.dp)
                                    .semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }
                            } else {
                                // A merged content description can suppress the heading and body.
                                Modifier
                                    .verticalScroll(rememberScrollState())
                                    .padding(start = 14.4.dp, end = 14.4.dp, top = 11.2.dp, bottom = 12.8.dp)
                                    .clearAndSetSemantics {
                                        liveRegion = LiveRegionMode.Polite
                                        contentDescription = "${said.title}. ${said.note} ${said.acrostic.spoken}"
                                    }
                            },
                        ),
                ) {
                    if (said.title.isNotEmpty()) Text(said.title, style = NoteTitle.copy(color = p.rubric), modifier = Modifier.padding(bottom = 3.2.dp))
                    Text(said.note, style = NoteText.copy(color = p.text))
                    said.acrostic?.let { acrostic ->
                        Column(Modifier.padding(top = 9.6.dp)) {
                            Text(
                                buildAnnotatedString {
                                    acrostic.titles.forEachIndexed { idx, title ->
                                        if (idx == 3 || idx == 5) append("\n")
                                        else if (idx > 0) withStyle(SpanStyle(color = p.muted)) { append("\u00A0· ") }
                                        if (title.isNotEmpty()) {
                                            withStyle(SpanStyle(color = if (p.dark) p.gold else Color(0xFF76561A), fontSize = 1.15.em)) { append(title.substring(0, 1)) }
                                            append(title.substring(1).replace(' ', '\u00a0'))
                                        }
                                    }
                                },
                                style = NoteText.copy(color = p.text, lineHeight = 23.56.sp, textAlign = TextAlign.Center),
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Text(
                                buildAnnotatedString {
                                    withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { append(acrostic.phrase) }
                                    append(" — ")
                                    append(acrostic.translation)
                                },
                                style = NoteText.copy(color = p.text, textAlign = TextAlign.Center),
                                modifier = Modifier.fillMaxWidth().padding(top = 9.6.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

/** The note's pointer at `x` along its card: a corner of the card's gold rule, toward the term. */
private fun DrawScope.pointer(x: Float, below: Boolean, fill: Color, rule: Color) {
    val a = Arrow.toPx()
    val edge = if (below) 0f else size.height
    val tip = if (below) -a else a
    val line = 1.dp.toPx()
    val inside = if (below) line else -line
    val wedge = Path().apply {
        moveTo(x - a, edge + inside)
        lineTo(x, edge + tip)
        lineTo(x + a, edge + inside)
        close()
    }
    drawPath(wedge, fill)
    drawLine(rule, Offset(x - a, edge), Offset(x, edge + tip), line)
    drawLine(rule, Offset(x, edge + tip), Offset(x + a, edge), line)
}
