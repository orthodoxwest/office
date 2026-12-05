package org.orthodoxwest.office

import android.graphics.Rect
import android.os.Build
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * The page's insets: the bars and any camera cutout, above and below on a phone upright, at the
 * sides on its side. With the status bar put away, a camera hole in the middle of the top edge
 * leaves the header's words room on either side of it (a Pixel's cutout band is as tall as a
 * status bar, about 67dp on a Pixel 11, for a hole a few dp across), so the header rises level with the
 * hole instead of standing under an empty band. A cutout anywhere else, or one wider than the
 * header's open middle, keeps the page below it.
 */
@Composable
fun pageInsets(): PaddingValues {
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val all = WindowInsets.systemBars.union(WindowInsets.displayCutout).asPaddingValues()
    // Read in composition so that a change in the bars or the cutout composes the page again.
    val status = WindowInsets.statusBars.getTop(density)
    val cutout = WindowInsets.displayCutout.getTop(density)
    val view = LocalView.current
    val width = LocalWindowInfo.current.containerSize.width
    val holes = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        view.rootWindowInsets?.displayCutout?.boundingRects.orEmpty()
    } else {
        emptyList()
    }
    val top = with(density) {
        topClearance(status, cutout, holes, width, HeaderRow.roundToPx()).toDp()
    }
    return PaddingValues(
        start = all.calculateStartPadding(direction),
        top = top,
        end = all.calculateEndPadding(direction),
        bottom = all.calculateBottomPadding(),
    )
}

/** The header's row above its beam: the words stand at its middle (Chrome.kt's `SiteHeader`). */
private val HeaderRow: Dp = 50.dp

/** The header's open middle, as a share of the screen's width, either side of the centre. */
private const val OPEN_MIDDLE = 0.1f

/**
 * How far below the window's top the page begins, in px: the status bar where it shows; else
 * the camera cutout's band, unless every cutout on the top edge sits in the header's open middle,
 * when the page begins at the top and only a hole reaching below the header's row moves it down.
 */
fun topClearance(statusTop: Int, cutoutTop: Int, holes: List<Rect>, width: Int, headerRow: Int): Int {
    if (statusTop > 0 || cutoutTop <= 0) return maxOf(statusTop, cutoutTop)
    val atTop = holes.filter { it.top < cutoutTop }
    if (atTop.isEmpty() || width <= 0) return cutoutTop
    val left = width * (0.5f - OPEN_MIDDLE)
    val right = width * (0.5f + OPEN_MIDDLE)
    if (atTop.any { it.left < left || it.right > right }) return cutoutTop
    return maxOf(0, atTop.maxOf { it.bottom } - headerRow)
}
