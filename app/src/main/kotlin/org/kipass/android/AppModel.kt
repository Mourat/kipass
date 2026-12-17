package org.kipass.android

import android.app.Application
import android.net.Uri
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import javax.crypto.Cipher

/** The state of the app. It lives as long as the process; all functions are for the main thread. */
class AppModel(app: Application) {
    val settings = Settings(app)
    val unlocker = QuickUnlock(app)
    val links = Links(app)
    val updater = Updater(app)

    private val file = DatabaseFile(app)
    private val scope = MainScope()
    private var fetching: Deferred<ByteArray?>? = null
    private var opening: Job? = null

    var databaseName by mutableStateOf(if (file.chosen) file.name else null)
        private set
    var keyFileName by mutableStateOf(file.keyFileName)
        private set
    var busy by mutableStateOf(false)
        private set

    /** String resource of the last error on the unlock screen. */
    var error by mutableStateOf<Int?>(null)

    var pinSet by mutableStateOf(unlocker.pinSet)
        private set
    var fingerprintSet by mutableStateOf(unlocker.fingerprintSet)
        private set

    /** The user chose to type the master password although there is a PIN. */
    var usePassword by mutableStateOf(false)

    /** Ask for a new PIN before the list is shown. */
    var offerPin by mutableStateOf(false)

    /** The open database; null while it is locked. */
    var root by mutableStateOf<Group?>(null)
        private set

    /** When the shown copy was saved, if the file itself could not be read. */
    var staleSince by mutableStateOf<Long?>(null)
        private set
    var query by mutableStateOf("")

    /** The group chosen in the side menu; null shows all entries. */
    var group by mutableStateOf<Group?>(null)
    var entry by mutableStateOf<Entry?>(null)
    var settingsOpen by mutableStateOf(false)

    // Hiding and locking

    private var shown = false

    /** Null while the app is visible; a turn of the screen does not count as hiding. */
    private var hiddenAt: Long? = null
    private var lockTimer: Job? = null
    private var touchedAt = 0L

    /** The user did something: start to count the idle time again. */
    fun onTouched() {
        touchedAt = SystemClock.elapsedRealtime()
    }

    fun onShown() {
        shown = true
        lockTimer?.cancel()
        // Android may have paused the app together with the timer.
        val tooLong = hiddenAt?.let { SystemClock.elapsedRealtime() - it >= settings.lockDelay * 1000L } ?: false
        hiddenAt = null
        if (root != null && tooLong) lock()
        else if (root == null && !busy) fetch()
        onTouched()
        lockTimer = scope.launch {
            while (true) {
                delay(1000)
                val idle = SystemClock.elapsedRealtime() - touchedAt
                if (root != null && settings.lockIdle > 0 && idle >= settings.lockIdle * 1000L) lock()
            }
        }
        updater.checkDaily(settings.checkUpdates)
    }

    fun onHidden() {
        shown = false
        hiddenAt = SystemClock.elapsedRealtime()
        lockTimer?.cancel()
        lockTimer = scope.launch {
            delay(settings.lockDelay * 1000L)
            lock()
        }
    }

    fun lock() {
        opening?.cancel()
        root = null
        goHome()
        staleSince = null
        error = null
        usePassword = false
        offerPin = false
        settingsOpen = false
        Native.close()
        fetching = null
        if (shown) fetch()
    }

    fun goHome() {
        entry = null
        group = null
        query = ""
    }

    // Opening

    fun choose(uri: Uri) {
        lock()
        forgetPin()
        links.clear()
        file.choose(uri)
        databaseName = file.name
        keyFileName = null
        fetch()
    }

    fun chooseKeyFile(uri: Uri?) {
        file.chooseKeyFile(uri)
        keyFileName = file.keyFileName
    }

    /** Starts early, while the user types: TeleDisk or Google Drive may have to download the file. */
    private fun fetch(): Deferred<ByteArray?> = scope.async(Dispatchers.IO) { if (file.chosen) file.fetch() else null }.also { fetching = it }

    fun open(password: String) = opening {
        val keyFile = if (file.keyFileName == null) null else file.keyFile() ?: return@opening R.string.error_key_file
        val secret = password.takeIf { it.isNotEmpty() || keyFile == null }?.toByteArray()
        val problem = load { Native.open(it, secret, keyFile) }
        if (problem == null) withContext(Dispatchers.Main) {
            unlocker.resetAttempts()
            offerPin = !pinSet && !settings.pinDeclined
        }
        problem
    }

    fun openWithPin(pin: String) = opening {
        val key = unlocker.openWithPin(pin)
        if (key != null) loadSaved(key)
        else if (unlocker.pinSet) R.string.pin_wrong
        else {
            withContext(Dispatchers.Main) { pinForgotten() }
            R.string.pin_gone
        }
    }

    fun openWithFingerprint(cipher: Cipher) = opening { unlocker.openWithFingerprint(cipher)?.let { loadSaved(it) } }

    private fun opening(work: suspend () -> Int?) {
        if (busy) return
        busy = true
        error = null
        opening = scope.launch {
            try {
                error = withContext(Dispatchers.Default) { work() }
                if (error == R.string.error_unreachable || error == R.string.error_damaged) fetch()
            } finally {
                busy = false
                // Locked in the meantime, for example by the screen going off.
                if (root == null) Native.close()
            }
        }
    }

    private suspend fun loadSaved(key: ByteArray): Int? {
        val problem = load { Native.openSaved(it, key) }
        if (problem != R.string.error_wrong_key) return problem
        withContext(Dispatchers.Main) { forgetPin() }
        return R.string.master_password_changed
    }

    private suspend fun load(open: (ByteArray) -> String?): Int? {
        val saved = file.saved()
        val fresh = (fetching ?: fetch()).let { f -> if (saved == null) f.await() else withTimeoutOrNull(6_000) { f.await() } }
        var used = fresh ?: saved ?: return R.string.error_unreachable
        var problem = open(used)
        if (problem == "DAMAGED" && used === fresh && saved != null) {
            // Probably caught in the middle of an upload.
            used = saved
            problem = open(used)
        }
        when (problem) {
            null -> {}
            "WRONG_KEY" -> return R.string.error_wrong_key
            "UNSUPPORTED" -> return R.string.error_unsupported
            else -> return R.string.error_damaged
        }
        if (used === fresh) file.save(used)
        val tree = parseTree(Native.tree()!!)
        withContext(Dispatchers.Main) {
            staleSince = if (used === fresh) null else file.savedAt
            usePassword = false
            onTouched()
            root = tree
        }
        return null
    }

    // PIN and fingerprint

    fun setPin(pin: String) {
        val key = Native.key() ?: return
        scope.launch {
            withContext(Dispatchers.Default) { unlocker.setPin(pin, key) }
            pinSet = true
            offerPin = false
        }
    }

    fun saveFingerprint(cipher: Cipher) {
        unlocker.saveFingerprint(cipher, Native.key() ?: return)
        fingerprintSet = true
    }

    fun forgetFingerprint() {
        unlocker.forgetFingerprint()
        fingerprintSet = false
    }

    fun forgetPin() {
        unlocker.forget()
        pinForgotten()
    }

    private fun pinForgotten() {
        pinSet = false
        fingerprintSet = false
        // It is gone, but the user did want one: offer it again.
        settings.pinDeclined = false
    }

    /** Entries for the quick search, in the order of the tree. */
    fun found(): List<Entry> {
        val ids = Native.search(query, now()).orEmpty().lines().toSet()
        return root?.allEntries().orEmpty().filter { it.id in ids }
    }
}

fun now() = System.currentTimeMillis() / 1000
