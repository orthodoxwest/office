package org.orthodoxwest.office

import android.Manifest
import android.content.Intent
import android.content.res.Configuration
import android.content.res.Resources
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.PredictiveBackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.core.SeekableTransitionState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.rememberTransition
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.orthodoxwest.office.core.CourseMonthView
import org.orthodoxwest.office.core.FeastPageView
import org.orthodoxwest.office.core.FindView
import org.orthodoxwest.office.core.HomeView
import org.orthodoxwest.office.core.HourView
import org.orthodoxwest.office.core.OrdoMonthView
import org.orthodoxwest.office.core.about
import org.orthodoxwest.office.core.failureWords
import org.orthodoxwest.office.core.ordoYear

/** The scrims `enableEdgeToEdge` gives a three-button navigation bar by default (Android 8–9). */
private val LIGHT_SCRIM = Color.argb(0xe6, 0xff, 0xff, 0xff)
private val DARK_SCRIM = Color.argb(0x80, 0x1b, 0x1b, 0x1b)

class MainActivity : ComponentActivity() {
    private val vm: OfficeViewModel by viewModels()

    // Turning reminders on asks for notifications first (Android 13+); on a refusal they are
    // still scheduled, and the page says how to let them through.
    private val askNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) {
        vm.setRemindersOn(true)
        vm.refreshReminderStatus()
    }

    // Following the sun asks for the phone's rough place; on a refusal the setting stays on, the
    // hours keep their chosen times, and the page says how to allow it.
    private val askLocation = registerForActivityResult(ActivityResultContracts.RequestPermission()) {
        vm.refreshReminderStatus()
        vm.setFollowSun(true)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        // The reader's theme from the first frame, not the phone's light or dark.
        val theme = ThemeChoice.saved(this)
        setTheme(theme.window)
        dress(theme, theme.dark((resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES))
        super.onCreate(savedInstanceState)
        // A restored activity still holds the intent that first opened it; the saved way back already includes it.
        if (savedInstanceState == null) openFrom(intent)
        Shortcuts.publish(this)
        hideStatusBar()
        setContent {
            val vm = vm
            val dark = vm.theme.dark(isSystemInDarkTheme())
            LaunchedEffect(vm.theme, dark) { dress(vm.theme, dark) }
            val dissolve = rememberDissolve()
            // Home's crown turns the look over with a play of its own (Crown.kt): the choice is
            // saved at the tap and shown at the play's turn; where there is no play, the Menu's
            // dissolve. Any other change of theme, a new page, or the window going, ends it.
            val crown = rememberCrown()
            val context = LocalContext.current
            crown.choice = { vm.theme }
            crown.deviceDark = isSystemInDarkTheme()
            crown.animationScale = { Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) }
            crown.save = vm::keepTheme
            crown.apply = vm::chooseTheme
            crown.plain = { t -> dissolve.change { vm.chooseTheme(t) } }
            val haptics = LocalHapticFeedback.current
            crown.closing = { haptics.cameToRest() }
            LaunchedEffect(vm.shown?.entry, vm.inFront, crown.deviceDark) { crown.cut() }
            DisposableEffect(crown) { onDispose { crown.finish() } }
            Box(Modifier.fillMaxSize().dissolving(dissolve).crowning(crown)) {
                OfficeTheme(choice = vm.theme, textSize = vm.textSize) {
                    CompositionLocalProvider(
                        LocalCrown provides crown,
                        LocalFirstLight provides if (vm.inFront && !crown.playing) {
                            remember(vm.entry, dark) { FirstLight(vm.entry) }
                        } else null,
                        LocalMartyrology provides MartyrologyChoice(vm.martyrology) { on -> if (on != vm.martyrology) vm.chooseMartyrology(on) },
                        LocalChant provides ChantChoice(vm.offersChant, vm.chant) { on -> if (on != vm.chant) vm.chooseChant(on) },
                    ) {
                        OfficeApp(
                            shown = vm.shown,
                            behind = vm.behind,
                            motion = vm.motion,
                            onBack = { vm.back() },
                            today = vm.today,
                            clockHour = vm.clockHour,
                            hours = vm.hours,
                            form = vm.form,
                            theme = vm.theme,
                            textSize = vm.textSize,
                            // The bars and any camera cutout, the header rising beside a centred hole (Cutout.kt).
                            insets = pageInsets(),
                            onOpen = vm::open,
                            onHome = vm::goHome,
                            onForm = vm::chooseForm,
                            onTheme = { t ->
                                crown.finish()
                                if (t != vm.theme) dissolve.change { vm.chooseTheme(t) }
                            },
                            onTextSize = { t -> if (t != vm.textSize) dissolve.change { vm.chooseTextSize(t) } },
                            reminders = vm.reminders,
                            reminderStatus = vm.reminderStatus,
                            onReminders = vm::changeReminders,
                            onTurnOn = ::turnOnReminders,
                            onTurnOff = { vm.setRemindersOn(false) },
                            onAllowNotifications = ::openNotificationSettings,
                            onAllowExact = ::openExactAlarmSettings,
                            onFollowSun = ::followSun,
                            onAllowLocation = ::openAppSettings,
                            onSearch = vm::search,
                            onFindAgain = vm::findAgain,
                            pageUnder = vm::pageUnder,
                            entries = vm.entries.map { it.id },
                            newcomer = vm.newcomer,
                        )
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        openFrom(intent)
    }

    override fun onResume() {
        super.onResume()
        rememberFast(this)
        vm.inFront = true
        vm.refreshReminderStatus()
        // Each visit extends the reminder schedule and keeps the widget current. For solar
        // reminders, update again when the phone reports its location.
        vm.syncReminders()
        vm.refreshPlace()
        vm.refreshWidgets()
        // Home may have been left showing an hour that has since passed.
        vm.refreshClock()
        // A return on a new day is that day's visit.
        vm.countVisit()
    }

    override fun onPause() {
        super.onPause()
        vm.inFront = false
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        // Back from a dialog or another app, the status bar is put away again.
        if (hasFocus) hideStatusBar()
    }

    /**
     * The clock and notifications put away while the app is open: a swipe down from the top
     * brings the status bar over the page for a moment, without moving the page, and it goes
     * again by itself. The navigation bar stays, so Back and Home are where the reader expects
     * them.
     */
    private fun hideStatusBar() {
        val bars = WindowCompat.getInsetsController(window, window.decorView)
        bars.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars.hide(WindowInsetsCompat.Type.statusBars())
    }

    /**
     * The status and navigation bars' icons, light over the Apse and dark over the Nave, whatever
     * the phone's own mode; and the launch screen of the next start in the same theme.
     */
    private fun dress(choice: ThemeChoice, dark: Boolean) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { dark },
            navigationBarStyle = SystemBarStyle.auto(LIGHT_SCRIM, DARK_SCRIM) { dark },
        )
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            splashScreen.setSplashScreenTheme(if (choice == ThemeChoice.DEFAULT) Resources.ID_NULL else choice.window)
        }
    }

    /**
     * Reminders open their scheduled hour, launcher shortcuts resolve the date when tapped, and
     * the widget opens today's home or the hour now.
     */
    private fun openFrom(intent: Intent?) {
        if (intent?.action == Widgets.HOME) return vm.goHome()
        val hour = intent?.getStringExtra(EXTRA_HOUR) ?: return
        if (intent.action == Shortcuts.OPEN) {
            Shortcuts.page(hour)?.let(vm::open)
            return
        }
        val date = intent.getStringExtra(EXTRA_DATE)?.let { runCatching { LocalDate.parse(it) }.getOrNull() } ?: return
        vm.open(Page.Hour(date, hour))
    }

    private fun turnOnReminders() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && !Notifications.allowed(this)) {
            askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else {
            vm.setRemindersOn(true)
        }
    }

    private fun followSun(on: Boolean) {
        if (on && !PhoneLocation.allowed(this)) {
            askLocation.launch(Manifest.permission.ACCESS_COARSE_LOCATION)
        } else {
            vm.setFollowSun(on)
        }
    }

    /** The app's own settings page, where its location permission is. */
    private fun openAppSettings() {
        startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
    }

    private fun openNotificationSettings() {
        startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, packageName))
    }

    private fun openExactAlarmSettings() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            startActivity(Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, Uri.parse("package:$packageName")))
        }
    }
}

/**
 * The app on its plaster wall, for the screenshot tests: `page` shown with whichever of `home`,
 * `hour`, `ordo` and the year's `course` is its content, still. `newcomer` is a reader's first week.
 */
@Composable
fun OfficeApp(
    page: Page,
    today: LocalDate,
    hours: List<String>,
    home: HomeView?,
    hour: HourView?,
    ordo: OrdoMonthView?,
    error: String?,
    form: String,
    theme: ThemeChoice,
    textSize: TextSize,
    insets: PaddingValues,
    onOpen: (Page) -> Unit,
    onHome: () -> Unit,
    onForm: (String) -> Unit,
    onTheme: (ThemeChoice) -> Unit,
    onTextSize: (TextSize) -> Unit,
    reminders: ReminderSettings,
    reminderStatus: ReminderStatus,
    onReminders: (ReminderSettings) -> Unit,
    onTurnOn: () -> Unit,
    onTurnOff: () -> Unit,
    onAllowNotifications: () -> Unit,
    onAllowExact: () -> Unit,
    onFollowSun: (Boolean) -> Unit = {},
    onAllowLocation: () -> Unit = {},
    entry: Long = 0,
    entries: List<Long> = listOf(entry),
    newcomer: Boolean = false,
    find: FindView? = null,
    feast: FeastPageView? = null,
    course: List<CourseMonthView>? = null,
    pageUnder: (Long) -> Page? = { null },
    // Home's screenshots are composed at 6 pm; About lights the same hour.
    clockHour: Int = 18,
) {
    val content = when {
        error != null -> Content.Failed(error)
        page is Page.Home -> home?.let(Content::Home)
        page is Page.Hour -> hour?.takeIf { it.hour == page.hour }?.let(Content::Hour)
        page is Page.Ordo -> ordo?.takeIf { it.year == page.year && it.month == page.month }?.let(Content::Ordo)
        page is Page.Find -> find?.let(Content::Find)
        page is Page.Feast -> feast?.takeIf { it.id == page.id }?.let(Content::Feast)
        page is Page.Year || page is Page.About -> Content.Year(course.orEmpty())
        else -> Content.Drawn
    }
    OfficeApp(
        shown = content?.let { Shown(Entry(entry, page), it) },
        behind = null,
        motion = Motion.FADE,
        onBack = null,
        today = today,
        clockHour = clockHour,
        hours = hours,
        form = form,
        theme = theme,
        textSize = textSize,
        insets = insets,
        onOpen = onOpen,
        onHome = onHome,
        onForm = onForm,
        onTheme = onTheme,
        onTextSize = onTextSize,
        reminders = reminders,
        reminderStatus = reminderStatus,
        onReminders = onReminders,
        onTurnOn = onTurnOn,
        onTurnOff = onTurnOff,
        onAllowNotifications = onAllowNotifications,
        onAllowExact = onAllowExact,
        onFollowSun = onFollowSun,
        onAllowLocation = onAllowLocation,
        pageUnder = pageUnder,
        entries = entries,
        newcomer = newcomer,
    )
}

/**
 * The app on its plaster wall: the page shown, under the shared header and menu. A new page
 * comes in as `motion` says, over the wall, once its content is ready; until then the page
 * before it stays. With `onBack`, the back gesture draws the page `behind` in as it is made. In a
 * reader's first week (`newcomer`) home offers the introduction.
 */
@Composable
fun OfficeApp(
    shown: Shown?,
    behind: Shown?,
    motion: Motion,
    onBack: (() -> Unit)?,
    today: LocalDate,
    /** The clock hour (0–23) at the last minute's check: About lights it and invites to it (tests: 6 pm, as home's). */
    clockHour: Int = 18,
    hours: List<String>,
    form: String,
    theme: ThemeChoice,
    textSize: TextSize,
    insets: PaddingValues,
    onOpen: (Page) -> Unit,
    onHome: () -> Unit,
    onForm: (String) -> Unit,
    onTheme: (ThemeChoice) -> Unit,
    onTextSize: (TextSize) -> Unit,
    reminders: ReminderSettings,
    reminderStatus: ReminderStatus,
    onReminders: (ReminderSettings) -> Unit,
    onTurnOn: () -> Unit,
    onTurnOff: () -> Unit,
    onAllowNotifications: () -> Unit,
    onAllowExact: () -> Unit,
    onFollowSun: (Boolean) -> Unit = {},
    onAllowLocation: () -> Unit = {},
    onSearch: (String) -> Unit = {},
    onFindAgain: () -> Unit = { onOpen(Page.Find("")) },
    pageUnder: (Long) -> Page? = { null },
    entries: List<Long>,
    newcomer: Boolean = false,
) {
    // About's words are the core's, the menu's name for the page and home's introduction among them.
    val aboutView = remember { about() }
    // The menu, or on a wide screen the header's Settings panel (the theme and text size).
    var overlay by remember { mutableStateOf(Overlay.NONE) }
    // Whatever moves to another page puts it away, a link in the page as well as the header's.
    LaunchedEffect(entries.lastOrNull()) { overlay = Overlay.NONE }
    // Each visit keeps its own scroll position and open sections, for Back and for a return
    // after Android has closed the app; a visit's state goes when it leaves the way back.
    val visits = rememberSaveableStateHolder()
    var kept by rememberSaveable { mutableStateOf(entries) }
    LaunchedEffect(entries) {
        (kept - entries.toSet()).forEach(visits::removeState)
        kept = entries
    }
    // The page shown, moved to as each is ready; the back gesture seeks it toward the page behind.
    val screen = remember { SeekableTransitionState(shown) }
    val latest by rememberUpdatedState(shown)
    var revealing by remember { mutableStateOf(false) }
    LaunchedEffect(shown) { screen.animateTo(shown) }
    val scope = rememberCoroutineScope()
    if (onBack != null) {
        PredictiveBackHandler(enabled = entries.size > 1) { progress ->
            val under = behind
            try {
                overlay = Overlay.NONE
                if (under != null) {
                    revealing = true
                    progress.collect { screen.seekTo(it.progress, under) }
                } else {
                    progress.collect {}
                }
                onBack()
            } catch (e: CancellationException) {
                // Let go short of the edge: the page settles back where it was.
                scope.launch { screen.animateTo(latest) }
                throw e
            } finally {
                revealing = false
            }
        }
    }
    // The web's desktop composition from its breakpoint up: a tablet, or a phone on its side.
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // The menu belongs to the narrow screen and Settings to the wide one: neither survives a
        // rotation or resize across the breakpoint, to come back later unasked.
        val wide = maxWidth >= WideFrom
        LaunchedEffect(wide) { overlay = Overlay.NONE }
        CompositionLocalProvider(LocalWide provides wide, LocalPrefs provides Prefs(theme, onTheme, textSize, onTextSize)) {
            // After Compline, Apse's wall settles into a deeper night blue full-bleed under the side bars too.
            val context = LocalContext.current
            val homeView = (screen.targetState?.content as? Content.Home)?.view
            val settledWall = remember(homeView?.complineNightDate, Prayed.version) {
                homeView?.complineNightDate?.let {
                    "compline" in Prayed.hours(context, LocalDate.of(it.year, it.month, it.day))
                } == true
            }
            val play = LocalCrown.current?.play
            if (play == null) {
                PlasterWall()
                if (LocalPalette.current.dark && settledWall) Box(Modifier.fillMaxSize().background(SettledApseWallVeil))
            } else {
                // Keep the same crop under the bars while the plaster changes in place.
                CompositionLocalProvider(LocalPalette provides Nave) { PlasterWall() }
                Box(Modifier.fillMaxSize().graphicsLayer { alpha = 1f - play.frame.daylight }) {
                    CompositionLocalProvider(LocalPalette provides Apse) { PlasterWall() }
                    if (settledWall) Box(Modifier.fillMaxSize().background(SettledApseWallVeil))
                }
            }
            // The wall runs under the bars; the page keeps clear of them at the sides (the screens
            // take the top and bottom themselves, so their backgrounds run under the bars).
            val direction = LocalLayoutDirection.current
            val travel = with(LocalDensity.current) { TRAVEL.roundToPx() }
            rememberTransition(screen).AnimatedContent(
                Modifier.padding(start = insets.calculateStartPadding(direction), end = insets.calculateEndPadding(direction)),
                transitionSpec = { moving(if (revealing) Motion.BACK else motion, travel) },
                contentKey = { it?.entry?.id },
            ) { visit ->
                if (visit == null) {
                    Preparing(insets, active = latest == null)
                    return@AnimatedContent
                }
                val page = visit.entry.page
                val front = visit.entry.id == screen.targetState?.entry?.id
                val nav = SiteNav(
                    onOrdo = {
                        overlay = Overlay.NONE
                        // The ordo at the day shown, as the web's /calendar opens at today's row.
                        onOpen(
                            when (page) {
                                is Page.Home -> Page.Ordo(page.date.year, page.date.monthValue, page.date.dayOfMonth)
                                is Page.Hour -> Page.Ordo(page.date.year, page.date.monthValue, page.date.dayOfMonth)
                                is Page.Ordo -> Page.Ordo(page.year, page.month)
                                is Page.Year -> Page.Year(page.year)
                                Page.Reminders, Page.About, is Page.Find, is Page.Feast -> Page.Ordo(today.year, today.monthValue, today.dayOfMonth)
                            },
                        )
                    },
                    ordoCurrent = page is Page.Ordo || page is Page.Year || page is Page.Find || page is Page.Feast,
                    onReminders = { overlay = Overlay.NONE; onOpen(Page.Reminders) },
                    remindersCurrent = page is Page.Reminders,
                    about = aboutView.menu,
                    onAbout = { overlay = Overlay.NONE; onOpen(Page.About) },
                    aboutCurrent = page is Page.About,
                    settingsOpen = overlay == Overlay.SETTINGS,
                    onSettings = { overlay = overlay.toggled(Overlay.SETTINGS) },
                )
                // Where the page's header beam ends, measured so a wrapped 200%-font header or
                // a taller wide header is never covered by the menu panel.
                var headerFootPx by remember { mutableIntStateOf(-1) }
                val chrome: @Composable () -> Unit = {
                    val density = LocalDensity.current
                    val availableWidth = this@BoxWithConstraints.maxWidth - insets.calculateStartPadding(direction) - insets.calculateEndPadding(direction)
                    val topOffset = if (headerFootPx >= 0) with(density) { headerFootPx.toDp() } else if (LocalWide.current) 61.dp else 56.dp
                    val panelLimit = (availableWidth - Gutter * 2).coerceAtLeast(0.dp)
                    val panelHeightLimit = (this@BoxWithConstraints.maxHeight - insets.calculateTopPadding() - insets.calculateBottomPadding() - topOffset - 32.dp).coerceAtLeast(120.dp)
                    Box(Modifier.fillMaxWidth()) {
                        SiteHeader(
                            onHome = { overlay = Overlay.NONE; onHome() },
                            menuOpen = overlay == Overlay.MENU,
                            onMenu = { overlay = overlay.toggled(Overlay.MENU) },
                            nav = nav,
                            modifier = Modifier.onGloballyPositioned { coords ->
                                val h = coords.size.height
                                if (h > 0 && h != headerFootPx) headerFootPx = h
                            },
                        )
                        // Only the page in front opens the menu: the one leaving keeps none.
                        if (front && !LocalWide.current) {
                            MenuPanel(
                                visible = overlay == Overlay.MENU,
                                onOrdo = nav.onOrdo,
                                onOrdoCurrent = nav.ordoCurrent,
                                onReminders = nav.onReminders,
                                onRemindersCurrent = nav.remindersCurrent,
                                about = nav.about,
                                onAbout = nav.onAbout,
                                onAboutCurrent = nav.aboutCurrent,
                                theme = theme,
                                onTheme = onTheme,
                                textSize = textSize,
                                onTextSize = onTextSize,
                                onDismiss = { overlay = Overlay.NONE },
                                topOffset = topOffset,
                                maxWidth = panelLimit,
                                maxHeight = panelHeightLimit,
                            )
                        }
                        if (front && LocalWide.current) {
                            // Under the header's end: the nav shell is held to 68rem and centred. The width is
                            // in the text size's dp, as the shell's 1088dp is, so the panel keeps to the
                            // Settings button at every size; the shell stands between the side insets.
                            MenuPanel(
                                visible = overlay == Overlay.SETTINGS,
                                onOrdo = nav.onOrdo,
                                onOrdoCurrent = nav.ordoCurrent,
                                onReminders = nav.onReminders,
                                onRemindersCurrent = nav.remindersCurrent,
                                about = nav.about,
                                onAbout = nav.onAbout,
                                onAboutCurrent = nav.aboutCurrent,
                                theme = theme,
                                onTheme = onTheme,
                                textSize = textSize,
                                onTextSize = onTextSize,
                                onDismiss = { overlay = Overlay.NONE },
                                topOffset = topOffset,
                                prefsOnly = true,
                                end = ((availableWidth - 1088.dp) / 2).coerceAtLeast(0.dp) + Gutter,
                                maxWidth = panelLimit,
                                maxHeight = panelHeightLimit,
                            )
                        }
                    }
                }
                val welcome = LocalFirstLight.current?.takeIf { front && it.entry == visit.entry && overlay == Overlay.NONE }
                visits.SaveableStateProvider(visit.entry.id) {
                    val content = visit.content
                    VisitSurface(content, front) {
                        when {
                            content is Content.Failed && content.title.isEmpty() -> Message(content.message, insets)
                            content is Content.Failed -> Failure(
                                content,
                                chrome,
                                insets,
                                onToday = { if (page == Page.Home(today)) onOpen(Page.Home(today)) else onHome() },
                            )
                            page is Page.Home && content is Content.Home -> CompositionLocalProvider(LocalFirstLight provides welcome) {
                                HomeScreen(
                                    view = content.view,
                                    lightMoves = content.seen,
                                    date = page.date,
                                    today = today,
                                    chrome = chrome,
                                    insets = insets,
                                    onDate = { onOpen(Page.Home(it)) },
                                    onHour = { d, h -> onOpen(Page.Hour(d, h)) },
                                    onOrdoDay = { onOpen(Page.Ordo(page.date.year, page.date.monthValue, page.date.dayOfMonth)) },
                                    onFeast = { onOpen(Page.Feast(it)) },
                                    introduction = aboutView.introduction.takeIf { newcomer },
                                    onIntroduction = { onOpen(Page.About) },
                                )
                            }
                            page is Page.Hour && content is Content.Hour -> CompositionLocalProvider(LocalFirstLight provides welcome) {
                                HourScreen(
                                    view = content.view,
                                    date = page.date,
                                    today = today,
                                    hours = hours,
                                    form = form,
                                    chrome = chrome,
                                    insets = insets,
                                    onDate = { onOpen(Page.Hour(it, page.hour)) },
                                    onForm = onForm,
                                    onHour = { d, h -> onOpen(Page.Hour(d, h)) },
                                    onAllHours = { onOpen(Page.Home(page.date)) },
                                    onFeast = { onOpen(Page.Feast(it)) },
                                    onAbout = { onOpen(Page.About) },
                                )
                            }
                            page is Page.Ordo && content is Content.Ordo -> OrdoScreen(
                                month = content.view,
                                year = page.year,
                                monthNumber = page.month,
                                today = today,
                                chrome = chrome,
                                insets = insets,
                                onMonth = { y, m -> onOpen(Page.Ordo(y, m)) },
                                onToday = { onOpen(Page.Ordo(today.year, today.monthValue, today.dayOfMonth)) },
                                onYear = { onOpen(Page.Year(it)) },
                                onDay = { onOpen(Page.Home(it)) },
                                onFind = { onOpen(Page.Find("")) },
                                onFeast = { onOpen(Page.Feast(it)) },
                                focusDay = page.day,
                            )
                            page is Page.Find && content is Content.Find -> FindScreen(
                                view = content.view,
                                query = page.query,
                                chrome = chrome,
                                insets = insets,
                                onQuery = onSearch,
                                onFeast = { onOpen(Page.Feast(it)) },
                                onDay = { onOpen(Page.Home(it)) },
                                onOrdo = { onOpen(Page.Ordo(today.year, today.monthValue, today.dayOfMonth)) },
                            )
                            page is Page.Feast && content is Content.Feast -> FeastScreen(
                                view = content.view,
                                chrome = chrome,
                                insets = insets,
                                // Named for the day or the ordo it was opened from, and back to it as
                                // Back goes (the web's `back_link`); else the search.
                                back = feastBack(pageUnder(visit.entry.id), today),
                                onBack = { onBack?.invoke() },
                                onFind = onFindAgain,
                                onFeast = { onOpen(Page.Feast(it)) },
                                onDay = { onOpen(Page.Home(it)) },
                            )
                            page is Page.Year -> OrdoYearScreen(
                                view = remember(page.year) { ordoYear(page.year) },
                                course = (content as? Content.Year)?.course,
                                today = today,
                                chrome = chrome,
                                insets = insets,
                                onMonth = { y, m -> onOpen(Page.Ordo(y, m)) },
                                onToday = { onOpen(Page.Ordo(today.year, today.monthValue, today.dayOfMonth)) },
                                onYear = { onOpen(Page.Year(it)) },
                                onDay = { onOpen(Page.Ordo(it.year, it.monthValue, it.dayOfMonth)) },
                                onFind = { onOpen(Page.Find("")) },
                                onFeast = { onOpen(Page.Feast(it)) },
                            )
                            page is Page.Reminders -> RemindersScreen(
                                settings = reminders,
                                status = reminderStatus,
                                chrome = chrome,
                                insets = insets,
                                onChange = onReminders,
                                onTurnOn = onTurnOn,
                                onTurnOff = onTurnOff,
                                onAllowNotifications = onAllowNotifications,
                                onAllowExact = onAllowExact,
                                today = today,
                                onFollowSun = onFollowSun,
                                onAllowLocation = onAllowLocation,
                            )
                            page is Page.About -> AboutScreen(
                                view = aboutView,
                                today = today,
                                clockHour = clockHour,
                                reminders = reminders,
                                chrome = chrome,
                                insets = insets,
                                onOpen = onOpen,
                                course = (content as? Content.Year)?.course,
                            )
                            else -> Preparing(insets, active = front)
                        }
                    }
                }
            }
        }
    }
}

/** Keep each date's gilding through the whole turn, including a partly revealed Back gesture. */
@Composable
private fun VisitSurface(content: Content, front: Boolean, page: @Composable () -> Unit) {
    val base = if (LocalPalette.current.dark) Apse else Nave
    val season = when (content) {
        is Content.Home -> content.view.ornament
        is Content.Hour -> content.view.ornament
        else -> ""
    }
    CompositionLocalProvider(
        LocalPalette provides seasoned(base, season),
        LocalOrnament provides ornament(base, season),
        LocalPageFront provides front,
    ) {
        // The page leaving is gone to a screen reader at once: it speaks the one coming in.
        Box(if (front) Modifier else Modifier.clearAndSetSemantics {}) { page() }
    }
}

/** How far a page travels as it comes in or leaves (Material's shared axis). */
private val TRAVEL = 30.dp

/**
 * The page's motion: along the axis, deeper and later from the end, back and earlier from the
 * start, the leaving page gone before the coming one settles, so the two never overlap for
 * long; or, with no order between them, a fade through the wall. The system's animation scale
 * governs it, so Remove animations shows each page at once.
 */
private fun AnimatedContentTransitionScope<Shown?>.moving(motion: Motion, travel: Int): ContentTransform {
    // The wall first: on a launch, home comes into the light on the wall the splash showed, over
    // Tempo's dim, opacity only (iOS's `Loaded` does the same once a launch). Only from nothing
    // composed yet, so never on a return to home within the session.
    if (initialState == null && targetState?.entry?.page is Page.Home) {
        return fadeIn(Tempo.dimIn.spec()) togetherWith fadeOut(Tempo.turnOut.spec()) using null
    }
    val transform = when (motion) {
        Motion.FADE -> fadeIn(Tempo.turnIn.spec()) togetherWith fadeOut(Tempo.turnOut.spec())
        else -> {
            val on = if (motion == Motion.BACK || motion == Motion.PREVIOUS) -1 else 1
            (slideInHorizontally(Tempo.travel.spec()) { on * travel } + fadeIn(Tempo.turnIn.spec())) togetherWith
                (slideOutHorizontally(Tempo.travel.spec()) { -on * travel } + fadeOut(Tempo.turnOut.spec()))
        }
    }
    return transform using null
}

/**
 * "Preparing the office…", only when composing takes long enough to be noticed: it waits 400ms and
 * then fades in over 200, so a quick open or cold start never flashes it (the iOS app's `Preparing`).
 */
@Composable
private fun Preparing(insets: PaddingValues, active: Boolean) {
    var shown by remember { mutableStateOf(false) }
    // AnimatedContent may still be carrying the old page when the delay expires.
    LaunchedEffect(active) {
        if (!active) return@LaunchedEffect
        delay(400)
        shown = true
    }
    val fade by animateFloatAsState(if (shown) 1f else 0f, Tempo.preparing.spec(), label = "preparing")
    Box(Modifier.fillMaxSize().alpha(fade).then(if (shown && active) Modifier else Modifier.clearAndSetSemantics {})) {
        Message("Preparing the office…", insets)
    }
}

/**
 * A page that could not be shown, as the web's notice: its title in the day's ink, what failed in
 * the muted ink, and the ways on, to today and to report it.
 */
@Composable
private fun Failure(failed: Content.Failed, chrome: @Composable () -> Unit, insets: PaddingValues, onToday: () -> Unit) {
    val p = LocalPalette.current
    val context = LocalContext.current
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val top = insets.calculateTopPadding()
        val bottom = insets.calculateBottomPadding()
        val tall = (maxHeight - top - bottom).coerceAtLeast(0.dp)
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(top = top, bottom = bottom),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.fillMaxWidth().heightIn(min = tall),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                chrome()
                Column(Modifier.padding(24.dp).widthIn(max = 480.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(failed.title, Modifier.semantics { heading() }, style = Type.dayName.copy(color = p.text, textAlign = TextAlign.Center))
                    if (failed.message.isNotEmpty()) {
                        Text(failed.message, Modifier.padding(top = 8.dp), style = Type.body.copy(color = p.muted, textAlign = TextAlign.Center))
                    }
                    Text(
                        "Go to today",
                        Modifier.padding(top = 12.dp).heightIn(min = 44.dp).tap { onToday() }.padding(vertical = 12.dp).goldUnderline(true, p.goldLine),
                        style = Type.label(16f, 0.08f).copy(color = p.accent, fontFeatureSettings = ALL_SMALL_CAPS),
                    )
                    Text(
                        "Report a problem",
                        Modifier.heightIn(min = 44.dp).tap(action = "report a problem") {
                            runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(failureWords().reportUrl))) }
                        }.wrapContentHeight(),
                        style = Type.small.copy(color = p.accent, textDecoration = TextDecoration.Underline, textAlign = TextAlign.Center),
                    )
                }
                Spacer(Modifier.height(0.dp))
            }
        }
    }
}

@Composable
private fun Message(text: String, insets: PaddingValues) {
    Box(Modifier.fillMaxSize().padding(insets), contentAlignment = Alignment.Center) {
        Text(text, Modifier.padding(24.dp), style = Type.body.copy(color = LocalPalette.current.muted, textAlign = TextAlign.Center))
    }
}
