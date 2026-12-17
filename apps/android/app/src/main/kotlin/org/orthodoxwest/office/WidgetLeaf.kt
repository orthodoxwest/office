package org.orthodoxwest.office

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BlendMode
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.os.Build
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.toArgb
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** The three footprints the Diurnal Leaf adapts to: 4×2 (default), 2×2, and 4×1. */
enum class WidgetShape { LEAF_4X2, COMPACT_2X2, STRIP_4X1 }

/** The day and hour the widget presents, shared by the painted ground, native TextViews, and TalkBack. */
data class WidgetData(
    val dateShort: String,
    val dateSpoken: String,
    val feastName: String,
    val feastAlias: String,
    val commemorations: List<String>,
    val penitential: List<String>,
    val octaveNote: String,
    val season: String,
    val color: String,
    val ornament: String,
    val firstClass: Boolean,
    val hour: String,
    val hourName: String,
    val prayLabel: String,
    val prayGloss: String,
    val prayDateIso: String,
    val period: Period,
    val prayed: Boolean,
    val settled: Boolean,
    val nextNote: String,
)

/**
 * Draws the painted ground of the Hybrid Diurnal Leaf widget into an ARGB_8888 bitmap clipped to
 * the widget's rounded corners: Nave limewash plaster or Apse night sky with margin stars, the
 * Ordo liturgical rail along the left edge, the consecration cross in the upper right, the single
 * hand-ruled terracotta divider, and the soft light pool behind an unprayed hour. All words and
 * inline ornaments sit above this ground in native RemoteViews TextViews and vector drawables so
 * they stay sharp at screen DPI and follow system accessibility settings.
 */
object WidgetLeaf {
    internal const val FOOT_4X2_DP = 46f
    internal const val FOOT_2X2_DP = 44f
    /** Matches the 65/35 LinearLayout weights in widget_leaf_4x1_body.xml so the vertical rule aligns at every width. */
    internal const val STRIP_DAY_SHARE = 0.65f

    fun shapeFor(widthDp: Float, heightDp: Float): WidgetShape = when {
        heightDp < 96f -> WidgetShape.STRIP_4X1
        widthDp < 220f -> WidgetShape.COMPACT_2X2
        else -> WidgetShape.LEAF_4X2
    }

    fun periodFor(hour: String): Period = when (hour) {
        "lauds", "prime" -> Period.MORNING
        "terce", "sext", "none" -> Period.DAY
        "vespers", "compline" -> Period.EVENING
        else -> Period.NIGHT
    }

    /** Renders the painted ground for `widthDp`×`heightDp` at `scale` px/dp into an ARGB_8888 bitmap clipped to the widget's corner radius. */
    fun renderGround(
        context: Context,
        data: WidgetData,
        widthDp: Float,
        heightDp: Float,
        dark: Boolean,
        scale: Float,
    ): Bitmap {
        val wDp = widthDp.coerceIn(110f, 560f)
        val hDp = heightDp.coerceIn(44f, 260f)
        val wPx = (wDp * scale).roundToInt().coerceAtLeast(1)
        val hPx = (hDp * scale).roundToInt().coerceAtLeast(1)
        val bitmap = Bitmap.createBitmap(wPx, hPx, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        val tokens = groundTokens(data, dark)

        // Clip to the launcher's rounded corner radius so corners stay cleanly rounded even on
        // pre-Android 12 launchers or software canvases, and use ARGB_8888 so Apse gradients never band.
        val rawDensity = context.resources.displayMetrics.density
        val density = if (rawDensity > 0f) rawDensity else 1f
        val radiusDp = min(context.resources.getDimension(R.dimen.widget_radius) / density, hDp / 2f)
        val rPx = radiusDp * scale
        val clip = Path().apply { addRoundRect(RectF(0f, 0f, wPx.toFloat(), hPx.toFloat()), rPx, rPx, Path.Direction.CW) }
        canvas.save()
        canvas.clipPath(clip)

        drawSurface(context, canvas, wPx.toFloat(), hPx.toFloat(), data, dark)

        when (shapeFor(wDp, hDp)) {
            WidgetShape.LEAF_4X2 -> draw4x2Ground(canvas, wDp, hDp, scale, data, dark, tokens)
            WidgetShape.COMPACT_2X2 -> draw2x2Ground(canvas, wDp, hDp, scale, data, dark, tokens)
            WidgetShape.STRIP_4X1 -> draw4x1Ground(canvas, wDp, hDp, scale, tokens)
        }
        canvas.restore()
        return bitmap
    }

    private data class GroundTokens(
        val orn: Ornament,
        val liningInk: Int,
        val railInk: Int,
        val poolInk: Int,
        val black: Boolean,
    )

    private fun groundTokens(data: WidgetData, dark: Boolean): GroundTokens {
        val base = if (dark) Apse else Nave
        val orn = ornament(base, data.ornament)
        val black = data.color == "black"
        val railColor = if (data.color == "white") {
            if (dark) Color(0xFFD8BC74) else Color(0xFFC9AC72)
        } else {
            dayColor(data.color, base)
        }
        val poolColor = when {
            black || data.prayed -> Color.Transparent
            dark -> Color(132, 160, 204).copy(alpha = 0.18f)
            else -> Ochre.copy(alpha = 0.24f)
        }
        return GroundTokens(
            orn = orn,
            liningInk = base.lining.toArgb(),
            railInk = railColor.copy(alpha = if (black) 0.65f else 0.92f).toArgb(),
            poolInk = poolColor.toArgb(),
            black = black,
        )
    }

    private fun drawSurface(context: Context, canvas: Canvas, w: Float, h: Float, data: WidgetData, dark: Boolean) {
        val rose = data.color == "rose"
        if (!dark) {
            canvas.drawColor(Nave.surface.toArgb())
            decodeTexture(context, R.drawable.panel_nave)?.let { tex ->
                drawCover(canvas, tex, w, h, Paint(Paint.FILTER_BITMAP_FLAG))
                tex.recycle()
            }
            if (rose) {
                val veil = Paint().apply {
                    shader = LinearGradient(
                        0f, 0f, 0f, h,
                        Color(255, 192, 252).copy(alpha = 0.08f).toArgb(),
                        Color(214, 128, 152).copy(alpha = 0.08f).toArgb(),
                        Shader.TileMode.CLAMP,
                    )
                }
                canvas.drawRect(0f, 0f, w, h, veil)
            }
            return
        }
        val ink = homeInk(Apse, rose = rose, settled = data.settled)
        val skyPaint = Paint(Paint.DITHER_FLAG).apply {
            shader = LinearGradient(
                0f, h * 0.08f, 0f, h * 0.92f,
                ink.skyDeep.toArgb(),
                ink.sky.toArgb(),
                Shader.TileMode.CLAMP,
            )
        }
        canvas.drawRect(0f, 0f, w, h, skyPaint)

        // Elliptical bottom glow toward the horizon, matching HomePaint's sky().
        val rx = 0.85f * w
        val ry = 0.60f * h
        if (rx > 0f && ry > 0f) {
            val glowPaint = Paint(Paint.DITHER_FLAG).apply {
                shader = RadialGradient(
                    w * 0.5f, h, rx,
                    intArrayOf(ink.skyLow.toArgb(), android.graphics.Color.TRANSPARENT),
                    floatArrayOf(0f, 0.75f),
                    Shader.TileMode.CLAMP,
                )
            }
            canvas.save()
            canvas.scale(1f, ry / rx, w * 0.5f, h)
            canvas.drawRect(0f, h - rx, w, h + rx, glowPaint)
            canvas.restore()
        }

        decodeTexture(context, R.drawable.sky_wash)?.let { wash ->
            val washPaint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.DITHER_FLAG).apply {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    blendMode = BlendMode.SOFT_LIGHT
                    alpha = (0.90f * 255f).roundToInt()
                } else {
                    xfermode = PorterDuffXfermode(PorterDuff.Mode.SCREEN)
                    alpha = (0.14f * 255f).roundToInt()
                }
            }
            drawCover(canvas, wash, w, h, washPaint, alignTop = true)
            wash.recycle()
        }
    }

    /** Downsample source plaster/wash JPEGs by 2× (still exceeds every widget ground size) to cut decode churn 4×. */
    private fun decodeTexture(context: Context, resId: Int): Bitmap? {
        val opts = BitmapFactory.Options().apply {
            inPreferredConfig = Bitmap.Config.ARGB_8888
            inSampleSize = 2
        }
        return runCatching { BitmapFactory.decodeResource(context.resources, resId, opts) }.getOrNull()
    }

    private fun drawCover(canvas: Canvas, bitmap: Bitmap, w: Float, h: Float, paint: Paint, alignTop: Boolean = false) {
        val bw = bitmap.width.toFloat()
        val bh = bitmap.height.toFloat()
        if (bw <= 0f || bh <= 0f) return
        val k = max(w / bw, h / bh)
        val dw = bw * k
        val dh = bh * k
        val left = (w - dw) / 2f
        val top = if (alignTop) 0f else (h - dh) / 2f
        canvas.drawBitmap(bitmap, null, RectF(left, top, left + dw, top + dh), paint)
    }

    private fun draw4x2Ground(
        canvas: Canvas,
        wDp: Float,
        hDp: Float,
        u: Float,
        data: WidgetData,
        dark: Boolean,
        tokens: GroundTokens,
    ) {
        val footH = FOOT_4X2_DP
        val crossSize = 18f
        val crossLeft = wDp - 16f - crossSize
        val crossTop = 14f
        if (dark) {
            val quietDay = wDp >= 290f && data.commemorations.isEmpty() && data.feastName.length < 24 && data.feastAlias.isEmpty()
            val textRight = if (quietDay) (wDp - 96f).coerceAtLeast(190f) else wDp - 44f
            val reserves = listOf(
                RectF(0f, 0f, 24f, hDp),
                RectF(22f, 24f, textRight, hDp - footH - 6f),
                RectF(crossLeft - 8f, crossTop - 6f, wDp, crossTop + crossSize + 8f),
                RectF(20f, hDp - footH - 4f, wDp - 10f, hDp),
            )
            drawStars(canvas, wDp, hDp, u, data, reserves, offsetX = 16f, offsetY = 32f)
        }
        drawRail(canvas, x = 12f, y = 18f, w = 3.5f, h = hDp - 36f, u = u, color = tokens.railInk)
        drawConsecrationCross(canvas, crossLeft, crossTop, crossSize, u, data, dark, tokens)
        val ruleY = hDp - footH
        drawRuledDivider(canvas, 25f, ruleY, wDp - 18f, ruleY, w = 1.0f, seed = 31, u = u, color = tokens.liningInk, alpha = 0.52f)
        drawLightPool(canvas, cxDp = 92f, cyDp = ruleY + (footH - 2f) / 2f, rxDp = 82f, ryDp = 16f, u = u, color = tokens.poolInk)
    }

    private fun draw2x2Ground(
        canvas: Canvas,
        wDp: Float,
        hDp: Float,
        u: Float,
        data: WidgetData,
        dark: Boolean,
        tokens: GroundTokens,
    ) {
        val footH = FOOT_2X2_DP
        val crossSize = 15f
        val crossLeft = wDp - 14f - crossSize
        val crossTop = 13f
        if (dark) {
            val textBottom = when {
                data.commemorations.isNotEmpty() && data.penitential.isNotEmpty() -> 100f
                data.commemorations.isNotEmpty() || data.penitential.isNotEmpty() -> 90f
                else -> 72f
            }.coerceAtMost(hDp - footH - 10f)
            val reserves = listOf(
                RectF(0f, 0f, 20f, hDp),
                RectF(18f, 10f, wDp, 32f),
                RectF(18f, 32f, wDp - 14f, textBottom),
                RectF(18f, hDp - footH - 4f, wDp - 8f, hDp),
            )
            // Offset the tile so delicate stars settle naturally in the open sky above the divider.
            drawStars(canvas, wDp, hDp, u, data, reserves, offsetX = 52f, offsetY = 124f)
        }
        drawRail(canvas, x = 11f, y = 18f, w = 3.0f, h = hDp - 36f, u = u, color = tokens.railInk)
        drawConsecrationCross(canvas, crossLeft, crossTop, crossSize, u, data, dark, tokens)
        val ruleY = hDp - footH
        drawRuledDivider(canvas, 22f, ruleY, wDp - 14f, ruleY, w = 0.9f, seed = 41, u = u, color = tokens.liningInk, alpha = 0.50f)
        drawLightPool(canvas, cxDp = 64f, cyDp = ruleY + (footH - 2f) / 2f, rxDp = 54f, ryDp = 14f, u = u, color = tokens.poolInk)
    }

    private fun draw4x1Ground(
        canvas: Canvas,
        wDp: Float,
        hDp: Float,
        u: Float,
        tokens: GroundTokens,
    ) {
        val dividerX = wDp * STRIP_DAY_SHARE
        val prayColW = wDp - dividerX
        val railX = if (wDp < 200f) 12f else 15f
        drawRail(canvas, x = railX, y = 14f, w = 3.2f, h = (hDp - 28f).coerceAtLeast(14f), u = u, color = tokens.railInk)
        drawRuledDivider(canvas, dividerX, 12f, dividerX, hDp - 12f, w = 0.9f, seed = 51, u = u, color = tokens.liningInk, alpha = 0.45f)
        drawLightPool(canvas, cxDp = dividerX + prayColW / 2f, cyDp = hDp / 2f, rxDp = prayColW * 0.42f, ryDp = 16f, u = u, color = tokens.poolInk)
    }

    /** Draws the Apse sky-tile stars in the open spaces clear of `reserves` (all coordinates in dp). */
    private fun drawStars(
        canvas: Canvas,
        wDp: Float,
        hDp: Float,
        u: Float,
        data: WidgetData,
        reserves: List<RectF>,
        offsetX: Float,
        offsetY: Float,
    ) {
        if (data.color == "black") return
        val catch = leafCatch(data.ornament)
        val starScale = if (data.firstClass) 1.14f else 0.92f
        val tileScale = 0.72f
        val tileSpan = SkyTile * tileScale
        val margin = 10f
        val leaf = Leaf(ornament(Apse, data.ornament))
        // Keep seasonal veils (Passiontide, Quiet, Eastertide) pure; warm only ordinary gold slightly.
        val stops = if (data.ornament.isEmpty()) {
            intArrayOf(
                mix(leaf.hi, Color(0xFFDFC496), 0.5f).toArgb(),
                mix(leaf.mid, Color(0xFFBA9B72), 0.5f).toArgb(),
                mix(leaf.lo, Color(0xFF8B6E4C), 0.5f).toArgb(),
            )
        } else {
            intArrayOf(leaf.hi.toArgb(), leaf.mid.toArgb(), leaf.lo.toArgb())
        }
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.FILL
            shader = RadialGradient(
                wDp * 0.5f * u,
                hDp * 0.62f * u,
                max(1f, wDp * 0.72f * u),
                stops,
                floatArrayOf(0f, 0.58f, 1f),
                Shader.TileMode.CLAMP,
            )
        }
        val path = Path()
        for (tx in listOf(0f, tileSpan)) {
            for (ty in listOf(0f, tileSpan)) {
                for (s in SkyTileField) {
                    val cx = s.x * tileSpan + tx - offsetX
                    val cy = s.y * tileSpan + ty - offsetY
                    val rr = s.r * tileScale * starScale
                    if (cx < margin || cx > wDp - margin || cy < margin || cy > hDp - margin) continue
                    if (reserves.any { cx + rr > it.left && cx - rr < it.right && cy + rr > it.top && cy - rr < it.bottom }) continue
                    path.reset()
                    val pts = s.outline
                    var i = 0
                    while (i < pts.size) {
                        val px = (cx + pts[i] * tileScale * starScale) * u
                        val py = (cy + pts[i + 1] * tileScale * starScale) * u
                        if (i == 0) path.moveTo(px, py) else path.lineTo(px, py)
                        i += 2
                    }
                    path.close()
                    val alpha = catch * if (data.firstClass) min(1f, s.leaf + 0.22f) else s.leaf * 0.82f
                    paint.alpha = (alpha.coerceIn(0f, 1f) * 255f).roundToInt()
                    canvas.drawPath(path, paint)
                }
            }
        }
    }

    private fun drawRail(canvas: Canvas, x: Float, y: Float, w: Float, h: Float, u: Float, color: Int) {
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.FILL
            this.color = color
        }
        val r = (w / 2f) * u
        canvas.drawRoundRect(RectF(x * u, y * u, (x + w) * u, (y + h) * u), r, r, paint)
    }

    private fun drawConsecrationCross(
        canvas: Canvas,
        leftDp: Float,
        topDp: Float,
        sizeDp: Float,
        u: Float,
        data: WidgetData,
        dark: Boolean,
        tokens: GroundTokens,
    ) {
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
        when {
            dark && tokens.black -> paint.color = Color(0xFFB0BAC4).copy(alpha = 0.70f).toArgb()
            data.firstClass -> {
                val colors = when {
                    dark && data.ornament.isEmpty() -> intArrayOf(
                        tokens.orn.hi.toArgb(),
                        Color(0xFFF6EBC9).toArgb(),
                        tokens.orn.flat.toArgb(),
                        tokens.orn.lo.toArgb(),
                    )
                    dark -> intArrayOf(
                        tokens.orn.hi.toArgb(),
                        mix(tokens.orn.hi, Color(0xFFF6EBC9), 0.28f).toArgb(),
                        tokens.orn.flat.toArgb(),
                        tokens.orn.lo.toArgb(),
                    )
                    data.ornament.isEmpty() -> intArrayOf(
                        Color(0xFFB98D3C).toArgb(),
                        Color(0xFFC89A3C).toArgb(),
                        Color(0xFF9A7328).toArgb(),
                        Color(0xFF735418).toArgb(),
                    )
                    else -> intArrayOf(
                        tokens.orn.hi.toArgb(),
                        mix(tokens.orn.hi, Color(0xFFF6EBC9), 0.22f).toArgb(),
                        tokens.orn.flat.toArgb(),
                        tokens.orn.lo.toArgb(),
                    )
                }
                paint.shader = LinearGradient(0f, 0f, 40f, 40f, colors, floatArrayOf(0.06f, 0.32f, 0.56f, 0.94f), Shader.TileMode.CLAMP)
            }
            else -> paint.color = tokens.liningInk
        }
        val k = (sizeDp * u) / 40f
        canvas.save()
        canvas.translate(leftDp * u, topDp * u)
        canvas.scale(k, k)
        canvas.drawPath(ConsecrationRing.asAndroidPath(), paint)
        canvas.drawPath(ConsecrationArms.asAndroidPath(), paint)
        canvas.restore()
    }

    private fun drawRuledDivider(canvas: Canvas, x1: Float, y1: Float, x2: Float, y2: Float, w: Float, seed: Int, u: Float, color: Int, alpha: Float) {
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.FILL
            this.color = color
            this.alpha = (alpha.coerceIn(0f, 1f) * 255f).roundToInt()
        }
        canvas.drawPath(ruledLine(x1 * u, y1 * u, x2 * u, y2 * u, w * u, seed, u).asAndroidPath(), paint)
    }

    private fun drawLightPool(canvas: Canvas, cxDp: Float, cyDp: Float, rxDp: Float, ryDp: Float, u: Float, color: Int) {
        if (android.graphics.Color.alpha(color) == 0 || rxDp <= 0f || ryDp <= 0f) return
        val cx = cxDp * u
        val cy = cyDp * u
        val rx = rxDp * u
        val ry = ryDp * u
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = RadialGradient(
                cx, cy, rx,
                intArrayOf(color, android.graphics.Color.TRANSPARENT),
                floatArrayOf(0f, 0.78f),
                Shader.TileMode.CLAMP,
            )
        }
        canvas.save()
        canvas.scale(1f, ry / rx, cx, cy)
        canvas.drawCircle(cx, cy, rx, paint)
        canvas.restore()
    }
}
