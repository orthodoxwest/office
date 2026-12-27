package org.orthodoxwest.office

import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Typeface
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFontFamilyResolver
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.ParagraphStyle
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.BaselineShift
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextIndent
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.core.content.res.ResourcesCompat
import org.orthodoxwest.office.core.BlockKind
import org.orthodoxwest.office.core.BlockView
import org.orthodoxwest.office.core.RunStyle
import org.orthodoxwest.office.core.SectionView
import org.orthodoxwest.office.core.Space
import org.orthodoxwest.office.core.spaceLines
import org.orthodoxwest.office.core.capHeight
import org.orthodoxwest.office.core.initialFit
import org.orthodoxwest.office.core.initialProfileEm
import org.orthodoxwest.office.core.initialSize
import org.orthodoxwest.office.core.raisedInitialGap
import org.orthodoxwest.office.core.raisedInitialSize
import kotlin.math.roundToInt

/** The verse gutter (`--verse-gutter`, 1.8rem): verse numbers and ℣/℟ sit in it, text beyond it. */
val VerseGutter: Dp = 28.8.dp

/** The ℣/℟ column and the space after it (the web's `.sigil`, 1.4rem + 0.4rem): together the verse gutter. */
private val SigilGap: Dp = 6.4.dp
private val SigilColumn: Dp = VerseGutter - SigilGap

/** How far "All:" may hang into the page's margin (`.sigil-all`, 2.25rem less ℣'s 1.4rem). */
private val AllHang: Dp = 13.6.dp

/**
 * A sigil set right-aligned in its column. A mark wider than the column hangs up to `hang` into
 * the margin before it; only beyond that (a large system font) does the column widen, so the
 * mark never wraps or leaves the page.
 */
private fun Modifier.sigilColumn(hang: Dp): Modifier = layout { measurable, constraints ->
    val mark = measurable.measure(constraints.copy(minWidth = 0))
    val width = maxOf(SigilColumn.roundToPx(), mark.width - hang.roundToPx())
    layout(width, mark.height) { mark.place(width - mark.width, 0) }
}

/** Latin within a small-caps label is set in lower case italic, as the web's `.psalm-incipit`. */
private const val NO_SMALL_CAPS = "'smcp' 0, 'c2sc' 0, lnum"

/**
 * A page's own leading for its blocks' prose, as a multiple of the type's size; null keeps the
 * hour's. A hymn's and a psalm's lines keep theirs (the feast page's `.feast-text`, iOS's
 * `BlockSet.leading`).
 */
val LocalProseLeading = staticCompositionLocalOf<Float?> { null }

/** The prayer's body line, the unit of the hour's rhythm, at this density and text size. */
fun Density.bodyLine(): Dp = Type.body.lineHeight.toDp()

/**
 * A step of the hour's rhythm (`render_blocks::Space`, as the web's `--space-*`) sized by the body
 * line, so the space between blocks grows with the reader's text.
 */
fun Space.of(line: Dp): Dp = line * spaceLines(this)

/**
 * One block of a composed hour, styled after the web's classes for the same text. A hymn's
 * stanzas and rubrics are set in `column`, the width of the hymn's longest line (see [hymnColumns]). A
 * heading with `cross` stands under a small painted cross, between the office's parts.
 */
@Composable
fun Block(block: BlockView, modifier: Modifier = Modifier, column: Dp? = null, cross: Boolean = false) {
    // One stop for a screen reader, in words (spoken): the drawn initial and gutter marks are for the eye.
    // A rubric's glossed terms ("secretly") and the one whose note is open; TalkBack opens a
    // note from the block's actions, as the drawn hairline is for the eye.
    val glossed = glosses(block)
    var open by remember(block) { mutableStateOf<Int?>(null) }
    val m = if (block.kind == BlockKind.GAP) modifier else modifier.clearAndSetSemantics {
        contentDescription = spoken(block)
        if (
            block.kind == BlockKind.HEADING ||
            block.kind == BlockKind.COMMEMORATION_HEADING ||
            block.kind == BlockKind.ITEM_LABEL ||
            block.kind == BlockKind.CANTICLE_SECTION
        ) {
            heading()
        }
        if (glossed.isNotEmpty()) {
            customActions = glossed.map { (i, gloss) -> CustomAccessibilityAction(explain(gloss)) { open = i; true } }
        }
    }
    @Composable
    fun rubricText(modifier: Modifier, style: TextStyle) {
        if (glossed.isEmpty()) Text(runs(block), modifier, style = style)
        else GlossedText(runs(block), block, open, { open = it }, modifier, style)
    }
    // A verse's or the Gloria Patri's words: a posture cue among them ("Bow.") answers a tap, as on the web.
    @Composable
    fun verseText(modifier: Modifier, style: TextStyle) = rubricText(modifier, style)
    val p = LocalPalette.current
    // A page's own leading for prose; a stanza's, a verse's and the Gloria Patri's lines keep theirs.
    val leading = LocalProseLeading.current
    fun TextStyle.led(): TextStyle = if (leading == null) this else copy(lineHeight = (fontSize.value * leading).sp)
    val text = Type.body.copy(color = p.text).led()
    val rubric = Type.rubric.led()
    val verse = Type.verse.copy(color = p.text)
    when (block.kind) {
        // A source's blank line: its space is the block's own, above it.
        BlockKind.GAP -> Spacer(m)
        // Tituli, as painted in red ochre on the limewash (gilt on the Apse night), clear of the rubrics' red.
        BlockKind.HEADING, BlockKind.COMMEMORATION_HEADING -> Column(m.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            if (cross) PaintedCross(Modifier.padding(bottom = Space.BIND.of(LocalDensity.current.bodyLine())).size(9.92.dp))
            val style = (if (block.kind == BlockKind.COMMEMORATION_HEADING) Type.commemorationName else Type.heading).led().copy(color = p.titulus)
            if (glossed.isEmpty()) Text(runs(block), Modifier.fillMaxWidth(), style = style)
            else GlossedText(runs(block), block, open, { open = it }, Modifier.fillMaxWidth(), style)
        }
        BlockKind.ITEM_LABEL -> ItemLabel(block, glossed.isNotEmpty(), open, { open = it }, m.fillMaxWidth(), Type.itemLabel.copy(color = p.titulus))
        BlockKind.LATIN_TITLE, BlockKind.CANTICLE_SECTION -> rubricText(
            m.fillMaxWidth(),
            text.copy(color = p.muted, fontStyle = FontStyle.Italic, textAlign = TextAlign.Center),
        )
        BlockKind.CHAPTER_REF, BlockKind.SCRIPTURE_REF -> Text(runs(block), m.fillMaxWidth(), style = Type.reference.led().copy(color = p.rubric))
        BlockKind.RUBRIC -> rubricText(m.fillMaxWidth(), rubric.copy(color = p.rubric))
        // Under the antiphon's words, past its "Ant." (the antiphon's hanging indent, which scales with text).
        BlockKind.ANTIPHON_NOTE -> rubricText(
            m.fillMaxWidth().padding(start = with(LocalDensity.current) { 21.6.sp.toDp() }),
            rubric.copy(color = p.rubric),
        )
        // Under an announcement, centred beneath its words.
        BlockKind.ANNOUNCEMENT_NOTE -> rubricText(
            m.fillMaxWidth().padding(horizontal = 4.dp),
            rubric.copy(color = p.rubric, textAlign = TextAlign.Center),
        )
        BlockKind.SPEAKER -> Text(runs(block), m.fillMaxWidth(), style = Type.speaker.copy(color = p.rubric))
        // The invitatory's repeats carry no "Ant.": each opens where "Ant." stands, out from the
        // strophes' edge, and a wrap hangs as the antiphon's does (the web's `.antiphon-repeat`).
        BlockKind.ANTIPHON if block.marker.isEmpty() ->
            Text(runs(block), m.fillMaxWidth(), style = text.copy(textIndent = TextIndent(restLine = 21.6.sp)))
        // Body antiphons hang left: the sigil opens the line, wrapped lines clear it. An announcement's
        // opening words stand centred over the psalm's label, as the web's `.antiphon-announce`.
        BlockKind.ANTIPHON, BlockKind.ANNOUNCED_ANTIPHON -> {
            val antText = buildAnnotatedString {
                if (block.markerGloss != null) pushStringAnnotation(GLOSS, "-1")
                withStyle(SpanStyle(color = p.titulus, fontFeatureSettings = ALL_SMALL_CAPS, letterSpacing = 1.4.sp)) { append(block.marker) }
                if (block.markerGloss != null) pop()
                append(" ")
                append(runs(block))
            }
            val antStyle = if (block.kind == BlockKind.ANNOUNCED_ANTIPHON) {
                text.copy(textAlign = TextAlign.Center)
            } else {
                text.copy(textIndent = TextIndent(restLine = 21.6.sp))
            }
            if (glossed.isEmpty()) Text(antText, m.fillMaxWidth(), style = antStyle)
            else GlossedText(antText, block, open, { open = it }, m.fillMaxWidth(), antStyle)
        }
        BlockKind.VERSE -> when {
            block.dropCap -> Opening(block, verse, m, textStart = VerseGutter, gloss = if (glossed.isEmpty()) null else (open to { open = it }))
            block.marker.isEmpty() -> verseText(m.fillMaxWidth().padding(start = VerseGutter), verse)
            else -> Row(m.fillMaxWidth()) {
                Text(
                    block.marker,
                    Modifier.widthIn(min = VerseGutter).padding(end = 8.dp).alignByBaseline(),
                    softWrap = false,
                    style = Type.verseNumber.copy(color = p.muted),
                )
                verseText(Modifier.alignByBaseline(), verse)
            }
        }
        // The Gloria Patri keeps the verses' edge; each line's wrap steps in (the web's `.source-line`, 1.1rem).
        BlockKind.GLORIA_PATRI -> verseText(
            m.fillMaxWidth().padding(start = VerseGutter),
            verse.copy(textIndent = TextIndent(restLine = 17.6.sp)),
        )
        BlockKind.VERSICLE, BlockKind.RESPONSE, BlockKind.ALL -> when {
            block.dropCap -> Opening(block, text, m, textStart = 0.dp, raised = true)
            block.marker.isEmpty() -> Text(runs(block), m.fillMaxWidth(), style = text)
            else -> Row(m.fillMaxWidth()) {
                // "All:" hangs its extra width into the page gutter, keeping its words on that edge.
                val hang = if (block.kind == BlockKind.ALL) AllHang else 0.dp
                Text(block.marker, Modifier.sigilColumn(hang).alignByBaseline(), softWrap = false, style = text.copy(color = p.rubric))
                Spacer(Modifier.width(SigilGap))
                Text(runs(block), Modifier.alignByBaseline(), style = text)
            }
        }
        // "Blessing." run in before its words in the rubrics' small red, as the Monastic Diurnal
        // prints it (p. 147), the words on the edge the ℣/℟ lines' words share (`.blessing-line`).
        BlockKind.BLESSING -> Text(
            buildAnnotatedString {
                withStyle(SpanStyle(color = p.rubric, fontSize = 0.9.em)) { append(block.marker) }
                append(" ")
                append(runs(block))
            },
            m.fillMaxWidth().padding(start = VerseGutter),
            style = text,
        )
        // The hymn's column, centred: the rag balanced by an equal indent on the left, as the
        // web's fit-content `.hymn-verses`. A wrapped line hangs beneath its own start (`.hymn-line`, 1.1rem).
        BlockKind.STANZA -> Box(m.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
            val style = verse.copy(textIndent = TextIndent(restLine = 17.6.sp))
            val inColumn = if (column != null) Modifier.width(column) else Modifier
            if (block.dropCap) Opening(block, style, inColumn, textStart = 0.dp) else Text(runs(block), inColumn.fillMaxWidth(), style = style)
        }
        // A rubric among the stanzas, centred in the hymn's column.
        BlockKind.HYMN_RUBRIC -> Box(m.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
            val inColumn = if (column != null) Modifier.width(column) else Modifier
            Text(runs(block), inColumn.fillMaxWidth(), style = rubric.copy(color = p.rubric, textAlign = TextAlign.Center))
        }
        // A prose opening (a chapter, a collect, the Our Father) turns over below its initial at the
        // edge its ℟'s words share, the initial hung in the gutter, as a psalm's first verse does.
        BlockKind.PARAGRAPH -> {
            if (block.dropCap) Opening(block, text, m, textStart = VerseGutter) else Text(runs(block), m.fillMaxWidth(), style = text)
        }
        BlockKind.SCORE -> Score(block, m)
        // A sung line's wrap hangs beneath its own start (`.chant-line`, 1.2rem).
        BlockKind.CHANT_LINE -> {
            val chant = text.copy(textIndent = TextIndent(restLine = 19.2.sp))
            if (block.dropCap) Opening(block, chant, m, textStart = 0.dp) else Text(runs(block), m.fillMaxWidth(), style = chant)
        }
    }
}

/**
 * An opening with its initial, set as the web's adaptive initial sets it. A painted capital two
 * lines deep stands beside the text as it wraps; a short responsory, or prose that fits on its
 * line, takes a smaller capital raised on that line; a psalm keeps its full capital, raised over
 * a single line (elevated), and may break after its mediant rather than leave a stub of a second
 * line (divided). Hymns and the Marian antiphon always drop. The rest of the first word, or the
 * next word after a lone O or I, turns to small caps as the eye leaves the capital. The capital
 * stands at the measure's edge (a psalm's and prose's hang into the verse gutter); `textStart`
 * places the lines that run on below it, and a raised capital's line stands at the measure's edge.
 * A line that turns over below the capital keeps its style's hanging indent (a hymn's, a sung line's).
 */
@Composable
internal fun Opening(
    block: BlockView,
    style: TextStyle,
    modifier: Modifier,
    textStart: Dp,
    raised: Boolean = false,
    // The open note and its setter, where the opening's words carry a gloss (a psalm's "Sit." at its
    // first mediant): its lines then answer a tap on the cue, as the other verses' do.
    gloss: Pair<Int?, (Int?) -> Unit>? = null,
) {
    @Composable
    fun Words(text: AnnotatedString, modifier: Modifier, style: TextStyle) {
        if (gloss == null) Text(text, modifier, style = style)
        else GlossedText(text, block, gloss.first, gloss.second, modifier, style)
    }
    val (letter, rest) = splitInitial(block, runs(block))
    if (letter == null) {
        Words(rest, modifier.fillMaxWidth().padding(start = textStart), style)
        return
    }
    val ochre = LocalOrnament.current.cap
    val density = LocalDensity.current
    // Flat ochre, as a painter laid it, with a hint of the brush's edge 1dp below; it goes quiet,
    // veils and brightens with the season's gilding, and a bare hour sets it in the muted ink.
    fun DrawScope.initial(letter: TextLayoutResult) {
        drawText(letter, color = ochre.copy(alpha = 0.3f), topLeft = Offset(0f, 1.dp.toPx()))
        drawText(letter, color = ochre)
    }
    val measurer = rememberTextMeasurer()
    val face = garamond()
    val plain = style.copy(textIndent = null)
    // Raised, the capital is a letter of its line: 1.65 times the text, its line's height unchanged.
    val fit = initialFit(letter)
    val raisedText = with(density) {
        buildAnnotatedString {
            val shadow = Shadow(ochre.copy(alpha = 0.3f), Offset(0f, 1.dp.toPx()), 0f)
            val after = raisedInitialGap() + fit.raisedTuck / raisedInitialSize()
            withStyle(SpanStyle(color = ochre, fontSize = raisedInitialSize().em, letterSpacing = after.em, shadow = shadow)) { append(letter) }
            append(rest)
        }
    }
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val width = constraints.maxWidth
        val start = with(density) { textStart.toPx() }
        val cap = remember(letter, plain, density, face) { dropCap(letter, plain, measurer, density, face) }
        // The lines beside the capital start at its fitted edge, the first line's opening word tucked
        // in or out from there; the nearer of the two is the column's edge.
        val (line1, line2) = cap.lines(start)
        val besideStart = minOf(line1, line2)
        val (firstIndent, restIndent) = with(density) { (line1 - besideStart).toSp() to (line2 - besideStart).toSp() }
        // The first line's indent holds to the first line only: a line after a forced break (a hymn's
        // next metrical line, a divided psalm's second half) starts as the second line does.
        fun indented(text: AnnotatedString): AnnotatedString = buildAnnotatedString {
            val nl = text.text.indexOf('\n')
            withStyle(ParagraphStyle(textIndent = TextIndent(firstIndent, restIndent))) { append(if (nl < 0) text else text.subSequence(0, nl)) }
            if (nl >= 0) withStyle(ParagraphStyle(textIndent = TextIndent(restIndent, restIndent))) { append(text.subSequence(nl + 1, text.length)) }
        }
        // Over a single line, the capital rises above it: the text starts at its lower contour, untucked.
        val elevatedStyle = with(density) { plain.copy(textIndent = TextIndent(firstLine = (maxOf(cap.edge, start) - start).toSp())) }
        // A line beside a dropped capital starts with its word, as CSS drops a space at a line's start
        // (after a lone O); a raised capital keeps the space, sharing its line.
        val body = rest.withoutLeadingSpace()
        val setting = remember(body, raisedText, firstIndent, restIndent, elevatedStyle, width, besideStart, raised, block.kind) {
            fun beside(text: AnnotatedString) =
                measurer.measure(indented(text), plain, constraints = Constraints(maxWidth = (width - besideStart.toInt()).coerceAtLeast(1)))
            val natural = beside(body)
            val divided = divideAtMediant(body)?.let { it to beside(it) }
            val psalm = block.kind == BlockKind.VERSE
            when {
                raised -> OpeningSetting.Raised
                psalm && natural.lineCount < 2 -> {
                    val elevated = measurer.measure(body, elevatedStyle, constraints = Constraints(maxWidth = (width - start.toInt()).coerceAtLeast(1)))
                    // Raising can widen the line past the measure: two whole half-verses beside a
                    // dropped capital are then better than a new short tail.
                    if (elevated.lineCount > 1 && divided != null && divided.second.lineCount == 2) {
                        OpeningSetting.Dropped(divided.first, divided.second)
                    } else {
                        OpeningSetting.Elevated(elevated)
                    }
                }
                // A one- or two-word tail under less than 30% of the first line: break at the mediant
                // instead, if that keeps two lines and clearly balances them.
                psalm && divided != null && natural.lineCount == 2 && words(natural, body, 1) <= 2 &&
                    lineWidth(natural, 1) < lineWidth(natural, 0) * 0.3f &&
                    divided.second.lineCount == 2 && balance(divided.second) > balance(natural) + 0.15f ->
                    OpeningSetting.Dropped(divided.first, divided.second)
                block.kind == BlockKind.PARAGRAPH &&
                    measurer.measure(raisedText, plain, constraints = Constraints(maxWidth = width.coerceAtLeast(1))).lineCount < 2 ->
                    OpeningSetting.Raised
                else -> OpeningSetting.Dropped(body, natural)
            }
        }
        when (setting) {
            OpeningSetting.Raised -> Words(raisedText, Modifier.fillMaxWidth(), plain)
            is OpeningSetting.Elevated -> {
                // One line pitch above the text, into which the capital rises; its ink top meets the
                // cap height of that empty line, its foot the text's baseline.
                val capTop = setting.layout.firstBaseline + cap.drop - cap.glyph.firstBaseline
                Column(Modifier.drawBehind { translate(cap.left, capTop) { initial(cap.glyph) } }) {
                    Spacer(Modifier.height(with(density) { style.lineHeight.toDp() }))
                    Words(body, Modifier.padding(start = textStart), elevatedStyle)
                }
            }
            is OpeningSetting.Dropped -> {
                val text = setting.text
                val shown = indented(text)
                val beside = setting.layout
                // Two lines beside the capital (three past a descending tail); the remainder runs on at the text edge.
                val split = beside.getLineEnd(minOf(cap.rows, beside.lineCount) - 1, visibleEnd = false)
                // Two lines of a hymn end at the stanza's own line break: it belongs to neither part. The
                // lines beside keep their indents; the remainder is the plain text after them (`shown`
                // has no first break, its paragraphs split there instead).
                val first = shown.subSequence(0, split).let { if (it.text.endsWith("\n")) it.subSequence(0, it.length - 1) else it }
                val nl = text.text.indexOf('\n')
                val from = if (nl in 0 until split) split + 1 else split
                // Split inside a line (not at its break), the remainder's first line is that line's
                // turnover: it takes the hanging indent too, rather than reading as a line of its own.
                val turnover = from in 1 until text.length && text.text[from - 1] != '\n' && text.text[from] != '\n'
                val hang = style.textIndent?.restLine ?: 0.sp
                val after = text.subSequence(from, text.length)
                    .let { if (it.text.startsWith("\n")) it.subSequence(1, it.length) else it }
                    .let { rest ->
                        val end = rest.text.indexOf('\n').let { if (it < 0) rest.length else it }
                        if (!turnover || hang.value == 0f) rest else buildAnnotatedString {
                            withStyle(ParagraphStyle(textIndent = TextIndent(hang, hang))) { append(rest.subSequence(0, end)) }
                            if (end < rest.length) append(rest.subSequence(end + 1, rest.length))
                        }
                    }
                // The capital's ink top meets the first line's cap height; its foot then stands on the second baseline.
                val capTop = beside.getLineBaseline(0) + cap.drop - cap.glyph.firstBaseline
                Column {
                    // Painted behind the lines beside it, taking no room of its own: the lines set the height.
                    Box(Modifier.drawBehind { translate(cap.left, capTop) { initial(cap.glyph) } }) {
                        Words(first, Modifier.padding(start = with(density) { besideStart.toDp() }), plain)
                    }
                    if (after.isNotEmpty()) Words(after, Modifier.padding(start = textStart), style)
                }
            }
        }
    }
}

/** How an opening's initial is set (see [Opening]). */
private sealed interface OpeningSetting {
    data object Raised : OpeningSetting
    class Elevated(val layout: TextLayoutResult) : OpeningSetting
    class Dropped(val text: AnnotatedString, val layout: TextLayoutResult) : OpeningSetting
}

/** Marks a posture cue's run, so a divided opening can keep the cue with its mediant. */
private const val POSTURE = "posture"

/**
 * The opening with a break after its mediant (the web's `.initial-divided`), if it has one. A
 * posture cue at the mediant ("Sit.") ends the first line with it rather than opening the second
 * beside the initial, where it read as the first word of the half-verse.
 */
private fun divideAtMediant(text: AnnotatedString): AnnotatedString? {
    val mediant = text.text.indexOf('*').takeIf { it >= 0 } ?: return null
    val next = (mediant + 1 until text.length).firstOrNull { !text.text[it].isWhitespace() }
    val cue = next?.let { n -> text.getStringAnnotations(POSTURE, n, n + 1).firstOrNull { it.start == n } }
    val at = cue?.end ?: (mediant + 1)
    return buildAnnotatedString {
        append(text.subSequence(0, at))
        append("\n")
        append(text.subSequence(at, text.length).withoutLeadingSpace())
    }
}

private fun lineWidth(layout: TextLayoutResult, line: Int) = layout.getLineRight(line) - layout.getLineLeft(line)

private fun words(layout: TextLayoutResult, text: AnnotatedString, line: Int) =
    text.text.substring(layout.getLineStart(line), layout.getLineEnd(line)).split(Regex("\\s+")).count { it.isNotEmpty() }

/** How evenly a two-line setting fills its lines: the shorter over the longer. */
private fun balance(layout: TextLayoutResult): Float {
    if (layout.lineCount != 2) return 0f
    val (a, b) = lineWidth(layout, 0) to lineWidth(layout, 1)
    return minOf(a, b) / maxOf(a, b)
}

/**
 * A dropped initial's glyph and where it stands, in px: `left` places the glyph from the measure's
 * edge, `drop` its baseline below the first line's. The lines beside it start at its `edge`, the
 * first line's opening word moved by `tuck`.
 */
private class DropCap(val glyph: TextLayoutResult, val left: Float, val drop: Float, val edge: Float, val tuck: Float, val rows: Int) {
    /**
     * Where the first and second lines start, for text whose own edge is `textStart`: as beside the
     * web's float, a line never starts short of the text's edge (an I or a V hanging into a psalm's
     * gutter), and the tuck moves the first line's word from wherever its line starts.
     */
    fun lines(textStart: Float): Pair<Float, Float> {
        val second = maxOf(edge, textStart)
        return second + tuck to second
    }
}

/**
 * A two-line initial as the web's `initial-letter: 2` sets it: its cap height spans a line pitch and
 * the text's cap height, and it is fitted by its ink (see `render_blocks::initials`) and the
 * capital's optical profile.
 */
private fun dropCap(letter: String, style: TextStyle, measurer: TextMeasurer, density: Density, face: Typeface): DropCap {
    val fit = initialFit(letter)
    val leading = if (style.lineHeight.isSp) style.lineHeight.value / style.fontSize.value else 1.65f
    val size = style.fontSize * initialSize(leading)
    val glyph = measurer.measure(letter, style.copy(textIndent = null, fontSize = size, lineHeight = size))
    return with(density) {
        val ink = Rect().also { Paint().apply { typeface = face; textSize = size.toPx() }.getTextBounds(letter, 0, letter.length, it) }
        // The profiles are measured in the web's declared initial, not the size it is drawn at.
        val em = initialProfileEm() * style.fontSize.toPx()
        val left = fit.hang * em
        DropCap(
            glyph, left - ink.left, -capHeight() * style.fontSize.toPx() - ink.top,
            left + ink.width() + fit.gap * em, fit.tuck * style.fontSize.toPx(), if (fit.depth > 0f) 3 else 2,
        )
    }
}

/** The text face, for an initial's ink. */
@Composable
private fun garamond(): Typeface {
    val context = LocalContext.current
    return remember(context) { ResourcesCompat.getFont(context, R.font.eb_garamond_regular) ?: Typeface.SERIF }
}

private fun AnnotatedString.withoutLeadingSpace() = subSequence(text.indexOfFirst { !it.isWhitespace() }.let { if (it < 0) length else it }, length)

private fun Char.inWord() = isLetter() || this == '\'' || this == '’' || this == '-'

/**
 * The opening letter and the text after it, with the small-caps transition applied. Only an
 * opening whose first run is ordinary spoken text takes an initial, or a psalm's whose opening
 * words go unsaid after its antiphon: the initial stays gilt, the words after it muted.
 */
private fun splitInitial(block: BlockView, text: AnnotatedString): Pair<String?, AnnotatedString> {
    val first = block.runs.firstOrNull()?.style
    if (first != RunStyle.PLAIN && !(first == RunStyle.SECRET && block.kind == BlockKind.VERSE)) return null to text
    val s = text.text
    val at = s.indexOfFirst { !it.isWhitespace() }
    if (at < 0 || !s[at].isLetter()) return null to text
    val rest = text.subSequence(at + 1, text.length)
    // The small caps take the rest of this word, or the next word after a lone letter.
    val r = rest.text
    var start = 0
    var end = r.indexOfFirst { !it.inWord() }.let { if (it < 0) r.length else it }
    if (end == 0) {
        start = r.indexOfFirst { !it.isWhitespace() }.coerceAtLeast(0)
        end = (start until r.length).firstOrNull { !r[it].inWord() } ?: r.length
    }
    val styled = buildAnnotatedString {
        append(rest)
        if (end > start) addStyle(SpanStyle(fontFeatureSettings = ALL_SMALL_CAPS, letterSpacing = 0.04.em), start, end)
    }
    return s.substring(at, at + 1) to styled
}

/**
 * A block as a screen reader says it: ℣ and ℟ named, the pointing marks (the mediant's * and
 * the flex †) turned to the pauses they mark, printed verse numbers left silent, and ✠ said as
 * the sign of the cross.
 */
fun spoken(block: BlockView): String {
    val words = block.runs.joinToString("") { run ->
        when (run.style) {
            // The pause between half-verses, as the printed psalter's colon.
            RunStyle.MEDIANT -> ": "
            RunStyle.CROSS -> CROSS_MARK
            RunStyle.BREAK -> " "
            // A posture cue within a verse ("Sit.") is an aside to the words around it.
            RunStyle.POSTURE -> " (${run.text.trim()}) "
            else -> run.text
        }
    }
        .replace("✠", CROSS_MARK)
        .replace("†", ", ")
        .replace("·", ".")
        .replace("℣.", "Versicle.").replace("℟.", "Response.")
        .replace("℣", "Versicle").replace("℟", "Response")
        .replace(Regex("[\\s\u00a0]+"), " ")
        .replace(Regex("[,;:]?\\s*$CROSS_MARK\\s*"), ", sign of the cross, ")
        // No pause doubled: a mark after punctuation, or a comma before it, gives way.
        .replace(Regex("([,.;:!?])\\s*[,:]"), "$1")
        .replace(Regex(",\\s*([,.;:!?])"), "$1")
        .replace(Regex(" ([,.;:!?])"), "$1")
        .trim()
        .removePrefix(", ")
        .removeSuffix(",")
        .replaceFirstChar { it.uppercase() }
    val marker = when (block.kind) {
        // The invitatory's unmarked repeats are said as the web says them, without the name.
        BlockKind.ANTIPHON, BlockKind.ANNOUNCED_ANTIPHON -> if (block.marker.isEmpty()) "" else "Antiphon."
        BlockKind.VERSICLE, BlockKind.RESPONSE -> block.marker
            .replace("℣.", "Versicle.").replace("℟.", "Response.")
            .replace("℣", "Versicle").replace("℟", "Response")
        BlockKind.VERSE -> ""
        BlockKind.SCORE -> block.marker.trim('.', ' ').let { if (it.isEmpty()) "" else "Stanza $it." }
        else -> block.marker
    }
    return listOf(marker, words).filter { it.isNotEmpty() }.joinToString(" ")
}

private const val CROSS_MARK = "\uE000"

/** The web's `.hymn-verses` max-width, 28rem. */
internal val HymnMax: Dp = 448.dp

/**
 * Slack on a hymn's column, so its longest line does not wrap on rounding. The web's `.hymn-line`
 * hang adds nothing to the column: its padding and negative text-indent cancel in `fit-content`.
 */
private val HymnSlack: Dp = 1.dp

/**
 * Each hymn's column width, by (section, block) index of its stanzas: its longest metrical line,
 * the opening initial included, capped at 28rem. The web centres `.hymn-verses` on the same
 * measure (`width: fit-content`). A hymn is a run of stanzas, with any rubric or gap among them.
 */
@Composable
fun hymnColumns(sections: List<SectionView>, density: Density = LocalDensity.current): Map<Pair<Int, Int>, Dp> {
    val p = LocalPalette.current
    val fontFamilyResolver = LocalFontFamilyResolver.current
    val layoutDirection = LocalLayoutDirection.current
    // At `density`, which the wide hour scales for its larger prayer type, not the composition's own.
    val measurer = remember(density, fontFamilyResolver, layoutDirection) { TextMeasurer(fontFamilyResolver, density, layoutDirection) }
    val style = Type.verse.copy(color = p.text)
    val face = garamond()
    val texts = sections.map { s -> s.blocks.map { if (it.kind == BlockKind.STANZA) runs(it) else null } }
    return remember(sections, style, density) {
        fun width(t: AnnotatedString) = measurer.measure(t, style, softWrap = false).size.width
        fun stanzaWidth(block: BlockView, text: AnnotatedString): Int {
            var start = 0
            val lines = text.text.split('\n').map { line -> text.subSequence(start, start + line.length).also { start += line.length + 1 } }
            return lines.mapIndexed { i, line ->
                val w = width(line)
                if (!block.dropCap || i > 1 || line.text.isBlank()) return@mapIndexed w
                // The initial stands beside the first two lines, which start at its fitted edges.
                val letter = line.text.trimStart().take(1)
                val (line1, line2) = dropCap(letter, style, measurer, density, face).lines(0f)
                if (i == 0) width(line.subSequence(line.text.indexOf(letter) + 1, line.length).withoutLeadingSpace()) + line1.roundToInt() else w + line2.roundToInt()
            }.maxOrNull() ?: 0
        }
        val out = mutableMapOf<Pair<Int, Int>, Dp>()
        sections.forEachIndexed { si, s ->
            var run = mutableListOf<Int>()
            var widest = 0
            fun close() {
                val col = with(density) { widest.toDp() + HymnSlack }.coerceAtMost(HymnMax)
                if (widest > 0) run.forEach { out[si to it] = col }
                run = mutableListOf()
                widest = 0
            }
            s.blocks.forEachIndexed { bi, b ->
                when (b.kind) {
                    BlockKind.STANZA -> {
                        run.add(bi)
                        widest = maxOf(widest, stanzaWidth(b, texts[si][bi]!!))
                    }
                    // A hymn's rubric takes its column without widening it (the web's width: 0; min-width: 100%).
                    BlockKind.HYMN_RUBRIC -> run.add(bi)
                    BlockKind.RUBRIC, BlockKind.GAP -> Unit
                    else -> close()
                }
            }
            close()
        }
        out
    }
}

/**
 * A psalm's number and its Latin incipit share a line, a dot between them. When the line cannot
 * hold both, the incipit stands on its own line beneath and the dot goes (the web's
 * `.item-label.stacked`): a separator ending a line alone separates nothing.
 */
@Composable
private fun ItemLabel(
    block: BlockView,
    hasGloss: Boolean,
    open: Int?,
    onOpen: (Int?) -> Unit,
    modifier: Modifier,
    style: TextStyle,
) {
    @Composable
    fun labelText(text: AnnotatedString, sub: BlockView, mod: Modifier) {
        if (hasGloss) GlossedText(text, sub, open, onOpen, mod, style)
        else Text(text, mod, style = style)
    }
    val latin = block.runs.indexOfFirst { it.style == RunStyle.LATIN }
    if (latin < 1) {
        labelText(runs(block), block, modifier)
        return
    }
    val whole = runs(block)
    val measurer = rememberTextMeasurer()
    BoxWithConstraints(modifier) {
        val width = constraints.maxWidth
        val fits = remember(whole, style, width) {
            !measurer.measure(whole, style, softWrap = false, maxLines = 1, constraints = Constraints(maxWidth = width)).didOverflowWidth
        }
        if (fits) {
            labelText(whole, block, Modifier.fillMaxWidth())
        } else {
            val head = block.copy(runs = block.runs.subList(0, latin - 1))
            Column(Modifier.fillMaxWidth()) {
                labelText(runs(head), head, Modifier.fillMaxWidth())
                Text(runs(block.copy(runs = block.runs.subList(latin, block.runs.size))), Modifier.fillMaxWidth(), style = style)
            }
        }
    }
}

/** A block's runs as styled text. */
@Composable
fun runs(block: BlockView): AnnotatedString {
    val p = LocalPalette.current
    return buildAnnotatedString {
        for ((i, run) in block.runs.withIndex()) {
            val style = runStyle(run.style, p)
            if (run.style == RunStyle.POSTURE) pushStringAnnotation(POSTURE, run.text)
            if (run.gloss != null) pushStringAnnotation(GLOSS, i.toString())
            if (style == null) append(run.text) else withStyle(style) { append(run.text) }
            if (run.gloss != null) pop()
            if (run.style == RunStyle.POSTURE) pop()
        }
    }
}

private fun runStyle(style: RunStyle, p: Palette): SpanStyle? = when (style) {
    RunStyle.PLAIN, RunStyle.BREAK -> null
    // The pointing asterisk is quiet in psalms, antiphons and responsories.
    // Lowered 0.25em to the line's optical middle, as the web's `.mediant` (Garamond draws its
    // asterisk high, as a footnote mark). Compose shifts by the face's ascent, 0.71em.
    RunStyle.MEDIANT -> SpanStyle(color = p.muted, baselineShift = BaselineShift(-0.25f / 0.71f))
    // The flex † is quiet as the mediant is, on the line (the web's `.flex`).
    RunStyle.FLEX -> SpanStyle(color = p.muted)
    RunStyle.CROSS -> SpanStyle(color = p.rubric, fontFamily = CrossFont, fontSize = 0.8.em)
    RunStyle.PRAYED -> SpanStyle(color = p.text)
    RunStyle.SECRET -> SpanStyle(color = p.unsaid)
    // A psalm's Latin incipit is muted beside its titulus, as Latin titles are.
    RunStyle.LATIN -> SpanStyle(color = p.muted, fontStyle = FontStyle.Italic, fontFeatureSettings = NO_SMALL_CAPS, letterSpacing = 0.4.sp)
    // "Commemoration of", on its own line in the heading's small caps and tracking, as the web's
    // `.commemoration-kicker`; the name beneath stays in mixed case.
    RunStyle.KICKER -> SpanStyle(fontSize = 0.78.em, color = p.muted, fontFeatureSettings = ALL_SMALL_CAPS, letterSpacing = 2.112.sp)
    RunStyle.POSTURE -> SpanStyle(color = p.rubric, fontSize = 0.9.em)
    // A psalm's numbers ("66 (67)") out of its label's small caps, as the web's `.psalm-num`: a
    // small-cap "1" is a bare stem that reads as the section numeral "i".
    RunStyle.NUMERAL -> SpanStyle(fontSize = 0.9.em, fontFeatureSettings = NO_SMALL_CAPS, letterSpacing = 0.02.em)
    // The Hebrew number beside it, "(67)", muted and a little smaller, as `.psalm-heb` (0.86 of
    // the numeral's 0.9em).
    RunStyle.HEBREW_NUMERAL -> SpanStyle(fontSize = 0.774.em, color = p.muted, fontFeatureSettings = NO_SMALL_CAPS, letterSpacing = 0.02.em)
    // GlossedText paints the enlarged O over its ordinary advance.
    RunStyle.ILLUMINATED_INITIAL -> SpanStyle(color = Color.Transparent)
}
