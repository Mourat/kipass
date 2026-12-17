package org.kipass.android

import android.app.Application
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

class AppModel(app: Application) : AndroidViewModel(app) {
    private val file = DatabaseFile(app)
    private var fetching: Deferred<ByteArray?>? = null

    var databaseName by mutableStateOf(if (file.chosen) file.name else null)
        private set
    var keyFileName by mutableStateOf(file.keyFileName)
        private set
    var busy by mutableStateOf(false)
        private set

    /** String resource of the last error on the unlock screen. */
    var error by mutableStateOf<Int?>(null)

    /** The open database; null while it is locked. */
    var root by mutableStateOf<Group?>(null)
        private set

    /** When the shown copy was saved, if the file itself could not be read. */
    var staleSince by mutableStateOf<Long?>(null)
    var query by mutableStateOf("")

    /** Groups the user went into, from the root down. */
    val path = mutableStateListOf<Group>()
    var entry by mutableStateOf<Entry?>(null)

    init {
        if (file.chosen) fetch()
    }

    fun choose(uri: Uri) {
        lock()
        file.choose(uri)
        databaseName = file.name
        keyFileName = null
        error = null
        fetch()
    }

    fun chooseKeyFile(uri: Uri?) {
        file.chooseKeyFile(uri)
        keyFileName = file.keyFileName
    }

    /** Starts early, while the user types the password: TeleDisk or Google Drive may have to download the file. */
    private fun fetch() {
        fetching = viewModelScope.async(Dispatchers.IO) { file.fetch() }
    }

    fun open(password: String) {
        if (busy) return
        busy = true
        error = null
        viewModelScope.launch {
            error = withContext(Dispatchers.Default) { tryOpen(password) }
            if (error != null) fetch()
            busy = false
        }
    }

    private suspend fun tryOpen(password: String): Int? {
        val saved = file.saved()
        val fresh = fetching?.let { f -> if (saved == null) f.await() else withTimeoutOrNull(10_000) { f.await() } }
        val keyFile = if (file.keyFileName == null) null else file.keyFile() ?: return R.string.error_key_file
        val secret = password.takeIf { it.isNotEmpty() || keyFile == null }?.toByteArray()

        var used = fresh ?: saved ?: return R.string.error_unreachable
        var problem = Native.open(used, secret, keyFile)
        if (problem == "DAMAGED" && used === fresh && saved != null) {
            // Probably caught in the middle of an upload.
            used = saved
            problem = Native.open(used, secret, keyFile)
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
            root = tree
        }
        return null
    }

    fun lock() {
        root = null
        entry = null
        path.clear()
        query = ""
        staleSince = null
        Native.close()
        if (file.chosen) fetch()
    }

    /** Entries for the quick search, in the order of the tree. */
    fun found(): List<Entry> {
        val ids = Native.search(query, now()).orEmpty().lines().toSet()
        return root?.allEntries().orEmpty().filter { it.id in ids }
    }
}

fun now() = System.currentTimeMillis() / 1000
