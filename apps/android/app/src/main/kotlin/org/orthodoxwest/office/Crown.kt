package org.orthodoxwest.office

import android.app.UiModeManager
import android.os.Build
import android.view.accessibility.AccessibilityManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.withSaveLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.IntSize
import java.time.LocalDate
import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.sin
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.orthodoxwest.office.core.CrownRgb
import org.orthodoxwest.office.core.TwilightFrame
import org.orthodoxwest.office.core.afterCrownTap
import org.orthodoxwest.office.core.twilightFrame

/** The consecration cross has a second use. The menu remains the advertised way to change themes. */
val LocalCrown = staticCompositionLocalOf<Crown?> { null }
internal val LocalCrownStage = staticCompositionLocalOf<Crown?> { null }

internal class CrownHead(val date: LocalDate, val settled: Boolean = false, val color: String = "") {
    var black = false
    var picking = false
    var tapBox = Rect.Zero
}

/** One sample of the shared sky for the whole screen. Only drawing reads the moving value. */
internal class Play(val choice: ThemeChoice, val dusk: Boolean, val head: CrownHead, val scale: Float) {
    private fun sample(ms: Float) = twilightFrame(dusk, head.date.monthValue, head.date.dayOfMonth, ms)

    var frame by mutableStateOf(sample(0f))
        private set
    var elapsed = 0f
        private set
    val duration = frame.duration.toFloat()
    var wall = 0f
    var lastTap = 0f
    var again = false
    var applied = false
    var ticked = false
    var rushAt: Float? = null

    fun advance(ms: Float) {
        wall = ms
        val rush = rushAt
        val time = if (rush == null) ms / scale else {
            val start = rush / scale
            // A touch in the last 300 ms must not slow the ending down.
            maxOf(ms / scale, start + (duration - start) * ((ms - rush) / 300f).coerceIn(0f, 1f))
        }
        elapsed = time.coerceIn(0f, duration)
        frame = sample(elapsed)
    }
}

/**
 * A single display clock runs from the hand's touch to the last glint. The live page never
 * leaves the screen. A slow frame simply samples the next instant of the same twilight.
 */
@Stable
class Crown internal constructor(private val scope: CoroutineScope) {
    var choice: () -> ThemeChoice = { ThemeChoice.DEFAULT }
    var deviceDark = false
    var animationScale: () -> Float = { 1f }
    var preferPlain: () -> Boolean = { false }
    var save: (ThemeChoice) -> Unit = {}
    var apply: (ThemeChoice) -> Unit = {}
    var plain: (ThemeChoice) -> Unit = {}
    var closing: () -> Unit = {}

    internal var play: Play? by mutableStateOf(null)
        private set
    internal var head: CrownHead? = null
    internal var rootSize = IntSize.Zero
    private var job: Job? = null
    private var turnedFrom: Pair<ThemeChoice, ThemeChoice>? = null
    val playing: Boolean get() = play != null

    /** A tap back restores even an explicit choice matching the device. */
    internal fun next(): ThemeChoice {
        val stored = choice()
        val restore = turnedFrom?.takeIf { it.second == stored }?.first
        val after = afterCrownTap(stored.name.lowercase(), deviceDark, restore?.name?.lowercase())
        val next = ThemeChoice.valueOf(after.choice.uppercase())
        turnedFrom = after.restore?.let { ThemeChoice.valueOf(it.uppercase()) to next }
        return next
    }

    fun tap() {
        play?.let { p ->
            if (p.rushAt != null) return
            // A deliberate second tap keeps a return journey. Ignore a double tap's flurry.
            if (p.wall - p.lastTap > 450f) p.again = !p.again
            p.lastTap = p.wall
            return
        }
        val next = next()
        val h = head
        val scale = animationScale()
        if (scale <= 0f || preferPlain() || h == null || h.black || h.picking || h.tapBox.isEmpty || rootSize == IntSize.Zero) {
            plain(next)
            return
        }
        save(next)
        val p = Play(next, next.dark(deviceDark), h, scale)
        play = p
        job = scope.launch {
            val start = withFrameNanos { it }
            while (play === p) {
                withFrameNanos { now ->
                    if (play === p) p.advance((now - start) / 1_000_000f)
                }
                if (play !== p) break
                // The system bars and the live controls change with the ink. The two
                // backgrounds remain in place, mixed by the same clock on both sides.
                if (!p.applied && (if (p.dusk) p.frame.ink <= 0.5f else p.frame.ink >= 0.5f)) {
                    p.applied = true
                    apply(p.choice)
                }
                if (!p.ticked && p.elapsed >= p.duration - 800f) {
                    p.ticked = true
                    if (!p.again && p.rushAt == null) closing()
                }
                if (p.elapsed >= p.duration) {
                    finish()
                    if (p.again) tap()
                    break
                }
            }
        }
    }

    /** A touch elsewhere keeps its ordinary action and lets the light settle promptly. */
    internal fun touched(at: Offset) {
        val p = play ?: return
        if (p.head.tapBox.contains(at)) return
        p.again = false
        if (p.rushAt == null) p.rushAt = p.wall
    }

    fun cut() = finish()

    fun finish() {
        val p = play ?: return
        play = null
        job?.cancel()
        job = null
        if (!p.applied) apply(p.choice)
    }
}

@Composable
fun rememberCrown(): Crown {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    return remember(scope, context) {
        Crown(scope).also { crown ->
            crown.preferPlain = {
                context.getSystemService(AccessibilityManager::class.java)?.isTouchExplorationEnabled == true ||
                    (Build.VERSION.SDK_INT >= 34 && (context.getSystemService(UiModeManager::class.java)?.contrast ?: 0f) > 0f)
            }
        }
    }
}

fun Modifier.crowning(crown: Crown): Modifier = this
    .onSizeChanged {
        if (crown.rootSize != IntSize.Zero && crown.rootSize != it) crown.cut()
        crown.rootSize = it
    }
    .pointerInput(crown) {
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                if (event.type == PointerEventType.Press) event.changes.firstOrNull()?.let { crown.touched(it.position) }
            }
        }
    }

@Composable
internal fun CrownHeadEffect(crown: Crown?, head: CrownHead?) {
    DisposableEffect(crown, head) {
        if (crown != null && head != null) crown.head = head
        onDispose {
            if (crown != null && crown.head === head) {
                crown.finish()
                crown.head = null
            }
        }
    }
}

private fun CrownRgb.color() = Color(r.toInt(), g.toInt(), b.toInt())

/** All words inside the arch turn together. The tint covers the palette change, then
 * recedes to reveal the original colours of the lettering. */
internal fun TwilightFrame.inkTint(sky: Boolean, night: Boolean): Color {
    val darkInk = if (sky) archInk else ink
    val paletteInk = if (night) 0f else 1f
    val strength = if (darkInk != paletteInk) 1f else {
        val middle = 1f - abs(2f * daylight - 1f)
        maxOf(if (sky) opacity else 0f, middle * 1.6f).coerceIn(0f, 1f)
    }
    return mix(Color(0xFF1A1120), Color(0xFFFFF9EA), darkInk).copy(alpha = strength)
}

internal fun TwilightFrame.inkShadow(sky: Boolean): Float {
    val darkInk = if (sky) archInk else ink
    return 0.75f * (1f - abs(2f * darkInk - 1f))
}

@Composable
internal fun Modifier.crownInk(sky: Boolean = false): Modifier {
    val p = LocalCrownStage.current?.play ?: return this
    val night = LocalPalette.current.dark
    val shadow by remember(p, sky) { derivedStateOf { p.frame.inkShadow(sky) } }
    return drawWithCache {
        val bounds = Rect(Offset.Zero, size)
        val impression = Paint().apply { colorFilter = ColorFilter.tint(Color.Black, BlendMode.SrcIn) }
        onDrawWithContent {
            // Only while the ink crosses the middle greys, draw its existing layer again
            // one dp lower. Keep the impression outside the tint and text layout.
            val opacity = shadow
            if (opacity > 0f) {
                impression.alpha = opacity
                translate(top = density) {
                    drawContext.canvas.withSaveLayer(bounds, impression) { this@onDrawWithContent.drawContent() }
                }
            }
            drawContent()
        }
    }.graphicsLayer {
        val tint = p.frame.inkTint(sky, night)
        colorFilter = if (tint.alpha > 0f) ColorFilter.tint(tint, BlendMode.SrcAtop) else null
    }
}

/** A clipped, continuous sky inside the existing arch. Its glow rises from below the horizon. */
internal fun DrawScope.twilight(frame: TwilightFrame, head: Path) {
    clipPath(head) {
        if (frame.opacity > 0f) drawRect(Brush.verticalGradient(frame.sky.map { it.color() }), alpha = frame.opacity)
        if (frame.glow > 0f) {
            val c = Offset(size.width * 0.5f, size.height * 1.04f)
            val rx = size.width * 0.72f
            val sun = frame.sun.color()
            val light = Brush.radialGradient(listOf(sun, sun.copy(alpha = 0f)), c, rx)
            scale(1f, size.height * 0.4f / rx, pivot = c) {
                drawCircle(light, rx, c, alpha = frame.glow)
            }
        }
    }
}

internal fun DrawScope.gild(frame: TwilightFrame, line: Path, gold: Ornament) {
    if (frame.gild <= 0f) return
    fun stroke(width: Float, alpha: Float, color: Color) =
        drawPath(line, color, alpha = frame.gild * alpha, style = Stroke(width * density, miter = 2f))
    stroke(6f, 0.07f, gold.flat)
    stroke(3f, 0.17f, gold.hi)
    stroke(1f, 0.86f, gold.hi)
}

internal fun Play.starLight(index: Int, y: Float, brightness: Float, brightest: Boolean): Float {
    val f = frame
    if (brightest) return f.star
    val height = y.coerceIn(0f, 1f) * f.stars.lastIndex
    val i = height.toInt().coerceAtMost(f.stars.lastIndex - 1)
    val local = f.stars[i] + (f.stars[i + 1] - f.stars[i]) * (height - i)
    val base = local.pow(1.35f - 0.7f * brightness)
    return if (brightness < 0.5f) base else base * (1f - f.shimmer * (0.5f + 0.5f * sin(elapsed * 0.002f + index * 2.4f)))
}
