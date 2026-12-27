package io.github.ajustor.browsingunicorns

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Build
import android.os.Handler
import android.os.SystemClock
import android.os.Looper
import android.os.Message
import android.util.Log
import android.view.MotionEvent
import android.view.PixelCopy
import android.view.View
import android.view.ViewGroup
import android.Manifest
import android.webkit.CookieManager
import android.webkit.GeolocationPermissions
import android.webkit.JavascriptInterface
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebViewClient
import android.webkit.WebViewRenderProcess
import android.webkit.WebViewRenderProcessClient
import android.widget.FrameLayout
import java.io.ByteArrayInputStream
import java.io.File
import java.io.FileInputStream
import java.util.concurrent.ConcurrentHashMap
import kotlin.concurrent.thread
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.webkit.ProfileStore
import androidx.webkit.ScriptHandler
import androidx.webkit.UserAgentMetadata
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import uniffi.mobile.BackgroundPage
import uniffi.mobile.CookieInfo
import uniffi.mobile.Interception
import uniffi.mobile.MobileBrowser
import uniffi.mobile.PageTarget
import uniffi.mobile.WebViewHost

/**
 * The engine side of the browser on Android: one WebView per tab, kept in
 * [container], only the active one visible; hidden ones for the extensions'
 * background pages, and one for an extension popup. The Rust core decides
 * what to open and show (WebViewHost); the WebViews report back what happens.
 * [context] follows the activity shown (BrowserCore): the WebViews outlive
 * an activity recreated by a configuration change.
 */
class WebViews(private val context: Context, private val downloads: Downloads) : WebViewHost {
    val container = FrameLayout(context)
    private val views = HashMap<ULong, WebView>()

    /** The main thread's queue (not the container's: it waits while detached). */
    private val main = Handler(Looper.getMainLooper())

    /** The browser ended ([destroy]): work still queued is dropped. */
    private var destroyed = false

    /**
     * Runs [work] on the main thread, where WebViews and [views] are touched:
     * always posted (in order), even from the main thread. Rust calls the
     * [WebViewHost] methods with its lock held; a WebView may call back at
     * once (load progress, focus, full screen left), and that callback going
     * into Rust would wait for the lock its own thread holds: a freeze for
     * good.
     */
    private fun onMain(work: () -> Unit) {
        main.post { if (!destroyed) CrashLog.guarded("page view", Unit, work) }
    }

    /** Each tab's page, readable from the WebView's IO thread (blocking rules). */
    private val pages = ConcurrentHashMap<ULong, String>()

    /** Each tab's page, reduced, as last seen (the tabs grid). Memory only. */
    val thumbnails = mutableStateMapOf<ULong, ImageBitmap>()

    /** Each tab's favicon, as the page announced it. */
    val favicons = mutableStateMapOf<ULong, ImageBitmap>()

    /** Each site's icon, kept small on disk: a tab asleep shows it. */
    private val faviconDir = File(context.filesDir, "favicons")

    /** The kept icons read so far, by host (null: none). */
    private val keptIcons = HashMap<String, ImageBitmap?>()

    /**
     * [tab]'s icon: its page's, else (asleep, or loading) the one kept for
     * the site of [url].
     */
    fun favicon(tab: ULong, url: String?): ImageBitmap? {
        favicons[tab]?.let { return it }
        val host = url?.let { faviconHost(it) } ?: return null
        return keptIcons.getOrPut(host) {
            // With or without "www.": sites redirect from one to the other.
            val other = host.removePrefix("www.").let { if (it == host) "www.$host" else it }
            listOf(host, other).firstNotNullOfOrNull {
                File(faviconDir, "$it.png").takeIf(File::exists)
                    ?.let { f -> BitmapFactory.decodeFile(f.path)?.asImageBitmap() }
            }
        }
    }

    /** Keeps [icon] for [url]'s site, once (off the main thread). */
    private fun keepFavicon(url: String?, icon: Bitmap) {
        val host = url?.let { faviconHost(it) } ?: return
        val file = File(faviconDir, "$host.png")
        if (file.exists()) return
        val copy = icon.copy(Bitmap.Config.ARGB_8888, false) ?: return
        thread(name = "favicon") {
            runCatching {
                faviconDir.mkdirs()
                file.outputStream().use { copy.compress(Bitmap.CompressFormat.PNG, 100, it) }
            }
        }
    }

    /** A plain host name, to name its icon's file by; else null. */
    private fun faviconHost(url: String): String? {
        val host = android.net.Uri.parse(url).host?.lowercase() ?: return null
        return host.takeIf { h -> h.isNotEmpty() && !h.startsWith('.') && h.all { it.isLetterOrDigit() || it == '.' || it == '-' } }
    }

    /**
     * Captures [tab]'s page as on screen, at a quarter of its size; nothing
     * if it isn't on screen. Copied from the window's last frame by the GPU,
     * in the background: drawing the WebView into a bitmap would render the
     * page again in software, on the main thread (tens of ms per switch).
     */
    private fun capture(tab: ULong) {
        val view = views[tab] ?: return
        if (view.width < 4 || view.height < 4 || !view.isAttachedToWindow || !view.isShown) return
        val window = activityOf(view.context)?.window ?: return
        val at = IntArray(2)
        view.getLocationInWindow(at)
        val rect = android.graphics.Rect(at[0], at[1], at[0] + view.width, at[1] + view.height)
        runCatching {
            val bitmap = Bitmap.createBitmap(view.width / 4, view.height / 4, Bitmap.Config.ARGB_8888)
            PixelCopy.request(window, rect, bitmap, { result ->
                // The tab may have closed meanwhile.
                if (result == PixelCopy.SUCCESS && views.containsKey(tab)) thumbnails[tab] = bitmap.asImageBitmap()
            }, main)
        }
    }

    /** The activity under [context] (the WebViews' context wraps it). */
    private fun activityOf(context: Context): android.app.Activity? {
        var c: Context? = context
        while (c is android.content.ContextWrapper) {
            if (c is android.app.Activity) return c
            c = c.baseContext
        }
        return null
    }

    /** Captures the visible tab (before showing the tabs grid). */
    fun captureActive() {
        views.entries.firstOrNull { it.value.visibility == View.VISIBLE }?.let { capture(it.key) }
    }

    /** The scripts injected into every page (extensions' content scripts, user scripts). */
    private var pageScripts: List<String> = emptyList()
    private val injected = HashMap<ULong, List<ScriptHandler>>()
    private val documentStart = WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)

    /** The ad blocker's scriptlets added to each tab, by origin. */
    private val scriptlets = HashMap<ULong, HashMap<String, ScriptHandler>>()

    /** Older WebViews: each tab's scriptlets for its next page, run in onPageStarted. */
    private val pendingScriptlets = HashMap<ULong, String>()

    /**
     * Before [url] loads in [tab]: its site's scriptlets, at document start
     * for that origin only (once per origin).
     */
    private fun prepareScriptlets(tab: ULong, view: WebView, url: String) {
        val uri = android.net.Uri.parse(url)
        val scheme = uri.scheme ?: return
        val host = uri.host ?: return
        if (scheme != "http" && scheme != "https") return
        val origin = "$scheme://$host" + if (uri.port != -1) ":${uri.port}" else ""
        val added = scriptlets.getOrPut(tab) { HashMap() }
        if (origin in added) return
        val script = runCatching { browser.scriptlets(url) }.getOrDefault("")
        if (script.isEmpty()) return
        if (documentStart) {
            runCatching { WebViewCompat.addDocumentStartJavaScript(view, script, setOf(origin)) }
                .onSuccess { added[origin] = it }
                .onFailure { Log.w(TAG, "scriptlets: adding for $origin failed", it) }
        } else {
            // Best effort (after the page's first scripts); the host guard
            // makes a run on another page harmless.
            pendingScriptlets[tab] = script
        }
    }

    /** Before a step [by] in [tab]'s history: the scriptlets of the page it lands on. */
    private fun prepareHistory(tab: ULong, view: WebView, by: Int) {
        val history = view.copyBackForwardList()
        val index = history.currentIndex + by
        if (index !in 0 until history.size) return
        history.getItemAtIndex(index)?.url?.let { prepareScriptlets(tab, view, it) }
    }

    /** The shown tab goes back a page, if it can (the system Back). */
    fun goBackActive(): Boolean {
        val (tab, view) = views.entries.firstOrNull { it.value.visibility == View.VISIBLE } ?: return false
        if (!view.canGoBack()) return false
        goBack(tab)
        return true
    }

    /** The ad blocker changed: the scriptlets added so far go. */
    fun clearScriptlets() {
        for (added in scriptlets.values) added.values.forEach { it.remove() }
        scriptlets.clear()
        pendingScriptlets.clear()
    }

    private val prefs = context.getSharedPreferences("browser", Context.MODE_PRIVATE)

    /** Pages inspectable from a computer's `chrome://inspect` (USB debugging). */
    var webDebugging: Boolean = prefs.getBoolean("web_debugging", false)
        set(value) {
            field = value
            prefs.edit().putBoolean("web_debugging", value).apply()
            WebView.setWebContentsDebuggingEnabled(value)
        }

    init {
        MediaService.onPause = { main.post { pauseMedia() } }
        WebView.setWebContentsDebuggingEnabled(webDebugging)
        // What private tabs left: the process ended without closing them.
        deletePrivateProfile()
    }

    /**
     * Private tabs can be opened: their WebViews get a profile of their own
     * (cookies, storage), deleted with the last of them. Without it, no
     * private tabs (they would share the normal tabs' cookies).
     */
    val privateSupported = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)

    /** The private tabs' views. */
    private val privateTabs = HashSet<ULong>()

    /** Gives [view] the private tabs' profile; call right after creating it. */
    private fun usePrivateProfile(view: WebView) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) return
        ProfileStore.getInstance().getOrCreateProfile(PRIVATE_PROFILE)
        WebViewCompat.setProfile(view, PRIVATE_PROFILE)
    }

    /** Deletes the private tabs' cookies and storage (not while a view uses them). */
    private fun deletePrivateProfile() {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) return
        runCatching { ProfileStore.getInstance().deleteProfile(PRIVATE_PROFILE) }
    }

    /** The extensions' background pages, by extension id. */
    private val backgrounds = HashMap<String, WebView>()

    /** The extension popup shown, if any. */
    var panel: WebView? = null
        private set

    /** Called when the popup opens or closes. */
    var onPanel: (WebView?) -> Unit = {}

    /** The page scripts' bridge to the Rust core, for the WebView of [target]; guarded by a token. */
    private inner class Bridge(private val target: PageTarget) {
        @JavascriptInterface
        fun call(message: String): String {
            val answer = CrashLog.guarded("page message", "") { browser.pageMessage(target, message) }
            // A sign-in sent: the bar offering to save it shows.
            if (message.contains("\"credentials.submit\"")) container.post { onChange() }
            // A page told what it offers to install: the install button shows.
            if (message.contains("\"webapp.info\"")) main.post { onChange() }
            return answer
        }
    }

    private val siteCookies = SiteCookies(context)

    override fun cookies(): List<CookieInfo>? = siteCookies.all()

    override fun setCookies(cookies: List<CookieInfo>) = siteCookies.set(cookies)

    /**
     * An extension's file, when [request] asks for one (`https://<id>.bu-ext.invalid/…`).
     * Rust tells by the request's headers whether its page may have it (another
     * site only gets the manifest's web accessible resources).
     */
    private fun extensionFile(request: WebResourceRequest): WebResourceResponse? {
        val url = request.url.toString()
        val host = request.url.host ?: return null
        if (!host.endsWith(".bu-ext.invalid")) return null
        val headers = request.requestHeaders.orEmpty().mapKeys { it.key.lowercase() }
        val file = runCatching {
            browser.extensionResource(url, headers["origin"], headers["referer"], headers["sec-fetch-site"])
        }.getOrNull()
            ?: return WebResourceResponse("text/plain", "utf-8", 404, "Not found", emptyMap(), ByteArrayInputStream(ByteArray(0)))
        return WebResourceResponse(
            file.mimeType,
            "utf-8",
            200,
            "OK",
            if (file.cors) mapOf("Access-Control-Allow-Origin" to "*") else emptyMap(),
            ByteArrayInputStream(file.data),
        )
    }

    override fun postToPage(target: PageTarget, script: String) {
        onMain {
            val view = when (target) {
                is PageTarget.Tab -> views[target.tab]
                is PageTarget.Background -> backgrounds[target.extension]
                is PageTarget.Panel -> panel
            }
            view?.evaluateJavascript(script, null)
        }
    }

    /** The version each background page runs: an update restarts it. */
    private val backgroundVersions = HashMap<String, String>()

    /** The address of each background page, to start it again after a crash. */
    private val backgroundUrls = HashMap<String, String>()

    /** How many times each background page's renderer died (restarts stop at [MAX_RESTARTS]). */
    private val backgroundCrashes = HashMap<String, Int>()

    override fun setBackgrounds(pages: List<BackgroundPage>) {
        onMain {
            val wanted = pages.associate { it.extension to it.url }
            val versions = pages.associate { it.extension to it.version }
            for (id in backgrounds.keys.filter { it !in wanted || backgroundVersions[it] != versions[it] }) {
                backgrounds.remove(id)?.let {
                    container.removeView(it)
                    it.destroy()
                }
                backgroundVersions.remove(id)
                backgroundCrashes.remove(id)
            }
            backgroundUrls.clear()
            backgroundUrls.putAll(wanted)
            for ((id, url) in wanted) {
                if (id in backgrounds) continue
                versions[id]?.let { backgroundVersions[id] = it }
                startBackground(id, url)
            }
        }
    }

    /** Runs extension [id]'s background page from [url]. */
    private fun startBackground(id: String, url: String) {
        val view = extensionView(PageTarget.Background(id))
        // Attached (scripts and timers run) but out of sight.
        view.visibility = View.INVISIBLE
        container.addView(view, FrameLayout.LayoutParams(1, 1))
        if (offScreen) view.onPause() else resumeTimers(view)
        backgrounds[id] = view
        view.loadUrl(url)
    }

    override fun showPanel(url: String?) {
        onMain {
            panel?.destroy()
            panel = url?.let { extensionView(PageTarget.Panel).apply { loadUrl(it) } }
            onPanel(panel)
        }
    }

    /** A WebView for an extension's own pages (background, popup). */
    @SuppressLint("SetJavaScriptEnabled")
    private fun extensionView(target: PageTarget): WebView = WebView(context).apply {
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        addJavascriptInterface(Bridge(target), "BUBridge")
        webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? =
                extensionFile(request)

            // Its renderer died: without this, the whole app would go with
            // it. A background page starts again (a few times), a popup closes.
            override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                (view.parent as? ViewGroup)?.removeView(view)
                view.destroy()
                when (target) {
                    is PageTarget.Background -> {
                        val id = target.extension
                        if (backgrounds[id] === view) {
                            backgrounds.remove(id)
                            val crashes = (backgroundCrashes[id] ?: 0) + 1
                            backgroundCrashes[id] = crashes
                            val url = backgroundUrls[id]
                            if (url != null && crashes <= MAX_RESTARTS) {
                                main.post { if (id !in backgrounds && backgroundUrls[id] == url) startBackground(id, url) }
                            } else {
                                Log.w(TAG, "background page of $id died $crashes times: not restarted")
                            }
                        }
                    }
                    is PageTarget.Panel -> if (panel === view) {
                        panel = null
                        onPanel(null)
                    }
                    is PageTarget.Tab -> {}
                }
                return true
            }
        }
    }

    override fun setPageScripts(scripts: List<String>) {
        onMain {
            pageScripts = scripts
            for ((tab, view) in views) if (tab !in privateTabs) inject(tab, view)
        }
    }

    /** Replaces the scripts of [view]; they run from its next page load. */
    private fun inject(tab: ULong, view: WebView) {
        if (!documentStart) return
        injected.remove(tab)?.forEach { it.remove() }
        injected[tab] = pageScripts.map { WebViewCompat.addDocumentStartJavaScript(view, it, setOf("*")) }
    }

    lateinit var browser: MobileBrowser

    /**
     * The address bar is being typed in: pages can't take the focus (an
     * autofocus field, a script calling focus(), a background page loading).
     */
    var addressBarFocused: Boolean = false
        set(value) {
            field = value
            container.descendantFocusability =
                if (value) ViewGroup.FOCUS_BLOCK_DESCENDANTS else ViewGroup.FOCUS_AFTER_DESCENDANTS
        }

    /** Called when the page is touched: the address bar gives the focus back. */
    var onPageTouched: () -> Unit = {}

    /** A link or an image of the shown page held down: what to do with it. */
    var onLongPress: (LongPressTarget) -> Unit = {}

    /** The shown page's find in page: the match shown (from 0) among [count]. */
    var onFindResult: (active: Int, count: Int) -> Unit = { _, _ -> }

    /**
     * Whether [view], held down, shows a link or an image: then the app's
     * menu, rather than the page's text selection.
     */
    private fun longPress(tab: ULong, view: WebView): Boolean {
        if (view.visibility != View.VISIBLE) return false
        val hit = view.hitTestResult
        val extra = hit.extra?.takeIf { it.isNotEmpty() } ?: return false
        when (hit.type) {
            WebView.HitTestResult.SRC_ANCHOR_TYPE -> onLongPress(LongPressTarget(tab, extra, null))
            WebView.HitTestResult.IMAGE_TYPE -> onLongPress(LongPressTarget(tab, null, extra))
            // An image in a link: the hit gives the image, the link is asked for.
            WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE -> {
                val reply = Handler(Looper.getMainLooper()) { message ->
                    val link = message.data.getString("url")?.takeIf { it.isNotEmpty() }
                    onLongPress(LongPressTarget(tab, link, extra))
                    true
                }
                view.requestFocusNodeHref(reply.obtainMessage())
            }
            else -> return false
        }
        return true
    }

    /** Downloads the image at [url], shown in [tab]'s page. */
    fun saveImage(tab: ULong, url: String) {
        val view = views[tab] ?: return
        val type = android.webkit.MimeTypeMap.getFileExtensionFromUrl(url)
            .takeIf { it.isNotEmpty() }
            ?.let { android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(it.lowercase()) }
        downloads.start(view, url, view.settings.userAgentString, null, type, pages[tab])
    }

    /** Finds [text] in the shown page (empty: the matches go). */
    fun find(text: String) {
        val view = active() ?: return
        if (text.isEmpty()) {
            view.clearMatches()
            onFindResult(0, 0)
        } else {
            view.findAllAsync(text)
        }
    }

    /** The next match (or the previous one) of the shown page. */
    fun findNext(forward: Boolean) {
        active()?.findNext(forward)
    }

    /** Find in page closed: the matches go. */
    fun clearFind() {
        views.values.forEach { it.clearMatches() }
    }

    /** The tabs asking for the sites' computer version. */
    private val desktopTabs = HashSet<ULong>()

    fun isDesktop(tab: ULong) = tab in desktopTabs

    /** [tab] asks for the sites' computer version (or the phone's again), and reloads. */
    fun setDesktop(tab: ULong, desktop: Boolean) {
        if (desktop) desktopTabs += tab else desktopTabs -= tab
        val view = views[tab] ?: return
        applyDesktop(view, desktop)
        view.reload()
    }

    /** The user agent and the layout of a computer's browser, or of the phone's. */
    private fun applyDesktop(view: WebView, desktop: Boolean) {
        val settings = view.settings
        settings.userAgentString = if (desktop) desktopUserAgent(WebSettings.getDefaultUserAgent(context)) else null
        // Laid out at a computer's width, shown whole.
        settings.useWideViewPort = desktop
        settings.loadWithOverviewMode = desktop
        // The client hints say it too (Sec-CH-UA-Mobile).
        if (WebViewFeature.isFeatureSupported(WebViewFeature.USER_AGENT_METADATA)) {
            runCatching {
                val metadata = WebSettingsCompat.getUserAgentMetadata(settings)
                WebSettingsCompat.setUserAgentMetadata(
                    settings,
                    UserAgentMetadata.Builder(metadata).setMobile(!desktop).build(),
                )
            }
        }
    }

    /** Pages without a dark theme of their own are darkened. */
    var darkPages: Boolean = prefs.getBoolean("dark_pages", false)
        set(value) {
            field = value
            prefs.edit().putBoolean("dark_pages", value).apply()
            views.values.forEach { applyDarkPages(it) }
        }

    /** Whether Android's WebView can darken pages. */
    val darkPagesSupported = WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING)

    private fun applyDarkPages(view: WebView) {
        if (darkPagesSupported) WebSettingsCompat.setAlgorithmicDarkeningAllowed(view.settings, darkPages)
    }

    /** Called after each page event, to refresh the screen. */
    var onChange: () -> Unit = {}

    /** A link opened in a new tab, behind the one shown. */
    var onLinkTab: () -> Unit = {}

    /**
     * Opens Android's file picker for a page's `<input type="file">` and
     * gives back the files chosen (null: none). The activity sets it.
     */
    var chooseFiles: (Intent, (Array<Uri>?) -> Unit) -> Unit = { _, done -> done(null) }

    /** Asks Android for [permissions]; true when all were granted. The activity sets it. */
    var androidPermissions: (Array<String>, (Boolean) -> Unit) -> Unit = { _, done -> done(false) }

    /** Shows (or, null, takes away) the question to the user about a site's request. */
    var askSite: (SiteAsk?) -> Unit = {}

    /** The user's answers, by site and need, for this run. */
    private val siteAnswers = HashMap<Pair<String, SiteNeed>, Boolean>()

    /**
     * Whether [host] may use [needs]: the answers already given, else the
     * user is asked, then Android (its own permissions) when allowed.
     */
    private fun decide(host: String, needs: List<SiteNeed>, done: (Boolean) -> Unit) {
        val known = needs.map { siteAnswers[host to it] }
        if (known.all { it == true }) return androidPermissions(needs.flatMap { it.android }.toTypedArray(), done)
        if (known.any { it == false }) return done(false)
        askSite(
            SiteAsk(host, needs) { yes ->
                askSite(null)
                needs.forEach { siteAnswers[host to it] = yes }
                if (!yes) {
                    done(false)
                } else {
                    androidPermissions(needs.flatMap { it.android }.toTypedArray(), done)
                }
            },
        )
    }

    /** Called with the page's load progress (0-100). */
    var onProgress: (Int) -> Unit = {}

    /** A page shows an element in full screen (a video), with how to leave
     *  it; `null` when it left. */
    var onFullscreen: (View?, (() -> Unit)?) -> Unit = { _, _ -> }

    /** The element in full screen now, and how to leave it (for a new activity). */
    var fullscreen: Pair<View, () -> Unit>? = null
        private set

    /** The shown page scrolled from [oldY] to [y] (pixels). */
    var onScrolled: (y: Int, oldY: Int) -> Unit = { _, _ -> }

    /** The shown tab started loading another page. */
    var onNavigation: () -> Unit = {}

    /** The shown page is pulled down from its top by that many pixels (0: let go). */
    var onPull: (Float) -> Unit = {}

    /** The pull went far enough: the page reloads. */
    var onPullRefresh: () -> Unit = {}

    /** How far a page is pulled down to reload, in pixels. */
    val pullDistance get() = 96f * context.resources.displayMetrics.density

    /**
     * A tab's WebView, which reports its scrolling (the bars fold away) and
     * its pulls past the top (reload).
     */
    @SuppressLint("ViewConstructor")
    private inner class PageView(private val tab: ULong) : WebView(context) {
        /** The finger moves down. */
        private var down = false
        private var lastY = 0f

        /** The page hit its top while the finger moved down. */
        private var atTop = false
        private var pullFrom = Float.NaN

        override fun onScrollChanged(l: Int, t: Int, oldl: Int, oldt: Int) {
            super.onScrollChanged(l, t, oldl, oldt)
            if (visibility == View.VISIBLE) onScrolled(t, oldt)
        }

        // The page (or a scroller of it, through scroll chaining) could not
        // scroll further up: what is pulled now pulls the page itself.
        override fun onOverScrolled(scrollX: Int, scrollY: Int, clampedX: Boolean, clampedY: Boolean) {
            super.onOverScrolled(scrollX, scrollY, clampedX, clampedY)
            if (clampedY && scrollY == 0 && down) atTop = true
        }

        /** Follows the finger for the pull to refresh; never takes the touch. */
        fun track(event: MotionEvent) {
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    lastY = event.y
                    down = false
                    atTop = false
                    pullFrom = Float.NaN
                }
                MotionEvent.ACTION_MOVE -> {
                    if (event.pointerCount > 1) return endPull(false)
                    down = event.y > lastY
                    lastY = event.y
                    if (pullFrom.isNaN() && atTop && down && !canScrollVertically(-1)) pullFrom = event.y
                    if (!pullFrom.isNaN()) {
                        val pulled = event.y - pullFrom
                        if (pulled < 0) endPull(false) else onPull(pulled)
                    }
                }
                MotionEvent.ACTION_UP -> endPull(!pullFrom.isNaN() && event.y - pullFrom >= pullDistance)
                MotionEvent.ACTION_CANCEL -> endPull(false)
            }
        }

        private fun endPull(refresh: Boolean) {
            if (pullFrom.isNaN()) return
            pullFrom = Float.NaN
            atTop = false
            onPull(0f)
            if (refresh) {
                reload(tab)
                onPullRefresh()
            }
        }
    }

    /**
     * The browser ends (its activity finished for good): every WebView goes,
     * and with the last private one their profile.
     */
    fun destroy() {
        destroyed = true
        val all = views.values + backgrounds.values + listOfNotNull(panel)
        views.clear()
        backgrounds.clear()
        backgroundVersions.clear()
        backgroundUrls.clear()
        panel = null
        fullscreen = null
        container.removeAllViews()
        all.forEach { it.destroy() }
        privateTabs.clear()
        desktopTabs.clear()
        popupWindow?.destroy()
        popupWindow = null
        popupTab = null
        if (playing.isNotEmpty()) {
            playing.clear()
            onPlaying(emptySet())
        }
        main.post { deletePrivateProfile() }
    }

    /** The app is off screen: the pages are paused. */
    private var offScreen = false

    /**
     * The app left the screen: every page pauses, and the JavaScript timers
     * of all of them (the extensions' background pages too) stop, for the
     * battery.
     */
    fun pause() {
        offScreen = true
        // A tab playing (music, a podcast) keeps playing, its scripts with it.
        val keep = playing.keys.mapNotNull { views[it] }.toSet()
        (views.values + backgrounds.values + listOfNotNull(panel, popupWindow))
            .filter { it !in keep }
            .forEach { it.onPause() }
        if (keep.isEmpty()) pauseTimersNow()
    }

    /** Any WebView, to reach the switch of the timers ([PageTimers]). */
    private fun anyView(): WebView? = (views.values + backgrounds.values + listOfNotNull(panel)).firstOrNull()

    /** Pauses the JavaScript timers of every WebView (one switch for all). */
    private fun pauseTimersNow() = PageTimers.browser(pause = true, anyView())

    /** Back on screen: the timers, the shown page and the hidden ones' work resume. */
    fun resume() {
        offScreen = false
        resumeTimers()
        (backgrounds.values + listOfNotNull(panel, popupWindow, active())).forEach { it.onResume() }
        // Its page went while off screen: loaded again now that it is seen.
        reviveOnResume?.let {
            reviveOnResume = null
            main.post { revive(it) }
        }
    }

    // --- Pages gone or stuck --------------------------------------------------

    /** The shown tab whose page Android took off screen, to load again. */
    private var reviveOnResume: ULong? = null

    /** When a page was last loaded again by itself (it isn't twice in a row). */
    private var lastRevive = -REVIVE_AGAIN_MS

    /** Loads [tab]'s page again, if it is still the one shown and still gone. */
    private fun revive(tab: ULong) {
        if (destroyed) return
        CrashLog.guarded("page revived", Unit) {
            val state = browser.state()
            if (state.active == tab && state.activeCrashed) {
                lastRevive = SystemClock.uptimeMillis()
                browser.reload()
            }
        }
        onChange()
    }

    /**
     * The shown page stopped answering (true), or answers again. All the
     * tabs share one renderer process: a page stuck in a script freezes them
     * all.
     */
    var onStuck: (Boolean) -> Unit = {}

    /** The user stopped the stuck page: it isn't loaded again by itself. */
    private var stopped = false

    /** Ends the stuck page's renderer; onRenderProcessGone follows for every tab. */
    fun stopStuckPage() {
        if (Build.VERSION.SDK_INT < 29) return
        stopped = active()?.webViewRenderProcess?.terminate() == true
        // It reaches every view at once: a later end is another one.
        main.postDelayed({ stopped = false }, STOP_MS)
    }

    /** Hears [view]'s renderer get stuck (Android 10+). */
    private fun watchRenderer(view: WebView) {
        if (Build.VERSION.SDK_INT < 29) return
        view.webViewRenderProcessClient = object : WebViewRenderProcessClient() {
            override fun onRenderProcessUnresponsive(view: WebView, renderer: WebViewRenderProcess?) {
                if (view.visibility == View.VISIBLE && !offScreen) onStuck(true)
            }

            override fun onRenderProcessResponsive(view: WebView, renderer: WebViewRenderProcess?) = onStuck(false)
        }
    }

    /** Restarts the timers if they were paused, through [view] or any WebView. */
    private fun resumeTimers(view: WebView? = null) {
        PageTimers.browser(pause = false, view ?: anyView())
    }

    /** Empties the cache the pages share. */
    fun clearCache() {
        views.values.firstOrNull()?.clearCache(true)
    }

    fun active(): WebView? = views.values.firstOrNull { it.visibility == View.VISIBLE }

    override fun openView(tab: ULong, url: String, private: Boolean) = onMain {
        val view = create(tab, private)
        views[tab] = view
        // No extension or user script in private tabs.
        if (private) privateTabs += tab else inject(tab, view)
        view.visibility = View.GONE
        // Its work waits until it is shown.
        view.onPause()
        if (!offScreen) resumeTimers(view)
        container.addView(
            view,
            FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT),
        )
        prepareScriptlets(tab, view, url)
        view.loadUrl(url)
    }

    override fun closeView(tab: ULong) = onMain {
        pages.remove(tab)
        injected.remove(tab)
        scriptlets.remove(tab)
        pendingScriptlets.remove(tab)
        thumbnails.remove(tab)
        favicons.remove(tab)
        if (popupTab == tab) closePopupWindow()
        setPlaying(tab, null, false)
        views.remove(tab)?.let {
            container.removeView(it)
            it.destroy()
        }
        // The last private tab: its cookies and storage go (once the view is gone).
        if (privateTabs.remove(tab) && privateTabs.isEmpty()) main.post { deletePrivateProfile() }
    }

    // --- A site's own window ----------------------------------------------------

    /** The window a page opened (a sign-in), over the browser; null: none. */
    var popupWindow: WebView? = null
        private set

    /** The tab whose page opened [popupWindow]. */
    private var popupTab: ULong? = null

    /** Called when [popupWindow] opens, loads another page, or closes (null). */
    var onPopupWindow: (WebView?) -> Unit = {}

    /** Gives the page of [tab] the window it asked for in [resultMsg]. */
    @SuppressLint("SetJavaScriptEnabled")
    private fun openPopupWindow(tab: ULong, private: Boolean, userAgent: String?, resultMsg: Message) {
        closePopupWindow()
        val popup = WebView(context)
        if (private) usePrivateProfile(popup)
        popup.settings.javaScriptEnabled = true
        popup.settings.domStorageEnabled = true
        // Its page's user agent (computer version included): sign-ins check it.
        popup.settings.userAgentString = userAgent
        allowSiteFeatures(popup)
        applyDarkPages(popup)
        popup.webViewClient = object : WebViewClient() {
            override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
                if (popupWindow === view) onPopupWindow(view)
            }

            // An app's sign-in or "open the app" (intent:, its own scheme):
            // to the app; the window, left empty, closes.
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val scheme = request.url.scheme?.lowercase() ?: return false
                if (scheme in setOf("http", "https", "about", "data", "blob", "javascript")) return false
                if (request.isForMainFrame && userActed(request)) {
                    openExternal(tab, request.url)
                    if (view.url.isNullOrEmpty() || view.url == "about:blank") main.post { if (popupWindow === view) closePopupWindow() }
                }
                return true
            }

            override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                if (popupWindow === view) closePopupWindow() else view.destroy()
                return true
            }
        }
        popup.webChromeClient = object : WebChromeClient() {
            // window.close(), from it or from its opener.
            override fun onCloseWindow(window: WebView) {
                if (popupWindow === window) closePopupWindow()
            }

            override fun onReceivedTitle(view: WebView, title: String?) {
                if (popupWindow === view) onPopupWindow(view)
            }
        }
        popupWindow = popup
        popupTab = tab
        (resultMsg.obj as WebView.WebViewTransport).webView = popup
        resultMsg.sendToTarget()
        onPopupWindow(popup)
    }

    /** Closes the site's window (its close button, window.close(), its tab closed). */
    fun closePopupWindow() {
        val popup = popupWindow ?: return
        popupWindow = null
        popupTab = null
        onPopupWindow(null)
        (popup.parent as? ViewGroup)?.removeView(popup)
        popup.destroy()
    }

    // --- Media playing --------------------------------------------------------

    /**
     * Reports, from every frame of the tabs, whether one of its audio or
     * video elements plays. Elements not in the document (new Audio())
     * are not seen.
     */
    private val mediaScript = """
        (() => {
          const media = window.BUMedia;
          if (!media) return;
          const frame = Math.random().toString(36).slice(2);
          const playing = new Set();
          const tell = () => { try { media.playing(frame, playing.size > 0); } catch (e) {} };
          document.addEventListener("playing", (e) => { playing.add(e.target); tell(); }, true);
          for (const type of ["pause", "ended", "emptied"]) {
            document.addEventListener(type, (e) => { if (playing.delete(e.target)) tell(); }, true);
          }
          addEventListener("pagehide", () => { if (playing.size) { playing.clear(); tell(); } });
          // The notification's pause: this frame's media, then its frames'.
          addEventListener("message", (e) => {
            if (e.data !== "bu-pause-media") return;
            document.querySelectorAll("audio, video").forEach((m) => m.pause());
            for (let i = 0; i < frames.length; i++) frames[i].postMessage("bu-pause-media", "*");
          });
        })();
    """.trimIndent()

    /** Each tab's frames playing media. */
    private val playing = HashMap<ULong, MutableSet<String>>()

    /** The tabs playing media, or not any more (the activity keeps the app running for them). */
    var onPlaying: (Set<ULong>) -> Unit = {}

    /** The tabs playing media now. */
    val playingTabs: Set<ULong> get() = playing.keys

    /** The page of a tab saying whether its frame [frame] plays. */
    private inner class MediaBridge(private val tab: ULong) {
        @JavascriptInterface
        fun playing(frame: String, now: Boolean) {
            main.post { if (views.containsKey(tab)) setPlaying(tab, frame, now) }
        }
    }

    /** [frame] of [tab] plays or not; null: none of its frames any more. */
    private fun setPlaying(tab: ULong, frame: String?, now: Boolean) {
        val before = playing.keys.toSet()
        if (frame == null) {
            playing.remove(tab)
        } else if (now) {
            playing.getOrPut(tab) { HashSet() } += frame
        } else {
            playing[tab]?.let {
                it -= frame
                if (it.isEmpty()) playing.remove(tab)
            }
        }
        if (playing.keys == before) return
        // Off screen, a tab that stopped playing stops its work too.
        if (offScreen && tab !in playing) {
            views[tab]?.onPause()
            if (playing.isEmpty()) pauseTimersNow()
        }
        onPlaying(playing.keys.toSet())
    }

    /** Pauses the media of every tab playing (the notification's button). */
    fun pauseMedia() {
        for (tab in playing.keys.toList()) {
            views[tab]?.evaluateJavascript("postMessage('bu-pause-media', '*');", null)
        }
    }

    /** The title of a tab playing media, for its notification. */
    fun playingTitle(): String? = playing.keys.firstOrNull()?.let { views[it]?.title }

    override fun show(tab: ULong?) = onMain {
        captureActive()
        for ((id, view) in views) {
            val shown = id == tab
            if (shown == (view.visibility == View.VISIBLE)) continue
            view.visibility = if (shown) View.VISIBLE else View.GONE
            // A hidden tab's animations and work pause until it shows again.
            if (shown && !offScreen) view.onResume() else if (!shown) view.onPause()
        }
    }

    override fun navigate(tab: ULong, url: String) = onMain {
        val view = views[tab] ?: return@onMain
        prepareScriptlets(tab, view, url)
        view.loadUrl(url)
    }

    // History steps bypass shouldOverrideUrlLoading: the scriptlets first.
    override fun goBack(tab: ULong) = onMain {
        val view = views[tab] ?: return@onMain
        prepareHistory(tab, view, -1)
        view.goBack()
    }

    override fun goForward(tab: ULong) = onMain {
        val view = views[tab] ?: return@onMain
        prepareHistory(tab, view, 1)
        view.goForward()
    }

    override fun reload(tab: ULong) = onMain {
        val view = views[tab] ?: return@onMain
        // After a blocker change the scriptlets were cleared: back for this page.
        view.url?.let { prepareScriptlets(tab, view, it) }
        view.reload()
    }

    /** A blocked script gets an empty one rather than an error, as uBlock
     *  Origin does: loaders (RequireJS) fail every module after one that
     *  does not load, and the page breaks (a cookie banner that can't be
     *  closed). */
    private fun blocked(script: Boolean = false) = if (script) {
        WebResourceResponse(
            "application/javascript",
            "utf-8",
            200,
            "OK",
            mapOf("Access-Control-Allow-Origin" to "*"),
            ByteArrayInputStream(ByteArray(0)),
        )
    } else {
        WebResourceResponse(
            "text/plain",
            "utf-8",
            403,
            "Blocked",
            emptyMap(),
            ByteArrayInputStream(ByteArray(0)),
        )
    }

    /**
     * Hands [uri] (mailto:, tel:, intent:...) to the app that handles it. An
     * `intent:` address is read as Chrome does: only to a browsable activity,
     * never a named component nor with permissions on the app's files; with
     * no app for it, its `browser_fallback_url` (web) loads in [tab].
     */
    private fun openExternal(tab: ULong, uri: Uri) {
        var fallback: String? = null
        val intent = if (uri.scheme.equals("intent", ignoreCase = true)) {
            val parsed = try {
                Intent.parseUri(uri.toString(), Intent.URI_INTENT_SCHEME)
            } catch (_: Exception) {
                return
            }
            fallback = parsed.getStringExtra("browser_fallback_url")
                ?.takeIf { Uri.parse(it).scheme?.lowercase() in setOf("http", "https") }
            // A file of this app (or of another, through its provider) never goes out.
            if (parsed.data?.scheme?.lowercase() in setOf("file", "content")) return
            parsed.apply {
                component = null
                selector = null
                clipData = null
            }
        } else {
            Intent(Intent.ACTION_VIEW, uri)
        }
        intent.addCategory(Intent.CATEGORY_BROWSABLE)
        // Replaces the flags the address gave (permissions on URIs among them).
        intent.flags = Intent.FLAG_ACTIVITY_NEW_TASK
        try {
            context.startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            fallback?.let { navigate(tab, it) }
        } catch (e: SecurityException) {
            Log.w(TAG, "external app refused for $uri", e)
        }
    }

    /** When the page was last touched (a finger lifted), for [userActed]. */
    private var lastTouchUp = 0L

    /**
     * The navigation follows the user's own action: a link tapped, or a
     * script run by a tap a moment ago (an "open the app" button, whose
     * navigation WebView doesn't always mark as a gesture).
     */
    private fun userActed(request: WebResourceRequest): Boolean =
        request.hasGesture() || SystemClock.uptimeMillis() - lastTouchUp < USER_ACTION_MS

    /**
     * Opens [uri] (http, https) in the installed app made for it (not a
     * browser), if there is one: Android 11+, which tells them apart.
     */
    private fun openInApp(uri: Uri): Boolean {
        if (Build.VERSION.SDK_INT < 30) return false
        val intent = Intent(Intent.ACTION_VIEW, uri)
            .addCategory(Intent.CATEGORY_BROWSABLE)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REQUIRE_NON_BROWSER)
        return try {
            context.startActivity(intent)
            true
        } catch (_: ActivityNotFoundException) {
            false
        } catch (_: SecurityException) {
            false
        }
    }

    @SuppressLint("SetJavaScriptEnabled", "ClickableViewAccessibility")
    private fun create(tab: ULong, private: Boolean): WebView = PageView(tab).apply {
        if (private) usePrivateProfile(this)
        allowSiteFeatures(this)
        setOnTouchListener { _, event ->
            if (event.actionMasked == MotionEvent.ACTION_DOWN) onPageTouched()
            if (event.actionMasked == MotionEvent.ACTION_UP) lastTouchUp = SystemClock.uptimeMillis()
            track(event)
            false
        }
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.setSupportMultipleWindows(true)
        settings.builtInZoomControls = true
        settings.displayZoomControls = false
        if (tab in desktopTabs) applyDesktop(this, true)
        applyDarkPages(this)
        setOnLongClickListener { longPress(tab, this) }
        setFindListener { active, count, _ -> if (visibility == View.VISIBLE) onFindResult(active, count) }
        addJavascriptInterface(MediaBridge(tab), "BUMedia")
        if (documentStart) WebViewCompat.addDocumentStartJavaScript(this, mediaScript, setOf("*"))
        addJavascriptInterface(Bridge(PageTarget.Tab(tab)), "BUBridge")
        downloads.attach(this)
        watchRenderer(this)
        setDownloadListener { url, userAgent, contentDisposition, mimeType, _ ->
            downloads.start(this, url, userAgent, contentDisposition, mimeType, pages[tab])
        }
        webViewClient = object : WebViewClient() {
            override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
                pages[tab] = url
                // Another page: what played went with the last one.
                setPlaying(tab, null, false)
                // Older WebViews: the scripts run as early as the app can.
                if (!documentStart) view.evaluateJavascript(mediaScript, null)
                downloads.pageStarted(view)
                if (!documentStart && !private) pageScripts.forEach { view.evaluateJavascript(it, null) }
                pendingScriptlets.remove(tab)?.let { view.evaluateJavascript(it, null) }
                CrashLog.guarded("load started", Unit) { browser.onLoadStarted(tab, url) }
                if (view.visibility == View.VISIBLE) onNavigation()
                onChange()
            }

            override fun onPageFinished(view: WebView, url: String) {
                CrashLog.guarded("load finished", Unit) { browser.onLoadFinished(tab, url) }
                onChange()
            }

            // Also catches history.pushState in single-page apps.
            override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
                CrashLog.guarded("history updated", Unit) { browser.onLoadFinished(tab, url) }
                onChange()
            }

            // The extensions' network rules, then the built-in ad blocker.
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
                extensionFile(request)?.let { return it }
                val headers = request.requestHeaders
                val verdict = runCatching {
                    browser.intercept(
                        tab,
                        request.url.toString(),
                        pages[tab],
                        request.isForMainFrame,
                        request.method ?: "GET",
                        headers["Accept"] ?: headers["accept"],
                        headers["Sec-Fetch-Dest"] ?: headers["sec-fetch-dest"],
                    )
                }.getOrDefault(Interception.Allow)
                return when (verdict) {
                    is Interception.Allow -> null
                    is Interception.Block -> {
                        val dest = headers["Sec-Fetch-Dest"] ?: headers["sec-fetch-dest"]
                        val path = request.url.path ?: ""
                        blocked(script = dest == "script" || (dest == null && path.endsWith(".js")))
                    }
                    is Interception.Serve -> runCatching {
                        WebResourceResponse(verdict.mimeType, "utf-8", FileInputStream(File(verdict.path)))
                    }.getOrElse { blocked() }
                }
            }

            // The page's renderer died (crashed, or killed by Android short
            // of memory): without this, the whole app would go with it. Rust
            // closes the view (closeView) and the tab waits to be reloaded.
            override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                // A view already replaced: its tab has another page now.
                if (views[tab] !== view) return true
                val shown = view.visibility == View.VISIBLE
                onStuck(false)
                // Its video in full screen can't leave by itself any more.
                if (shown && fullscreen != null) {
                    fullscreen = null
                    onFullscreen(null, null)
                }
                CrashLog.guarded("page crashed", Unit) { browser.onPageCrashed(tab) }
                // Only killed for memory: the page did nothing wrong, it
                // loads again (unless it was just loaded again, or stopped).
                if (shown && !detail.didCrash() && !stopped &&
                    SystemClock.uptimeMillis() - lastRevive >= REVIVE_AGAIN_MS
                ) {
                    if (offScreen) reviveOnResume = tab else main.post { revive(tab) }
                }
                onChange()
                return true
            }

            // mailto:, tel:, intent:... go to the app that handles them, on
            // a tap in the page (a link, or a button's script just after),
            // from the page itself only (not a frame). A link tapped to
            // another site an installed app opens (Gmail, YouTube...): that
            // app, as in Chrome.
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val scheme = request.url.scheme?.lowercase() ?: return false
                if (scheme in setOf("http", "https")) {
                    if (request.isForMainFrame && request.hasGesture() && tab !in privateTabs &&
                        request.url.host != pages[tab]?.let { Uri.parse(it).host } && openInApp(request.url)
                    ) {
                        return true
                    }
                    if (request.isForMainFrame) prepareScriptlets(tab, view, request.url.toString())
                    return false
                }
                if (scheme in setOf("about", "file", "data", "javascript", "blob")) return false
                if (request.isForMainFrame && userActed(request)) openExternal(tab, request.url)
                return true
            }
        }
        webChromeClient = object : WebChromeClient() {
            // <input type="file">: Android's picker.
            override fun onShowFileChooser(
                view: WebView,
                callback: ValueCallback<Array<Uri>>,
                params: FileChooserParams,
            ): Boolean {
                val intent = try {
                    params.createIntent()
                } catch (_: Exception) {
                    callback.onReceiveValue(null)
                    return true
                }
                if (params.mode == FileChooserParams.MODE_OPEN_MULTIPLE) {
                    intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                }
                chooseFiles(intent) { callback.onReceiveValue(it) }
                return true
            }

            // Camera, microphone: the user decides, site by site; protected
            // media (DRM) goes through, as in other browsers.
            override fun onPermissionRequest(request: PermissionRequest) {
                val resources = request.resources.toSet()
                val needs = buildList {
                    if (PermissionRequest.RESOURCE_VIDEO_CAPTURE in resources) add(SiteNeed.Camera)
                    if (PermissionRequest.RESOURCE_AUDIO_CAPTURE in resources) add(SiteNeed.Microphone)
                }
                val media = PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID
                if (needs.isEmpty()) {
                    if (media in resources) request.grant(arrayOf(media)) else request.deny()
                    return
                }
                decide(request.origin.host ?: "", needs) { allowed ->
                    if (!allowed) return@decide request.deny()
                    val granted = resources.filter {
                        it == PermissionRequest.RESOURCE_VIDEO_CAPTURE ||
                            it == PermissionRequest.RESOURCE_AUDIO_CAPTURE || it == media
                    }
                    request.grant(granted.toTypedArray())
                }
            }

            override fun onPermissionRequestCanceled(request: PermissionRequest) = askSite(null)

            override fun onGeolocationPermissionsShowPrompt(
                origin: String,
                callback: GeolocationPermissions.Callback,
            ) {
                val host = Uri.parse(origin).host ?: origin
                decide(host, listOf(SiteNeed.Location)) { callback.invoke(origin, it, false) }
            }

            override fun onGeolocationPermissionsHidePrompt() = askSite(null)

            override fun onReceivedTitle(view: WebView, title: String?) {
                CrashLog.guarded("title changed", Unit) { browser.onTitleChanged(tab, title ?: "") }
                onChange()
            }

            override fun onProgressChanged(view: WebView, newProgress: Int) {
                if (view.visibility == View.VISIBLE) onProgress(newProgress)
            }

            // A video's full screen button: its view over everything.
            override fun onShowCustomView(view: View, callback: CustomViewCallback) {
                val leave = { callback.onCustomViewHidden() }
                fullscreen = view to leave
                onFullscreen(view, leave)
            }

            override fun onHideCustomView() {
                fullscreen = null
                onFullscreen(null, null)
            }

            override fun onReceivedIcon(view: WebView, icon: Bitmap?) {
                icon?.let {
                    favicons[tab] = it.asImageBitmap()
                    if (tab !in privateTabs) keepFavicon(view.url, it)
                }
            }

            // target="_blank" / window.open: a throwaway WebView catches the
            // address, which opens in a new tab next to this one, this one
            // staying shown. Only on a tap or click: a script's popups are
            // refused.
            override fun onCreateWindow(
                view: WebView,
                isDialog: Boolean,
                isUserGesture: Boolean,
                resultMsg: Message,
            ): Boolean {
                if (!isUserGesture) return false
                // Not a link tapped (a button's window.open: a sign-in with
                // Google, Apple...): a window over the page, which keeps its
                // link to it (window.opener, postMessage, close()).
                val hit = view.hitTestResult.type
                if (hit != WebView.HitTestResult.SRC_ANCHOR_TYPE && hit != WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE) {
                    openPopupWindow(tab, private, view.settings.userAgentString, resultMsg)
                    return true
                }
                val catcher = WebView(context)
                if (private) usePrivateProfile(catcher)
                var gone = false
                // Once, off its own callbacks; also when the window never
                // navigates (it would hold the private profile).
                val drop = Runnable {
                    if (!gone) {
                        gone = true
                        catcher.destroy()
                    }
                }
                catcher.webViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(v: WebView, request: WebResourceRequest): Boolean {
                        if (gone) return true
                        val target = request.url
                        val scheme = target.scheme?.lowercase()
                        if (scheme != "http" && scheme != "https") {
                            // An app's link (intent:, market:...): to the app, no tab.
                            openExternal(tab, target)
                            main.removeCallbacks(drop)
                            main.post(drop)
                            return true
                        }
                        if (!private && target.host != pages[tab]?.let { Uri.parse(it).host } && openInApp(target)) {
                            main.removeCallbacks(drop)
                            main.post(drop)
                            return true
                        }
                        runCatching { browser.onNewWindow(tab, target.toString()) }
                        onChange()
                        onLinkTab()
                        main.removeCallbacks(drop)
                        main.post(drop)
                        return true
                    }

                    // Its renderer dying must not take the app with it.
                    override fun onRenderProcessGone(v: WebView, detail: RenderProcessGoneDetail): Boolean {
                        main.removeCallbacks(drop)
                        main.post(drop)
                        return true
                    }
                }
                catcher.webChromeClient = WebChromeClient()
                main.postDelayed(drop, CATCHER_TIMEOUT_MS)
                (resultMsg.obj as WebView.WebViewTransport).webView = catcher
                resultMsg.sendToTarget()
                return true
            }
        }
    }

    companion object {
        /** The WebView profile of the private tabs. */
        const val PRIVATE_PROFILE = "bu-private"

        private const val TAG = "WebViews"

        /** A background page whose renderer died more often stays stopped. */
        private const val MAX_RESTARTS = 3

        /** A script's navigation this soon after a tap counts as the user's. */
        private const val USER_ACTION_MS = 5_000L

        /** A page gone again this soon after it was loaded again waits for the user. */
        private const val REVIVE_AGAIN_MS = 30_000L

        /** How long the end of a renderer the user stopped takes to reach the views, at most. */
        private const val STOP_MS = 5_000L

        /** A new window that hasn't navigated after this long is dropped. */
        private const val CATCHER_TIMEOUT_MS = 10_000L
    }
}

/** What was held down in [tab]'s page: a link, an image, or an image in a link. */
data class LongPressTarget(val tab: ULong, val link: String?, val image: String?)

/**
 * A computer's Chrome user agent, of the same version as [mobile] (the
 * WebView's own): what sites give their computer version to.
 */
fun desktopUserAgent(mobile: String): String {
    val chrome = Regex("Chrome/([\\d.]+)").find(mobile)?.groupValues?.get(1) ?: "130.0.0.0"
    // Chrome's reduced user agent: the version's minor numbers are zeros.
    val major = chrome.substringBefore('.')
    return "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/$major.0.0.0 Safari/537.36"
}

/** What a site may ask to use, and the Android permissions it takes. */
enum class SiteNeed(val android: List<String>) {
    Camera(listOf(Manifest.permission.CAMERA)),
    Microphone(listOf(Manifest.permission.RECORD_AUDIO, Manifest.permission.MODIFY_AUDIO_SETTINGS)),
    Location(listOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION)),
}

/** A site's request, waiting for the user: [answer] with their choice. */
class SiteAsk(val host: String, val needs: List<SiteNeed>, val answer: (Boolean) -> Unit)

/**
 * What sites expect of a browser, off by default in a WebView: cookies of
 * other sites in a page (sign-ins and payments served from another domain,
 * as Chrome allows them) and the Payment Request API (Google Pay).
 */
fun allowSiteFeatures(view: WebView) {
    CookieManager.getInstance().setAcceptThirdPartyCookies(view, true)
    if (WebViewFeature.isFeatureSupported(WebViewFeature.PAYMENT_REQUEST)) {
        WebSettingsCompat.setPaymentRequestEnabled(view.settings, true)
    }
}
