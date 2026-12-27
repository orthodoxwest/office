package org.orthodoxwest.office

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.CacheDrawScope
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.withSaveLayer
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.imageResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import org.orthodoxwest.office.core.HomeView
import org.orthodoxwest.office.core.LightFrame
import org.orthodoxwest.office.core.dayNameGloss
import org.orthodoxwest.office.core.epiphanyStar
import org.orthodoxwest.office.core.homeGlosses
import org.orthodoxwest.office.core.homeNight
import org.orthodoxwest.office.core.hourLightAt
import org.orthodoxwest.office.core.hourLightTotalMs
import org.orthodoxwest.office.core.hourNote
import org.orthodoxwest.office.core.penitentialGloss
import org.orthodoxwest.office.core.seasonGloss

private val HOME_GLOSSES by lazy { homeGlosses() }

/** The Night's one office, set after the day's three periods: Matins, coming soon (`home_night`). */
private val HOME_NIGHT by lazy { homeNight() }

private val PERIODS = listOf(
    Triple(Period.MORNING, "Morning", listOf("lauds", "prime")),
    Triple(Period.DAY, "Day", listOf("terce", "sext", "none")),
    Triple(Period.EVENING, "Evening", listOf("vespers", "compline")),
)

/**
 * Home: the day's frontispiece, the invitation to pray, and the hours of the day. In a reader's
 * first week `introduction` names the link to About beside Change date.
 */
@Composable
fun HomeScreen(
    view: HomeView,
    /** Composed for a turn of the hour seen while home was in front: the light moves with it. */
    lightMoves: Boolean = false,
    date: LocalDate,
    today: LocalDate,
    chrome: @Composable () -> Unit,
    insets: PaddingValues,
    onDate: (LocalDate) -> Unit,
    onHour: (LocalDate, String) -> Unit,
    onOrdoDay: () -> Unit,
    onFeast: (String) -> Unit = {},
    introduction: String? = null,
    onIntroduction: () -> Unit = {},
) {
    // Where the niche stands in the room, which the chapel light follows.
    var room by remember { mutableStateOf<LayoutCoordinates?>(null) }
    var nicheBounds by remember { mutableStateOf<Rect?>(null) }
    val base = LocalPalette.current
    val night = base.dark
    val rose = view.color == "rose"
    val context = LocalContext.current
    val crown = LocalCrown.current
    val play = crown?.play
    val settled = remember(view.complineNightDate, Prayed.version) {
        view.complineNightDate?.let {
            "compline" in Prayed.hours(context, LocalDate.of(it.year, it.month, it.day))
        } == true
    }
    val palette = if (night && settled) base.copy(bg = SettledApseBg) else base
    BoxWithConstraints(Modifier.fillMaxSize().onGloballyPositioned { room = it }) {
        val top = insets.calculateTopPadding()
        val bottom = insets.calculateBottomPadding()
        // The wall's one field, fixed to the screen and phased from its top: by night the vault,
        // clearing the header and thinning toward the foot; by day the powdering, cut square under
        // the beam.
        // By night the stars are the apse's own, inside the arch (`sky`), on a phone and in the
        // wide niche alike: the wall outside it is plain dark plaster.
        if (!night || play != null) CompositionLocalProvider(LocalPalette provides Nave) {
            val field = if (play == null) Modifier else Modifier.graphicsLayer { alpha = play.frame.daylight }
            WallField(field.fillMaxSize(), seam = top) {
                val seam = (top + 64.dp).toPx() / size.height
                listOf(0f to 0f, seam to 0f, seam to 1f, 1f to 1f)
            }
        }
        // A wide screen sets the frontispiece in a niche, and lights the room toward it.
        val screen = maxWidth
        val textScale = LocalPrefs.current?.textSize?.scale ?: 1f
        // The height home has under the bars, which sets a phone's tier as the web's viewport does.
        val tall = maxHeight - top - bottom
        val niche = if (LocalWide.current) nicheTokens(palette, rose = rose, settled = settled) else null
        if (niche != null) {
            if (play == null) ChapelLight(niche) { nicheBounds }
            else {
                val dark = if (settled) Apse.copy(bg = SettledApseBg) else Apse
                Box(Modifier.fillMaxSize().graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }) {
                    ChapelLight(nicheTokens(Nave, rose), Modifier.graphicsLayer { alpha = play.frame.daylight }) { nicheBounds }
                    ChapelLight(nicheTokens(dark, rose, settled), Modifier.graphicsLayer {
                        alpha = 1f - play.frame.daylight
                        blendMode = BlendMode.Plus
                    }) { nicheBounds }
                }
            }
        }
        // "Change date"'s picker unfolds at the card's foot, under the screen's on a phone: the
        // page rises as it opens (`Unfold`), to show the card's foot and the gutter under it
        // clear of the navigation bar.
        val scroll = rememberScrollState()
        FirstLightOnOpening { scroll.value == 0 && view.color != "black" }
        val density = LocalDensity.current
        val foot = if (niche == null) 20.dp else Gutter
        val follow = remember(scroll, density, top, bottom, foot) {
            with(density) { Follow(scroll, { room }, top.toPx(), bottom.toPx(), foot.toPx()) }
        }
        // Scrolling leaves the page immediately in the chosen theme.
        if (crown != null) LaunchedEffect(scroll, crown) { snapshotFlow { scroll.value }.drop(1).collect { crown.cut() } }
        CompositionLocalProvider(LocalPalette provides palette, LocalFollow provides follow, LocalCrownStage provides crown) {
            Column(
                Modifier.fillMaxSize().verticalScroll(scroll).padding(top = top, bottom = bottom),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                if (niche != null) {
                    // Home is at least a screen tall, its colophon at the foot, and the niche centred
                    // between the header and the foot, as the web's wide home: a lancet for the
                    // screen's orientation at one scale, which the niche's density carries, so every
                    // measure inside it, its type included, is zoomed as the web's `zoom` does.
                    val layout = NicheLayout(screen, tall)
                    val outer = LocalDensity.current
                    val heavy = (view.penitential.isNotEmpty() && view.commemorations.isNotEmpty()) ||
                        (!view.isToday && (view.commemorations.isNotEmpty() || view.octaveNote.isNotEmpty() || view.penitential.isNotEmpty()))
                    // Where the heaviest day does not fit with the colophon (`--niche-fits`), the header
                    // and niche take the screen and the colophon waits under the fold, rather than
                    // being cut through by it.
                    Column(
                        Modifier.fillMaxWidth().heightIn(min = tall),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(
                            Modifier.fillMaxWidth().then(if (layout.fits) Modifier else Modifier.heightIn(min = tall)),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.SpaceBetween,
                        ) {
                            chrome()
                            CompositionLocalProvider(LocalDensity provides Density(outer.density * layout.zoom, outer.fontScale)) {
                                Frontispiece(
                                    view, date, today, onDate, onHour, onOrdoDay, introduction, onIntroduction,
                                    // The header's own 20dp margin stays unzoomed, clear of the moulding.
                                    Modifier.padding(horizontal = 24.dp).padding(top = layout.air + 20.dp / layout.zoom).widthIn(max = layout.card).fillMaxWidth()
                                        .onGloballyPositioned { card -> nicheBounds = room?.takeIf { it.isAttached }?.localBoundingBoxOf(card) },
                                    HomeTier(screen = screen, tall = tall, card = layout.card, dyn = outer.fontScale, textScale = textScale, wide = layout, heavy = heavy),
                                    niche = niche,
                                    onFeast = onFeast,
                                    lightMoves = lightMoves,
                                    rose = rose,
                                    settled = settled,
                                )
                            }
                            // Centred under the header: the niche's own room is the space below it.
                            if (!layout.fits) Spacer(Modifier.height(0.dp))
                        }
                        Footer(reserve = true)
                    }
                } else {
                    // A phone's card stands from the header to the screen's foot, short of it by the
                    // gutter: whatever height home has beyond its own goes to the panel, above the
                    // band. The phone's home has no colophon; the wide home keeps it.
                    // The two stone surrounds keep the same room. On a phone turned sideways
                    // cap the width again to keep the invitation under the arch in view.
                    val panel = minOf(576.dp, screen - 23.dp * 2, maxOf(344.dp, tall * 1.02f)).coerceAtLeast(0.dp)
                    // A day with no height to give (the web's heavy phone days): two
                    // commemorations, a fast with a commemoration, or a day opened from another (its
                    // "Go to today") with a commemoration or a fast.
                    val crowded = view.commemorations.size > 1 ||
                        (view.penitential.isNotEmpty() && view.commemorations.isNotEmpty()) ||
                        (!view.isToday && (view.commemorations.isNotEmpty() || view.penitential.isNotEmpty()))
                    PhoneHome(
                        tall,
                        header = chrome,
                        card = {
                            Frontispiece(
                                view, date, today, onDate, onHour, onOrdoDay, introduction, onIntroduction,
                                Modifier.width(panel).padding(top = 22.dp),
                                HomeTier(screen = screen, tall = tall, card = panel, dyn = LocalDensity.current.fontScale, textScale = textScale, crowded = crowded),
                                onFeast = onFeast,
                                lightMoves = lightMoves,
                                rose = rose,
                                settled = settled,
                            )
                        },
                        foot = foot,
                    )
                }
            }
        }
        if (play != null) Spacer(Modifier.fillMaxSize().drawBehind { crownReflection(play) })
    }
}

/**
 * A phone's home: the header and the card, at least `height` tall, the card given the height left
 * over above `foot` as its least, so it stands from the header to `foot` above the screen's foot.
 */
@Composable
private fun PhoneHome(height: Dp, header: @Composable () -> Unit, card: @Composable () -> Unit, foot: Dp) {
    Layout(contents = listOf(header, card), modifier = Modifier.fillMaxWidth()) { (headers, cards), constraints ->
        val width = constraints.maxWidth
        val loose = Constraints(maxWidth = width)
        val top = headers.map { it.measure(loose) }
        val below = foot.roundToPx()
        val spare = (height.roundToPx() - top.sumOf { it.height } - below).coerceAtLeast(0)
        val middle = cards.map { it.measure(Constraints(maxWidth = width, minHeight = spare)) }
        val total = maxOf(top.sumOf { it.height } + middle.sumOf { it.height } + below, height.roundToPx())
        layout(width, total) {
            var y = 0
            (top + middle).forEach { it.place((width - it.width) / 2, y); y += it.height }
        }
    }
}

/**
 * Home's measures at a size of screen, as style.css's home tiers set them. A phone's head, its
 * cross and the room above the date go by the height home has (`tall`): from 800 high the card
 * has height to spare, so the head rises further to a sharper point, the cross and the date stand
 * lower in it, and the spare height is parted two to three above and below the day rather than
 * centred about it; from 880 more so. The rows and invitation grow continuously from 760 to
 * 880 high, leaving room on narrower phones for wrapped titles. A wide screen's niche
 * (`wide`) has its own, before its zoom, which the niche's density
 * carries ([NicheLayout]); a heavy day there (`heavy`: a fast with a commemoration, or a day opened
 * from another with a fast, a commemoration or an octave) closes up its title so the niche keeps
 * its height. `card` is the card's width; `dyn` the system's font scale, which sp carries.
 */
private class HomeTier(
    screen: Dp,
    tall: Dp,
    private val card: Dp,
    private val dyn: Float,
    textScale: Float,
    val wide: NicheLayout? = null,
    val heavy: Boolean = false,
    val crowded: Boolean = false,
) {
    val desk = wide != null
    /**
     * A phone up to 760 high has no height for a fourth band of a thumb's height, and Matins is no
     * target: its mark follows its name on one line there (the web's max-width 700, max-height 760).
     * A taller phone does the same on a day with no height to give (`crowded`: two commemorations,
     * a fast with a commemoration, or a day opened from another with a commemoration or a fast), so
     * the heaviest days still fit.
     */
    val nightInline = !desk && (tall <= 760.dp || crowded)
    /** The wide niche's hours one to a line (from 1000 high), else its glossed table. */
    val list = wide?.list == true
    private val upright = wide?.upright == true
    private val zoom = wide?.zoom ?: 1f
    val controlScale = minOf(1f, zoom * textScale)
    /**
     * A niche's small words never fall under 12 on the glass, however small the niche (a short
     * screen): each stands back from the zoom just enough, as the web's.
     */
    private fun legible(size: Float) = maxOf(size, 12f / zoom)
    /** The list of seven's middle column. */
    val listMiddle = wide?.listMiddle ?: 0.dp
    /** Allow for the enlarged Compline and its prayed mark before the gloss's lozenge. */
    val listNameWidth = maxOf(113.6f, 106f * dyn).dp
    /** A short screen's niche (a phone on its side), fitted down to the invitation. */
    val shortScreen = wide?.short == true
    /**
     * The taller designs are for a slender phone (the web's `max-aspect-ratio: 4/7`): a squatter
     * window (a foldable's inner screen, a tablet in split view) keeps the standard head, which fits it.
     */
    private val slender = screen.value <= tall.value * 4f / 7f
    private val step = if (desk || !slender) 0 else if (tall >= 880.dp) 2 else if (tall >= 800.dp) 1 else 0
    private val narrow = screen < 375.dp
    private val toTall = if (slender) ((tall.value - 760f) / 70f).coerceIn(0f, 1f) else 0f
    private val toTaller = if (slender) ((tall.value - 830f) / 50f).coerceIn(0f, 1f) else 0f
    private fun fit(short: Float, tall: Float, taller: Float, narrowPhone: Float): Float =
        if (narrow) short + (narrowPhone - short) * toTall
        else short + (tall - short) * toTall + (taller - tall) * toTaller
    private fun <T> rise(niche: T, vararg phone: T): T = if (desk) niche else phone[step]

    val arch = wide?.arch ?: rise(NicheArch, PhoneArch, TallArch, TallerArch)
    /**
     * The head's type is fitted to the panel, not to the system's font scale (the web's
     * `--date-size`). The head is as tall as the arch's rise, a share of the card's width, plus
     * whatever height home has to spare, so type set by the font scale floats in it on a phone
     * whose text is set small and crowds it set large. The date is 7% of the card's inline size
     * (its width inside 12dp of padding) or 2.92% of home's height, whichever is more, within
     * bounds that keep the font scale; the feast and the commemorations follow in proportion.
     * The fitted size is in dp, so the font scale sp carries is divided out of it. The usual
     * scale at 375×667 gives the sizes the head had (22, 17 and 14sp), a tall phone the sizes its
     * tier had (25 and 27sp for the date). A niche keeps its own sizes: the date 2.1rem, 2.3rem
     * over the list of seven (2.2rem upright).
     */
    private fun fitted(inline: Float, height: Float, lo: Float, hi: Float) = (maxOf(inline, height) / dyn).coerceIn(lo, hi)
    val side = if (desk) 36.dp else 12.dp
    private val inline = (card - side * 2).value
    val date = if (desk) (if (list) (if (upright) 35.2f else 36.8f) else 33.6f) else fitted(0.07f * inline, 0.0292f * tall.value, 19.2f, 32f)
    /** The date's line, its size and a fifth, in dp. */
    private val dateLine = (date * dyn * 1.2f).dp
    /**
     * The room under the point for the cross and air, before the date. On a phone the date's tap
     * box is a thumb's height with its line at the foot, so the room gives back the box's slack
     * above the line: the date stands where it stood centred in the box, the feast closer under it.
     * An upright niche sets its title lower in its taller head; a heavy day closes it up.
     */
    val headPad = if (desk) {
        // Let enlarged titles down into the wider part of the arch.
        val base = if (upright) (if (heavy) 118.4.dp else 144.dp) else if (heavy) 92.8.dp else 118.4.dp
        base + ((dyn - 1f).coerceAtLeast(0f) * date).dp
    } else {
        rise(0.dp, 86.4.dp, 105.6.dp, 118.4.dp) - (44.dp - dateLine) / 2
    }
    val crownTop = if (desk) (if (upright) (if (heavy) 62.4.dp else 73.6.dp) else if (heavy) 49.6.dp else 57.6.dp) else rise(0.dp, 33.6.dp, 49.6.dp, 54.4.dp)
    val crownSize = if (desk) (if (heavy) 32.dp else if (list) 40.dp else 36.8.dp) else rise(0.dp, 30.4.dp, 35.2.dp, 40.dp)
    /**
     * The crown's tap box: at least 44 by 44 on the glass, sized against the niche's zoom, standing
     * on the roundel's foot and growing up into the point, clear of the date's own (the web's
     * `.home-crown-tap`).
     */
    val crownTap = (46f / controlScale).dp
    /** Spare height under the head is parted 2:3 above and below the day, else the day is centred in it. */
    val split = !desk && step > 0
    /** The lining stands this far inside the card's edge: 20dp in the niche (`--lining-inset`). */
    val lining = if (desk) 20.dp else PanelInset
    /**
     * How far in from the card's edge the day's words stand: inside the lining's hairline (its
     * inset, then 9dp) with clear air (12dp, a rem in the niche), so a long feast name breaks
     * rather than running over the lining.
     */
    val dayClear = lining + 9.dp + if (desk) 16.dp else 12.dp
    val bottom = if (desk) 17.6.dp else 12.dp
    val dateTracking = date * (if (desk) 0.005f else 0.01f)
    /**
     * The head's width `y` below the card's top inside the lining's hairline, less the day's 12dp
     * of air each side: a line of the day set there clears the lining.
     */
    private fun clear(y: Dp): Dp = (archChord(arch, card.value, -(lining + 9.dp).value, y.value) - 24f).coerceAtLeast(0f).dp
    val weekdayMeasure = clear(headPad)
    fun dateMeasure(heavy: Boolean) = clear(headPad + ((weekday() + 0.15f * rest(heavy)) * dyn).dp)
    /**
     * The weekday is a titulus in spaced small caps over the rest of the date set 10% larger (6%
     * on a short phone), as the web's `.home-date-weekday` and `.home-date-rest`: the weekday's
     * size, tracking and line, the rest's size and line. A day with no room to give (two
     * commemorations, or one opened from another day) closes the title up on a taller phone. In
     * the niche the weekday is half the date, tracked wider, over the date at its own size.
     */
    private val short = !desk && tall <= 700.dp
    fun weekday(): Float = if (desk) legible(0.5f * date) else maxOf(0.66f * date, 15.2f / dyn)
    val weekdayTracking = if (desk) 0.2f else 0.15f
    fun weekdayLine(heavy: Boolean): Float = if (desk) (if (heavy) 1.4f else 1.7f) else if (short) 1.18f else if (heavy) 1.06f else 1.5f
    fun rest(heavy: Boolean): Float = if (desk) date else date * if (short) 1.06f else if (heavy) 1.02f else 1.1f
    fun restLine(heavy: Boolean): Float = if (desk) 1.1f else if (short) 1.08f else if (heavy) 1f else 1.12f
    val feast = if (desk) legible(if (list) 22.72f else 21.12f) else fitted(0.055f * inline, 0.0215f * tall.value, 15.2f, 24f)
    /**
     * The feast's measure, the head's width at its first line, when the day stands at the head's
     * room: a long name breaks there rather than running over the lining further up the arch. The
     * niche's is 25rem.
     */
    fun feastMeasure(heavy: Boolean) = minOf(if (desk) 400.dp else card, clear(headPad + maxOf(tap, ((weekday() + rest(heavy)) * dyn).dp) + 2.dp))
    /** A short phone's commemorations give way, so a past date with them still fits. */
    val commemoration = if (!desk && tall <= 700.dp) 13.6f else if (desk) legible(if (list) 16.64f else 16f) else fitted(0.046f * inline, 0.0175f * tall.value, 12.8f, 17.6f)
    val commemorationLine = if (!desk && tall <= 700.dp) 1.3f else 1.4f
    /**
     * Three commemorations are the year's longest heads: on a phone their lines are set closer,
     * and up to 760 high their type gives way a little more, so each name keeps to a line and
     * the card still ends above the screen's foot (the web's `li + li + li` rules).
     */
    private val shortOrMid = !desk && tall <= 760.dp
    fun commemorationSize(count: Int) = if (count > 2 && shortOrMid) 12.8f else commemoration
    fun commemorationLeading(count: Int) = if (count > 2 && !desk) 1.18f else commemorationLine
    val fast = legible(if (desk) 14.4f else 14f)
    val octave = legible(12.48f)
    val soon = legible(12.8f)
    /**
     * The day's versicle's size, set only where a phone is over 700 high, and its measure, at most
     * 19rem wide and inside the day's clearance of the lining.
     */
    val versicle: Float? = if (!desk && tall <= 700.dp) null else legible(15.36f)
    val versicleMeasure = minOf(304.dp, card - dayClear * 2)
    /** Below the day, to the band. */
    val dayGap = if (desk) 17.6.dp else fit(5.6f, 12f, 12f, 5.6f).dp
    val band = legible(if (desk) 16f else 15.68f)
    val bandGap = if (desk) 17.6.dp else fit(8f, 16f, 20f, 12f).dp
    val pray = if (desk) maxOf(25.6f, 18f / zoom) else fit(21.12f, 24.8f, 24.8f, 21.12f)
    val prayGloss = legible(if (desk) 13.76f else 15.04f)
    val prayTop = if (shortScreen) 8.2.dp else if (desk) 14.6.dp else fit(8.2f, 13.5f, 15.9f, 11.9f).dp
    val prayBottom = if (shortScreen) 8.2.dp else if (desk) 15.4.dp else fit(9f, 13.5f, 15.9f, 11.9f).dp
    val prayGap = if (desk) 14.4.dp else fit(7.2f, 20f, 24f, 11.2f).dp
    /** The niche can shrink to half size on a phone turned sideways. Its targets must not. */
    val tap = (44f / controlScale).dp
    val pickerInset = if (shortScreen) 16.dp else side
    val row = maxOf(tap, if (desk) (if (list) 49.6.dp else 56.dp) else fit(44f, 54.4f, 62.4f, 44f).dp)
    val hour = if (desk) legible(if (list) 19.84f else 18.56f) else 16.96f
    val hourNow = if (desk) legible(if (list) 22.72f else 21.12f) else 18.56f
    /** Every hour's gloss in the niche; a phone's, the hour that is now's, under the invitation's words. */
    val gloss = if (desk) legible(if (list) 16f else 13.76f) else 13.76f
    /** The periods' labels: larger in the niche, where they stand beside the list. */
    val period = legible(if (desk) 14.4f else 13.2f)
    val periodWidth = if (desk) maxOf(80f, 62f / zoom).dp else 83.dp
    val periodTracking = if (desk) 0.1f else 0.08f
    val metaGap = if (desk) 8.8.dp else fit(8.8f, 16f, 19.2f, 8.8f).dp
    /** The season and "Change date" at the foot, in small caps. */
    val meta = legible(15.04f)

    /** Give each hour a line before the names or their glosses start clipping at large text. */
    fun stackHours(labelWidth: Dp): Boolean = when {
        list -> dyn >= 1.15f
        shortScreen -> dyn > 1f
        desk -> dyn >= 1.3f
        else -> {
            val available = if (labelAbove(labelWidth)) inline else roomForHours(labelWidth)
            inline <= 224f || (dyn > 1f && available < dyn * 2 * 4.2f * hourNow + 20f)
        }
    }
    /** Narrow phones give the hours the whole band before asking the names to shrink. */
    fun labelAbove(labelWidth: Dp) = (!desk && inline <= 296f) ||
        (dyn > 1f && roomForHours(labelWidth) < dyn * 4.2f * hourNow + 20f)
    private fun roomForHours(labelWidth: Dp) = (card - side * 2 - labelWidth - 1.dp).value
}

/** The date with its weekday and the rest each kept whole, so a break never parts a month from its day. */
internal fun unbroken(date: String): String {
    val at = date.indexOf(", ")
    if (at < 0) return date
    return date.substring(0, at + 1).replace(' ', '\u00A0') + " " + date.substring(at + 2).replace(' ', '\u00A0')
}

/**
 * The frontispiece's frame (`.home-hero`), the same at every width; the rules within are ruled by
 * hand in the lining (`HourDirectory`, `PrayNow`).
 */
private fun frontispieceFrame(p: Palette): Color = if (p.dark) Color(208, 176, 106).copy(alpha = 0.34f) else Color(87, 52, 33).copy(alpha = 0.3f)

/** The crown's tap box reaches this far below the roundel's foot (0.15rem). */
private val CrownFoot = 2.4.dp

/** The phone panel's lining stands this far inside its edge (`--panel-inset`); the niche's 26dp. */
private val PanelInset = 12.dp

@Composable
private fun Frontispiece(
    view: HomeView,
    date: LocalDate,
    today: LocalDate,
    onDate: (LocalDate) -> Unit,
    onHour: (LocalDate, String) -> Unit,
    onOrdoDay: () -> Unit,
    introduction: String?,
    onIntroduction: () -> Unit,
    modifier: Modifier,
    tier: HomeTier,
    niche: NicheTokens? = null,
    onFeast: (String) -> Unit = {},
    lightMoves: Boolean = false,
    rose: Boolean = false,
    settled: Boolean = false,
) {
    val p = LocalPalette.current
    val o = LocalOrnament.current
    val light = rememberHourLight(HourLit(view.currentHour, view.prayNowGloss, view.prayNowLabel, view.prayNowEve), lightMoves)
    // These are the same textures as the resting card. Keep both ready for either direction.
    val dayPlaster = ImageBitmap.imageResource(Nave.panel)
    val nightPlaster = ImageBitmap.imageResource(Apse.panel)
    var picking by remember { mutableStateOf(false) }
    val follow = LocalFollow.current
    // How far "Change date" has turned the stage from the hours to the calendar, 0 to 1, on the
    // disclosures' curves; while it opens, the page follows the card's foot where it lengthens.
    val turn = remember { Animatable(if (picking) 1f else 0f) }
    // Where the page stood before the open raised it, and where the open left it: folding lets
    // the page back down by the same distance, so long as the reader has not scrolled it since
    // (app.js's raisedFrom and raisedTo).
    val raised = remember { floatArrayOf(Float.NaN, Float.NaN) }
    BackHandler(enabled = LocalPageFront.current && picking) { picking = false }
    LaunchedEffect(picking) {
        val startTurn = turn.value
        coroutineScope {
            launch { turn.animateTo(if (picking) 1f else 0f, (if (picking) Tempo.unfoldIn else Tempo.unfoldOut).spec()) }
            if (picking && follow != null) launch {
                raised[0] = follow.scroll.value.toFloat()
                raised[1] = raised[0]
                // Follow the foot while the first controls are in view. At large type the hours
                // may already start above the screen, so ease back to their top with the turn.
                val initial = minOf(0f, follow.shift())
                try {
                    do {
                        val atRest = !turn.isRunning && turn.value >= 1f
                        withFrameNanos {}
                        val shift = follow.shift()
                        val by = if (shift < 0f) minOf(0f, shift - initial * (1f - turn.value)) else shift
                        if (abs(by) > 0.5f) follow.scroll.scrollBy(by)
                        raised[1] = follow.scroll.value.toFloat()
                    } while (!atRest)
                } finally {
                    raised[1] = follow.scroll.value.toFloat()
                }
            }
            val from = raised[0]
            val top = raised[1]
            if (!picking && follow != null && !top.isNaN() && top > from && abs(follow.scroll.value - top) <= 1f) launch {
                // Folding, the page comes down with the stage frame by frame, as it rose with
                // it, and rests where it stood before the open; never pushed up where it has
                // come down on its own.
                val span = startTurn.coerceAtLeast(0.001f)
                do {
                    val atRest = !turn.isRunning && turn.value <= 0f
                    withFrameNanos {}
                    val progress = (1f - turn.value / span).coerceIn(0f, 1f)
                    val by = top - (top - from) * progress - follow.scroll.value
                    if (by < -0.5f) follow.scroll.scrollBy(by)
                } while (!atRest)
            }
            if (!picking) {
                raised[0] = Float.NaN
                raised[1] = Float.NaN
            }
        }
    }
    // The picker's full height as it was last laid out, so the head can ease in step with its
    // unfolding (below); written while the picker is measured, read in the same measure pass.
    val unfolded = remember { IntArray(1) }
    // The hours prayed on this day, marked again when one is prayed.
    val context = LocalContext.current
    val prayed = remember(date, Prayed.version) { Prayed.hours(context, date) }
    // Whether the invitation is to the hour now and that hour is prayed: its day is the
    // invitation's own, so Compline after midnight asks yesterday's marks (the web's `.pray-now.is-prayed`).
    val invitePrayed = remember(view.isToday, view.prayNowDate, view.prayNowHour, Prayed.version) {
        view.isToday && view.prayNowHour in Prayed.hours(context, LocalDate.of(view.prayNowDate.year, view.prayNowDate.month, view.prayNowDate.day))
    }
    val day = dayColor(view.color, p)
    // The lining's inner line is the day's colour, beside the cross on the plaster; a white day's
    // would be tan there, and takes the gold line by day.
    val liningDay = if (view.color == "white") Nave.goldLine else dayColor(view.color, Nave)
    val desk = tier.desk
    val home = homeInk(p, rose = rose, settled = settled)
    // By night the head is the apse's sky (the web's `.home-sky`), a phone's and the niche's alike.
    val night = p.dark
    val season = view.ornament
    val catch = leafCatch(season)
    val nightGold = ornament(Apse, season)
    val dayGold = ornament(Nave, season)
    val leaf = Leaf(nightGold)
    val nightInk = homeInk(Apse, rose, settled)
    val epiphany = remember(date) { epiphanyStar(date.monthValue, date.dayOfMonth) }
    val black = view.color == "black"
    val first = view.firstClass
    // The day's red work and muted ink, lifted on the sky to keep their contrast.
    val rubric = if (night) home.skyRubric else p.rubric
    val muted = if (night) home.skyMuted else p.muted
    // The frontal: the day's colour inside the invitation's frame; on a white day gold by day and
    // lime white by night on the sky, where the fillet is the one gold line; the lining thinned on
    // a bare black day.
    val frontal = when {
        black -> p.lining.copy(alpha = 0.8f)
        view.color == "white" -> if (night) home.limeWhite else p.goldLine
        else -> day
    }
    val pigment = ImageBitmap.imageResource(R.drawable.pigment)
    val wash = ImageBitmap.imageResource(R.drawable.sky_wash)
    // The painter's reserve round the day's words, which the sky's stars keep clear of.
    val reserve = remember { Reserve() }
    val side = tier.side
    // Only the cross's accessible name gives away its other use.
    val crown = LocalCrown.current
    val play = crown?.play
    val head = remember(crown, date, settled, view.color) { crown?.let { CrownHead(date, settled, view.color) } }
    head?.black = black
    head?.picking = picking
    CrownHeadEffect(crown, head)
    val welcome = LocalFirstLight.current?.frame
    val haptics = LocalHapticFeedback.current
    Layout(
        contents = listOf<@Composable () -> Unit>(
            // The consecration cross in the point of the head, with clear air round it: painted
            // through the pigment, gilt on a first-class feast by day, leaf by night on the sky.
            {
                // The cross stands at the foot of its tap box, which grows up into the point. With a
                // crown it is a button with the same keyboard focus as the rest of the card.
                val button = if (crown == null) Modifier else Modifier
                    .onGloballyPositioned { head?.tapBox = it.boundsInRoot() }
                    .tap(label = if (night) "Switch to Nave" else "Switch to Apse") {
                        haptics.chose()
                        crown.tap()
                    }
                Box(Modifier.size(tier.crownTap).then(button).padding(bottom = CrownFoot), contentAlignment = Alignment.BottomCenter) {
                    val mark = Modifier.size(tier.crownSize)
                    when {
                        play != null -> Spacer(mark.graphicsLayer().drawWithCache {
                            val cross = crownBlend { dark ->
                                if (dark) {
                                    val gold = Brush.linearGradient(0f to leaf.hi, 0.55f to leaf.mid, 1f to leaf.lo)
                                    consecrationCross(Apse.lining, brush = gold, alpha = 0.35f + 0.65f * catch)
                                } else if (first) consecrationCross(Nave.lining, brush = giltBrush(dayGold))
                                else consecrationCross(Nave.lining, pigment = pigment)
                            }
                            onDrawBehind {
                                val f = play.frame
                                scale(f.press) {
                                    cross(f.daylight)
                                    crownGlint(f)
                                }
                            }
                        })
                        night && black -> ConsecrationCross(mark, ink = muted.copy(alpha = 0.7f))
                        night -> ConsecrationCross(mark, brush = Brush.linearGradient(0f to leaf.hi, 0.55f to leaf.mid, 1f to leaf.lo), alpha = 0.35f + 0.65f * catch)
                        first -> ConsecrationCross(mark, brush = giltBrush(o))
                        else -> ConsecrationCross(mark, pigment = pigment)
                    }
                }
            },
            // A lining painted round the head on the back wall, down to the inscription band; by
            // night on a phone, the apse's sky with its stars, ringed by a leaf fillet and the day's
            // hairline.
            {
                Spacer(
                    Modifier.graphicsLayer().drawWithCache {
                        val centre = tier.crownTop.toPx() + tier.crownSize.toPx() / 2f
                        val arch = tier.arch
                        val clip = archPath(arch, size.width, -5f * density, size.height + 2f * density)
                        val line = archPath(arch, size.width, -11.5f * density, size.height, open = true)
                        val field = if (!black && (night || play != null)) {
                            val mark = tier.crownSize.toPx()
                            val pad = 11.dp.toPx()
                            val clear = reserve.rects.values.flatten().map { Rect(it.left - 14.dp.toPx(), it.top - 6.dp.toPx(), it.right + 14.dp.toPx(), it.bottom + 6.dp.toPx()) } +
                                Rect((size.width - mark) / 2f - pad, tier.crownTop.toPx() - pad, (size.width + mark) / 2f + pad, tier.crownTop.toPx() + mark + pad)
                            SkyField(arch, size.width, size.height, density, leaf, catch, first, clear, centre, epiphany)
                        } else null
                        val skyLayer = if (play == null) null else obtainGraphicsLayer().apply {
                            record { sky(clip, wash, nightInk) }
                        }
                        val hair = if (view.color == "white") nightInk.limeWhite else dayColor(view.color, Apse)
                        val lines = if (play == null) null else crownBlend { dark ->
                            if (dark) skyLining(arch, leaf, catch, hair, first)
                            else {
                                if (desk && first) giltHead(arch, dayGold)
                                lining(arch, tier.lining.toPx(), Nave.lining, liningDay, pigment)
                            }
                        }
                        onDrawBehind {
                            val frame = welcome?.value
                            val f = play?.frame
                            if (f != null && skyLayer != null) {
                                skyLayer.alpha = 1f - f.daylight
                                drawLayer(skyLayer)
                                twilight(play, clip)
                            } else if (night) sky(clip, wash, nightInk)
                            if (field != null) clipPath(clip) { field.draw(this, play, frame) }
                            if (f != null && lines != null) {
                                lines(f.daylight)
                                gild(play, line, nightGold)
                            } else if (night) {
                                if (!black) skyLining(arch, leaf, catch, hair, first)
                            } else {
                                if (desk && first) giltHead(arch, o)
                                lining(arch, tier.lining.toPx(), p.lining, liningDay, pigment)
                            }
                            if (frame != null) {
                                firstLightGlow(frame, o.hi, Offset(size.width / 2f, centre))
                                firstLightArch(frame, arch, tier.lining.toPx(), night, o.hi)
                            }
                        }
                    },
                )
            },
            // The day.
            {
                Column(Modifier.fillMaxWidth().padding(horizontal = tier.dayClear), horizontalAlignment = Alignment.CenterHorizontally) {
                    val dateModifier = Modifier.crownInk(sky = true)
                        .semantics(mergeDescendants = true) {
                            heading()
                            stateDescription = "Liturgical color: ${view.color}"
                        }
                        .tap(label = view.dateLabel, action = "open the ordo", onClick = onOrdoDay)
                        .heightIn(min = tier.tap)
                        .wrapContentHeight(Alignment.Bottom)
                    val at = view.dateLabel.indexOf(", ")
                    val heavy = if (desk) tier.heavy else tier.crowded
                    if (at < 0) {
                        Text(
                            unbroken(view.dateLabel),
                            dateModifier.widthIn(max = tier.weekdayMeasure).then(reserve.at("date")),
                            style = Type.body.copy(fontSize = tier.date.sp, lineHeight = (tier.date * 1.2f).sp, letterSpacing = tier.dateTracking.sp, fontFeatureSettings = "onum, pnum", color = p.text, textAlign = TextAlign.Center),
                            onTextLayout = reserve.layout("date"),
                        )
                    } else {
                        // The weekday is a titulus over the rest of the date, on a phone the two a full
                        // thumb's height at least, as the web's, the rest at the foot so the feast
                        // stands close under it. A reader hears "Tuesday, November 10, 2026".
                        Column(
                            dateModifier,
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            val weekday = tier.weekday()
                            BasicText(
                                view.dateLabel.substring(0, at),
                                Modifier.widthIn(max = tier.weekdayMeasure).then(reserve.at("weekday")),
                                maxLines = 1,
                                autoSize = TextAutoSize.StepBased(minFontSize = (0.6f * weekday).sp, maxFontSize = weekday.sp),
                                style = Type.body.copy(
                                    fontSize = weekday.sp,
                                    lineHeight = (weekday * tier.weekdayLine(heavy)).sp,
                                    letterSpacing = (weekday * tier.weekdayTracking).sp,
                                    fontFeatureSettings = ALL_SMALL_CAPS,
                                    color = p.titulus,
                                    textAlign = TextAlign.Center,
                                ),
                                onTextLayout = reserve.layout("weekday"),
                            )
                            val rest = tier.rest(heavy)
                            // Keep even September together at ordinary size. With enlarged text
                            // give the year a line of its own where the arch is too narrow.
                            val enlarged = LocalDensity.current.fontScale > 1f
                            BasicText(
                                unbroken(view.dateLabel.substring(at + 2)),
                                Modifier.widthIn(max = tier.dateMeasure(heavy)).then(reserve.at("date")),
                                maxLines = if (enlarged) 2 else 1,
                                autoSize = TextAutoSize.StepBased(minFontSize = (0.75f * rest).sp, maxFontSize = rest.sp),
                                style = Type.body.copy(
                                    fontSize = rest.sp,
                                    lineHeight = (rest * tier.restLine(heavy)).sp,
                                    letterSpacing = (if (desk) tier.dateTracking else rest * 0.005f).sp,
                                    fontFeatureSettings = "onum, pnum",
                                    color = p.text,
                                    textAlign = TextAlign.Center,
                                ),
                                onTextLayout = reserve.layout("date"),
                            )
                        }
                    }
                    // The day's feast leads to its page, underlined as the web's `.feast-link`, though in
                    // its own ink: a text decoration takes no colour.
                    val dayGloss = if (view.feastId.isEmpty()) dayNameGloss(view.feastName) else null
                    val feastBoxMod = Modifier.padding(top = 2.dp).widthIn(max = tier.feastMeasure(heavy)).crownInk(sky = true)
                    if (dayGloss != null) {
                        GlossMark(dayGloss, view.feastName, feastBoxMod, reaches = false) {
                            FeastName(
                                view.feastName,
                                view.feastAlias,
                                tier.feast,
                                Modifier,
                                linked = false,
                                reserve = reserve,
                            )
                        }
                    } else {
                        FeastName(
                            view.feastName,
                            view.feastAlias,
                            tier.feast,
                            feastBoxMod.then(if (view.feastId.isEmpty()) Modifier else Modifier.tap(action = "open the feast's page") { onFeast(view.feastId) }),
                            linked = view.feastId.isNotEmpty(),
                            reserve = reserve,
                        )
                    }
                    if (view.octaveNote.isNotEmpty()) {
                        GlossMark(HOME_GLOSSES.octave, view.octaveNote, Modifier.crownInk(sky = true).then(reserve.at("octave")), reaches = false) {
                            Text(view.octaveNote, style = Type.small.copy(fontSize = tier.octave.sp, lineHeight = maxOf(19.97f, 1.35f * tier.octave).sp, color = muted, textAlign = TextAlign.Center), onTextLayout = reserve.layout("octave"))
                        }
                    }
                    if (view.penitential.isNotEmpty()) {
                        FlowRow(Modifier.padding(top = if (desk && tier.heavy) 0.dp else 12.dp).crownInk(sky = true).semantics(mergeDescendants = true) {}, horizontalArrangement = Arrangement.spacedBy(9.6.dp, Alignment.CenterHorizontally)) {
                            val fast = Type.small.copy(
                                fontSize = tier.fast.sp, lineHeight = (tier.fast * 1.4f).sp, textAlign = TextAlign.Center,
                                color = rubric, fontFeatureSettings = ALL_SMALL_CAPS, letterSpacing = (tier.fast * 0.08f).sp,
                            )
                            view.penitential.forEachIndexed { i, it ->
                                val pg = penitentialGloss(it)
                                if (pg != null) {
                                    GlossMark(pg, it, reserve.at("fast$i"), reaches = false) {
                                        Text(it, style = fast, onTextLayout = reserve.layout("fast$i"))
                                    }
                                } else {
                                    Text(it, reserve.at("fast$i"), style = fast, onTextLayout = reserve.layout("fast$i"))
                                }
                            }
                        }
                    }
                    if (view.commemorations.isNotEmpty()) {
                        Column(Modifier.padding(top = 8.dp).crownInk(sky = true), horizontalAlignment = Alignment.CenterHorizontally) {
                            Text("ALSO", reserve.at("also").semantics { contentDescription = "Also" }, style = Type.label(tier.soon, 0.1f).copy(color = muted), onTextLayout = reserve.layout("also"))
                            // A second commemoration is joined to the first with "and", as the web's
                            // `.commemorations li + li::before`, so the list reads as a sentence.
                            view.commemorations.forEachIndexed { i, name ->
                                val id = view.commemorationIds.getOrElse(i) { "" }
                                val text = buildAnnotatedString {
                                    if (i > 0) withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { append("and ") }
                                    withStyle(SpanStyle(textDecoration = if (id.isEmpty()) null else TextDecoration.Underline)) { append(name) }
                                }
                                Text(
                                    text,
                                    reserve.at("also$i").then(if (id.isEmpty()) Modifier else Modifier.tap(action = "open the feast's page") { onFeast(id) }),
                                    style = Type.small.copy(color = p.text, textAlign = TextAlign.Center, fontSize = tier.commemorationSize(view.commemorations.size).sp, lineHeight = (tier.commemorationSize(view.commemorations.size) * tier.commemorationLeading(view.commemorations.size)).sp),
                                    onTextLayout = reserve.layout("also$i"),
                                )
                            }
                        }
                    }
                }
            },
            // The day's versicle, when the head has the height to spare for it.
            {
                val style = tier.versicle
                if (style != null && view.versicle.isNotEmpty()) {
                    Box(Modifier.fillMaxWidth().padding(top = 12.dp), contentAlignment = Alignment.TopCenter) {
                        Column(Modifier.widthIn(max = tier.versicleMeasure).crownInk(sky = true), horizontalAlignment = Alignment.CenterHorizontally) {
                            VersicleLine("℣.", view.versicle, style, rubric, reserve, "versicle")
                            VersicleLine("℟.", view.response, style, rubric, reserve, "response")
                        }
                    }
                }
            },
            // After the day's facts, so they read together.
            {
                if (!view.isToday) {
                    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
                        Text(
                            "GO TO TODAY",
                            Modifier.crownInk(sky = true).heightIn(min = tier.tap).tap(label = "Go to today") { onDate(today) }.wrapContentHeight().padding(vertical = 12.dp).then(reserve.at("today")).goldUnderline(true, p.goldLine),
                            style = Type.label(tier.octave, 0.08f).copy(color = p.accent),
                            onTextLayout = reserve.layout("today"),
                        )
                    }
                }
            },
            // The inscription band, at the head of the stage.
            {
                // Measure directly between the jambs. Subtracting and restoring the side
                // padding can lose a physical pixel at fractional zoom.
                Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                    // The inscription band: flat green earth between oxblood edges and leaf
                    // fillets, ruled by hand (the web's `rule()`), its letters leaf that catches the
                    // light at their heads.
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .semantics(mergeDescendants = true) { heading() }
                            .drawWithCache {
                                val u = density
                                val w = size.width
                                val h = size.height
                                val upper = ruledLine(0f, 0.6f * u, w, 0.6f * u, 1.3f * u, 11, u)
                                val lower = ruledLine(0f, h - 0.6f * u, w, h - 0.6f * u, 1.3f * u, 12, u)
                                val topLeaf = ruledLine(0f, 2.2f * u, w, 2.2f * u, 0.9f * u, 13, u)
                                val bottomLeaf = ruledLine(0f, h - 2.2f * u, w, h - 2.2f * u, 0.9f * u, 14, u)
                                onDrawBehind {
                                    val light = play?.frame?.daylight
                                    drawRect(if (light == null) p.inscriptionGround else mix(Nave.inscriptionGround, Apse.inscriptionGround, light))
                                    val edge = if (light == null) p.inscriptionEdge else mix(Nave.inscriptionEdge, Apse.inscriptionEdge, light)
                                    val fillet = (if (light == null) o.ink else mix(dayGold.ink, nightGold.ink, light)).copy(alpha = 0.3f)
                                    drawPath(upper, edge)
                                    drawPath(lower, edge)
                                    drawPath(topLeaf, fillet)
                                    drawPath(bottomLeaf, fillet)
                                    if (play != null) crownBand(play)
                                }
                            }
                            .padding(vertical = 3.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        val letters = Brush.verticalGradient(0.2f to mix(o.ink, Color.White, 0.7f), 0.58f to o.ink)
                        val inscription = Type.label(tier.band, 0.135f).copy(
                            brush = letters, fontFeatureSettings = ALL_SMALL_CAPS,
                            lineHeight = (tier.band * 1.3f).sp, textAlign = TextAlign.Center,
                        )
                        Lozenged("Pray the hours", inscription, o.ink, Modifier.offset(y = (tier.band * 0.06f).dp))
                    }
                }
            },
            // The stage's first face: the invitation and the hours, which "Change date" turns into
            // the calendar in their place (the web's `.home-hours-face`).
            {
                Column(
                    Modifier.fillMaxWidth().padding(horizontal = side).then(if (picking) Modifier.clearAndSetSemantics {} else Modifier),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Spacer(Modifier.height(tier.bandGap))
                    // The light moves with the hours: drawn each frame of a pass from the shared
                    // figures, and at rest from the view.
                    val lit = light?.lit ?: HourLit(view.currentHour, view.prayNowGloss, view.prayNowLabel, view.prayNowEve)
                    // A phone says what the hour is under the invitation's words, so the hours' table keeps
                    // one shape whichever hour is now; the niche glosses every hour in its table, and
                    // under the invitation only an eve's "First Vespers of …" (#959), at the phone's size as on the web.
                    PrayNow(
                        lit.label, tier.pray, tier.prayTop, tier.prayBottom, frontal,
                        if (black) Color.Transparent else home.tabletWash, if (night) home.liningLifted else null,
                        light?.words ?: 1f, gloss = if (desk && !lit.eve) "" else lit.note,
                        glossSize = tier.prayGloss, glossInk = home.nowGloss,
                        prayed = invitePrayed && lit.label == view.prayNowLabel, minHeight = tier.tap,
                    ) { onHour(LocalDate.of(view.prayNowDate.year, view.prayNowDate.month, view.prayNowDate.day), view.prayNowHour) }
                    Spacer(Modifier.height(tier.prayGap))
                    HourDirectory(lit.hour, light, prayed, tier, titulusNow(p, season), home, dayGold.flat, nightGold.flat) { onHour(date, it) }
                }
            },
            // The stage's second face: the day's turn and the calendar, always laid out so its
            // height is known before it is turned to; shown only as far as the turn has opened the
            // stage, clipped to it.
            {
                Box(
                    Modifier.fillMaxWidth().padding(horizontal = tier.pickerInset).clipToBounds()
                        .then(if (picking) Modifier else Modifier.clearAndSetSemantics {})
                        .layout { measurable, constraints ->
                            val placeable = measurable.measure(constraints.copy(minHeight = 0, maxHeight = Constraints.Infinity))
                            unfolded[0] = placeable.height
                            layout(placeable.width, minOf(placeable.height, constraints.maxHeight)) { placeable.place(0, 0) }
                        },
                    contentAlignment = Alignment.TopCenter,
                ) {
                    // Use the page's own density where the niche is reduced, so its calendar
                    // still has ordinary-sized type and a full-height target for each day.
                    val density = LocalDensity.current
                    val pickerDensity = if (tier.controlScale < 1f) Density(density.density / tier.controlScale, density.fontScale) else density
                    CompositionLocalProvider(LocalDensity provides pickerDensity) {
                        DatePicker(date, today, centred = true) {
                            // A new day replaces this visit. Leave the old page at rest until
                            // then, instead of collapsing its picker under the page transition.
                            if (it == date) picking = false else onDate(it)
                        }
                    }
                }
            },
            // The season and "Change date", under the stage.
            {
                Column(Modifier.fillMaxWidth().padding(horizontal = side).crownInk(), horizontalAlignment = Alignment.CenterHorizontally) {
                    // Season and date control share one line after the hours (`.home-day-meta`), in
                    // small caps, a gilt point between them, open or shut: the calendar opens in the
                    // hours' place above, not under the control.
                    Spacer(Modifier.height(tier.metaGap + 1.dp))
                    HomeFoot(tier, view.season, introduction, onIntroduction, picking) { picking = !picking }
                }
            },
        ),
        modifier = modifier.onGloballyPositioned {
            reserve.root = it
            follow?.target = it
        }.crownPanel(play, night) { dark ->
            // The niche keeps the same geometry by day and by night.
            if (niche != null && !dark) {
                val tokens = nicheTokens(Nave, rose)
                niche(tier.arch, tokens, Nave, mix(dayColor(view.color, Nave), tokens.revealMid, 0.78f), dayPlaster, rose = rose)
            } else {
                val base = if (!dark) Nave else if (settled) Apse.copy(bg = SettledApseBg) else Apse
                val frame = frontispieceFrame(base)
                val ring = if (dark) nightInk.skyRim else mix(dayColor(view.color, Nave), frame, 0.7f)
                panel(tier.arch, base, ring, frame, if (dark) nightPlaster else dayPlaster, rose = rose, settled = settled)
            }
        },
    ) { slots, constraints ->
        val (cross, walls, dayBlock, verses, backs) = slots
        val width = constraints.maxWidth
        val full = Constraints.fixedWidth(width)
        val mark = cross.first().measure(Constraints())
        val facts = dayBlock.first().measure(full)
        val versicle = verses.firstOrNull()?.measure(full)
        val back = backs.firstOrNull()?.measure(full)
        val band = slots[5].first().measure(full)
        val hours = slots[6].first().measure(full)
        // The calendar as far as the turn has opened the stage: its full height comes from its own
        // measure (`unfolded`), which it takes whatever it is offered.
        val turned = turn.value
        val stage = hours.height + ((unfolded[0] - hours.height) * turned).roundToInt()
        val chooser = slots[7].first().measure(Constraints(minWidth = width, maxWidth = width, minHeight = 0, maxHeight = if (turned > 0f) stage else 0))
        val meta = slots[8].first().measure(full)
        val after = band.height + meta.height
        val headPad = tier.headPad.roundToPx()
        val foot = tier.bottom.roundToPx()
        val day = facts.height + (back?.height ?: 0) + tier.dayGap.roundToPx()
        val rise = (tier.arch.rise * width).roundToInt()
        // The day under the head's room for the cross, and the band no higher than the springing,
        // so it never crosses the arch; on a phone, the height the card is given beyond its own.
        val shut = maxOf(headPad + day, rise, constraints.minHeight - after - hours.height - foot)
        // The versicle takes only the height the head has to spare: where it would make the card
        // taller, the head goes without it. It is fitted to the card with the hours shown, as the
        // web's is, so turning to the calendar never takes it away.
        val verse = versicle?.takeIf { headPad + day + it.height <= shut }
        // "Change date" turns the stage from the hours to the calendar, which is taller. Where the
        // head's spare height holds the difference, it gives it up in step with the turn, so the
        // day rises as the calendar opens and nothing scrolls; where it does not, the head keeps its
        // height, the card lengthens, and the page rises with its foot (`Follow`), the arch never
        // pressed down for a scroll that comes anyway (the web's and iOS's alike).
        val floor = maxOf(headPad + day + (verse?.height ?: 0), rise)
        val room = constraints.minHeight - after - unfolded[0] - foot
        val open = if (room >= floor) room else shut
        val summary = shut - ((shut - open) * turned).roundToInt()
        val spare = summary - headPad - day - (verse?.height ?: 0)
        val wall = walls.first().measure(Constraints.fixed(width, summary))
        val height = summary + after + stage + foot
        // The hours fade out over the turn's first half, the calendar in over all but its start.
        val hoursAlpha = (1f - turned / 0.46f).coerceIn(0f, 1f)
        val chooserAlpha = ((turned - 0.23f) / 0.77f).coerceIn(0f, 1f)
        layout(width, height) {
            follow?.pickerTop = summary + band.height
            wall.place(0, 0)
            // The tap box stands on the roundel's foot, so the cross is where it always stood.
            mark.place((width - mark.width) / 2, (tier.crownTop + tier.crownSize + CrownFoot).roundToPx() - mark.height)
            var y = headPad + if (tier.split) spare * 2 / 5 else spare / 2
            facts.place(0, y)
            y += facts.height
            verse?.let { it.place(0, y); y += it.height }
            back?.place(0, y)
            band.place(0, summary)
            if (turned < 1f) hours.placeWithLayer(0, summary + band.height) { alpha = hoursAlpha }
            if (turned > 0f) chooser.placeWithLayer(0, summary + band.height) { alpha = chooserAlpha }
            meta.place(0, summary + band.height + stage)
        }
    }
}

/** Mix the two paints in isolation, including their coverage at the edges. Laying one
 * translucent coat over the other would let a quarter of the wall through at halfway. */
internal fun CacheDrawScope.crownBlend(
    area: IntSize = IntSize(size.width.roundToInt(), size.height.roundToInt()),
    paint: DrawScope.(Boolean) -> Unit,
): DrawScope.(Float) -> Unit {
    fun coat(dark: Boolean) = obtainGraphicsLayer().apply { record(size = area) { paint(dark) } }
    val day = coat(false)
    val night = coat(true)
    val bounds = Rect(0f, 0f, area.width.toFloat(), area.height.toFloat())
    val layer = Paint()
    return { light ->
        day.alpha = light
        night.alpha = 1f - light
        night.blendMode = if (light > 0f) BlendMode.Plus else BlendMode.SrcOver
        when (light) {
            0f -> drawLayer(night)
            1f -> drawLayer(day)
            else -> drawContext.canvas.withSaveLayer(bounds, layer) {
                drawLayer(day)
                drawLayer(night)
            }
        }
    }
}

/** Extend the panel's drawing bounds to include its shadow and projecting stonework.
 * Words, controls and sky remain live above it. */
private fun Modifier.crownPanel(play: Play?, night: Boolean, paint: DrawScope.(Boolean) -> Unit): Modifier {
    if (play == null) return drawBehind { paint(night) }
    return graphicsLayer().drawWithCache {
        val pad = 64.dp.roundToPx()
        val expanded = IntSize(size.width.roundToInt() + 2 * pad, size.height.roundToInt() + 2 * pad)
        val panel = crownBlend(expanded) { dark -> inset(pad.toFloat()) { paint(dark) } }
        onDrawBehind {
            translate(-pad.toFloat(), -pad.toFloat()) {
                panel(play.frame.daylight)
            }
        }
    }
}

/** Keep the same disclosure in TalkBack focus. Place the gilt point only when both words fit beside it. */
@Composable
private fun HomeFoot(tier: HomeTier, season: String, introduction: String?, onIntroduction: () -> Unit, picking: Boolean, onToggle: () -> Unit) {
    val p = LocalPalette.current
    val point = LocalOrnament.current.flat.copy(alpha = 0.7f)
    val action = Type.label(tier.meta, 0.075f).copy(color = p.accent, fontFeatureSettings = ALL_SMALL_CAPS, textAlign = TextAlign.Center)
    val lead = introduction ?: season
    Layout(
        modifier = Modifier.fillMaxWidth(),
        content = {
            val intro = if (introduction == null) Modifier else Modifier.heightIn(min = tier.tap).tap(action = "open About the Office", onClick = onIntroduction)
            Box(intro, contentAlignment = Alignment.Center) {
                if (introduction != null) {
                    Text(lead, style = action)
                } else if (lead.isNotEmpty()) {
                    val gloss = seasonGloss(lead)
                    val label = action.copy(color = p.muted)
                    if (gloss != null) {
                        GlossMark(gloss, lead, reaches = false) {
                            Text(lead, Modifier.heightIn(min = tier.tap).wrapContentHeight(), style = label)
                        }
                    } else {
                        Text(lead, style = label)
                    }
                }
            }
            Canvas(Modifier.padding(start = 14.4.dp, end = 8.8.dp).size(5.dp)) { lozenge(center, 2.5.dp.toPx(), point, null) }
            Disclosure("Change date", picking, onToggle, modifier = Modifier.heightIn(min = tier.tap), style = action, upper = false)
        },
    ) { items, constraints ->
        val (first, dot, change) = items.map { it.measure(Constraints(maxWidth = constraints.maxWidth)) }
        val width = constraints.maxWidth
        val span = first.width + dot.width + change.width
        val together = lead.isNotEmpty() && span <= width
        val height = if (together) maxOf(first.height, change.height) else first.height + change.height
        layout(width, height) {
            if (together) {
                val x = (width - span) / 2
                first.place(x, (height - first.height) / 2)
                dot.place(x + first.width, (height - dot.height) / 2)
                change.place(x + first.width + dot.width, (height - change.height) / 2)
            } else {
                first.place((width - first.width) / 2, 0)
                change.place((width - change.width) / 2, first.height)
            }
        }
    }
}

/**
 * The feast's name broken into balanced lines, as the web's, and its familiar name in italic: beside
 * it where the line has room, else on a line of its own. At accessibility sizes even the alias
 * may need the full measure and a break of its own. A reader hears the two
 * together.
 */
@Composable
private fun FeastName(name: String, alias: String, size: Float, modifier: Modifier, linked: Boolean = false, reserve: Reserve? = null) {
    val p = LocalPalette.current
    val style = Type.body.copy(
        fontSize = size.sp,
        lineHeight = (size * 1.25f).sp,
        color = p.accent,
        textAlign = TextAlign.Center,
        lineBreak = LineBreak.Heading,
        textDecoration = if (linked) TextDecoration.Underline else null,
    )
    FlowRow(modifier.semantics(mergeDescendants = true) {}, horizontalArrangement = Arrangement.spacedBy((size * 0.25f).dp, Alignment.CenterHorizontally)) {
        Text(name, reserve?.at("feast") ?: Modifier, style = style, onTextLayout = reserve?.layout("feast") ?: {})
        if (alias.isNotEmpty()) Text(alias, reserve?.at("alias") ?: Modifier, style = style.copy(fontStyle = FontStyle.Italic), onTextLayout = reserve?.layout("alias") ?: {})
    }
}

/** A line of the day's versicle: its ℣ or ℟ upright in the rubrics' red (`rubric`), the words in italic, the text's ink a little withdrawn. */
@Composable
private fun VersicleLine(sigil: String, words: String, size: Float, rubric: Color, reserve: Reserve, key: String) {
    val p = LocalPalette.current
    val spokenSigil = sigil.replace("℣.", "Versicle.").replace("℟.", "Response.")
    GlossMark(HOME_GLOSSES.versicle, "$spokenSigil $words", reserve.at(key), reaches = false) {
        Text(
            buildAnnotatedString {
                withStyle(SpanStyle(fontStyle = FontStyle.Normal, color = rubric)) { append(sigil) }
                append(" ")
                append(words)
            },
            style = Type.body.copy(
                fontSize = size.sp,
                lineHeight = (size * 1.32f).sp,
                fontStyle = FontStyle.Italic,
                color = p.text.copy(alpha = p.text.alpha * 0.84f),
                textAlign = TextAlign.Center,
                lineBreak = LineBreak.Heading,
            ),
            onTextLayout = reserve.layout(key),
        )
    }
}

/**
 * The painter's reserve round the day's words (the web's, from `Range.getClientRects`): each
 * laid-out line of the day block, by its text's layout, in the card's space (`root`). The sky's
 * stars keep clear of it. Written as the text is placed, read only when the sky is drawn.
 */
private class Reserve {
    var root: LayoutCoordinates? = null
    val rects = mutableStateMapOf<String, List<Rect>>()
    private val layouts = HashMap<String, TextLayoutResult>()

    fun layout(key: String): (TextLayoutResult) -> Unit = { layouts[key] = it }

    fun at(key: String): Modifier = Modifier.onGloballyPositioned { c ->
        val r = root?.takeIf { it.isAttached } ?: return@onGloballyPositioned
        val l = layouts[key] ?: return@onGloballyPositioned
        val o = r.localPositionOf(c, Offset.Zero)
        val lines = (0 until l.lineCount).filter { l.getLineRight(it) - l.getLineLeft(it) > 1f }.map {
            Rect(o.x + l.getLineLeft(it), o.y + l.getLineTop(it), o.x + l.getLineRight(it), o.y + l.getLineBottom(it))
        }
        if (rects[key] != lines) rects[key] = lines
    }
}

/**
 * The invitation: a thin wash (`tablet.png`, feathered so no edge of it lies on a rule) in a
 * frame ruled by hand twice, the lining and inside it the day's colour (`frontal`) stopping short
 * of the corners; neither veils with the season, and a bare black day has no wash. Its words are
 * the tituli's red ochre, or by night the lining, lifted on a phone (`lifted`). About's foot sets
 * the same tablet; on home `size`, `top` and `bottom` are the tier's. On a phone's home a quiet
 * italic line under the words says what the hour is (`gloss`, the web's `.pray-now-gloss`).
 */
@Composable
fun PrayNow(label: String, size: Float, top: Dp, bottom: Dp, frontal: Color, wash: Color, lifted: Color?, words: Float = 1f, gloss: String = "", glossSize: Float = 13.76f, glossInk: Color = Color.Unspecified, prayed: Boolean = false, minHeight: Dp = 44.dp, onClick: () -> Unit) {
    val p = LocalPalette.current
    val tablet = ImageBitmap.imageResource(R.drawable.tablet)
    // The tablet answers the finger as a thing, not a dimmed word (the web's `.pray-now:active`):
    // its inner rule takes the accent and its wash deepens by half again, at once, and both go back
    // over Tempo's touch; the outer lining stands, and nothing scales.
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val focused by source.collectIsFocusedAsState()
    val held by animateFloatAsState(if (pressed) 1f else 0f, if (pressed) snap() else Tempo.touchOut.spec(), label = "tablet")
    val play = LocalCrownStage.current?.play
    fun deeper(dark: Boolean) = if (dark) Color(132, 160, 204).copy(alpha = 0.2f) else Ochre.copy(alpha = 0.29f)
    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(min = minHeight)
            .tap(source = source, onClick = onClick)
            // Said after the words and the gloss, as the web's "Prayed" and iOS's value.
            .then(if (prayed) Modifier.semantics { stateDescription = "Prayed" } else Modifier)
            .drawWithCache {
                // The rules and wash stay outside the lettering's tint. Cache both painted
                // tablets including their hand-drawn paths, then blend in the changing light.
                val paints = if (play == null) null else crownBlend { dark ->
                    val palette = if (dark) Apse else Nave
                    val home = homeInk(palette, settled = play.head.settled)
                    val color = play.head.color
                    val inner = if (color == "white") {
                        if (dark) home.limeWhite else palette.goldLine
                    } else dayColor(color, palette)
                    tabletWash(tablet, lerp(home.tabletWash, deeper(dark), held))
                    invitationRules(palette.lining, inner)
                }
                onDrawBehind {
                    val daylight = play?.frame?.daylight
                    if (paints != null && daylight != null) paints(daylight)
                    else {
                        tabletWash(tablet, lerp(wash, deeper(p.dark), held))
                        invitationRules(p.lining, frontal)
                    }
                    if (held > 0f) {
                        val accent = if (daylight == null) p.accent else mix(Nave.accent, Apse.accent, daylight)
                        invitationRules(Color.Transparent, accent.copy(alpha = held), day = 1f)
                    }
                    if (focused) focusRing(if (daylight == null) p.gold else mix(Nave.gold, Apse.gold, daylight))
                }
            }
            .crownInk()
            .padding(top = top, bottom = bottom, start = 13.8.dp, end = 13.8.dp),
        contentAlignment = Alignment.Center,
    ) {
        // The words (and the gloss under them) alone go out and come back as the light moves to
        // another hour.
        Column(if (words < 1f) Modifier.alpha(words) else Modifier, horizontalAlignment = Alignment.CenterHorizontally) {
            Box {
                Text(label, style = Type.body.copy(fontSize = size.sp, lineHeight = (size * 1.3f).sp, letterSpacing = (size * 0.012f).sp, color = lifted ?: if (p.dark) p.lining else p.titulus, textAlign = TextAlign.Center))
                // The hour now, once prayed: the directory's small gilt cross at the words'
                // shoulder, taking no room, so the tablet keeps its height and still opens the hour.
                if (prayed) PaintedCross(Modifier.align(Alignment.TopEnd).offset(x = (size * 0.6f).dp, y = (size * 0.18f).dp).size((size * 0.42f).dp), ink = p.gold)
            }
            if (gloss.isNotEmpty()) {
                // One line: a long "First Vespers of …" is cut short rather than growing the tablet.
                Text(gloss, Modifier.padding(top = 1.3.dp), style = Type.small.copy(fontSize = glossSize.sp, lineHeight = (glossSize * 1.2f).sp, color = glossInk, fontStyle = FontStyle.Italic, textAlign = TextAlign.Center), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/**
 * The hours by period in horizontal bands, ruled as a fine book rules a table (the web's
 * `.home-hour-links`): a firmer rule above and below and finer ones between the periods, by hand,
 * in the lining, and none upright. The periods are the margin's index in the quiet ink, with no
 * cell of their own; gilt points part the hours in a band. The hour that is now lies under a pool
 * of light with no edge, its name rubricated (`now`). On a phone no hour carries a gloss, so the
 * table keeps one shape whichever hour is now: the invitation says what the hour is ([PrayNow]).
 * The current hour is larger at every width. In the wide niche every hour carries its gloss,
 * and from 1000 high upright the hours stand one to a line there ([HourList]).
 * The Night's band follows them, Matins alone in it and no link until the app prays it ([NightBand]).
 */
@Composable
private fun HourDirectory(
    current: String, light: HourLightNow?, prayed: Set<String>, tier: HomeTier, now: Color, home: HomeInk,
    dayGold: Color, nightGold: Color, onHour: (String) -> Unit,
) {
    val p = LocalPalette.current
    val o = LocalOrnament.current
    val desk = tier.desk
    val labelStyle = Type.label(tier.period, tier.periodTracking).copy(
        color = mix(p.accent, p.muted, if (desk) 0.7f else 0.45f),
        fontFeatureSettings = ALL_SMALL_CAPS, lineHeight = (tier.period * 1.3f).sp,
    )
    // One width for the three period labels, widened past the web's 83dp only when the reader's
    // font size needs it, so the hours still line up in columns.
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val labelWidth = remember(labelStyle, density, tier.periodWidth) {
        with(density) { (PERIODS.map { it.second } + HOME_NIGHT.label).maxOf { measurer.measure(it, labelStyle).size.width }.toDp() + 8.dp }.coerceAtLeast(tier.periodWidth)
    }
    val stack = tier.stackHours(labelWidth)
    // Where the periods meet, for the rules between them: the day's three and the Night's band.
    val joints = remember { FloatArray(PERIODS.size) }
    val play = LocalCrownStage.current?.play
    Column(
        Modifier.fillMaxWidth().drawWithCache {
            val u = 1.dp.toPx()
            val w = size.width
            val h = size.height
            val upper = ruledLine(0f, 0.5f * u, w, 0.5f * u, 1.3f * u, 31, u)
            val lower = ruledLine(0f, h - 0.5f * u, w, h - 0.5f * u, 1.3f * u, 32, u)
            val dividers = joints.indices.mapNotNull { i ->
                val y = joints[i] + 0.5f * u
                if (joints[i] > 0f) ruledLine(0f, y, w, y, 0.9f * u, 41 + i, u) else null
            }
            onDrawBehind {
                val lining = if (play == null) p.lining else mix(Nave.lining, Apse.lining, play.frame.daylight)
                drawPath(upper, lining, alpha = 0.78f)
                drawPath(lower, lining, alpha = 0.78f)
                dividers.forEach { drawPath(it, lining, alpha = 0.36f) }
            }
        },
    ) {
        PERIODS.forEachIndexed { k, (period, label, hours) ->
            // The day's periods first; the rule above each but the first (joints[k - 1]).
            val i = k + 1
            if (tier.list && !stack) {
                HourList(i, period, label, hours, current, light, prayed, tier, now, home, labelStyle, joints, onHour)
                return@forEachIndexed
            }
            PeriodBand(
                period, label, periodSignAlpha(hours, current), tier, labelStyle, labelWidth,
                Modifier.padding(top = 1.dp)
                    .onGloballyPositioned { if (i > 1) joints[i - 2] = it.positionInParent().y - 1f },
            ) { group ->
                HourCells(group, hours, tier.row, stack) { cell, j, h ->
                    val done = h in prayed
                    val isNow = h == current
                    // The niche glosses every hour; a phone none (its invitation says the hour that is now).
                    val gloss = if (desk) hourNote(h) else ""
                    val said = listOfNotNull(hourLabel(h), gloss.ifEmpty { null }, "now".takeIf { isNow }, "prayed".takeIf { done })
                    // The light rests on the hour that is now: a pool with no edge, at most
                    // 9.5rem across (11rem in the niche). A finger lights any hour's ([Lit]).
                    val shape = if (desk) PoolShape(outsetX = 6.dp, outsetY = 4.dp, max = 176.dp) else PoolShape(outsetX = 4.dp, outsetY = 2.dp, max = 152.dp)
                    val lightness = light?.pool(h) ?: if (isNow) 1f else 0f
                    val pool = hourPool(home.nowPool, shape, lightness)
                    // A phone on its side: a gloss wider than its cell takes a second line, so the
                    // cells start at their names, which keep one line, the glosses hanging under
                    // them, and the point stands on the names' line, clear of a long gloss (the
                    // web's short-screen niche).
                    val hang = tier.shortScreen && !stack
                    Box(
                        cell.then(pool).drawBehind {
                            // The point straddles two cells. Keep it outside the bounded ink layer.
                            val y = if (hang) HangTop.toPx() + (tier.hour * 1.2f).sp.toPx() / 2f else size.height / 2f
                            if (j > 0) rotate(45f, Offset(0f, y)) {
                                val d = 3.5.dp.toPx()
                                val gold = if (play == null) o.flat else mix(dayGold, nightGold, play.frame.daylight)
                                drawRect(gold.copy(alpha = 0.7f), Offset(-d / 2f, y - d / 2f), Size(d, d))
                            }
                        }.crownInk().tap(label = if (said.size > 1) said.joinToString(", ") else null, lit = Lit(home.nowPool, shape, if (p.dark) 1f else 0.7f, isNow)) { onHour(h) },
                        contentAlignment = if (hang) Alignment.TopCenter else Alignment.Center,
                    ) {
                        // An hour prayed today withdraws to the muted ink, a small gilt cross at its
                        // shoulder, as the web's `.is-prayed`; the cross takes no width.
                        val ink = light?.ink(h, if (done) p.muted else now, if (done) p.muted else p.text) ?: if (done) p.muted else if (isNow) now else p.text
                        val size = if (isNow) tier.hourNow else tier.hour
                        val name = Type.body.copy(fontSize = size.sp, lineHeight = (if (desk) size * 1.2f else 22.4f).sp, letterSpacing = if (desk) 0.31.sp else 0.15.sp, color = ink)
                        val seat = light?.name(h) ?: 1f
                        Column(if (hang) Modifier.padding(top = HangTop) else if (desk) Modifier else Modifier.offset(y = 1.6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                            Box(if (seat < 1f) Modifier.alpha(seat) else Modifier) {
                                // Never broken mid-word: at the largest font sizes a name steps down to fit its cell.
                                BasicText(
                                    hourLabel(h),
                                    Modifier.padding(horizontal = 2.dp),
                                    style = name,
                                    maxLines = 1,
                                    autoSize = TextAutoSize.StepBased(minFontSize = 11.sp, maxFontSize = name.fontSize),
                                )
                                if (done) PaintedCross(Modifier.align(Alignment.TopEnd).offset(x = 9.dp, y = 2.dp).size(7.dp), ink = p.gold)
                            }
                            // What the hour is, for a newcomer, as the web's `.home-hour-link-note`.
                            if (gloss.isNotEmpty()) {
                                // A short screen's gloss, held at 12 in so small a niche, takes a
                                // second, balanced line rather than running into its neighbour.
                                val glossStyle = Type.small.copy(fontSize = tier.gloss.sp, lineHeight = (tier.gloss * 1.15f).sp, color = light?.ink(h, home.nowGloss, p.muted) ?: if (isNow) home.nowGloss else p.muted, fontStyle = FontStyle.Italic, textAlign = TextAlign.Center, lineBreak = LineBreak.Heading)
                                Text(gloss, style = glossStyle)
                            }
                        }
                    }
                }
            }
        }
        // The Night after the evening, its rule the last joint.
        NightBand(current, tier, labelStyle, labelWidth, Modifier.onGloballyPositioned { joints[PERIODS.size - 1] = it.positionInParent().y - 1f })
        Spacer(Modifier.height(1.dp))
    }
}

/** Keep the current hour's translucent pool separate from the words above it. */
@Composable
private fun hourPool(color: Color, shape: PoolShape, lightness: Float): Modifier {
    if (lightness <= 0f) return Modifier
    val play = LocalCrownStage.current?.play
    return Modifier.drawWithCache {
        val day = homeInk(Nave).nowPool
        val night = homeInk(Apse, settled = play?.head?.settled == true).nowPool
        onDrawBehind {
            poolOfLight(if (play == null) color else mix(day, night, play.frame.daylight), shape, lightness)
        }
    }
}

/** Keep the period next to its hours until the longest hour would touch it. */
@Composable
private fun PeriodBand(
    period: Period,
    label: String,
    sign: Float,
    tier: HomeTier,
    labelStyle: TextStyle,
    labelWidth: Dp,
    modifier: Modifier,
    links: @Composable (Modifier) -> Unit,
) {
    val night = period == Period.NIGHT
    val ink = LocalOrnament.current.flat
    val icon = Modifier.scale(if (tier.desk) 1.12f else 1.1f)
    val tag: @Composable (Modifier) -> Unit = { box ->
        val labelBox = (if (night) box else box.crownInk()).padding(start = 1.4.dp).semantics(mergeDescendants = true) { heading() }
        val above = tier.labelAbove(labelWidth)
        // The Night's label on one line, wherever Matins' band is one (a short or crowded phone,
        // the niche's table): its star beside the word, not over it. The word keeps the column's
        // centre as the other periods' do, the star hanging before it (a phone's 3.2 apart, so
        // the row shifts by half the star and the gap); the niche's column is narrower, so there
        // the word stands 4.8 right of centre, the star against it (style.css's "Night's label
        // on one line").
        val beside = night && !above && !tier.list &&
            ((tier.nightInline && !tier.stackHours(labelWidth)) || (tier.desk && !tier.stackHours(labelWidth)))
        if (above || beside) {
            Row(
                labelBox.padding(vertical = if (beside && tier.desk) 0.dp else 4.dp)
                    .offset(x = if (!beside) 0.dp else if (tier.desk) (-4.7).dp else (-11.1).dp),
                horizontalArrangement = Arrangement.spacedBy(if (!beside) 4.8.dp else if (tier.desk) 0.dp else 3.2.dp, Alignment.CenterHorizontally),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PeriodIcon(period, ink, icon, alpha = sign)
                Text(label, softWrap = false, style = labelStyle)
            }
        } else {
            Column(
                labelBox.padding(vertical = if (night && tier.desk) 0.dp else 6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                PeriodIcon(period, ink, icon, alpha = sign)
                Text(label, Modifier.padding(top = 2.dp), softWrap = false, style = labelStyle)
            }
        }
    }
    if (tier.labelAbove(labelWidth)) {
        Column(modifier.fillMaxWidth()) {
            tag(Modifier.fillMaxWidth())
            links(Modifier.fillMaxWidth())
        }
    } else {
        Row(modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
            tag(Modifier.width(labelWidth).fillMaxHeight())
            Spacer(Modifier.width(1.dp))
            links(Modifier.weight(1f))
        }
    }
}

/** In a column each name starts a fresh line, with no separator beside it. */
@Composable
private fun HourCells(
    modifier: Modifier, hours: List<String>, height: Dp, stack: Boolean,
    cell: @Composable (Modifier, Int, String) -> Unit,
) {
    if (stack) {
        Column(modifier) {
            hours.forEach { cell(Modifier.fillMaxWidth().heightIn(min = height), 0, it) }
        }
    } else {
        Row(modifier.heightIn(min = height), verticalAlignment = Alignment.CenterVertically) {
            hours.forEachIndexed { j, h -> cell(Modifier.weight(1f).fillMaxHeight().heightIn(min = height), j, h) }
        }
    }
}

/** Above the names where the cells start at them (a phone on its side): the web's 0.45rem. */
private val HangTop = 7.2.dp

/**
 * The niche's table's gap between Matins and its gloss: the web's 0.75em of the link's 1.1875rem
 * (14.25), less the 2dp the name keeps each side.
 */
private val NightNameGap = 12.25.dp

/**
 * The Night's band after the day's three (the web's `.home-hour-group-night`): its star in the
 * margin, and Matins alone and centred, with no gilt point beside it. The app does not yet pray
 * it, so it is no link, never the hour that is now and never marked prayed; its name stands in a
 * quieter ink, with "coming soon" in small capitals. On a phone the mark stands under the name, or
 * beside it on one line where the phone is short ([HomeTier.nightInline]), the star beside "Night"
 * there too; in the niche's table name, gloss and mark are one line ("Matins  The night office ·
 * coming soon"), with no thumb's height, so the band costs a line, not a row; in the niche's list the name takes the names' column and the gloss the
 * glosses', with the mark under the gloss. Its sign stands back with the others while an hour is
 * now ([periodSignAlpha]).
 */
@Composable
private fun NightBand(current: String, tier: HomeTier, labelStyle: TextStyle, labelWidth: Dp, modifier: Modifier = Modifier) {
    val p = LocalPalette.current
    val o = LocalOrnament.current
    val night = HOME_NIGHT
    val desk = tier.desk
    val nameStyle = Type.body.copy(fontSize = tier.hour.sp, lineHeight = (tier.hour * 1.2f).sp, letterSpacing = if (desk) 0.31.sp else 0.15.sp, color = p.muted)
    val soonSize = tier.soon
    val soonStyle = Type.label(soonSize, 0.105f).copy(lineHeight = (soonSize * 1.2f).sp, color = p.muted, fontFeatureSettings = ALL_SMALL_CAPS)
    val glossStyle = Type.small.copy(fontSize = tier.gloss.sp, lineHeight = (tier.gloss * 1.15f).sp, color = p.muted, fontStyle = FontStyle.Italic)
    // A phone shows no gloss, so says none (the web's phone hides `.home-hour-link-note`).
    val said = listOfNotNull(night.name, night.gloss.ifEmpty { null }?.takeIf { desk }, night.comingSoon).joinToString(", ")
    // At a large font the one line would not hold the mark: it stands under the name instead.
    val stack = tier.shortScreen || tier.stackHours(labelWidth)
    val inline = tier.nightInline && !stack && LocalDensity.current.fontScale <= 1.3f
    val sign = periodSignAlpha(listOf(night.hour), current)
    if (tier.list && !stack) {
        Layout(
            contents = listOf(
                {
                    Column(Modifier.padding(end = 22.4.dp).semantics(mergeDescendants = true) { heading() }, horizontalAlignment = Alignment.CenterHorizontally) {
                        PeriodIcon(Period.NIGHT, o.flat, modifier = Modifier.scale(1.25f), alpha = sign)
                        Text(night.label, Modifier.padding(top = 4.dp), softWrap = false, style = labelStyle)
                    }
                },
                {
                    Row(
                        Modifier.padding(vertical = 4.8.dp).heightIn(min = tier.row).wrapContentHeight().clearAndSetSemantics { contentDescription = said },
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        // The gloss keeps the name's baseline; "coming soon" stands under the
                        // gloss, past the gilt point, in the glosses' column.
                        Box(Modifier.width(tier.listNameWidth).alignByBaseline()) {
                            Text(night.name, style = nameStyle, maxLines = 1, softWrap = false)
                        }
                        Column(Modifier.alignByBaseline()) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Canvas(Modifier.padding(end = 13.6.dp).size(5.dp)) { lozenge(center, 1.75.dp.toPx(), o.flat.copy(alpha = 0.7f), null) }
                                Text(night.gloss, style = glossStyle, maxLines = 1, softWrap = false)
                            }
                            Text(night.comingSoon, Modifier.padding(start = 18.6.dp), style = soonStyle, maxLines = 1, softWrap = false)
                        }
                    }
                },
            ),
            modifier = modifier.fillMaxWidth().padding(top = 1.dp).crownInk(),
        ) { (labels, lists), constraints ->
            // As [HourList]: the label in the first of three columns, the hour across the others.
            val width = constraints.maxWidth
            val middle = tier.listMiddle.roundToPx()
            val side = ((width - middle) / 2).coerceAtLeast(0)
            val list = lists.first().measure(Constraints(maxWidth = (width - side).coerceAtLeast(0)))
            val tag = labels.first().measure(Constraints(maxWidth = side))
            val height = maxOf(list.height, tag.height)
            layout(width, height) {
                tag.place(side - tag.width, (height - tag.height) / 2)
                list.place(side, 0)
            }
        }
        return
    }
    PeriodBand(Period.NIGHT, night.label, sign, tier, labelStyle, labelWidth, modifier.padding(top = 1.dp).crownInk()) { group ->
        // The niche's table: no target, so no thumb's height, only 0.35rem over the line and
        // 0.3rem under it (the band 2.156rem high, as [NicheFigures]' fit counts it).
        val cell = when {
            inline -> Modifier.padding(vertical = 1.6.dp)
            desk -> Modifier.padding(top = 5.6.dp, bottom = 4.8.dp)
            else -> Modifier.heightIn(min = tier.row).padding(vertical = 4.dp)
        }
        Box(
            group.fillMaxHeight().then(cell).clearAndSetSemantics { contentDescription = said },
            contentAlignment = Alignment.Center,
        ) {
            val name: @Composable (Modifier) -> Unit = { mod ->
                BasicText(
                    night.name,
                    mod.padding(horizontal = 2.dp),
                    style = nameStyle,
                    maxLines = 1,
                    autoSize = TextAutoSize.StepBased(minFontSize = 11.sp, maxFontSize = nameStyle.fontSize),
                )
            }
            when {
                // A short phone: "Matins  coming soon" on one line, its band only the line's height.
                inline -> Row {
                    name(Modifier.alignByBaseline())
                    Text(night.comingSoon, Modifier.alignByBaseline().padding(start = (tier.hour * 0.6f - 2f).dp), style = soonStyle, maxLines = 1, softWrap = false)
                }
                // The niche's table: one line, centred, on one baseline: the name, 0.75em, then
                // the gloss and the mark parted by a point ("Matins  The night office · coming soon").
                desk && !stack -> Row {
                    name(Modifier.alignByBaseline())
                    Text(night.gloss, Modifier.alignByBaseline().padding(start = NightNameGap), style = glossStyle, maxLines = 1, softWrap = false)
                    Text(
                        buildAnnotatedString {
                            withStyle(SpanStyle(color = p.muted, fontFeatureSettings = "normal", letterSpacing = 0.sp)) { append("·") }
                            append("\u2002")
                            append(night.comingSoon)
                        },
                        Modifier.alignByBaseline().padding(start = (soonSize * 0.4f).dp),
                        style = soonStyle,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
                // A taller phone: "coming soon" under the name, on two lines if a large font
                // needs them.
                else -> Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    name(Modifier)
                    if (desk) Text(night.gloss, style = glossStyle, textAlign = TextAlign.Center)
                    Text(night.comingSoon, style = soonStyle, textAlign = TextAlign.Center)
                }
            }
        }
    }
}

/**
 * One period of the niche's list of seven (the web's from 1000px high upright, 1203px on its
 * side): its label in the margin beside its hours, and each hour on a line of its own, its name and
 * its gloss on one baseline parted by a gilt point; the label and the hours, read as one block,
 * stand centred in the niche ([NicheLayout.listMiddle]).
 */
@Composable
private fun HourList(
    i: Int,
    period: Period,
    label: String,
    hours: List<String>,
    current: String,
    light: HourLightNow?,
    prayed: Set<String>,
    tier: HomeTier,
    now: Color,
    home: HomeInk,
    labelStyle: TextStyle,
    joints: FloatArray,
    onHour: (String) -> Unit,
) {
    val p = LocalPalette.current
    val o = LocalOrnament.current
    Layout(
        contents = listOf(
            {
                Column(Modifier.padding(end = 22.4.dp).crownInk().semantics(mergeDescendants = true) { heading() }, horizontalAlignment = Alignment.CenterHorizontally) {
                    PeriodIcon(period, o.flat, modifier = Modifier.scale(1.25f), alpha = periodSignAlpha(hours, current))
                    Text(label, Modifier.padding(top = 4.dp), softWrap = false, style = labelStyle)
                }
            },
            {
                Column(Modifier.padding(vertical = 4.8.dp)) {
                    hours.forEach { h ->
                        val done = h in prayed
                        val isNow = h == current
                        val gloss = hourNote(h)
                        val said = listOfNotNull(hourLabel(h), gloss.ifEmpty { null }, "now".takeIf { isNow }, "prayed".takeIf { done })
                        // The pool of light under the hour that is now, from a little before its
                        // name; a finger lights any hour's ([Lit]).
                        val shape = PoolShape(span = 272.dp, lead = 19.2.dp, outsetY = 3.dp)
                        val lightness = light?.pool(h) ?: if (isNow) 1f else 0f
                        val pool = hourPool(home.nowPool, shape, lightness)
                        Row(
                            Modifier.fillMaxWidth().heightIn(min = tier.row).then(pool).crownInk()
                                .tap(label = said.joinToString(", "), lit = Lit(home.nowPool, shape, if (p.dark) 1f else 0.7f, isNow)) { onHour(h) },
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            val ink = light?.ink(h, if (done) p.muted else now, if (done) p.muted else p.text) ?: if (done) p.muted else if (isNow) now else p.text
                            val size = if (isNow) tier.hourNow else tier.hour
                            val seat = light?.name(h) ?: 1f
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Box(Modifier.width(tier.listNameWidth).alignByBaseline()) {
                                    Box(if (seat < 1f) Modifier.alpha(seat) else Modifier) {
                                        Text(hourLabel(h), style = Type.body.copy(fontSize = size.sp, lineHeight = (size * 1.2f).sp, letterSpacing = 0.31.sp, color = ink), maxLines = 1, softWrap = false)
                                        if (done) PaintedCross(Modifier.align(Alignment.TopEnd).offset(x = 9.dp, y = 2.dp).size(7.dp), ink = p.gold)
                                    }
                                }
                                Canvas(Modifier.padding(end = 13.6.dp).size(5.dp)) { lozenge(center, 1.75.dp.toPx(), o.flat.copy(alpha = 0.7f), null) }
                                Text(gloss, Modifier.alignByBaseline(), style = Type.small.copy(fontSize = tier.gloss.sp, lineHeight = (tier.gloss * 1.15f).sp, color = light?.ink(h, home.nowGloss, p.muted) ?: if (isNow) home.nowGloss else p.muted, fontStyle = FontStyle.Italic), maxLines = 1, softWrap = false)
                            }
                        }
                    }
                }
            },
        ),
        modifier = Modifier.fillMaxWidth().padding(top = 1.dp)
            .onGloballyPositioned { if (i > 1) joints[i - 2] = it.positionInParent().y - 1f },
    ) { (labels, lists), constraints ->
        // grid-template-columns: 1fr middle 1fr, the label in the first column, the hours across
        // the other two.
        val width = constraints.maxWidth
        val middle = tier.listMiddle.roundToPx()
        val side = ((width - middle) / 2).coerceAtLeast(0)
        val list = lists.first().measure(Constraints(maxWidth = (width - side).coerceAtLeast(0)))
        val tag = labels.first().measure(Constraints(maxWidth = side))
        val height = maxOf(list.height, tag.height)
        layout(width, height) {
            tag.place(side - tag.width, (height - tag.height) / 2)
            list.place(side, 0)
        }
    }
}

/**
 * A period's sign in home's table: lit while one of its hours is now, the others standing back,
 * and all four alike when no hour is (the web's `.home-hour-group:has(.is-current)`). The Night's
 * Matins is never now, so its sign only ever stands back or rests with the rest.
 */
internal fun periodSignAlpha(hours: List<String>, current: String): Float = when {
    current.isEmpty() -> 0.9f
    current in hours -> 1f
    else -> 0.64f
}

/**
 * What home's light rests on: the hour that is now (none in the small hours), the invitation's
 * words and its gloss, and whether that gloss is the eve's "First Vespers of …" (`eve`).
 */
internal data class HourLit(val hour: String, val note: String, val label: String, val eve: Boolean = false)

/** The light moving with the hours (the web's `HOUR_LIGHT`, `render_blocks::hour_light`), from one hour to the next. */
internal class HourLightPass(val from: HourLit, val to: HourLit)

/**
 * The light on home, moving when the hour that is now turns while home is in front (`moves`) and
 * the system animates (Remove animations shows the new hour at once, as a return does). A second
 * turn during a pass starts from where the first was going. Null at rest.
 */
@Composable
private fun rememberHourLight(lit: HourLit, moves: Boolean): HourLightNow? {
    val context = LocalContext.current
    var shown by remember { mutableStateOf(lit) }
    var pass by remember { mutableStateOf<HourLightPass?>(null) }
    val elapsed = remember { Animatable(0f) }
    val animates = remember(context) {
        android.provider.Settings.Global.getFloat(context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) > 0f
    }
    val passes = moves && animates
    LaunchedEffect(lit) {
        val from = shown
        shown = lit
        if (from == lit || !passes) return@LaunchedEffect
        val mine = HourLightPass(from, lit)
        try {
            elapsed.snapTo(0f)
            pass = mine
            val total = hourLightTotalMs().toInt()
            elapsed.animateTo(total.toFloat(), tween(total, easing = LinearEasing))
        } finally {
            if (pass === mine) pass = null
        }
    }
    // The frame that brings the new hour, before the pass has begun, is the pass's first.
    val now = pass ?: if (passes && lit != shown) HourLightPass(shown, lit) else null
    return now?.let { HourLightNow(it, hourLightAt(if (pass != null) elapsed.value else 0f)) }
}

/**
 * One frame of a pass. The pool under the old hour dies as the new one's gathers, the names' ink
 * turns, and a name whose seat changes, along with the invitation's words (and a phone's gloss
 * under them), go out where they stood and come back where they belong ([lit] changes while they
 * are out), never sliding.
 */
internal class HourLightNow(private val pass: HourLightPass, private val frame: LightFrame) {
    /** What the page is laid out for: the old hour's until the words are out, then the new's. */
    val lit: HourLit get() = if (frame.seated) pass.to else pass.from
    private val moves = pass.from.hour != pass.to.hour
    private fun touched(h: String) = moves && (h == pass.from.hour || h == pass.to.hour)

    /** The invitation's words, and on a phone the gloss under them. */
    val words: Float get() = if (pass.from.label == pass.to.label && pass.from.note == pass.to.note) 1f else frame.words

    /** The pool under `h`, or null where the pass leaves it as it is. */
    fun pool(h: String): Float? = if (!touched(h)) null else if (h == pass.from.hour) frame.leavingPool else frame.comingPool

    /** A name's opacity: out and back as its seat changes. */
    fun name(h: String): Float = if (touched(h)) frame.words else 1f

    /** The ink of `h`'s name or gloss, between its ink as the hour that is now and its plain ink. */
    fun ink(h: String, now: Color, plain: Color): Color? =
        if (!touched(h)) null else mix(now, plain, if (h == pass.from.hour) 1f - frame.ink else frame.ink)
}
