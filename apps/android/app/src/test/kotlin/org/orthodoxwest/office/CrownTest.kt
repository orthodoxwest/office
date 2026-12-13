package org.orthodoxwest.office

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import java.time.LocalDate
import kotlin.math.hypot
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.orthodoxwest.office.core.HomeView
import org.orthodoxwest.office.core.epiphanyStar
import org.orthodoxwest.office.core.twilightFrame
import org.orthodoxwest.office.core.hourNames
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Home's crown: the tap rule from the core, the play landing on the right look and leaving the
 * plain themed screen, the tap back kept for the settle, a touch elsewhere passing through, and
 * the plain path for a black day. Renders the play's middle into build/screenshots/ for review
 * beside the web's strips.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w390dp-h844dp-xxhdpi")
class CrownTest {
    @get:Rule
    val compose = createComposeRule()

    private val lent = LocalDate.of(2026, 3, 15)

    private inner class Stage(start: ThemeChoice, val deviceDark: Boolean = false) {
        var theme by mutableStateOf(start)
        var saved: ThemeChoice? = null
        var plain = 0
        var ticks = 0
        var opened = 0
        var scale = 1f
        lateinit var crown: Crown
        lateinit var view: HomeView
    }

    private fun show(stage: Stage, date: LocalDate = lent) {
        val view = Office.core.home(date.toCivil(), lent.toCivil(), 18)
        stage.view = view
        compose.setContent {
            val crown = rememberCrown()
            stage.crown = crown
            crown.choice = { stage.theme }
            crown.deviceDark = stage.deviceDark
            crown.animationScale = { stage.scale }
            crown.closing = { stage.ticks++ }
            crown.save = { stage.saved = it }
            crown.apply = { stage.theme = it }
            crown.plain = { stage.plain++; stage.theme = it }
            Box(Modifier.fillMaxSize().crowning(crown)) {
                OfficeTheme(choice = stage.theme, season = view.ornament) {
                    CompositionLocalProvider(LocalCrown provides crown) {
                        OfficeApp(
                            Page.Home(date), lent, hourNames(), view, null, null, null, "private", stage.theme, TextSize.DEFAULT, PaddingValues(),
                            onOpen = { stage.opened++ }, onHome = {}, onForm = {}, onTheme = {}, onTextSize = {},
                            reminders = ReminderStore(ApplicationProvider.getApplicationContext()).load(),
                            reminderStatus = ReminderStatus(notificationsAllowed = true, exactAllowed = true),
                            onReminders = {}, onTurnOn = {}, onTurnOff = {}, onAllowNotifications = {}, onAllowExact = {},
                        )
                    }
                }
            }
        }
        compose.waitForIdle()
        compose.mainClock.autoAdvance = false
    }

    private fun advance(ms: Long) = compose.mainClock.advanceTimeBy(ms)

    private fun shoot(name: String) = compose.onRoot().captureRoboImage("build/screenshots/$name.png")

    @Test
    fun theTapRuleIsTheCoresWithTheTapBackKept() {
        val stage = Stage(ThemeChoice.APSE, deviceDark = true)
        show(stage)
        val crown = stage.crown
        // An Apse chosen on a dark phone: the look turns light, saved as Nave, and the tap back
        // brings Apse back, not Default.
        assertEquals(ThemeChoice.NAVE, crown.next())
        stage.theme = ThemeChoice.NAVE
        assertEquals(ThemeChoice.APSE, crown.next())
        stage.theme = ThemeChoice.APSE
        // Default on a light phone turns dark as Apse; a look matching the device is Default.
        val light = Stage(ThemeChoice.DEFAULT)
        crown.choice = { light.theme }
        crown.deviceDark = false
        assertEquals(ThemeChoice.APSE, crown.next())
        light.theme = ThemeChoice.APSE
        assertEquals(ThemeChoice.DEFAULT, crown.next())
    }

    /** The display clock and every brush read one sample of the same civil day. */
    private fun plays(dusk: Boolean) {
        val start = if (dusk) ThemeChoice.NAVE else ThemeChoice.APSE
        val end = if (dusk) ThemeChoice.APSE else ThemeChoice.DEFAULT
        val stage = Stage(start)
        val day = if (dusk) LocalDate.of(2026, 6, 21) else LocalDate.of(2026, 1, 6)
        show(stage, day)
        val label = if (dusk) "Switch to Apse" else "Switch to Nave"
        val button = compose.onNodeWithContentDescription(label)
        val bounds = button.fetchSemanticsNode().boundsInRoot
        button.performClick()
        advance(160)
        val play = stage.crown.play!!
        assertEquals(day, play.head.date)
        assertEquals(end, stage.saved)
        assertEquals(start, stage.theme)
        assertTrue(play.frame.press < 1f)
        assertEquals(if (dusk) 18000f else 16000f, play.duration, 0f)
        // Wait for the real worker before advancing the synthetic clock by seconds.
        val pending = compose.runOnIdle { stage.crown.cloudFor(play.frame.seed) }
        val image = runBlocking { pending.await() }
        assertEquals(306, image.width)
        var at = 160L
        for (ms in listOf(2000L, 4500L, 6850L, 8800L, 9400L, 10150L, 12500L, 15300L)) {
            advance(ms - at)
            at = ms
            assertEquals(ms.toFloat(), play.elapsed, 96f)
            assertEquals(twilightFrame(dusk, day.monthValue, day.dayOfMonth, play.elapsed), play.frame)
            assertEquals(bounds, play.head.tapBox)
            if (ms == 8800L) {
                assertSame(image, play.clouds)
                checkPaintedClouds(play)
            }
            shoot("crown-" + (if (dusk) "dusk-" else "dawn-") + ms)
        }
        advance(play.duration.toLong() - at + 250L)
        compose.waitForIdle()
        assertFalse(stage.crown.playing)
        assertEquals(0, stage.plain)
        assertEquals(1, stage.ticks)
        assertEquals(end, stage.theme)
        assertEquals(bounds, compose.onNodeWithContentDescription(if (dusk) "Switch to Nave" else "Switch to Apse").fetchSemanticsNode().boundsInRoot)
    }

    private fun checkPaintedClouds(play: Play) {
        // Use the same arch and display time. Only the presence of the image differs.
        fun pixels(p: Play) = ImageBitmap(358, 330).also { target ->
            CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, Canvas(target), Size(358f, 330f)) {
                twilight(p, archPath(PhoneArch, size.width, -5f, size.height))
            }
        }.toPixelMap()
        val clear = Play(play.choice, play.dusk, play.head, play.scale)
        clear.advance(play.wall)
        val a = pixels(play)
        val b = pixels(clear)
        var brighter = 0
        for (y in 0 until a.height) for (x in 0 until a.width) {
            if (a[x, y].green - b[x, y].green > 5f / 255f) brighter++
        }
        assertTrue("Only $brighter pixels caught the cloud light", brighter > 1000)

        clear.showClouds(checkNotNull(play.clouds))
        clear.advance(play.wall + 600f)
        assertEquals(0f, clear.cloudOpacity, 0f)
        clear.advance(play.wall + 700f)
        assertEquals(clear.frame.clouds * 0.15625f, clear.cloudOpacity, 0.0001f)
        clear.rushAt = clear.wall
        clear.advance(play.wall + 730f)
        assertEquals(clear.frame.clouds * 0.15625f, clear.cloudOpacity, 0.0001f)
    }

    @Test
    fun duskPlaysAndSettlesOnTheApse() = plays(true)

    @Test
    fun dawnPlaysAndSettlesOnTheNave() = plays(false)

    @Test
    fun theWallCannotShowThroughThePanelAtHalfLight() {
        compose.setContent {
            Box(Modifier.size(40.dp).testTag("panel").background(Color.Green).drawWithCache {
                val panel = crownBlend { dark -> drawRect(if (dark) Color.Blue else Color.Red) }
                onDrawBehind { panel(0.5f) }
            })
        }
        val pixels = compose.onNodeWithTag("panel").captureToImage().toPixelMap()
        val color = pixels[pixels.width / 2, pixels.height / 2]
        assertEquals(0f, color.green, 0.01f)
        assertEquals(0.5f, color.red, 0.01f)
        assertEquals(0.5f, color.blue, 0.01f)
    }

    @Test
    fun allTheArchWordsUseTheSameInkEvenWhenTheWallDiffers() {
        val frame = twilightFrame(false, 1, 6, 6500f).copy(archInk = 0.25f, ink = 0.75f)
        val dark = Color(0xFF1A1120)
        val light = Color(0xFFFFF9EA)
        for (night in listOf(false, true)) {
            assertEquals(mix(Color(0xFFEDBD78), mix(dark, light, 0.25f), 0.3075f), frame.inkTint(sky = true, night = night))
            assertEquals(mix(Color(0xFFEDBD78), mix(dark, light, 0.75f), 0.3075f), frame.inkTint(sky = false, night = night))
        }
        val end = twilightFrame(false, 1, 6, frame.duration.toFloat())
        assertEquals(0f, end.inkTint(sky = true, night = false).alpha, 0f)
        assertEquals(0f, end.inkShadow(sky = true), 0f)
        assertEquals(0.721875f, frame.inkShadow(sky = true), 0.00001f)
        val midway = frame.copy(archInk = 0.5f, ink = 0f)
        assertEquals(0.77f, midway.inkShadow(sky = true), 0f)
        assertEquals(0f, midway.inkShadow(sky = false), 0f)
    }

    @Test
    fun aSlowFrameSeeksDirectlyToTheRightSky() {
        val day = LocalDate.of(2026, 12, 21)
        val head = CrownHead(day)
        val p = Play(ThemeChoice.APSE, true, head, 2f)
        for (ms in listOf(0f, 32f, 3000f, 3200f, 10100f, 13800f, 13816f, 16789f, 22001f, 29000f, 36000f)) {
            p.advance(ms)
            assertEquals(twilightFrame(true, 12, 21, ms / 2f), p.frame)
            assertEquals(p.frame.star, p.starLight(0, 0.3f, 1f, true, 0.5f), 0f)
        }
        assertEquals(1f, p.starLight(2, 0.5f, 0.7f, false, 0.4f), 0f)
    }

    @Test
    fun epiphanyAddsOneRayToTheNearestStarInTheExistingField() {
        fun field(day: Int) = SkyField(PhoneArch, 360f, 320f, 1f, Leaf(ornament(Apse, "")), 1f, false, emptyList(), 48f, epiphanyStar(1, day))
        val ordinary = field(5)
        val bright = ordinary.brightest!!
        assertEquals(ordinary.marks.maxOf { it.r }, bright.r, 0f)
        val nearest = ordinary.marks.indices.minBy { i ->
            val s = ordinary.marks[i]
            hypot(s.x - 180f, s.y * 320f - 48f)
        }
        for (day in listOf(6, 10, 13, 14)) {
            val field = field(day)
            assertEquals(ordinary.marks.size, field.marks.size)
            assertEquals(ordinary.marks.indexOf(bright), field.marks.indexOf(field.brightest!!))
            for ((i, star) in field.marks.withIndex()) {
                val original = ordinary.marks[i]
                assertEquals(original.x, star.x, 0f)
                assertEquals(original.y, star.y, 0f)
                assertEquals(original.r, star.r, 0f)
                assertEquals(original.alpha, star.alpha, 0f)
                if (day <= 13 && i == nearest) {
                    assertTrue(star === field.ray)
                    assertEquals(star.y * 320f + 1.65f * star.r, star.path.getBounds().bottom, 0.001f)
                } else {
                    assertFalse(star === field.ray)
                    assertEquals(original.path.getBounds(), star.path.getBounds())
                }
            }
            for (dusk in listOf(false, true)) {
                val head = CrownHead(LocalDate.of(2026, 1, day))
                val choice = if (dusk) ThemeChoice.APSE else ThemeChoice.NAVE
                val play = Play(choice, dusk, head, 1f)
                for (ms in listOf(5200f, 9000f, 10500f, 12100f, 15300f, play.duration)) {
                    play.advance(ms)
                    for (i in field.marks.indices) {
                        val base = ordinary.visibility(play, i)
                        val expected = if (!dusk && day <= 13 && i == nearest) maxOf(base, play.frame.epiphany) else base
                        assertEquals(expected, field.visibility(play, i), 0f)
                    }
                }
            }
        }
    }

    @Test
    fun theEpiphanyRayExtendsOnePointOfATiltedStar() {
        val field = SkyField(TallerArch, 274f, 340f, 1f, Leaf(ornament(Apse, "")), 1f, true, emptyList(), 74.4f, true)
        val ray = field.ray!!
        val original = skyStars(TallerArch).first { it.x * 274f == ray.x && it.y * 274f / 340f == ray.y }
        val outline = original.outline
        val tip = (1 until outline.size step 2).maxBy { outline[it] }
        val path = ray.path.asAndroidPath()
        assertFalse(android.graphics.PathMeasure(path, true).nextContour())
        val points = path.approximate(0.01f)
        val bottom = (2 until points.size step 3).maxBy { points[it] }
        val rise = 1.65f * ray.r * 1.14f
        assertEquals(ray.y * 340f + rise, points[bottom], 0.001f)
        assertEquals(ray.x + rise * outline[tip - 1] / outline[tip], points[bottom - 1], 0.001f)
    }

    @Test
    fun aSecondTapQueuesOneJourneyBackAndRestoresTheChoice() {
        val stage = Stage(ThemeChoice.NAVE)
        show(stage)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        advance(100)
        val out = stage.crown.play!!
        val pending = compose.runOnIdle { stage.crown.cloudFor(out.frame.seed) }
        val image = runBlocking { pending.await() }
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        assertFalse(out.again)
        advance(1400)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        assertTrue(out.again)
        advance(out.duration.toLong())
        val back = stage.crown.play!!
        assertFalse(back.dusk)
        assertSame(image, back.clouds)
        assertSame(out.clouds, back.clouds)
        advance(back.duration.toLong() + 200)
        assertFalse(stage.crown.playing)
        assertEquals(ThemeChoice.NAVE, stage.theme)
        assertEquals(ThemeChoice.NAVE, stage.saved)
        assertEquals(1, stage.ticks)
        compose.runOnIdle {
            val next = stage.crown.cloudFor(back.frame.seed + 1u)
            assertNotSame(pending, next)
            assertNotSame(pending, stage.crown.cloudFor(back.frame.seed))
        }
    }

    @Test
    fun aTouchElsewhereRunsThePlayOutAndPassesThrough() {
        val stage = Stage(ThemeChoice.NAVE)
        show(stage)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        advance(5000)
        assertTrue(stage.crown.playing)
        compose.runOnIdle {
            stage.crown.touched(Offset.Zero)
            stage.crown.tap()
            assertFalse(stage.crown.play!!.again)
        }
        compose.onNodeWithText(stage.view.prayNowLabel).performClick()
        advance(500)
        assertEquals(1, stage.opened)
        assertFalse(stage.crown.playing)
        assertEquals(0, stage.plain)
        assertEquals(0, stage.ticks)
        assertEquals(ThemeChoice.APSE, stage.theme)
    }

    @Test
    fun anInterruptedOpeningStillAppliesTheSavedChoice() {
        val stage = Stage(ThemeChoice.NAVE)
        show(stage)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        advance(200)
        compose.runOnIdle { stage.crown.cut() }
        assertFalse(stage.crown.playing)
        assertEquals(ThemeChoice.APSE, stage.theme)
        assertEquals(stage.saved, stage.theme)
    }

    @Test
    fun explicitCrownTapPlaysAtNormalSpeedWhenSystemAnimationsAreOff() {
        val stage = Stage(ThemeChoice.NAVE)
        stage.scale = 0f
        show(stage)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        advance(5000)
        val play = stage.crown.play!!
        assertEquals(5000f, play.elapsed, 100f)
        assertTrue(play.frame.clouds > 0f)
        advance(13500)
        assertFalse(stage.crown.playing)
        assertEquals(0, stage.plain)
        assertEquals(ThemeChoice.APSE, stage.theme)
    }

    @Test
    fun theAccessiblePathKeepsTheSameThemeChoice() {
        val stage = Stage(ThemeChoice.APSE)
        show(stage)
        stage.crown.preferPlain = { true }
        compose.onNodeWithContentDescription("Switch to Nave").performClick()
        assertFalse(stage.crown.playing)
        assertEquals(1, stage.plain)
        assertEquals(ThemeChoice.DEFAULT, stage.theme)
    }

    @Test
    fun aBlackDayTakesTheMenusChange() {
        val stage = Stage(ThemeChoice.NAVE)
        // All Souls.
        show(stage, LocalDate.of(2026, 11, 2))
        assertEquals("black", stage.view.color)
        compose.onNodeWithContentDescription("Switch to Apse").performClick()
        advance(100)
        assertFalse(stage.crown.playing)
        assertEquals(1, stage.plain)
        assertEquals(ThemeChoice.APSE, stage.theme)
        assertNull(stage.crown.play)
    }
}
