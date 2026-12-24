package org.orthodoxwest.office

import android.graphics.Paint
import android.graphics.Typeface
import android.util.LruCache
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.FirstBaseline
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.core.content.res.ResourcesCompat
import org.orthodoxwest.neuma.Chant
import org.orthodoxwest.neuma.ChantOptions
import org.orthodoxwest.neuma.Ink
import org.orthodoxwest.neuma.Item
import org.orthodoxwest.neuma.LayoutOptions
import org.orthodoxwest.neuma.LyricFont
import org.orthodoxwest.neuma.ModeCase
import org.orthodoxwest.neuma.Page
import org.orthodoxwest.neuma.PathCommand
import org.orthodoxwest.neuma.TextRole
import org.orthodoxwest.neuma.glyphOutline
import org.orthodoxwest.office.core.BlockView
import kotlin.math.roundToInt

/** Staff spaces per lyric em: neuma's default lyric size, as the web's render-html/src/chant.rs. */
private const val LYRIC_SPACES = 2.45f

/** The band above a numbered stanza's score for its number, in the verse's em (style.css's `.chant-stanza`). */
private const val NUMBER_BAND = 0.4f

/** Te lucis stanza 2's first line, in verse ems. */
private const val NORMAL_STAFF_TOP = 0.877045f

/**
 * How far a stanza's number stands above the score, in verse ems, when the staff starts
 * [NORMAL_STAFF_TOP] down: the web's `.chant-stanza-number` box rises 1.1 of its own ems (0.85 of
 * the verse's) and, at line-height 1, holds its baseline at Garamond's 0.71em ascent. Its baseline
 * thus stands 0.877 + 0.3315 = 1.2085 verse ems above the first staff line at any staff top.
 */
private const val NUMBER_ABOVE = 0.85f * (1.1f - 0.71f)

/**
 * A chant score (a `BlockKind.SCORE` block, with the Chant setting on): neuma engraves its GABC
 * at the column's width with its lyrics at the hymn's text size, as the web's chant.js lays it
 * out at its column's, and the staff takes a tint of the theme's lining, as the web's
 * `.chant-score` does. The score keeps to the hymn's measure, as the web's `.hymn-verses`. The
 * opening score carries its mode's figure over the initial, which neuma engraves in capitals,
 * and a whole hymn's stanzas after the first carry their number
 * (the marker), in the rubric's red above the score.
 */
@Composable
fun Score(block: BlockView, modifier: Modifier) {
    val p = LocalPalette.current
    val density = LocalDensity.current
    val lyric = with(density) { Type.verse.fontSize.toPx() }
    val ornament = LocalOrnament.current
    val faces = scoreFaces()
    val inks = remember(p, ornament) { ScoreInks.of(p, ornament) }
    val paint = remember { Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG) }
    Box(modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
        // A numbered stanza takes a band above it for its number (`NUMBER_BAND`, the web's
        // `.chant-stanza` margin), clear of the last stanza's words.
        val band = if (block.marker.isEmpty()) 0f else lyric * NUMBER_BAND
        BoxWithConstraints(Modifier.padding(top = with(density) { band.toDp() }).widthIn(max = HymnMax).fillMaxWidth()) {
            val width = constraints.maxWidth.toFloat()
            val page = remember(block.score, block.dropCap, block.phrases, width, lyric) {
                engrave(block.score, block.dropCap, block.phrases, width, lyric)
            }
            // A custos may reach past the measure: the whole score is fitted to the column.
            val fit = if (page.width > width) width / page.width else 1f
            Canvas(Modifier.fillMaxWidth().height(with(density) { (page.height * fit).toDp() })) {
                scale(fit, Offset.Zero) { drawScore(page, inks, faces, paint, fit) }
            }
            if (block.marker.isNotEmpty()) {
                val staffTop = page.firstStaffTop?.let { it * fit } ?: (NORMAL_STAFF_TOP * lyric)
                val baseline = (staffTop - (NORMAL_STAFF_TOP + NUMBER_ABOVE) * lyric).roundToInt()
                Text(
                    block.marker,
                    Modifier.layout { measurable, constraints ->
                        val number = measurable.measure(constraints)
                        layout(number.width, 0) { number.place(0, baseline - number[FirstBaseline]) }
                    },
                    style = Type.rubric.copy(color = p.rubric, fontSize = Type.verse.fontSize * 0.85f),
                )
            }
        }
    }
}

private data class PageKey(val gabc: String, val initial: Boolean, val phrases: Boolean, val width: Float, val lyric: Float)

// LazyColumn discards a row's remember state as the reader scrolls away.
private val pages = LruCache<PageKey, Page>(64)

/**
 * The score laid out `width` pixels wide with its lyrics `lyric` pixels high; the first stanza
 * alone takes the initial. Set as the web sets it (`page_options` in render-html's chant.rs):
 * lyrics measured in the app's own Garamond (the table the core sets, `LyricFont.CUSTOM`); a
 * hyphen between every two syllables; the initial half the Solesmes size and flush with the
 * margin, the mode's figure over it; the lyrics nearer their own staff than the next; the last
 * staff ending at the final bar; and a hymn's phrases each on a staff of their own.
 */
internal fun engrave(gabc: String, initial: Boolean, phrases: Boolean, width: Float, lyric: Float): Page {
    val key = PageKey(gabc, initial, phrases, width, lyric)
    pages.get(key)?.let { return it }
    return Chant(
        gabc,
        ChantOptions(
            initial = if (initial) 1 else 0,
            font = LyricFont.CUSTOM,
            everyHyphen = true,
            initialScale = 0.5f,
            initialMargin = 0f,
            shortLastStaff = true,
            phraseLines = phrases,
            lyricDrop = 2.6f,
            modeCase = ModeCase.UPPER,
        ),
    ).use { chant ->
        chant.layout(width, LayoutOptions(scale = lyric / LYRIC_SPACES)).use { it.page() }
    }.also { pages.put(key, it) }
}

/**
 * The theme's inks for a score, the web's `--chant-*` tokens (style.css): neumes and lyrics in
 * the text's ink, staves a tint of the lining (fainter on a night ground), the initial gilt as
 * every dropped initial is, the mode and rubric runs in the rubric's red.
 */
internal class ScoreInks(val note: Color, val text: Color, val staff: Color, val rubric: Color, val initial: Color) {
    companion object {
        fun of(p: Palette, ornament: Ornament) = ScoreInks(
            note = p.text,
            text = p.text,
            staff = mix(p.lining, p.bg, if (p.dark) 0.62f else 0.82f),
            rubric = p.rubric,
            // The painted caps' ink, so a bare hour's initial is muted as the web's --chant-initial.
            initial = ornament.cap,
        )
    }
}

internal class ScoreFaces(val regular: Typeface, val italic: Typeface)

@Composable
private fun scoreFaces(): ScoreFaces {
    val context = LocalContext.current
    return remember(context) {
        ScoreFaces(
            ResourcesCompat.getFont(context, R.font.eb_garamond_regular) ?: Typeface.SERIF,
            ResourcesCompat.getFont(context, R.font.eb_garamond_italic) ?: Typeface.create(Typeface.SERIF, Typeface.ITALIC),
        )
    }
}

/** Each glyph's outline, fetched once (neuma's path data, in the units an item's scale converts from). */
private val outlines = HashMap<Int, Path?>()

private fun outline(id: Int): Path? = synchronized(outlines) {
    outlines.getOrPut(id) {
        val commands = glyphOutline(id)?.commands ?: return@synchronized null
        Path().apply {
            for (command in commands) {
                when (command) {
                    is PathCommand.MoveTo -> moveTo(command.x, command.y)
                    is PathCommand.LineTo -> lineTo(command.x, command.y)
                    is PathCommand.CubicTo -> cubicTo(command.x1, command.y1, command.x2, command.y2, command.x, command.y)
                    PathCommand.Close -> close()
                }
            }
        }
    }
}

/**
 * neuma's display list in the theme's inks: glyphs and rectangles, then lyrics in EB Garamond with
 * ligatures off. Drawn at `fit` of its size: staff and ledger lines are snapped to whole device
 * pixels, so every line of a staff is as crisp and as heavy as the others.
 */
internal fun DrawScope.drawScore(page: Page, inks: ScoreInks, faces: ScoreFaces, paint: Paint, fit: Float) {
    fun ink(role: Ink) = if (role == Ink.STAFF || role == Ink.LEDGER) inks.staff else inks.note
    for (item in page.items) {
        when (item) {
            is Item.Glyph -> outline(item.glyph)?.let { path ->
                translate(item.x, item.y) { scale(item.scale, Offset.Zero) { drawPath(path, ink(item.role)) } }
            }
            is Item.Rect -> if (item.role == Ink.STAFF || item.role == Ink.LEDGER) {
                val top = Math.round(item.y * fit) / fit
                val height = maxOf(1, Math.round(item.h * fit)) / fit
                drawRect(inks.staff, Offset(item.x, top), Size(item.w, height))
            } else {
                drawRect(ink(item.role), Offset(item.x, item.y), Size(item.w, item.h))
            }
            is Item.Text -> drawIntoCanvas { canvas ->
                var x = item.x
                for (run in item.runs) {
                    paint.typeface = if (run.italic) faces.italic else faces.regular
                    paint.isFakeBoldText = run.bold
                    paint.isUnderlineText = run.underline
                    paint.textSize = item.size
                    paint.fontFeatureSettings = if (run.smallCaps) "'liga' 0, 'smcp' 1" else "'liga' 0"
                    paint.color = when {
                        item.role == TextRole.INITIAL -> inks.initial
                        run.rubric || item.role == TextRole.RUBRIC || item.role == TextRole.ANNOTATION -> inks.rubric
                        else -> inks.text
                    }.toArgb()
                    canvas.nativeCanvas.drawText(run.text, x, item.baseline, paint)
                    x += paint.measureText(run.text)
                }
            }
        }
    }
}
