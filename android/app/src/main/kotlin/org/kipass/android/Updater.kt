package org.kipass.android

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.IntentCompat
import androidx.core.content.edit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.net.HttpURLConnection
import java.net.URL

/** Finds a newer release on GitHub and installs it. Android accepts it only with the signature of this app. */
class Updater(private val context: Context) {
    enum class State { IDLE, CHECKING, LATEST, NO_ANSWER, LOADING, INSTALLING, FAILED }

    private val prefs = context.getSharedPreferences("update", Context.MODE_PRIVATE)
    private val scope = MainScope()
    var state by mutableStateOf(State.IDLE)

    /** The newer version that was found. */
    var version by mutableStateOf(prefs.getString("version", null)?.takeIf { BuildConfig.UPDATES && isNewer(it, BuildConfig.VERSION_NAME) })
        private set
    var progress by mutableStateOf(0f)
        private set

    fun checkDaily(wanted: Boolean) {
        if (BuildConfig.UPDATES && wanted && now() - prefs.getLong("checked", 0) > 24 * 3600) check()
    }

    fun check() {
        if (!BuildConfig.UPDATES || state == State.CHECKING || state == State.LOADING) return
        state = State.CHECKING
        scope.launch {
            val found = withContext(Dispatchers.IO) { runCatching { latest() } }
            if (found.isSuccess) {
                version = found.getOrNull()?.takeIf { isNewer(it, BuildConfig.VERSION_NAME) }
                prefs.edit { putLong("checked", now()).putString("version", version) }
            }
            state = if (found.isFailure) State.NO_ANSWER else if (version == null) State.LATEST else State.IDLE
        }
    }

    /**
     * The repository holds the releases of every KiPass program; Android ones are tagged android-v1.2.3.
     * GitHub lists releases newest first.
     */
    private fun latest(): String? {
        val api = BuildConfig.RELEASES.replace("https://github.com/", "https://api.github.com/repos/")
        val c = URL("$api?per_page=50").openConnection() as HttpURLConnection
        c.setRequestProperty("Accept", "application/vnd.github+json")
        c.connectTimeout = 15_000
        c.readTimeout = 15_000
        try {
            check(c.responseCode == 200)
            return newestAndroid(c.inputStream.bufferedReader().use { it.readText() })
        } finally {
            c.disconnect()
        }
    }

    fun install() {
        val wanted = version ?: return
        // While installing it is allowed: the user may have closed the question of Android.
        if (state == State.LOADING) return
        state = State.LOADING
        progress = 0f
        scope.launch {
            val ok = withContext(Dispatchers.IO) { runCatching { load(wanted) } }.isSuccess
            state = if (ok) State.INSTALLING else State.FAILED
        }
    }

    private fun load(version: String) {
        val installer = context.packageManager.packageInstaller
        installer.mySessions.forEach { installer.abandonSession(it.sessionId) }
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(context.packageName)
        // After the first update made by the app itself, Android can do the next ones without a question.
        if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        installer.openSession(installer.createSession(params)).use { session ->
            val c = URL("${BuildConfig.RELEASES}/download/$TAG$version/KiPass-$version.apk").openConnection() as HttpURLConnection
            c.connectTimeout = 15_000
            c.readTimeout = 30_000
            c.inputStream.use { input ->
                session.openWrite("KiPass.apk", 0, -1).use { output ->
                    val buffer = ByteArray(64 * 1024)
                    var done = 0L
                    while (true) {
                        val n = input.read(buffer)
                        if (n < 0) break
                        output.write(buffer, 0, n)
                        done += n
                        if (c.contentLengthLong > 0) progress = done.toFloat() / c.contentLengthLong
                    }
                    check(c.contentLengthLong < 0 || done == c.contentLengthLong)
                    session.fsync(output)
                }
            }
            val intent = Intent(context, UpdateReceiver::class.java)
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
            session.commit(PendingIntent.getBroadcast(context, 0, intent, flags).intentSender)
        }
    }
}

/** Answers of the Android installer. */
class UpdateReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val updater = context.model.updater
        when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java)
                ?.let { context.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
            PackageInstaller.STATUS_SUCCESS, PackageInstaller.STATUS_FAILURE_ABORTED -> updater.state = Updater.State.IDLE
            else -> updater.state = Updater.State.FAILED
        }
    }
}

/** Compares versions like 0.10.1 number by number. */
fun isNewer(a: String, b: String): Boolean {
    val (x, y) = listOf(a, b).map { v -> v.split(".").map { it.toIntOrNull() ?: 0 } }
    for (i in 0 until maxOf(x.size, y.size)) {
        val d = x.getOrElse(i) { 0 } - y.getOrElse(i) { 0 }
        if (d != 0) return d > 0
    }
    return false
}

private const val TAG = "android-v"

/** The newest published Android version in GitHub's release list (newest first), or null. */
internal fun newestAndroid(json: String): String? {
    val list = org.json.JSONArray(json)
    return (0 until list.length()).map { list.getJSONObject(it) }
        .filter { !it.optBoolean("draft") && !it.optBoolean("prerelease") }
        .map { it.optString("tag_name").substringAfter(TAG, "") }
        .firstOrNull { Regex("""\d+(\.\d+)*""").matches(it) }
}
