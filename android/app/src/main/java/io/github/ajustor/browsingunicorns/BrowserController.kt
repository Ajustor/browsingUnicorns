package io.github.ajustor.browsingunicorns

import android.content.Context
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.mobile.AppOffer
import uniffi.mobile.BlockerInfo
import uniffi.mobile.BrowserState
import uniffi.mobile.CredentialChoice
import uniffi.mobile.CredentialOffer
import uniffi.mobile.ExtensionInfo
import uniffi.mobile.MobileBrowser
import uniffi.mobile.MobileException
import uniffi.mobile.SavedCredential
import uniffi.mobile.SuggestionInfo
import uniffi.mobile.SyncInfo
import uniffi.mobile.UserScriptInfo
import uniffi.mobile.WebAppInfo

enum class Screen { Browser, Tabs, History, Bookmarks, Sync, Extensions, Settings, Apps }

/**
 * The screen's state, refreshed from the Rust core after every action, and
 * the actions themselves. Sync rounds run on the IO dispatcher. [context]
 * gives the messages' texts, in the app's language.
 */
class BrowserController(
    private val context: Context,
    val browser: MobileBrowser,
    val views: WebViews,
    private val downloads: Downloads,
    val updates: AppUpdates,
    private val scope: CoroutineScope,
) {
    var state by mutableStateOf(browser.state())

    /** A site's request (camera, location...) waiting for the user. */
    var siteAsk by mutableStateOf<SiteAsk?>(null)
        private set

    /** The shown page stopped answering: the user may stop it. */
    var stuck by mutableStateOf(false)
        private set
    private var askStuckAfter = 0L

    /** The user waits for the stuck page: asked again only after a while. */
    fun waitForStuckPage() {
        stuck = false
        askStuckAfter = SystemClock.uptimeMillis() + STUCK_ASK_AGAIN_MS
    }

    fun stopStuckPage() {
        stuck = false
        views.stopStuckPage()
    }

    var sync by mutableStateOf(browser.syncInfo())
        private set
    var screen by mutableStateOf(Screen.Browser)

    /** The series the tabs grid shows: the private tabs, or the others. */
    var showPrivate by mutableStateOf(false)

    /** The tab shown is private (its bars turn anthracite). */
    val activePrivate: Boolean
        get() = state.tabs.firstOrNull { it.id == state.active }?.private == true

    /** Shows the tabs grid on the series of the tab shown. */
    fun openTabs() {
        views.captureActive()
        showPrivate = activePrivate
        screen = Screen.Tabs
    }
    var progress by mutableIntStateOf(100)
        private set
    var message by mutableStateOf<String?>(null)

    /** A download just saved, offered to open. */
    var downloadDone by mutableStateOf<DownloadDone?>(null)

    /** Opens [download] (the bar's action). */
    fun openDownload(download: DownloadDone) = downloads.open(download)
    var syncing by mutableStateOf(false)
        private set
    var extensions by mutableStateOf<List<ExtensionInfo>>(emptyList())
        private set
    var installing by mutableStateOf(false)
        private set
    var userScripts by mutableStateOf<List<UserScriptInfo>>(emptyList())
        private set

    /** The ad blocker on the active tab's page. */
    var blocker by mutableStateOf<BlockerInfo?>(null)
        private set

    /** A sign-in typed in a page, that the user is asked to save. */
    var credentialOffer by mutableStateOf<CredentialOffer?>(null)
        private set

    // --- Bars folded away while reading ---------------------------------------

    /** The page scrolled down: the address bar shrinks to the site's name, the bottom bar hides. */
    var barsCollapsed by mutableStateOf(false)
        private set

    /** How far the page is pulled down past its top (pixels), to reload it. */
    var pull by mutableFloatStateOf(0f)
        private set

    private val density = context.resources.displayMetrics.density

    /** Scrolled this far one way (pixels, signed) since the last change of way. */
    private var scrollRun = 0
    private var ignoreScrollUntil = 0L

    /** The shown page scrolled from [oldY] to [y]: down folds the bars, up brings them back. */
    private fun onScrolled(y: Int, oldY: Int) {
        if (y <= TOP_SLOP_DP * density) return foldBars(false)
        // The page's own size changed when the bars did: not the user's scroll.
        if (SystemClock.uptimeMillis() < ignoreScrollUntil) return
        val dy = y - oldY
        scrollRun = if (dy == 0 || (dy > 0) == (scrollRun > 0)) scrollRun + dy else dy
        val threshold = SCROLL_THRESHOLD_DP * density
        if (scrollRun > threshold) foldBars(true) else if (scrollRun < -threshold) foldBars(false)
    }

    /** Brings the bars back (a tap on the folded address bar, a new page). */
    fun expandBars() = foldBars(false)

    private fun foldBars(collapsed: Boolean) {
        scrollRun = 0
        if (barsCollapsed == collapsed) return
        barsCollapsed = collapsed
        ignoreScrollUntil = SystemClock.uptimeMillis() + 300
    }

    /** A page's element in full screen (a video), and how to leave it. */
    var fullscreen by mutableStateOf<android.view.View?>(null)
        private set
    private var leaveFullscreen: (() -> Unit)? = null

    /** Leaves the full screen of a page's element. */
    fun exitFullscreen() {
        leaveFullscreen?.invoke()
        fullscreen = null
        leaveFullscreen = null
    }

    /** Removes the history, the cookies and site data, the cache. */
    fun clearBrowsingData(history: Boolean, cookies: Boolean, cache: Boolean) {
        if (history) act { clearHistory() }
        if (cookies) {
            android.webkit.CookieManager.getInstance().removeAllCookies(null)
            android.webkit.WebStorage.getInstance().deleteAllData()
        }
        if (cache) views.clearCache()
        message = context.getString(R.string.browsing_data_cleared)
    }

    // --- Long press, sharing ---------------------------------------------------

    /** A link or an image held down in the page: its menu shows. */
    var longPress by mutableStateOf<LongPressTarget?>(null)

    /** Opens [url] in a new tab behind the one shown, or in a private tab (shown). */
    fun openInNewTab(from: ULong, url: String, private: Boolean) {
        if (private) {
            act { openTab(url, true) }
        } else {
            act { onNewWindow(from, url) }
            message = context.getString(R.string.opened_in_new_tab)
        }
    }

    fun saveImage(target: LongPressTarget) {
        target.image?.let { views.saveImage(target.tab, it) }
    }

    /** Puts [text] on the clipboard. */
    fun copy(text: String) {
        val clipboard = context.getSystemService(android.content.ClipboardManager::class.java) ?: return
        clipboard.setPrimaryClip(android.content.ClipData.newPlainText(text, text))
        // Android 13+ says it itself.
        if (android.os.Build.VERSION.SDK_INT < 33) message = context.getString(R.string.copied)
    }

    /** Android's share sheet for [text]. */
    fun share(text: String, subject: String? = null) {
        val send = android.content.Intent(android.content.Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(android.content.Intent.EXTRA_TEXT, text)
        subject?.takeIf { it.isNotBlank() }?.let { send.putExtra(android.content.Intent.EXTRA_SUBJECT, it) }
        val chooser = android.content.Intent.createChooser(send, null)
            .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { context.startActivity(chooser) }
    }

    /** Shares the shown page's address. */
    fun sharePage() {
        val url = state.activeUrl ?: return
        share(url, state.tabs.firstOrNull { it.id == state.active }?.title)
    }

    // --- A site's window (a sign-in) -----------------------------------------

    /** The window a page opened, over the browser, and the address it shows. */
    var popupWindow by mutableStateOf<android.webkit.WebView?>(null)
        private set
    var popupWindowUrl by mutableStateOf<String?>(null)
        private set

    fun closePopupWindow() = views.closePopupWindow()

    /** Back in the site's window: its previous page, else it closes. */
    fun popupWindowBack() {
        val popup = popupWindow ?: return
        if (popup.canGoBack()) popup.goBack() else closePopupWindow()
    }

    // --- Find in page ----------------------------------------------------------

    /** Find in page is open (its bar in place of the address bar). */
    var finding by mutableStateOf(false)
        private set

    /** The match shown (from 0) and how many there are. */
    var findActive by mutableIntStateOf(0)
        private set
    var findCount by mutableIntStateOf(0)
        private set

    fun openFind() {
        findActive = 0
        findCount = 0
        expandBars()
        finding = true
    }

    fun closeFind() {
        if (!finding) return
        finding = false
        views.clearFind()
    }

    fun find(text: String) = views.find(text)

    fun findNext(forward: Boolean) = views.findNext(forward)

    // --- Computer version, dark pages -----------------------------------------

    /** The shown tab asks for the sites' computer version. */
    var desktop by mutableStateOf(false)
        private set

    fun toggleDesktop() {
        val tab = state.active ?: return
        views.setDesktop(tab, !views.isDesktop(tab))
        desktop = views.isDesktop(tab)
    }

    var darkPages by mutableStateOf(views.darkPages)
        private set

    fun changeDarkPages(dark: Boolean) {
        views.darkPages = dark
        darkPages = dark
    }

    /** The extension popup shown, and its title. */
    var popup by mutableStateOf<android.webkit.WebView?>(null)
        private set
    var popupTitle by mutableStateOf("")
        private set

    private var lastSync = 0L

    init {
        views.onChange = ::refresh
        views.onProgress = {
            progress = it
            refreshBlocker()
        }
        views.onPanel = { popup = it }
        views.onFullscreen = { view, leave ->
            fullscreen = view
            leaveFullscreen = leave
        }
        views.onLinkTab = { message = context.getString(R.string.opened_in_new_tab) }
        views.askSite = { siteAsk = it }
        views.onStuck = { stuck = it && SystemClock.uptimeMillis() >= askStuckAfter }
        views.onScrolled = ::onScrolled
        views.onNavigation = ::expandBars
        views.onPull = { pull = it }
        views.onPullRefresh = { refresh() }
        views.onLongPress = { longPress = it }
        views.onPopupWindow = {
            popupWindow = it
            popupWindowUrl = it?.url
        }
        views.onPlaying = { tabs ->
            val app = context.applicationContext
            if (tabs.isEmpty()) MediaService.stop(app) else MediaService.start(app, views.playingTitle())
        }
        popupWindow = views.popupWindow
        popupWindowUrl = popupWindow?.url
        views.onFindResult = { active, count ->
            findActive = active
            findCount = count
        }
        // A recreated activity: what the browser already showed.
        popup = views.panel
        views.fullscreen?.let { (view, leave) ->
            fullscreen = view
            leaveFullscreen = leave
        }
        updates.onMessage = { message = it }
        downloads.onMessage = { message = it }
        downloads.onDone = { downloadDone = it }
        refreshExtensions()
    }

    /** Shows an extension's popup; it sees the active tab. */
    fun openPopup(id: String, name: String) {
        val url = browser.extensionPopupUrl(id) ?: return
        popupTitle = name
        views.showPanel(url)
    }

    fun closePopup() {
        views.showPanel(null)
        browser.extensionPopupClosed()
    }

    fun openOptions(id: String) {
        val url = browser.extensionOptionsUrl(id) ?: return
        open(url, newTab = true)
    }

    fun refresh() {
        val before = state.active
        state = browser.state()
        if (state.active != before) {
            expandBars()
            // Find in page was the other tab's.
            closeFind()
            longPress = null
            stuck = false
        }
        desktop = state.active?.let { views.isDesktop(it) } == true
        credentialOffer = browser.pendingCredential()
        appOffer = state.active?.let { runCatching { browser.appOffer(it) }.getOrNull() }
        refreshBlocker()
    }

    // --- Sites installed as apps ----------------------------------------------

    /** What installing the shown page would make (null: it can't be). */
    var appOffer by mutableStateOf<AppOffer?>(null)
        private set

    /** The install window is open, for this offer. */
    var installingApp by mutableStateOf<AppOffer?>(null)

    /** An install is running (icon download). */
    var appBusy by mutableStateOf(false)
        private set

    var webApps by mutableStateOf<List<WebAppInfo>>(emptyList())
        private set

    fun refreshWebApps() {
        webApps = browser.webApps()
    }

    /** Opens the install window for the shown page. */
    fun offerInstall() {
        installingApp = appOffer ?: return
    }

    /**
     * Installs the shown page as [name]: its icon downloaded, then its
     * shortcut asked for on the home screen.
     */
    fun installApp(name: String) {
        val tab = state.active ?: return
        if (appBusy) return
        appBusy = true
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                try {
                    Result.success(browser.installApp(tab, name))
                } catch (e: MobileException) {
                    Result.failure<WebAppInfo>(Exception(reason(e)))
                }
            }
            appBusy = false
            installingApp = null
            result.onSuccess { app ->
                message = if (WebAppShortcuts.pin(context, app)) {
                    context.getString(R.string.app_installed, app.name)
                } else {
                    context.getString(R.string.app_installed_no_shortcut, app.name)
                }
            }.onFailure { message = context.getString(R.string.app_install_failed, it.message.orEmpty()) }
            refresh()
            refreshWebApps()
        }
    }

    fun openApp(app: WebAppInfo) = WebAppShortcuts.open(context, app)

    /** Puts [app]'s shortcut on the home screen again. */
    fun pinApp(app: WebAppInfo) {
        if (!WebAppShortcuts.pin(context, app)) message = context.getString(R.string.app_no_shortcut)
    }

    fun uninstallApp(app: WebAppInfo) {
        act { uninstallApp(app.id) }
        WebAppShortcuts.remove(context, app)
        message = context.getString(R.string.app_uninstalled, app.name)
        refreshWebApps()
    }

    // --- Passwords ------------------------------------------------------------

    fun answerCredential(choice: CredentialChoice) {
        act { answerCredential(choice) }
        refreshCredentials()
    }

    /** The saved sign-ins (and the sites never saved), for the settings. */
    var savedCredentials by mutableStateOf<List<SavedCredential>>(emptyList())
        private set

    fun refreshCredentials() {
        savedCredentials = browser.savedCredentials()
    }

    fun removeCredential(c: SavedCredential) {
        act { if (c.never) allowSavingFor(c.origin) else removeCredential(c.origin, c.username) }
        refreshCredentials()
    }

    private fun refreshBlocker() {
        blocker = state.active?.let { browser.blockerInfo(it) }
    }

    /** Runs [action], refreshes, and shows its error if it fails. */
    fun act(action: MobileBrowser.() -> Unit) {
        try {
            browser.action()
        } catch (e: MobileException) {
            message = reason(e)
        } catch (e: Exception) {
            // A bug of the core: kept for the report, the app goes on.
            CrashLog.caught("action", e)
            message = context.getString(R.string.something_went_wrong)
        }
        refresh()
    }

    /** What went wrong last time the app ran, offered to be shared (null: nothing). */
    var crashReport by mutableStateOf<String?>(null)

    /** What the address bar proposes for [input]: past searches, then pages of the history. */
    fun suggest(input: String): List<SuggestionInfo> =
        if (input.isBlank()) emptyList() else browser.suggest(input, 6u)

    /** Moves tab [id] where tab [target] is (both of the same series). */
    fun moveTab(id: ULong, target: ULong) {
        val to = state.tabs.indexOfFirst { it.id == target }
        if (to >= 0) act { moveTab(id, to.toUInt()) }
    }

    fun open(url: String, newTab: Boolean = false) {
        act { open(url, newTab) }
        screen = Screen.Browser
    }

    fun goBack(): Boolean = views.goBackActive()

    // --- Ad blocker ---------------------------------------------------------

    /** Installs the extensions' newer versions from their stores (once a day). */
    fun updateExtensions() {
        scope.launch {
            val updated = withContext(Dispatchers.IO) { runCatching { browser.updateExtensions() }.getOrDefault(0u) }
            if (updated > 0u) refreshExtensions()
        }
    }

    /** Loads the cached lists, and downloads them when due (once a day). */
    fun updateBlockerLists() {
        scope.launch {
            val changed = withContext(Dispatchers.IO) { browser.updateBlockerLists() }
            // A new engine: the scriptlets are asked again from the next page.
            if (changed) views.clearScriptlets()
            refresh()
        }
    }

    /** Turns the ad blocker on or off, then reloads the page. */
    fun setBlocker(enabled: Boolean) {
        act {
            setBlocker(enabled)
            views.clearScriptlets()
            reload()
        }
    }

    /** Turns the ad blocker on or off for [host], then reloads the page. */
    fun setBlockerForSite(host: String, enabled: Boolean) {
        act {
            setBlockerForSite(host, enabled)
            views.clearScriptlets()
            reload()
        }
    }

    // --- Developer tools ----------------------------------------------------

    var webDebugging by mutableStateOf(views.webDebugging)
        private set

    fun toggleWebDebugging() {
        views.webDebugging = !views.webDebugging
        webDebugging = views.webDebugging
        message = context.getString(if (webDebugging) R.string.web_debugging_on else R.string.web_debugging_off)
    }

    // --- Extensions ---------------------------------------------------------

    fun refreshExtensions() {
        extensions = browser.extensions()
        userScripts = browser.userScripts()
    }

    /** Downloads and installs a user script from its `.user.js` address. */
    fun installUserScript(url: String) {
        if (installing) return
        installing = true
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                try {
                    context.getString(R.string.user_script_installed, browser.installUserScript(url))
                } catch (e: MobileException) {
                    reason(e)
                }
            }
            installing = false
            refreshExtensions()
            message = result
        }
    }

    fun setUserScriptEnabled(id: String, enabled: Boolean) {
        act { setUserScriptEnabled(id, enabled) }
        refreshExtensions()
    }

    fun removeUserScript(id: String) {
        act { removeUserScript(id) }
        refreshExtensions()
    }

    /** Downloads and installs from a Chrome Web Store link or id. */
    fun installExtension(input: String) {
        if (installing) return
        installing = true
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                try {
                    context.getString(R.string.extension_installed, browser.installExtension(input))
                } catch (e: MobileException) {
                    reason(e)
                }
            }
            installing = false
            refreshExtensions()
            message = result
        }
    }

    /**
     * The extension of the Web Store page shown, when it isn't installed yet:
     * the store's own button only works in Chrome, so the app offers its own.
     */
    val storeOffer: StoreOffer?
        get() {
            val id = storeExtensionId(state.activeUrl) ?: return null
            if (extensions.any { it.id == id }) return null
            val title = state.tabs.firstOrNull { it.id == state.active }?.title.orEmpty()
            val name = title.substringBeforeLast(" - Chrome Web Store").trim()
            return StoreOffer(id, name)
        }

    fun setExtensionEnabled(id: String, enabled: Boolean) {
        act { setExtensionEnabled(id, enabled) }
        refreshExtensions()
    }

    fun removeExtension(id: String) {
        act { removeExtension(id) }
        refreshExtensions()
    }

    // --- Sync ---------------------------------------------------------------

    fun refreshSync() {
        sync = browser.syncInfo()
    }

    fun syncTurnOn() {
        act { syncTurnOn() }
        syncNow()
    }

    fun syncJoin(code: String) {
        act { syncJoin(code) }
        refreshSync()
        if (sync.enabled) syncNow()
    }

    fun syncTurnOff() {
        scope.launch {
            withContext(Dispatchers.IO) { runCatching { browser.syncTurnOff() } }
            refreshSync()
        }
    }

    fun syncNow() {
        if (syncing) return
        syncing = true
        refreshSync()
        scope.launch {
            val error = withContext(Dispatchers.IO) {
                try {
                    browser.syncNow()
                    null
                } catch (e: MobileException) {
                    reason(e)
                }
            }
            lastSync = System.currentTimeMillis()
            syncing = false
            refreshSync()
            refresh()
            if (error != null && screen == Screen.Sync) message = error
        }
    }

    /**
     * While the app is shown, every minute: the tabs unseen half an hour
     * go to sleep (their WebView destroyed, their page loaded again once
     * shown), as on the desktop.
     */
    suspend fun sleepLoop() {
        while (true) {
            delay(60_000)
            sleepIdleTabs(SLEEP_AFTER_S)
        }
    }

    /** Puts the tabs unseen `idleSeconds` to sleep (0: all but the one shown). */
    fun sleepIdleTabs(idleSeconds: Long) {
        if (browser.sleepIdleTabs(idleSeconds.toULong(), views.playingTabs.toList()) > 0u) refresh()
    }

    /**
     * While the app is in the foreground: a round 2 minutes after a change,
     * and at least every 15 minutes (as on the desktop).
     */
    suspend fun syncLoop() {
        while (true) {
            if (sync.enabled && !syncing) {
                val since = System.currentTimeMillis() - lastSync
                if (since >= SYNC_EVERY_MS || (since >= SYNC_AFTER_CHANGE_MS && browser.hasUnsyncedChanges())) syncNow()
            }
            delay(5_000)
        }
    }

    companion object {
        /** A tab unseen this long goes to sleep (seconds). */
        private const val SLEEP_AFTER_S = 30L * 60

        /** Sync rounds: this long after a change, at least this often. */
        private const val SYNC_AFTER_CHANGE_MS = 2L * 60_000
        private const val SYNC_EVERY_MS = 15L * 60_000

        /** Told to wait for a stuck page, the user is asked again after this long. */
        private const val STUCK_ASK_AGAIN_MS = 30_000L

        /** Scrolled this far (dp) one way, the bars fold or come back. */
        private const val SCROLL_THRESHOLD_DP = 48

        /** Closer than this (dp) to the page's top, the bars stay. */
        private const val TOP_SLOP_DP = 8

        fun reason(e: MobileException): String = when (e) {
            is MobileException.Failed -> e.reason
        }
    }
}

/** [name] is empty when the page title gives none. */
data class StoreOffer(val id: String, val name: String)

/**
 * The extension id of a Chrome Web Store or Edge Add-ons detail page
 * (`…/detail/<name>/<id>`), if [url] is one.
 */
fun storeExtensionId(url: String?): String? {
    val uri = android.net.Uri.parse(url ?: return null)
    val path = uri.pathSegments ?: return null
    val onStore = when (uri.host) {
        "chromewebstore.google.com" -> path.firstOrNull() == "detail"
        "chrome.google.com" -> path.take(2) == listOf("webstore", "detail")
        "microsoftedge.microsoft.com" -> path.take(2) == listOf("addons", "detail")
        else -> false
    }
    if (!onStore) return null
    return path.drop(1).lastOrNull { seg -> seg.length == 32 && seg.all { it in 'a'..'p' } }
}
