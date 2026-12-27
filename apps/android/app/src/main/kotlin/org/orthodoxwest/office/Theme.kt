package org.orthodoxwest.office

import android.content.Context
import androidx.annotation.DrawableRes
import androidx.annotation.StyleRes
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.sp

/**
 * The web's design tokens (apps/office-web/static/style.css): Nave is its `:root`, Apse its
 * `[data-theme="dark"]` block. [TokensTest] checks each value against the stylesheet, so a
 * retuned token there fails here until the app follows it.
 */
@Immutable
data class Palette(
    val dark: Boolean,
    val text: Color,
    val bg: Color,
    val accent: Color,
    val gold: Color,
    val goldLine: Color,
    val muted: Color,
    /** Words not said aloud: secret prayer, a psalm's opening its antiphon has just said. */
    val unsaid: Color,
    val border: Color,
    val rubric: Color,
    val surface: Color,
    val surfaceEdge: Color,
    val pressedWash: Color,
    /** The header's beam, in both themes. */
    val oak: Color,
    /** The light catching a timber's upper edge. */
    val materialHighlight: Color,
    val inscriptionGround: Color,
    val inscriptionEdge: Color,
    val inscriptionWash: Color,
    /** Painted rules, linings and crosses: terracotta, opaque, and never veiled with the season. */
    val lining: Color,
    /** The tituli (section headings, psalm numbers, "Ant."): red ochre on Nave, gilt on Apse. */
    val titulus: Color,
    /** The ordo's doubles, slate blue beside the great feasts' red letter. */
    val kalendarBlue: Color,
    /** The moon in the Vespers and Compline headpieces: Nave's gold, Apse's silver. */
    val moonInk: Color,
    @param:DrawableRes val plaster: Int,
    /** The phone home panel's plaster: the texture as soft light on the surface, veiled on the Apse (bake-plaster.py). */
    @param:DrawableRes val panel: Int,
)

val Nave = Palette(
    dark = false,
    text = Color(0xFF241C17),
    bg = Color(0xFFFAF3E9),
    accent = Color(0xFF6B3A1F),
    gold = Color(0xFF9A7328),
    goldLine = Color(0xFFC9AC72),
    muted = Color(0xFF6B5D54),
    unsaid = Color(0xFF786B62),
    border = Color(0xFFDCCFC3),
    rubric = Color(0xFF8B1A1A),
    surface = Color(0xFFF6EDDF),
    surfaceEdge = Color(107, 58, 31).copy(alpha = 0.12f),
    pressedWash = Color(107, 58, 31).copy(alpha = 0.09f),
    oak = Color(0xFF3F372F),
    materialHighlight = Color.White.copy(alpha = 0.38f),
    inscriptionGround = Color(0xFF4C574D),
    inscriptionEdge = Color(0xFF5E2A27),
    inscriptionWash = Color(87, 94, 65).copy(alpha = 0.055f),
    lining = Color(0xFFA85A48),
    titulus = Color(0xFF93412C),
    kalendarBlue = Color(0xFF34507A),
    moonInk = Color(0xFF9A7328),
    plaster = R.drawable.plaster_nave,
    panel = R.drawable.panel_nave,
)

val Apse = Palette(
    dark = true,
    text = Color(0xFFDDD6C3),
    bg = Color(0xFF121C28),
    accent = Color(0xFFD0B06A),
    gold = Color(0xFFD8BC74),
    goldLine = Color(0xFF6A5C3A),
    muted = Color(0xFF9AA4B0),
    unsaid = Color(0xFF9AA4B0),
    border = Color(0xFF2A3648),
    rubric = Color(0xFFD47070),
    surface = Color(0xFF172232),
    surfaceEdge = Color(208, 176, 106).copy(alpha = 0.18f),
    pressedWash = Color(208, 176, 106).copy(alpha = 0.12f),
    oak = Color(0xFF3F372F),
    materialHighlight = Color(208, 176, 106).copy(alpha = 0.065f),
    inscriptionGround = Color(0xFF263431),
    inscriptionEdge = Color(0xFF5C2B35),
    inscriptionWash = Color(208, 176, 106).copy(alpha = 0.04f),
    lining = Color(0xFFCF8C6A),
    titulus = Color(0xFFD8BC74),
    kalendarBlue = Color(0xFFA9BEDF),
    moonInk = Color(0xFFC9D0D9),
    plaster = R.drawable.plaster_apse,
    panel = R.drawable.panel_apse,
)

/**
 * The gilding, which alone follows the season ("Seasonal ornament" in style.css): gold leaf
 * through most of the year, quiet through the penitential seasons and on the violet days, veiled
 * in Passiontide, warmed at Eastertide. Functional gold (controls, selections) stays
 * [Palette.gold]. Out of season `line` is the painted lining, as the web's `--ornament-line`
 * resolves to `--lining`. `hi` and `lo` are the leaf's two stops, which the web still lights the
 * Apse vault with; the initials are flat, in `cap`: the gilding, except on a bare hour (the
 * Triduum, the Office of the Dead), whose capitals are set in the muted ink (the web's `--cap-ink`).
 */
@Immutable
data class Ornament(val flat: Color, val line: Color, val hi: Color, val lo: Color, val ink: Color, val cap: Color = flat)

fun ornament(palette: Palette, season: String): Ornament = when {
    season == "passiontide" && palette.dark -> Ornament(Color(0xFFB0A4C2), Color(0xFF565070), Color(0xFFCAC1D7), Color(0xFF988AAD), Color(0xFFDDD6E8))
    season == "passiontide" -> Ornament(Color(0xFF756A7E), Color(0xFFB5AABD), Color(0xFF8D8395), Color(0xFF605469), Color(0xFFDDD6E8))
    season == "quiet" && palette.dark -> Ornament(Color(0xFFB7AA86), Color(0xFF5C5544), Color(0xFFC6BB9A), Color(0xFFA4976F), Color(0xFFD9D0B4))
    season == "quiet" -> Ornament(Color(0xFF857350), Color(0xFFB9AD90), Color(0xFF978660), Color(0xFF6C5C3C), Color(0xFFD9D0B4))
    season == "eastertide" && palette.dark -> Ornament(Color(0xFFE6CF8C), Color(0xFF7A6A44), Color(0xFFF2E2B1), Color(0xFFD3B86F), Color(0xFFF2E2B1))
    season == "eastertide" -> Ornament(Color(0xFFA4731A), Color(0xFFD0B06C), Color(0xFFC8922D), Color(0xFF886011), Color(0xFFF2E2B1))
    // Apse declares no inscription ink of its own: the band's letters are the root's pale gilt.
    palette.dark -> Ornament(palette.gold, palette.lining, Color(0xFFE7D295), Color(0xFFC0A25A), Color(0xFFECD9A0))
    else -> Ornament(palette.gold, palette.lining, Color(0xFFB98D3C), Color(0xFF7D5C1C), Color(0xFFECD9A0))
}

/**
 * The palette as the season leaves it ("Seasonal ornament" in style.css). Apse's tituli are gilt,
 * so they go quiet, veil in Passiontide and warm at Eastertide with the rest of the gilding;
 * Nave's are painted and stay. The moon goes quiet and veils with the gilding, and at Eastertide
 * Nave's gold moon warms while Apse's silver keeps its own ink.
 */
fun seasoned(palette: Palette, season: String): Palette {
    if (season != "quiet" && season != "passiontide" && season != "eastertide") return palette
    val o = ornament(palette, season)
    return palette.copy(
        titulus = if (palette.dark) o.flat else palette.titulus,
        moonInk = if (season != "eastertide" || !palette.dark) o.flat else palette.moonInk,
    )
}

/** The liturgical colours of the ordo rails and the band across an hour's top (`.day-color-*`). */
fun dayColor(name: String): Color = when (name) {
    "red" -> Color(0xFFB02A24)
    "green" -> Color(0xFF3A6B3A)
    "violet" -> Color(0xFF6A3A8A)
    "black" -> Color(0xFF3A3A3A)
    "rose" -> Color(0xFFC4607A)
    else -> Color(0xFFC9B896)
}

/**
 * A day's colour as home sets it: on the Apse night white and black are lifted, as `.day-color-*`
 * is, and so are red, green and violet, which are mixed for limewash and would sink into the night.
 */
fun dayColor(name: String, p: Palette): Color = when {
    p.dark && name == "white" -> Color(0xFFD0B06A)
    p.dark && name == "black" -> Color(0xFF8A94A0)
    p.dark && name == "red" -> Color(0xFFC9503F)
    p.dark && name == "green" -> Color(0xFF4F8A52)
    p.dark && name == "violet" -> Color(0xFF8D62AD)
    else -> dayColor(name)
}

/**
 * A day's colour as an hour's title lozenge and the ordo's rails set it (`.day-color-*` outside
 * home): on the Apse night white and black alone are lifted.
 */
fun railColor(name: String, p: Palette): Color = if (p.dark && (name == "white" || name == "black")) dayColor(name, p) else dayColor(name)

/**
 * The vestment-trim band across an hour's top (`.color-band-*`): the day's colour, white as ivory
 * rather than the lozenge's stone, in both themes; on the Apse night red, green, violet and black
 * take home's lifts, so the band does not sink into the night.
 */
fun bandColor(name: String, p: Palette): Color = if (name == "white") Color(0xFFE8E0CC) else dayColor(name, p)

/**
 * The menu's Theme row: Default follows the device; Nave and Apse are the web's names. `window`
 * is the style that colours the window, and the launch screen, before Compose draws.
 */
enum class ThemeChoice(val label: String, @StyleRes val window: Int) {
    DEFAULT("Default", R.style.Theme_Office),
    NAVE("Nave", R.style.Theme_Office_Nave),
    APSE("Apse", R.style.Theme_Office_Apse),
    ;

    fun dark(system: Boolean): Boolean = when (this) {
        DEFAULT -> system
        NAVE -> false
        APSE -> true
    }

    companion object {
        /** The reader's choice, as the menu saved it. */
        fun saved(context: Context): ThemeChoice {
            val name = context.getSharedPreferences("office", Context.MODE_PRIVATE).getString("theme", null)
            return entries.firstOrNull { it.name == name } ?: DEFAULT
        }
    }
}

/** The menu's Text row, scaling the whole page as the web scales its root (93%, 100%, 110%). */
enum class TextSize(val scale: Float) { SMALL(0.93f), DEFAULT(1f), LARGE(1.1f) }

/**
 * EB Garamond, as the web sets it (tools/gengaramond.py: the variable fonts pinned a step heavier
 * than Regular). Regular and Italic only, since the app sets nothing bold: when Android's Bold
 * text setting raises every weight, Compose synthesizes the heavier stroke from Regular, so small
 * caps, sigils and ligatures stay.
 */
val Garamond = FontFamily(
    Font(R.font.eb_garamond_regular, FontWeight.Normal, FontStyle.Normal),
    Font(R.font.eb_garamond_italic, FontWeight.Normal, FontStyle.Italic),
)

/** Only ✠: the Garamond cut has no cross. */
val CrossFont = FontFamily(Font(R.font.noto_sans_symbols_cross, FontWeight.Bold))

/** Garamond's own small caps for lower and upper case, as `font-variant-caps: all-small-caps`. */
const val ALL_SMALL_CAPS = "smcp, c2sc"

val LocalPalette = staticCompositionLocalOf { Nave }
val LocalOrnament = staticCompositionLocalOf { ornament(Nave, "") }

/**
 * The type scale, in the web's CSS pixels at a phone's width (one CSS px to one dp). Line
 * heights are exact, and trimmed to the text so blocks stack by their margins alone.
 */
object Type {
    private val trim = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None)
    private fun face(size: Float, line: Float) = TextStyle(fontFamily = Garamond, fontSize = size.sp, lineHeight = line.sp, lineHeightStyle = trim)

    val body = face(20f, 32f)
    val verse = face(20f, 33f)
    val rubric = face(18f, 27f)
    val heading = face(19.2f, 24.96f).copy(fontFeatureSettings = ALL_SMALL_CAPS, letterSpacing = 2.112.sp, textAlign = TextAlign.Center)
    // A commemoration's name, in mixed case under its small-caps kicker, as the web's `.commemoration-name`.
    val commemorationName = face(19.2f, 25.92f).copy(letterSpacing = 0.29.sp, textAlign = TextAlign.Center)
    val itemLabel = face(20f, 27f).copy(fontFeatureSettings = "$ALL_SMALL_CAPS, lnum", letterSpacing = 1.4.sp, textAlign = TextAlign.Center)
    // References, verse numbers, the date line and the day's name take old-style figures, as the
    // web's "Old-style figures" block sets them in running text; controls and day numbers stay lining.
    val reference = face(17f, 23.8f).copy(textAlign = TextAlign.Center, fontFeatureSettings = "onum")
    val verseNumber = face(15.6f, 25.74f).copy(textAlign = TextAlign.End, fontFeatureSettings = "onum")
    val speaker = face(17f, 22.1f).copy(fontFeatureSettings = ALL_SMALL_CAPS, letterSpacing = 0.94.sp)
    val hourTitle = face(24.8f, 39.68f).copy(letterSpacing = 1.984.sp, textAlign = TextAlign.Center)
    val meta = face(14.4f, 20.88f).copy(textAlign = TextAlign.Center, fontFeatureSettings = "onum")

    /** Uppercase working labels: "Change date", "Menu", continuation labels. */
    fun label(size: Float, tracking: Float) = face(size, size * 1.6f).copy(letterSpacing = (size * tracking).sp)

    val brand = label(14.4f, 0.08f)
    val menu = label(12.48f, 0.08f)
    val control = label(11.52f, 0.1f)
    /**
     * Home's foot letter, true small capitals: the season and "Change date" at home's foot, and an
     * hour's Prayer form under its title (`.page-hour .leader-selector > summary`).
     */
    val smallCapsControl = label(14.4f, 0.08f).copy(fontFeatureSettings = ALL_SMALL_CAPS)
    /** The day's name under an hour's title, in the text's ink (`.hour-meta-feast`). */
    val dayName = face(17.28f, 22.46f).copy(textAlign = TextAlign.Center, fontFeatureSettings = "onum", lineBreak = androidx.compose.ui.text.style.LineBreak.Heading)
    /** A page's section titulus (About's sections, Reminders' groups and "On this phone"): 0.95rem, 0.14em tracking. */
    val sectionTitulus = face(15.2f, 19.76f).copy(fontFeatureSettings = ALL_SMALL_CAPS, letterSpacing = (15.2f * 0.14f).sp)
    val small = face(12.48f, 19.97f)
}

/** The largest system font scale the type follows, as iOS caps Dynamic Type (Theme.swift). */
const val MaxFontScale = 2f

@Composable
fun OfficeTheme(
    choice: ThemeChoice = ThemeChoice.DEFAULT,
    textSize: TextSize = TextSize.DEFAULT,
    season: String = "",
    content: @Composable () -> Unit,
) {
    val dark = choice.dark(isSystemInDarkTheme())
    val base = if (dark) Apse else Nave
    val palette = seasoned(base, season)
    val container = palette.pressedWash.compositeOver(palette.surface)
    val scheme = (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = palette.accent,
        // What stands on the accent (the time dialog's numeral on its handle) is in the ground's
        // ink, not Material's baseline white or, by night, its purple.
        onPrimary = palette.bg,
        primaryContainer = container,
        onPrimaryContainer = palette.text,
        secondary = palette.gold,
        onSecondary = palette.bg,
        secondaryContainer = container,
        onSecondaryContainer = palette.text,
        background = palette.bg,
        surface = palette.surface,
        surfaceVariant = palette.surface,
        surfaceContainer = palette.surface,
        surfaceContainerLow = palette.bg,
        surfaceContainerLowest = palette.bg,
        surfaceContainerHigh = palette.surface,
        surfaceContainerHighest = palette.bg,
        onBackground = palette.text,
        onSurface = palette.text,
        onSurfaceVariant = palette.muted,
        outline = palette.border,
        outlineVariant = palette.border,
        error = palette.rubric,
        onError = palette.bg,
        errorContainer = palette.bg,
        onErrorContainer = palette.rubric,
    )
    // Text size scales every measure together, as the web scales its root. The system's font scale
    // reaches the type up to twice its default, as on iOS (Theme.swift `Metrics.factor`): past that
    // the measure breaks every line.
    val density = LocalDensity.current
    val scaled = Density(density.density * textSize.scale, density.fontScale.coerceAtMost(MaxFontScale))
    CompositionLocalProvider(
        LocalPalette provides palette,
        LocalOrnament provides ornament(base, season),
        LocalDensity provides scaled,
    ) {
        MaterialTheme(colorScheme = scheme, typography = MaterialTheme.typography.copy(bodyLarge = Type.body.copy(color = palette.text))) {
            content()
        }
    }
}
