package org.kipass.android

import android.app.Application
import android.net.Uri
import android.os.SystemClock
import android.widget.Toast
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import android.util.Base64
import androidx.core.net.toUri
import org.json.JSONArray
import org.json.JSONObject
import javax.crypto.Cipher

/** The state of the app. It lives as long as the process; all functions are for the main thread. */
class AppModel(private val app: Application) {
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

    /** A change is being written to the file. */
    var saving by mutableStateOf(false)
        private set

    /** A change that waits until the user allows writing by choosing the file again. */
    var waiting by mutableStateOf<(() -> Unit)?>(null)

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

    /** A list of its own instead of a group: one-time codes, expired entries or the recycle bin. */
    var special by mutableStateOf<Special?>(null)

    /** The entry editor when it is open. */
    var edit by mutableStateOf<Edit?>(null)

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
        edit = null
        waiting = null
        Native.close()
        fetching = null
        if (shown) fetch()
    }

    fun goHome() {
        entry = null
        special = null
        group = null
        query = ""
    }

    // Opening

    fun choose(uri: Uri) {
        val change = waiting
        val key = Native.key()
        waiting = null
        if (uri == file.uri) sameFile(uri, change)
        else if (change == null || key == null) otherFile(uri)
        else scope.launch {
            // The picker can give another address for the same file. Then it opens with the same key.
            val data = withContext(Dispatchers.IO) { file.fetch(uri) }
            val same = data != null && withContext(Dispatchers.Default) { Native.openSaved(data, key) } == null
            if (root == null) Native.close()
            if (same) sameFile(uri, change) else otherFile(uri)
        }
    }

    private fun sameFile(uri: Uri, change: (() -> Unit)?) {
        file.keep(uri)
        if (root == null) fetch() else if (file.writable) change?.invoke() else if (change != null) say(R.string.read_only)
    }

    private fun otherFile(uri: Uri) {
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
            if (!saving) file.repair()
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
        shownBytes = used
        val tree = parseTree(Native.tree()!!)
        withContext(Dispatchers.Main) {
            staleSince = if (used === fresh) null else file.savedAt
            usePassword = false
            onTouched()
            root = tree
        }
        return null
    }

    // Changing

    /** The change goes into the file as it is now, so changes made on the computer stay. */
    fun setGroups(entry: Entry, home: Group, others: List<Group>) {
        change({ setGroups(entry, home, others) }, { before, key -> Native.setGroups(before, key, entry.id, home.id, others.joinToString("\n") { it.id }, now()) }, id = entry.id)
    }

    /** Saves the editor's fields and shows the entry. */
    fun saveEntry(edit: Edit, change: EntryChange) {
        val json = JSONObject()
            .put("id", edit.entry?.id ?: JSONObject.NULL)
            .put("group", edit.group.id)
            .put("fields", JSONArray(change.fields.map { JSONObject().put("key", it.key).put("value", it.value).put("secret", it.secret) }))
            .apply {
                // An icon left as it was keeps a picture of the database that is not of the KiPass set.
                val icon = if (change.icon == edit.entry?.icon) JSONObject().put("icon", change.icon.id) else iconJson(app, change.icon)
                icon.keys().forEach { put(it, icon.get(it)) }
            }
            .put("expiry", change.expiry ?: JSONObject.NULL)
            .put("attachments", change.attachments?.let { list ->
                JSONArray(list.map { (name, data) -> JSONObject().put("name", name).put("data", data?.let { Base64.encodeToString(it, Base64.NO_WRAP) } ?: JSONObject.NULL) })
            } ?: JSONObject.NULL)
            .toString()
        val old = root?.allEntries().orEmpty().map { it.id }.toSet()
        change({ saveEntry(edit, change) }, { before, key -> Native.saveEntry(before, key, json, now()) }, id = edit.entry?.id) { tree ->
            if (this.edit === edit) this.edit = null
            if (edit.entry == null) entry = tree.allEntries().find { it.id !in old }
        }
    }

    /** Moves the entry to the recycle bin of the database. */
    fun deleteEntry(e: Entry) {
        change({ deleteEntry(e) }, { before, key -> Native.delete(before, key, e.id, false, app.getString(R.string.recycle_bin), now()) }) {
            if (entry?.id == e.id) entry = null
        }
    }

    /** Moves the group with everything in it to the recycle bin. */
    fun deleteGroup(g: Group) {
        change({ deleteGroup(g) }, { before, key -> Native.delete(before, key, g.id, true, app.getString(R.string.recycle_bin), now()) })
    }

    /** A new top-level group, or [g] renamed; [icon] null keeps the icon. */
    fun saveGroup(g: Group?, name: String, icon: IconRef?) {
        val parent = root?.id ?: return
        val json = icon?.let { iconJson(app, it).toString() }.orEmpty()
        change({ saveGroup(g, name, icon) }, { before, key -> Native.saveGroup(before, key, g?.id.orEmpty(), parent, name, json, now()) }) { tree ->
            if (g == null) {
                group = tree.groups.find { it.name == name.trim() && it.entries.isEmpty() && it.groups.isEmpty() } ?: group
                special = null
            }
        }
    }

    /** Adds an entry for every account of a Google Authenticator export and shows the codes. */
    fun importCodes(uri: String) {
        val parent = root?.id ?: return
        change({ importCodes(uri) }, { before, key -> Native.importCodes(before, key, parent, uri, now()) }) {
            group = null
            query = ""
            special = Special.CODES
        }
    }

    /** Writes a new empty database to [uri] and opens it. */
    fun create(uri: Uri, name: String, password: String) {
        scope.launch {
            val data = withContext(Dispatchers.Default) { Native.create(name, password) }
            val written = data != null && withContext(Dispatchers.IO) { runCatching { app.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(data) } }.isSuccess }
            if (!written) return@launch say(R.string.save_failed)
            otherFile(uri)
            open(password)
        }
    }

    /** A copy of the entry next to it; the copy opens. */
    fun duplicate(e: Entry) {
        val old = root?.allEntries().orEmpty().map { it.id }.toSet()
        change({ duplicate(e) }, { before, key -> Native.duplicate(before, key, e.id, app.getString(R.string.copy_suffix), now()) }) { tree ->
            tree.allEntries().find { it.id !in old }?.let { entry = it }
        }
    }

    /** Puts the older version [index] of the entry back; the current one goes to the history. */
    fun restoreVersion(e: Entry, index: Int) {
        change({ restoreVersion(e, index) }, { before, key -> Native.restore(before, key, e.id, index.toLong(), now()) }, id = e.id)
    }

    /** Moves an entry out of the recycle bin into [to]. */
    fun restoreEntry(e: Entry, to: Group) {
        change({ restoreEntry(e, to) }, { before, key -> Native.moveEntry(before, key, e.id, to.id, now()) }, id = e.id) { tree ->
            entry = tree.allEntries().find { it.id == e.id }
        }
    }

    /** Deletes everything in the recycle bin for good. */
    fun emptyBin() {
        change({ emptyBin() }, { before, key -> Native.emptyBin(before, key, now()) }) { entry = null }
    }

    /** A new master password; the key file, if any, stays. PIN and fingerprint held the old key, so they go. */
    fun changeKey(password: String) {
        scope.launch {
            val keyFile = if (file.keyFileName == null) null else withContext(Dispatchers.IO) { file.keyFile() } ?: return@launch say(R.string.error_key_file)
            val next = withContext(Dispatchers.Default) { Native.makeKey(password, keyFile) } ?: return@launch say(R.string.save_failed)
            change({ changeKey(password) }, { before, key -> Native.changeKey(before, key, next, now()) }, next, background = false) {
                unlocker.forget()
                pinForgotten()
                offerPin = true
                say(R.string.key_changed)
            }
        }
    }

    /** Bytes of the database as it is shown: the next change is shown made to them at once. */
    private var shownBytes: ByteArray? = null
    private val previews = Mutex()
    private val writes = Mutex()
    private var queued = 0
    private var failed = false
    private var written: ByteArray? = null

    /** Entries whose change is still being written to the file, with the number of such changes. */
    val writing = mutableStateMapOf<String, Int>()

    /**
     * Shows [work] made at once and writes it in the background, one change after another, so the user can go on.
     * Each change is made again to the newest file, so changes made on the computer stay. [done] runs on the shown tree.
     * A [background] of false waits for the file first: for a new master password, which must not be shown before it is written.
     */
    private fun change(retry: () -> Unit, work: (ByteArray, ByteArray) -> ByteArray?, next: ByteArray? = null, id: String? = null, background: Boolean = true, done: (Group) -> Unit = {}) {
        val key = Native.key() ?: return
        if (!file.writable) {
            waiting = retry
            return
        }
        if (!background && saving) return
        // Not stopped by a lock: a file must not stay half written.
        scope.launch {
            var ids = emptyList<String>()
            previews.withLock {
                if (background) {
                    val base = shownBytes ?: return@launch
                    val preview = withContext(Dispatchers.Default) { work(base, key) } ?: return@launch say(R.string.save_failed)
                    val tree = withContext(Dispatchers.Default) { if (Native.openSaved(preview, next ?: key) == null) parseTree(Native.tree()!!) else null }
                        ?: return@launch say(R.string.save_failed)
                    val old = root?.allEntries().orEmpty().map { it.id }.toSet()
                    ids = listOfNotNull(id) + tree.allEntries().map { it.id }.filter { it !in old }
                    shownBytes = preview
                    show(tree)
                    done(tree)
                }
                ids.forEach { writing[it] = (writing[it] ?: 0) + 1 }
                queued++
                saving = true
            }
            try {
                writes.withLock { write(work, key) }
            } finally {
                ids.forEach { val n = (writing[it] ?: 1) - 1; if (n <= 0) writing.remove(it) else writing[it] = n }
                previews.withLock {
                    if (--queued == 0) settle(background, next ?: key, done)
                }
            }
        }
    }

    /** Makes the change to the newest file and writes it. */
    private suspend fun write(work: (ByteArray, ByteArray) -> ByteArray?, key: ByteArray) {
        val before = withTimeoutOrNull(30_000) { fetch().await() } ?: return fail(R.string.save_unreachable)
        settings.backupFolder.takeIf { it.isNotEmpty() }?.let { folder ->
            val backup = withContext(Dispatchers.IO) { runCatching { Backups.write(app, folder.toUri(), databaseName ?: "KiPass", before) } }
            if (backup.isFailure) say(R.string.backup_failed)
        }
        val after = withContext(Dispatchers.Default) { work(before, key) } ?: return fail(R.string.save_failed)
        when (withContext(Dispatchers.IO) { file.replace(before, after) }) {
            true -> written = after
            false -> fail(R.string.save_failed)
            null -> fail(R.string.save_unknown)
        }
    }

    private fun fail(text: Int) {
        failed = true
        say(text)
    }

    /** All changes are written: shows the file as it is now, or reloads it if a change could not be written. */
    private suspend fun settle(background: Boolean, key: ByteArray, done: (Group) -> Unit) {
        val last = written
        val bad = failed
        written = null
        failed = false
        saving = false
        if (root == null) return
        if (bad) {
            if (background) load { Native.openSaved(it, Native.key() ?: key) }
            return
        }
        last ?: return
        say(R.string.saved)
        val tree = withContext(Dispatchers.Default) { if (Native.openSaved(last, key) == null) parseTree(Native.tree()!!) else null } ?: return
        shownBytes = last
        show(tree)
        if (!background) done(tree)
    }

    /** Replaces the tree and keeps the place in it. */
    private fun show(tree: Group) {
        staleSince = null
        root = tree
        group = group?.let { old -> tree.lines().find { it.first.id == old.id }?.first }
        entry = entry?.let { old -> tree.allEntries().find { it.id == old.id } }
    }

    private fun say(text: Int) = Toast.makeText(app, text, Toast.LENGTH_LONG).show()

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

enum class Special(val title: Int) { CODES(R.string.one_time_codes), EXPIRED(R.string.expired_entries), BIN(R.string.recycle_bin) }
