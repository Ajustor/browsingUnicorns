package io.github.ajustor.browsingunicorns

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.drawable.Icon
import android.net.Uri
import uniffi.mobile.WebAppInfo

/**
 * Installed sites on the home screen: a pinned shortcut each, that opens it
 * in [WebAppActivity] (a task of its own in the recent apps).
 */
object WebAppShortcuts {
    /** The address [WebAppActivity] is opened with: `bu-app:<id>`. */
    private const val SCHEME = "bu-app"

    private fun shortcutId(id: String) = "webapp-$id"

    /** The application [intent] opens, if it is one of ours. */
    fun appId(intent: Intent?): String? =
        intent?.data?.takeIf { it.scheme == SCHEME }?.schemeSpecificPart

    /** Opens application [id] (its task, if it already runs). */
    fun intent(context: Context, id: String): Intent =
        Intent(context, WebAppActivity::class.java)
            .setAction(Intent.ACTION_VIEW)
            .setData(Uri.fromParts(SCHEME, id, null))

    fun open(context: Context, app: WebAppInfo) {
        context.startActivity(intent(context, app.id).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /**
     * Asks the launcher to pin [app] on the home screen (it shows its own
     * confirmation); already pinned, its name and icon are updated. False
     * when the launcher can't pin shortcuts.
     */
    fun pin(context: Context, app: WebAppInfo): Boolean {
        val manager = context.getSystemService(ShortcutManager::class.java) ?: return false
        val shortcut = ShortcutInfo.Builder(context, shortcutId(app.id))
            .setShortLabel(app.name.take(SHORT_LABEL))
            .setLongLabel(app.name)
            .setIcon(Icon.createWithBitmap(icon(context, app)))
            .setIntent(intent(context, app.id))
            .build()
        return runCatching {
            if (manager.pinnedShortcuts.any { it.id == shortcut.id }) {
                manager.enableShortcuts(listOf(shortcut.id))
                manager.updateShortcuts(listOf(shortcut))
                true
            } else {
                manager.isRequestPinShortcutSupported && manager.requestPinShortcut(shortcut, null)
            }
        }.getOrDefault(false)
    }

    /**
     * [app] uninstalled: its shortcut is disabled (Android lets only the
     * user remove it from the home screen) and its window closed.
     */
    fun remove(context: Context, app: WebAppInfo) {
        val id = shortcutId(app.id)
        context.getSystemService(ShortcutManager::class.java)?.let { manager ->
            runCatching {
                manager.disableShortcuts(listOf(id), context.getString(R.string.app_uninstalled, app.name))
            }
        }
        context.getSystemService(ActivityManager::class.java)?.appTasks?.forEach { task ->
            val base = runCatching { task.taskInfo?.baseIntent }.getOrNull()
            if (appId(base) == app.id) runCatching { task.finishAndRemoveTask() }
        }
    }

    /** [app]'s icon: the site's, else its initial on its color. */
    fun icon(context: Context, app: WebAppInfo): Bitmap {
        app.iconPath?.let { path -> BitmapFactory.decodeFile(path)?.let { return it } }
        val side = (context.resources.displayMetrics.density * 48).toInt().coerceAtLeast(96)
        val bitmap = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        val color = app.themeColor?.let { (0xFF000000 or it.toLong()).toInt() } ?: 0xFF5B3FA6.toInt()
        canvas.drawCircle(side / 2f, side / 2f, side / 2f, Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = color })
        val letter = app.name.trim().firstOrNull()?.uppercase() ?: "?"
        val text = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            this.color = if (luminance(color) > 0.6) 0xFF241B3D.toInt() else 0xFFFFFFFF.toInt()
            textSize = side * 0.5f
            typeface = Typeface.DEFAULT_BOLD
            textAlign = Paint.Align.CENTER
        }
        canvas.drawText(letter, side / 2f, side / 2f - (text.descent() + text.ascent()) / 2, text)
        return bitmap
    }

    /** [argb]'s relative brightness, 0 to 1. */
    fun luminance(argb: Int): Double {
        val r = (argb shr 16 and 0xFF) / 255.0
        val g = (argb shr 8 and 0xFF) / 255.0
        val b = (argb and 0xFF) / 255.0
        return 0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /** A launcher shows about this many characters under an icon. */
    private const val SHORT_LABEL = 25
}
