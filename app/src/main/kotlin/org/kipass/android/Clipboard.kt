package org.kipass.android

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.PersistableBundle
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Copies a value; a secret one is hidden in the system's copy preview and removed after 30 seconds. */
object Clipboard {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var clearing: Job? = null

    fun copy(context: Context, text: String, secret: Boolean) {
        val manager = context.applicationContext.getSystemService(ClipboardManager::class.java)
        val clip = ClipData.newPlainText("KiPass", text)
        if (secret) {
            clip.description.extras = PersistableBundle().apply {
                putBoolean(if (Build.VERSION.SDK_INT >= 33) ClipDescription.EXTRA_IS_SENSITIVE else "android.content.extra.IS_SENSITIVE", true)
            }
        }
        manager.setPrimaryClip(clip)
        clearing?.cancel()
        if (!secret) return
        // shortcut: Android may freeze the app in the background before the 30 seconds are over;
        // a short foreground service is needed before the first release.
        clearing = scope.launch {
            delay(30_000)
            if (Build.VERSION.SDK_INT >= 28) manager.clearPrimaryClip() else manager.setPrimaryClip(ClipData.newPlainText("", ""))
        }
    }
}
