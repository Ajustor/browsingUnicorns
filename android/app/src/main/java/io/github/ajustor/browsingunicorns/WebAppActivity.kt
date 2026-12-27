package io.github.ajustor.browsingunicorns

import android.annotation.SuppressLint
import android.app.ActivityManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Message
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.addCallback
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewFeature
import io.github.ajustor.browsingunicorns.ui.BrowsingUnicornsTheme
import io.github.ajustor.browsingunicorns.ui.SiteAskDialog
import io.github.ajustor.browsingunicorns.ui.Unicorn
import uniffi.mobile.WebAppInfo
import uniffi.mobile.installedWebApp
import uniffi.mobile.webAppOwns

/**
 * An installed site in a window of its own: no tabs nor address bar, a slim
 * bar in its color. It shares the browser's cookies and site data (the same
 * WebView profile): one stays signed in. Links tapped to other sites open
 * in the browser. One task per application (`documentLaunchMode`, keyed by
 * the `bu-app:<id>` address), in the recent apps under its name and icon.
 */
class WebAppActivity : ComponentActivity() {
    private lateinit var app: WebAppInfo
    private lateinit var web: WebView
    private lateinit var downloads: Downloads
    private lateinit var icon: Bitmap

    private var pageTitle by mutableStateOf("")
    private var pageUrl by mutableStateOf("")
    private var pageProgress by mutableIntStateOf(100)
    private var fullscreen by mutableStateOf<View?>(null)
    private var leaveFullscreen: (() -> Unit)? = null
    private var siteAsk by mutableStateOf<SiteAsk?>(null)

    /** The page's renderer died: the view is gone, the activity starts again. */
    private var crashed = false

    /** A page's file picker waiting for its files. */
    private var pickedFiles: ValueCallback<Array<Uri>>? = null
    private val pickFiles = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val data = result.data
        val clip = data?.clipData
        val uris = if (result.resultCode == RESULT_OK && clip != null) {
            Array(clip.itemCount) { clip.getItemAt(it).uri }
        } else {
            WebChromeClient.FileChooserParams.parseResult(result.resultCode, data)
        }
        pickedFiles?.onReceiveValue(uris)
        pickedFiles = null
    }

    /** Android's answer for the permissions a site needs. */
    private var permissionsAnswer: ((Boolean) -> Unit)? = null
    private val askPermissions = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { granted ->
        val ok = granted.filterKeys { it != android.Manifest.permission.ACCESS_FINE_LOCATION }.values.all { it }
        permissionsAnswer?.invoke(ok)
        permissionsAnswer = null
    }

    private var storageAnswer: ((Boolean) -> Unit)? = null
    private val askStorage = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        storageAnswer?.invoke(granted)
        storageAnswer = null
    }

    /** The bar's color: the site's `theme_color`, else the browser's night. */
    private val barColor: Int
        get() = app.themeColor?.let { (0xFF000000 or it.toLong()).toInt() } ?: 0xFF241A3D.toInt()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        CrashLog.install(this)
        val found = WebAppShortcuts.appId(intent)?.let { installedWebApp(filesDir.absolutePath, it) }
        if (found == null) {
            // Uninstalled since its shortcut was pinned.
            Toast.makeText(this, R.string.app_not_installed, Toast.LENGTH_LONG).show()
            finishAndRemoveTask()
            return
        }
        app = found
        icon = WebAppShortcuts.icon(this, app)
        pageTitle = app.name
        val transparent = android.graphics.Color.TRANSPARENT
        enableEdgeToEdge(
            statusBarStyle = if (WebAppShortcuts.luminance(barColor) > 0.6) {
                SystemBarStyle.light(transparent, transparent)
            } else {
                SystemBarStyle.dark(transparent)
            },
        )
        describeTask()

        downloads = Downloads(this)
        downloads.onMessage = { Toast.makeText(this, it, Toast.LENGTH_SHORT).show() }
        downloads.onDone = { Toast.makeText(this, getString(R.string.download_saved, it.name), Toast.LENGTH_LONG).show() }
        downloads.askStorage = { done ->
            storageAnswer?.invoke(false)
            storageAnswer = done
            askStorage.launch(android.Manifest.permission.WRITE_EXTERNAL_STORAGE)
        }
        web = createWebView()
        if (savedInstanceState == null || web.restoreState(savedInstanceState) == null) {
            web.loadUrl(app.startUrl)
        }

        setContent {
            BrowsingUnicornsTheme {
                Screen()
            }
        }

        onBackPressedDispatcher.addCallback(this) {
            when {
                fullscreen != null -> exitFullscreen()
                web.canGoBack() -> web.goBack()
                else -> {
                    isEnabled = false
                    onBackPressedDispatcher.onBackPressed()
                    isEnabled = true
                }
            }
        }
    }

    /** Its name, icon and color in the recent apps. */
    private fun describeTask() {
        val description = if (Build.VERSION.SDK_INT >= 33) {
            ActivityManager.TaskDescription.Builder()
                .setLabel(app.name)
                .setIcon(android.graphics.drawable.Icon.createWithBitmap(icon))
                .setPrimaryColor(barColor)
                .build()
        } else {
            @Suppress("DEPRECATION")
            ActivityManager.TaskDescription(app.name, icon, barColor)
        }
        setTaskDescription(description)
    }

    @Composable
    private fun Screen() {
        val bar = Color(barColor)
        val onBar = if (WebAppShortcuts.luminance(barColor) > 0.6) Unicorn.LightText else Color.White
        val inScope = pageUrl.isEmpty() || webAppOwns(app.scopeUrl, pageUrl)
        val image = remember { icon.asImageBitmap() }
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
            Column(Modifier.fillMaxSize()) {
                Surface(color = bar, contentColor = onBar) {
                    Row(
                        Modifier.fillMaxWidth().statusBarsPadding().height(44.dp).padding(horizontal = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        // Back to its start page.
                        Image(
                            image,
                            contentDescription = stringResource(R.string.app_start_page),
                            modifier = Modifier.padding(horizontal = 8.dp).size(22.dp).clip(RoundedCornerShape(5.dp))
                                .clickable { web.loadUrl(app.startUrl) },
                        )
                        Column(Modifier.weight(1f)) {
                            Text(
                                pageTitle.ifBlank { app.name },
                                style = MaterialTheme.typography.titleSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            // Out of its pages: says where it is.
                            if (!inScope) {
                                Text(
                                    Uri.parse(pageUrl).host ?: pageUrl,
                                    style = MaterialTheme.typography.labelSmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                        IconButton(onClick = { web.reload() }) {
                            Icon(Icons.Filled.Refresh, contentDescription = stringResource(R.string.reload))
                        }
                        Menu()
                    }
                }
                if (pageProgress < 100) {
                    Box(Modifier.fillMaxWidth().height(2.dp).background(bar.copy(alpha = 0.3f))) {
                        Box(Modifier.fillMaxWidth(pageProgress / 100f).height(2.dp).background(Unicorn.Cyan))
                    }
                }
                AndroidView(
                    factory = {
                        (web.parent as? ViewGroup)?.removeView(web)
                        web
                    },
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                )
                Box(Modifier.fillMaxWidth().background(bar).navigationBarsPadding())
            }
            fullscreen?.let { view ->
                AndroidView(
                    factory = {
                        (view.parent as? ViewGroup)?.removeView(view)
                        view
                    },
                    modifier = Modifier.fillMaxSize().background(Color.Black),
                )
            }
            siteAsk?.let { SiteAskDialog(it) }
        }
    }

    @Composable
    private fun Menu() {
        var open by remember { mutableStateOf(false) }
        Box {
            IconButton(onClick = { open = true }) {
                Icon(Icons.Filled.MoreVert, contentDescription = stringResource(R.string.menu))
            }
            DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                DropdownMenuItem(text = { Text(stringResource(R.string.open_in_browser)) }, onClick = {
                    open = false
                    openInBrowser(pageUrl.ifEmpty { app.startUrl })
                })
                DropdownMenuItem(text = { Text(stringResource(R.string.share_page)) }, onClick = {
                    open = false
                    share()
                })
                DropdownMenuItem(text = { Text(stringResource(R.string.copy_page_address)) }, onClick = {
                    open = false
                    copy()
                })
            }
        }
    }

    private fun share() {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, pageUrl)
        runCatching { startActivity(Intent.createChooser(send, null)) }
    }

    private fun copy() {
        val clipboard = getSystemService(android.content.ClipboardManager::class.java) ?: return
        clipboard.setPrimaryClip(android.content.ClipData.newPlainText(pageUrl, pageUrl))
        if (Build.VERSION.SDK_INT < 33) Toast.makeText(this, R.string.copied, Toast.LENGTH_SHORT).show()
    }

    /** [address] in a tab of the browser. */
    private fun openInBrowser(address: String) {
        val open = Intent(Intent.ACTION_VIEW, Uri.parse(address))
            .setClass(this, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { startActivity(open) }
    }

    /** mailto:, tel:, intent:... to the app that handles them (never one of this app's files). */
    private fun openExternal(uri: Uri) {
        val intent = if (uri.scheme.equals("intent", ignoreCase = true)) {
            val parsed = runCatching { Intent.parseUri(uri.toString(), Intent.URI_INTENT_SCHEME) }.getOrNull() ?: return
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
        intent.flags = Intent.FLAG_ACTIVITY_NEW_TASK
        try {
            startActivity(intent)
        } catch (_: ActivityNotFoundException) {
        } catch (_: SecurityException) {
        }
    }

    private fun exitFullscreen() {
        leaveFullscreen?.invoke()
        fullscreen = null
        leaveFullscreen = null
    }

    /** Asks the user, then Android, for what a site needs. */
    private fun decide(host: String, needs: List<SiteNeed>, answer: (Boolean) -> Unit) {
        siteAsk = SiteAsk(host, needs) { allowed ->
            siteAsk = null
            if (!allowed) return@SiteAsk answer(false)
            val missing = needs.flatMap { it.android }.filter {
                checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED
            }
            if (missing.isEmpty()) {
                answer(true)
            } else {
                permissionsAnswer?.invoke(false)
                permissionsAnswer = answer
                askPermissions.launch(missing.toTypedArray())
            }
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun createWebView(): WebView = WebView(this).apply {
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.builtInZoomControls = true
        settings.displayZoomControls = false
        // window.open and target="_blank" load here; links to other sites
        // tapped go to the browser (shouldOverrideUrlLoading).
        settings.setSupportMultipleWindows(false)
        allowSiteFeatures(this)
        val darkPages = getSharedPreferences("browser", MODE_PRIVATE).getBoolean("dark_pages", false)
        if (WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING)) {
            WebSettingsCompat.setAlgorithmicDarkeningAllowed(settings, darkPages)
        }
        downloads.attach(this)
        setDownloadListener { address, userAgent, contentDisposition, mimeType, _ ->
            downloads.start(this, address, userAgent, contentDisposition, mimeType, pageUrl)
        }
        webViewClient = object : WebViewClient() {
            override fun onPageStarted(view: WebView, address: String, favicon: Bitmap?) {
                pageUrl = address
                downloads.pageStarted(view)
            }

            override fun doUpdateVisitedHistory(view: WebView, address: String, isReload: Boolean) {
                pageUrl = address
            }

            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val target = request.url
                val scheme = target.scheme?.lowercase() ?: return false
                if (scheme in setOf("about", "data", "javascript", "blob")) return false
                if (scheme !in setOf("http", "https")) {
                    if (request.hasGesture() && request.isForMainFrame) openExternal(target)
                    return true
                }
                // A link tapped to another site: the browser. A redirect
                // (a sign-in going through its provider) stays here.
                val scopeHost = Uri.parse(app.scopeUrl).host
                if (request.isForMainFrame && request.hasGesture() &&
                    target.host != scopeHost && !webAppOwns(app.scopeUrl, target.toString())
                ) {
                    openInBrowser(target.toString())
                    return true
                }
                return false
            }

            override fun onRenderProcessGone(view: WebView, detail: android.webkit.RenderProcessGoneDetail): Boolean {
                // The page died: a new view starts again from the start page.
                crashed = true
                (view.parent as? ViewGroup)?.removeView(view)
                view.destroy()
                recreate()
                return true
            }
        }
        webChromeClient = object : WebChromeClient() {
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
                pickedFiles?.onReceiveValue(null)
                pickedFiles = callback
                try {
                    pickFiles.launch(intent)
                } catch (_: Exception) {
                    pickedFiles = null
                    callback.onReceiveValue(null)
                }
                return true
            }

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

            override fun onPermissionRequestCanceled(request: PermissionRequest) {
                siteAsk = null
            }

            override fun onGeolocationPermissionsShowPrompt(origin: String, callback: GeolocationPermissions.Callback) {
                val host = Uri.parse(origin).host ?: origin
                decide(host, listOf(SiteNeed.Location)) { callback.invoke(origin, it, false) }
            }

            override fun onGeolocationPermissionsHidePrompt() {
                siteAsk = null
            }

            override fun onReceivedTitle(view: WebView, title: String?) {
                pageTitle = title.orEmpty()
            }

            override fun onProgressChanged(view: WebView, newProgress: Int) {
                pageProgress = newProgress
            }

            override fun onShowCustomView(view: View, callback: CustomViewCallback) {
                fullscreen = view
                leaveFullscreen = { callback.onCustomViewHidden() }
            }

            override fun onHideCustomView() {
                fullscreen = null
                leaveFullscreen = null
            }

            // Not offered (setSupportMultipleWindows(false)); refused all the same.
            override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message) = false
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        if (::web.isInitialized && !crashed) web.saveState(outState)
    }

    override fun onStart() {
        super.onStart()
        if (!::web.isInitialized) return
        // The browser going off screen pauses the timers of every page.
        PageTimers.appWindow(shown = true, web.takeIf { !crashed })
        if (!crashed) web.onResume()
    }

    /** Off screen: the page stops working (battery), its cookies are saved. */
    override fun onStop() {
        super.onStop()
        if (::web.isInitialized) {
            if (!crashed) web.onPause()
            PageTimers.appWindow(shown = false, web.takeIf { !crashed })
        }
        CookieManager.getInstance().flush()
    }

    override fun onDestroy() {
        if (::web.isInitialized && !crashed) {
            (web.parent as? ViewGroup)?.removeView(web)
            web.destroy()
        }
        if (::downloads.isInitialized) downloads.close()
        super.onDestroy()
    }
}
