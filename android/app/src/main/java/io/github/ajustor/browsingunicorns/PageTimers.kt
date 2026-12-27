package io.github.ajustor.browsingunicorns

import android.webkit.WebView

/**
 * The pages' JavaScript timers: Android has one switch for all the WebViews
 * of the process, the browser's and the installed sites' windows
 * (WebAppActivity). They are paused while the browser is off screen, unless
 * such a window shows. Kept for the process, as the switch is: a browser
 * closed off screen leaves it off, for the next one to turn on again. Main
 * thread only.
 */
object PageTimers {
    private var browserPaused = false
    private var appsShown = 0

    /** Where Android's switch is. */
    private var paused = false

    /** The browser needs the timers or not; [view]: any WebView (null: applied by a later call). */
    fun browser(pause: Boolean, view: WebView?) {
        browserPaused = pause
        apply(view)
    }

    /** An installed site's window comes on screen, or leaves it. */
    fun appWindow(shown: Boolean, view: WebView?) {
        appsShown += if (shown) 1 else -1
        apply(view)
    }

    private fun apply(view: WebView?) {
        val pause = browserPaused && appsShown == 0
        if (view == null || pause == paused) return
        if (pause) view.pauseTimers() else view.resumeTimers()
        paused = pause
    }
}
