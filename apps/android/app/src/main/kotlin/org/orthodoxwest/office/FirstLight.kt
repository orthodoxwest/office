package org.orthodoxwest.office

import android.content.Context
import android.provider.Settings
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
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
import org.orthodoxwest.office.core.FirstLightFrame
import org.orthodoxwest.office.core.firstLightAt
import org.orthodoxwest.office.core.firstLightVisit

// Keep the clock out of the page's composition. Only the head reads it, as it draws.
internal val LocalFirstLight = compositionLocalOf<State<FirstLightFrame?>?> { null }

@Composable
internal fun rememberFirstLight(vm: OfficeViewModel, dark: Boolean, playing: Boolean): State<FirstLightFrame?> {
    val context = LocalContext.current
    val shown = vm.shown
    val active = vm.inFront && shown != null && shown.entry == vm.entry
    val frame = remember(shown?.entry, active, dark, playing) { mutableStateOf<FirstLightFrame?>(null) }
    LaunchedEffect(frame) {
        if (!active || shown == null || playing || shown.content is Content.Failed) return@LaunchedEffect
        val page = shown.entry.page
        val date = when (page) {
            is Page.Home -> page.date
            is Page.Hour -> page.date
            else -> null
        }
        val visit = firstLightVisit(vm.today.toCivil(), date?.toCivil(), (page as? Page.Hour)?.hour.orEmpty(), vm.clockHour)
        val prefs = context.getSharedPreferences("office", Context.MODE_PRIVATE)
        val key = "first-light"
        if (visit.remember) prefs.edit().putString(key, visit.easter).apply()
        if (shown.content is Content.Hour && shown.content.view.bare) return@LaunchedEffect
        if (shown.content is Content.Home && shown.content.view.color == "black") return@LaunchedEffect
        if (!visit.welcome || prefs.getString(key, null) != visit.easter) return@LaunchedEffect
        // Take it before the first frame. A reader leaving early never sees a replay.
        prefs.edit().remove(key).apply()
        if (Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f) return@LaunchedEffect
        val start = withFrameNanos { it }
        do {
            val ms = withFrameNanos { (it - start) / 1_000_000f }
            frame.value = if (ms < 2000f) firstLightAt(ms) else null
        } while (ms < 2000f)
    }
    return frame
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
