package org.orthodoxwest.office

import android.app.UiModeManager
import android.graphics.Bitmap
import android.graphics.Matrix
import android.graphics.RadialGradient
import android.graphics.Shader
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
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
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
import kotlin.math.exp
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import org.orthodoxwest.office.core.CrownRgb
import org.orthodoxwest.office.core.TwilightFrame
import org.orthodoxwest.office.core.afterCrownTap
import org.orthodoxwest.office.core.twilightClouds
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
    var clouds by mutableStateOf<ImageBitmap?>(null)
        private set
    private var cloudAt: Float? = null

    fun showClouds(image: ImageBitmap) {
        // A late worker may finish at the end of a stalled frame. Start on the next tick.
        cloudAt = if (elapsed == 0f) 0f else null
        clouds = image
    }

    // Normally ready during the clear opening. A rush mustn't accelerate a late fade.
    val cloudOpacity: Float
        get() {
            val at = cloudAt ?: return 0f
            val ready = (((rushAt ?: wall) / scale - at) / 400f).coerceIn(0f, 1f)
            return frame.clouds * ready * ready * (3f - 2f * ready)
        }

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
        if (cloudAt == null && clouds != null) cloudAt = elapsed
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
    private var cloud: Pair<UInt, Deferred<ImageBitmap>>? = null

    // Keep only the selected day's image, including work still in flight on a tap back.
    internal fun cloudFor(seed: UInt): Deferred<ImageBitmap> {
        cloud?.takeIf { it.first == seed }?.let { return it.second }
        val image = scope.async(Dispatchers.Default) { cloudImage(seed) }
        cloud = seed to image
        return image
    }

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
        // A deliberate tap requests the entire sky even when system animations
        // are disabled. Preserve positive animation scales and the menu's rules.
        val scale = animationScale().takeIf { it > 0f } ?: 1f
        if (preferPlain() || h == null || h.black || h.picking || h.tapBox.isEmpty || rootSize == IntSize.Zero) {
            plain(next)
            return
        }
        save(next)
        val p = Play(next, next.dark(deviceDark), h, scale)
        play = p
        val image = cloudFor(p.frame.seed)
        job = scope.launch {
            // A cut cancels this delivery without cancelling the cached work.
            launch { p.showClouds(image.await()) }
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
    val base = mix(Color(0xFF1A1120), Color(0xFFFFF9EA), darkInk)
    return mix(Color(0xFFEDBD78), base, 0.41f * 4f * darkInk * (1f - darkInk)).copy(alpha = strength)
}

internal fun TwilightFrame.inkShadow(sky: Boolean): Float {
    val darkInk = if (sky) archInk else ink
    val c = 2f * darkInk - 1f
    return 0.77f * (1f - c * c * c * c)
}

@Composable
internal fun Modifier.crownInk(sky: Boolean = false): Modifier {
    val p = LocalCrownStage.current?.play ?: return this
    val night = LocalPalette.current.dark
    val shadow by remember(p, sky) { derivedStateOf { p.frame.inkShadow(sky) } }
    return drawWithCache {
        val bounds = Rect(Offset.Zero, size)
        val impression = Paint().apply { colorFilter = ColorFilter.tint(Color(0xFF140C19), BlendMode.SrcIn) }
        onDrawWithContent {
            // Only while the ink crosses the middle greys, draw its existing layer again
            // just under the type. Keep the impression outside the tint and text layout.
            val opacity = shadow
            if (opacity > 0f) {
                impression.alpha = opacity
                translate(top = density * 0.78f) {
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

/** Convert straight-alpha RGBA to Android's packed ARGB on the worker. */
private fun cloudImage(seed: UInt): ImageBitmap {
    val map = twilightClouds(seed)
    val bytes = map.rgba
    val w = map.width.toInt()
    val h = map.height.toInt()
    fun channel(i: Int) = bytes[i].toInt() and 255
    val pixels = IntArray(w * h) { n ->
        val i = 4 * n
        (channel(i + 3) shl 24) or (channel(i) shl 16) or (channel(i + 1) shl 8) or channel(i + 2)
    }
    return Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888).asImageBitmap()
}

internal val Play.sunX: Float
    get() = frame.origin + (if (dusk) -1 else 1) * (frame.rise - 0.5f) * 0.1f

/** The radii are independent fractions of the painting surface. */
private fun DrawScope.pool(
    x: Float, y: Float, rx: Float, ry: Float, color: Color, alpha: Float = 1f,
    middle: Pair<Float, Color>? = null, blend: BlendMode = BlendMode.SrcOver,
) {
    if (alpha <= 0f || size.isEmpty()) return
    val c = Offset(size.width * x, size.height * y)
    val radius = rx * size.width
    val edge = color.copy(alpha = 0f)
    val brush = if (middle == null) Brush.radialGradient(listOf(color, edge), c, radius)
    else Brush.radialGradient(0f to color, middle, 1f to edge, center = c, radius = radius)
    scale(1f, size.height * ry / radius, pivot = c) { drawCircle(brush, radius, c, alpha = alpha, blendMode = blend) }
}

internal fun DrawScope.twilight(play: Play, head: Path) {
    val f = play.frame
    val x = play.sunX
    val hot = if (play.dusk) Color(0xFFFFDB84) else Color(0xFFFFE7AC)
    val warm = if (play.dusk) Color(0xFFFA7741) else Color(0xFFFFAC79)
    val cold = if (play.dusk) Color(0xFF2C2552) else Color(0xFF213871)
    val pearl = if (play.dusk) Color(0xFFFFF9BF) else Color(0xFFFFFDE4)
    clipPath(head) {
        if (f.opacity > 0f) drawRect(Brush.verticalGradient(f.sky.map { it.color() }), alpha = f.opacity)
        pool(1f - x, 0.23f, 0.87f, 1.15f, cold, f.opacity * f.glow * 0.26f)
        val clouds = play.clouds
        val cloudOpacity = play.cloudOpacity
        if (clouds != null && cloudOpacity > 0f) {
            val shift = (if (play.dusk) -4f else 4f) * density * (f.rise - 0.5f)
            val width = size.width * 1.02f
            translate(shift - 0.01f * size.width) {
                drawImage(clouds, dstSize = IntSize(width.roundToInt(), size.height.roundToInt()), alpha = cloudOpacity)
            }
        }
        // Apply opacity once to the pair of washes so they don't form a bright seam.
        val area = Rect(Offset.Zero, size)
        if (f.glow > 0f) {
            val paint = Paint().apply { alpha = f.glow * if (play.dusk) 0.74f else 0.63f }
            drawContext.canvas.withSaveLayer(area, paint) {
                pool(x, 1.06f, 0.76f * f.halo, 0.6f, warm)
                pool(x, 1.17f - 0.33f * f.rise, 0.34f * f.halo, 0.21f, hot)
            }
        }
        if (f.horizon > 0f) {
            drawContext.canvas.withSaveLayer(area, Paint().apply { alpha = f.horizon }) {
                pool(x, 1.04f, 0.51f, 0.11f, hot)
                pool(x, 1.02f, 0.12f + 0.11f * f.rise, 0.065f, pearl)
            }
        }
    }
}

internal fun DrawScope.crownReflection(play: Play) {
    val f = play.frame
    if (f.reflection <= 0f) return
    val right = f.origin > 0.5f
    // Softlight falls back to SrcOver on pre-Q devices. Use a low opacity there.
    val paint = Paint().apply {
        blendMode = BlendMode.Softlight
        alpha = f.reflection * if (Build.VERSION.SDK_INT >= 29) 1f else 0.14f
    }
    drawContext.canvas.withSaveLayer(Rect(Offset.Zero, size), paint) {
        // Project the screen corners onto the web's fixed 122° / 238° axis.
        val half = (0.8480481f * size.width + 0.5299193f * size.height) / 2f
        val axis = Offset(if (right) -0.8480481f else 0.8480481f, 0.5299193f) * half
        drawRect(Brush.linearGradient(
            0.26f to Color.Transparent, 0.43f to Color(0x8AFFE2A6), 0.57f to Color.Transparent,
            0.74f to Color(0x6B1E264E), 0.94f to Color.Transparent,
            start = center - axis, end = center + axis,
        ))
        pool(0.5f + (play.sunX - 0.5f) * 1.8f, 0.55f + 0.42f * f.rise, 0.58f, 0.47f, Color(0xFFFFD994),
            middle = 0.45f to Color(0xA1F79E49))
    }
}

internal fun DrawScope.crownBand(play: Play) {
    clipRect {
        pool(play.sunX, -0.2f, 0.42f, 2f, Color(0xFFFFCE75), play.frame.gild * (0.2f / 0.94f), blend = BlendMode.Screen)
    }
}

internal fun DrawScope.crownGlint(f: TwilightFrame) {
    if (f.glint <= 0f || size.isEmpty()) return
    // consecrationCross scales the brush along with its 40-unit paths.
    val center = Offset((if (f.origin > 0.5f) 0.89f else 0.11f) * 40f, (1.21f - 1.31f * f.rise) * 40f)
    val brush = Brush.radialGradient(
        0f to Color(0xFFFFFBE1), 0.37f to Color(0xFFFFDC88), 0.72f to Color(0xFFD0913E), 1f to Color(0xFFAD622C),
        center = center, radius = 40f * 0.94f,
    )
    consecrationCross(Color(0xFFFFDC88), brush = brush, alpha = f.glint)
}

internal fun DrawScope.gild(play: Play, line: Path, gold: Ornament) {
    val f = play.frame
    if (f.gild <= 0f || size.isEmpty()) return
    fun stroke(width: Float, alpha: Float, color: Color) =
        drawPath(line, color, alpha = f.gild * alpha, style = Stroke(width * density, miter = 2f))
    stroke(6f, 0.07f, gold.flat)
    stroke(3f, 0.17f, gold.hi)
    // Scale only the shader. The moulding stays one dp wide on a wide tablet.
    val x = play.sunX * size.width
    val y = (1.05f - 0.92f * f.rise) * size.height
    val radius = size.width * 0.67f
    val leaf = ShaderBrush(RadialGradient(
        x, y, radius, intArrayOf(0xFFFFFFDF.toInt(), 0xFFFFE696.toInt(), 0xFFE8A557.toInt(), 0x47D48A41),
        floatArrayOf(0.05f, 0.43f, 0.76f, 1f), Shader.TileMode.CLAMP,
    ).apply { setLocalMatrix(Matrix().apply { setScale(1f, size.height * 0.45f / radius, x, y) }) })
    drawPath(line, leaf, alpha = f.gild, style = Stroke(density, miter = 2f))
}

internal fun Play.starLight(index: Int, y: Float, brightness: Float, brightest: Boolean, x: Float): Float {
    val f = frame
    if (brightest) return f.star
    val height = y.coerceIn(0f, 1f) * f.stars.lastIndex
    val i = height.toInt().coerceAtMost(f.stars.lastIndex - 1)
    val local = f.stars[i] + (f.stars[i + 1] - f.stars[i]) * (height - i)
    val base = local.pow(1.35f - 0.7f * brightness)
    val alpha = if (brightness < 0.5f) base else base * (1f - f.shimmer * (0.5f + 0.5f * sin(f.skyMs * 0.002f + index * 2.4f)))
    val dx = x - f.origin
    return alpha * (1f - 0.43f * exp(-4f * dx * dx) * 4f * alpha * (1f - alpha))
}
