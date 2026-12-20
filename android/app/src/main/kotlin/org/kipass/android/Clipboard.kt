package org.kipass.android

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PersistableBundle

/** Copies a value; a secret one is hidden in the system's copy preview and removed after 30 seconds. */
object Clipboard {
    /** The last thing copied was a secret and is still there. */
    private var secretInside = false

    fun copy(context: Context, text: String, secret: Boolean) {
        val clip = ClipData.newPlainText("KiPass", text)
        if (secret) {
            clip.description.extras = PersistableBundle().apply {
                putBoolean(if (Build.VERSION.SDK_INT >= 33) ClipDescription.EXTRA_IS_SENSITIVE else "android.content.extra.IS_SENSITIVE", true)
            }
        }
        context.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
        secretInside = secret
        if (secret) context.startForegroundService(Intent(context, ClipboardService::class.java))
    }

    fun clear(context: Context) {
        if (!secretInside) return
        secretInside = false
        val manager = context.getSystemService(ClipboardManager::class.java)
        if (Build.VERSION.SDK_INT >= 28) manager.clearPrimaryClip() else manager.setPrimaryClip(ClipData.newPlainText("", ""))
    }
}

/** Keeps the app running for the 30 seconds: in the background Android would soon pause it. */
class ClipboardService : Service() {
    private val handler = Handler(Looper.getMainLooper())

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val channel = NotificationChannel("clipboard", getString(R.string.clipboard), NotificationManager.IMPORTANCE_LOW)
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        startForeground(
            1,
            Notification.Builder(this, channel.id)
                .setSmallIcon(R.drawable.key)
                .setContentTitle(getString(R.string.clipboard_notice))
                .build(),
        )
        handler.removeCallbacksAndMessages(null)
        handler.postDelayed({
            Clipboard.clear(this)
            stopSelf()
        }, 30_000)
        return START_NOT_STICKY
    }

    /** The user swiped the app away: the timer may not live until its end. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        Clipboard.clear(this)
        stopSelf()
    }

    override fun onBind(intent: Intent?): IBinder? = null
}
