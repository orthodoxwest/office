package org.orthodoxwest.office

import android.content.Context
import android.provider.Settings
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import java.time.LocalDateTime
import org.orthodoxwest.office.core.FirstLightFrame
import org.orthodoxwest.office.core.firstLightAt
import org.orthodoxwest.office.core.firstLightVisit

private const val KEY = "first-light"

internal fun rememberFast(context: Context) {
    val now = LocalDateTime.now()
    val visit = firstLightVisit(now.toLocalDate().toCivil(), null, "", now.hour)
    if (!visit.remember) return
    val prefs = context.getSharedPreferences("office", Context.MODE_PRIVATE)
    if (prefs.getString(KEY, null) != "seen:" + visit.easter) prefs.edit().putString(KEY, visit.easter).apply()
}

// Only the incoming visit can receive the welcome. An hour reopening at a
// saved place leaves it for a later page, even if its title is offscreen.
internal class FirstLight(val entry: Entry) {
    val frame = mutableStateOf<FirstLightFrame?>(null)
}

internal val LocalFirstLight = compositionLocalOf<FirstLight?> { null }

@Composable
internal fun FirstLightOnOpening(atTop: () -> Boolean) {
    val pass = LocalFirstLight.current ?: return
    val context = LocalContext.current
    LaunchedEffect(pass) {
        if (!atTop()) return@LaunchedEffect
        val page = pass.entry.page
        val date = when (page) {
            is Page.Home -> page.date
            is Page.Hour -> page.date
            else -> return@LaunchedEffect
        }
        val now = LocalDateTime.now()
        val visit = firstLightVisit(now.toLocalDate().toCivil(), date.toCivil(), (page as? Page.Hour)?.hour.orEmpty(), now.hour)
        val prefs = context.getSharedPreferences("office", Context.MODE_PRIVATE)
        if (!visit.welcome || prefs.getString(KEY, null) != visit.easter) return@LaunchedEffect
        prefs.edit().putString(KEY, "seen:" + visit.easter).apply()
        if (Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f) return@LaunchedEffect
        val start = withFrameNanos { it }
        try {
            do {
                val ms = withFrameNanos { (it - start) / 1_000_000f }
                pass.frame.value = if (ms < 2000f) firstLightAt(ms) else null
            } while (ms < 2000f)
        } finally {
            pass.frame.value = null
        }
    }
}

internal fun DrawScope.firstLightGlow(frame: FirstLightFrame, gold: Color, at: Offset) {
    val radius = 82.dp.toPx()
    drawCircle(Brush.radialGradient(listOf(gold, Color.Transparent), at, radius), radius, at, alpha = 0.44f * frame.glow)
}

internal fun DrawScope.firstLightArch(frame: FirstLightFrame, arch: Arch, inset: Float, night: Boolean, gold: Color) {
    val end = size.height * 1.55f * frame.reach
    val brush = Brush.verticalGradient(
        0f to Color.Transparent, 0.64f to gold, 0.84f to Color.White, 1f to Color.Transparent,
        startY = end - size.height * 0.55f, endY = end,
    )
    val outer = if (night) 5.dp.toPx() else inset
    fun line(d: Float, weight: Float) {
        drawPath(archPath(arch, size.width, -d - weight / 2f, size.height, open = true), brush, alpha = frame.light, style = Stroke(weight, miter = 2f))
    }
    line(outer, 2.dp.toPx())
    line(outer + (if (night) 6.dp else 8.dp).toPx(), 1.dp.toPx())
}
