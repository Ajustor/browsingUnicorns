package io.github.ajustor.browsingunicorns

import android.content.Context
import android.os.Build
import android.util.Log
import java.io.File
import java.io.PrintWriter
import java.io.StringWriter
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * What went wrong, kept in the app's files to be shown at the next start
 * (and shared by the user): the crash that stopped the app, and the errors
 * of the Rust core caught in the pages' callbacks (which would have stopped
 * it). Never sent anywhere by the app itself.
 */
object CrashLog {
    private const val FILE = "crash-report.txt"

    /** Past this, older entries go. */
    private const val MAX_BYTES = 64 * 1024

    private var file: File? = null

    /** Records the crashes of this process from now on; once per process. */
    @Synchronized
    fun install(context: Context) {
        if (file != null) return
        file = File(context.applicationContext.filesDir, FILE)
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            runCatching { write("Crash (thread ${thread.name})", error) }
            previous?.uncaughtException(thread, error)
        }
    }

    /** An error caught without stopping the app ([what] it was doing). */
    fun caught(what: String, error: Throwable) {
        Log.e("CrashLog", what, error)
        runCatching { write("Error caught: $what", error) }
    }

    /** Runs [work]; an error it throws is recorded rather than stopping the app. */
    inline fun <T> guarded(what: String, fallback: T, work: () -> T): T =
        try {
            work()
        } catch (e: Exception) {
            caught(what, e)
            fallback
        }

    @Synchronized
    private fun write(title: String, error: Throwable) {
        val target = file ?: return
        val trace = StringWriter().also { error.printStackTrace(PrintWriter(it)) }.toString()
        val time = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.ROOT).format(Date())
        val entry = buildString {
            append("== $title, $time ==\n")
            append("Browsing Unicorns ${BuildConfig.VERSION_NAME}, Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), ${Build.MANUFACTURER} ${Build.MODEL}\n")
            append(trace)
            append('\n')
        }
        val old = if (target.exists()) target.readText() else ""
        target.writeText((old + entry).takeLast(MAX_BYTES))
    }

    /** What was recorded since it was last shown, and forgets it; null: nothing. */
    @Synchronized
    fun take(context: Context): String? {
        val target = File(context.applicationContext.filesDir, FILE)
        if (!target.exists()) return null
        val text = runCatching { target.readText() }.getOrNull()
        target.delete()
        return text?.takeIf { it.isNotBlank() }
    }
}
