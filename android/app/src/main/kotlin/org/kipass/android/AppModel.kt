package org.kipass.android

import android.app.Application
import android.net.Uri
import android.os.SystemClock
import android.widget.Toast
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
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

    private val scope = MainScope()
    private var opening: Job? = null

    /** The known databases, in the order of the list; each stays open until the app locks. */
    val dbs = mutableStateListOf<Db>().apply {
        var list = DatabaseList.parse(settings.databases)
        // Saved by a version that knew one database only.
        if (list.ids.isEmpty() && DatabaseFile(app).chosen) list = list.add(FIRST_DATABASE, false)
        list.ids.forEach { add(Db(it, DatabaseFile(app, it), it in list.agents)) }
    }

    /** The database on screen, or the one that waits for its password. */
    var current by mutableStateOf(dbs.find { it.id == settings.lastDatabase } ?: dbs.firstOrNull())
        private set

    val openDbs get() = dbs.filter { it.root != null }
    private val anyOpen get() = dbs.any { it.root != null }

    val databaseName get() = current?.name
    val keyFileName get() = current?.keyFileName

    /** The open database on screen; null while it is locked. */
    val root get() = current?.root
    val staleSince get() = current?.staleSince
    val writing: Map<String, Int> get() = current?.writing.orEmpty()
    var query: String
        get() = current?.query.orEmpty()
        set(v) { current?.query = v }

    /** The group chosen in the side menu; null shows all entries. */
    var group: Group?
        get() = current?.group
        set(v) { current?.group = v }
    var entry: Entry?
        get() = current?.entry
        set(v) { current?.entry = v }

    /** A list of its own instead of a group: one-time codes, expired entries or the recycle bin. */
    var special: Special?
        get() = current?.special
        set(v) { current?.special = v }

    /** The entry editor when it is open. */
    var edit: Edit?
        get() = current?.edit
        set(v) { current?.edit = v }

    var busy by mutableStateOf(false)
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

    var settingsOpen by mutableStateOf(false)

    /** A new agents' database: its code and file name, until the user has seen them. */
    var agentsCreated by mutableStateOf<Pair<String, String>?>(null)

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
        if (anyOpen && tooLong) lock()
        else if (!anyOpen && !busy) dbs.forEach(::fetch)
        onTouched()
        lockTimer = scope.launch {
            while (true) {
                delay(1000)
                val idle = SystemClock.elapsedRealtime() - touchedAt
                if (anyOpen && settings.lockIdle > 0 && idle >= settings.lockIdle * 1000L) lock()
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

    /** Locks all open databases. */
    fun lock() {
        opening?.cancel()
        dbs.forEach { it.close() }
        error = null
        usePassword = false
        offerPin = false
        settingsOpen = false
        waiting = null
        Native.close()
        if (shown) dbs.forEach(::fetch)
    }

    fun goHome() {
        current?.goHome()
    }

    /** Puts [db] on screen. A locked one asks for its master password. */
    fun select(db: Db) {
        current = db
        settings.lastDatabase = db.id
        Native.select(db.id)
        error = null
        if (db.root == null) usePassword = true
    }

    // Opening

    fun choose(uri: Uri) {
        val change = waiting
        waiting = null
        val db = current
        val key = db?.takeIf { it.root != null }?.let { Native.key(it.id) }
        val known = dbs.find { it.file.uri == uri }
        if (known != null && (change == null || known === db)) sameFile(known, uri, change)
        else if (change == null || db == null || key == null) add(uri)
        else scope.launch {
            // The picker can give another address for the same file. Then it opens with the same key.
            val data = withContext(Dispatchers.IO) { db.file.fetch(uri) }
            val same = data != null && withContext(Dispatchers.Default) { Native.openSaved(SCRATCH, data, key) } == null
            Native.release(SCRATCH)
            if (same) sameFile(db, uri, change) else add(uri)
        }
    }

    private fun sameFile(db: Db, uri: Uri, change: (() -> Unit)?) {
        db.file.keep(uri)
        if (change == null) select(db)
        if (db.root == null) fetch(db) else if (db.file.writable) change?.invoke() else if (change != null) say(R.string.read_only)
    }

    /** A file that is not known yet joins the list and waits for its password. */
    private fun add(uri: Uri, agents: Boolean = false): Db {
        dbs.find { it.file.uri == uri }?.let { it.file.keep(uri); select(it); return it }
        val id = DatabaseList(dbs.map { it.id }).nextId()
        val db = Db(id, DatabaseFile(app, id).also { it.choose(uri) }, agents)
        dbs += db
        settings.databases = DatabaseList(dbs.map { it.id }, dbs.filter { it.agents }.map { it.id }.toSet()).format()
        select(db)
        fetch(db)
        return db
    }

    fun chooseKeyFile(uri: Uri?) {
        val db = current ?: return
        db.file.chooseKeyFile(uri)
        db.keyFileName = db.file.keyFileName
    }

    /** Starts early, while the user types: TeleDisk or Google Drive may have to download the file. */
    private fun fetch(db: Db): Deferred<ByteArray?> = scope.async(Dispatchers.IO) { db.file.fetch() }.also { db.fetching = it }

    fun open(password: String) {
        val db = current ?: return
        opening {
            val keyFile = if (db.file.keyFileName == null) null else db.file.keyFile() ?: return@opening R.string.error_key_file
            val secret = password.takeIf { it.isNotEmpty() || keyFile == null }?.toByteArray()
            val problem = load(db) { Native.open(db.id, it, secret, keyFile) }
            if (problem == null) {
                // The PIN and the fingerprint open this database too from now on.
                if (pinSet) Native.key(db.id)?.let { unlocker.add(db.id, it) }
                withContext(Dispatchers.Main) {
                    unlocker.resetAttempts()
                    offerPin = !pinSet && !settings.pinDeclined
                }
            }
            problem
        }
    }

    fun openWithPin(pin: String) = opening {
        val keys = unlocker.openWithPin(pin)
        if (keys != null) loadSaved(keys)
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
                if (error == R.string.error_unreachable || error == R.string.error_damaged) current?.let(::fetch)
            } finally {
                busy = false
                // Locked in the meantime, for example by the screen going off.
                if (!anyOpen) Native.close()
            }
        }
    }

    /** Opens every database that has a stored key, all at once. One that cannot be opened does not keep the others locked. */
    private suspend fun loadSaved(keys: Map<Int, ByteArray>): Int? {
        val results = coroutineScope {
            dbs.filter { it.id in keys }.map { db -> async { db to load(db) { Native.openSaved(db.id, it, keys.getValue(db.id)) } } }.awaitAll()
        }
        val failed = results.filter { it.second != null }
        // The master password of these was changed somewhere else.
        failed.filter { it.second == R.string.error_wrong_key }.forEach { unlocker.remove(it.first.id) }
        withContext(Dispatchers.Main) {
            if (unlocker.stored.isEmpty()) forgetPin()
            if (current?.root == null) openDbs.firstOrNull()?.let(::select)
        }
        if (failed.size == results.size) return failed.firstOrNull()?.second.let { if (it == R.string.error_wrong_key) R.string.master_password_changed else it }
            ?: R.string.master_password_changed
        withContext(Dispatchers.Main) { failed.forEach { say(if (it.second == R.string.error_wrong_key) R.string.master_password_changed else it.second!!) } }
        return null
    }

    private suspend fun load(db: Db, open: (ByteArray) -> String?): Int? {
        val file = db.file
        val saved = file.saved()
        val fresh = (db.fetching ?: fetch(db)).let { f -> if (saved == null) f.await() else withTimeoutOrNull(6_000) { f.await() } }
        var used = fresh ?: saved ?: return R.string.error_unreachable
        var problem = open(used)
        if (problem == "DAMAGED" && used === fresh && saved != null) {
            // Probably caught in the middle of an upload.
            if (!db.saving) file.repair()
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
        db.shownBytes = used
        val tree = parseTree(Native.tree(db.id)!!)
        withContext(Dispatchers.Main) {
            db.staleSince = if (used === fresh) null else file.savedAt
            usePassword = false
            onTouched()
            db.root = tree
        }
        return null
    }

    // Changing

    /** The change goes into the file as it is now, so changes made on the computer stay. */
    fun setGroups(entry: Entry, home: Group, others: List<Group>) {
        val db = current ?: return
        change(db, { setGroups(entry, home, others) }, { before, key -> Native.setGroups(before, key, entry.id, home.id, others.joinToString("\n") { it.id }, now()) }, id = entry.id)
    }

    /** Saves the editor's fields and shows the entry. */
    fun saveEntry(edit: Edit, change: EntryChange) {
        val db = current ?: return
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
        val old = db.root?.allEntries().orEmpty().map { it.id }.toSet()
        change(db, { saveEntry(edit, change) }, { before, key -> Native.saveEntry(before, key, json, now()) }, id = edit.entry?.id) { tree ->
            if (db.edit === edit) db.edit = null
            if (edit.entry == null) db.entry = tree.allEntries().find { it.id !in old }
        }
    }

    /** Moves the entry to the recycle bin of the database. */
    fun deleteEntry(e: Entry) {
        val db = current ?: return
        change(db, { deleteEntry(e) }, { before, key -> Native.delete(before, key, e.id, false, app.getString(R.string.recycle_bin), now()) }) {
            if (db.entry?.id == e.id) db.entry = null
        }
    }

    /** Moves the group with everything in it to the recycle bin. */
    fun deleteGroup(g: Group) {
        val db = current ?: return
        change(db, { deleteGroup(g) }, { before, key -> Native.delete(before, key, g.id, true, app.getString(R.string.recycle_bin), now()) })
    }

    /** A new top-level group, or [g] renamed; [icon] null keeps the icon. */
    fun saveGroup(g: Group?, name: String, icon: IconRef?) {
        val db = current ?: return
        val parent = db.root?.id ?: return
        val json = icon?.let { iconJson(app, it).toString() }.orEmpty()
        change(db, { saveGroup(g, name, icon) }, { before, key -> Native.saveGroup(before, key, g?.id.orEmpty(), parent, name, json, now()) }) { tree ->
            if (g == null) {
                db.group = tree.groups.find { it.name == name.trim() && it.entries.isEmpty() && it.groups.isEmpty() } ?: db.group
                db.special = null
            }
        }
    }

    /** Adds an entry for every account of a Google Authenticator export and shows the codes. */
    fun importCodes(uri: String) {
        val db = current ?: return
        val parent = db.root?.id ?: return
        change(db, { importCodes(uri) }, { before, key -> Native.importCodes(before, key, parent, uri, now()) }) {
            db.group = null
            db.query = ""
            db.special = Special.CODES
        }
    }

    /** Writes a new empty database to [uri] and opens it. */
    fun create(uri: Uri, name: String, password: String) {
        scope.launch {
            val data = withContext(Dispatchers.Default) { Native.create(name, password) }
            if (data == null || !write(uri, data)) return@launch say(R.string.save_failed)
            add(uri)
            open(password)
        }
    }

    /** Writes a new agents' database to [uri], opens it with its generated code and shows the code. */
    fun createAgents(uri: Uri) {
        scope.launch {
            val made = withContext(Dispatchers.Default) { Native.createAgents() }
            if (made == null || !write(uri, made[0])) return@launch say(R.string.save_failed)
            val db = add(uri, agents = true)
            val code = String(made[1])
            agentsCreated = code to db.name
            open(code)
        }
    }

    private suspend fun write(uri: Uri, data: ByteArray) =
        withContext(Dispatchers.IO) { runCatching { app.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(data) } }.isSuccess }

    /** A copy of the entry next to it; the copy opens. */
    fun duplicate(e: Entry) {
        val db = current ?: return
        val old = db.root?.allEntries().orEmpty().map { it.id }.toSet()
        change(db, { duplicate(e) }, { before, key -> Native.duplicate(before, key, e.id, app.getString(R.string.copy_suffix), now()) }) { tree ->
            tree.allEntries().find { it.id !in old }?.let { db.entry = it }
        }
    }

    /** Puts the older version [index] of the entry back; the current one goes to the history. */
    fun restoreVersion(e: Entry, index: Int) {
        val db = current ?: return
        change(db, { restoreVersion(e, index) }, { before, key -> Native.restore(before, key, e.id, index.toLong(), now()) }, id = e.id)
    }

    /** Moves an entry out of the recycle bin into [to]. */
    fun restoreEntry(e: Entry, to: Group) {
        val db = current ?: return
        change(db, { restoreEntry(e, to) }, { before, key -> Native.moveEntry(before, key, e.id, to.id, now()) }, id = e.id) { tree ->
            db.entry = tree.allEntries().find { it.id == e.id }
        }
    }

    /** Deletes everything in the recycle bin for good. */
    fun emptyBin() {
        val db = current ?: return
        change(db, { emptyBin() }, { before, key -> Native.emptyBin(before, key, now()) }) { db.entry = null }
    }

    /** A new master password; the key file, if any, stays. The stored key of this database is replaced. */
    fun changeKey(password: String) {
        val db = current ?: return
        scope.launch {
            val keyFile = if (db.file.keyFileName == null) null else withContext(Dispatchers.IO) { db.file.keyFile() } ?: return@launch say(R.string.error_key_file)
            val next = withContext(Dispatchers.Default) { Native.makeKey(password, keyFile) } ?: return@launch say(R.string.save_failed)
            change(db, { changeKey(password) }, { before, key -> Native.changeKey(before, key, next, now()) }, next, background = false) {
                // An older stored key cannot take a new one: then PIN and fingerprint go, and a new PIN is offered.
                if (!pinSet || !unlocker.add(db.id, next)) {
                    unlocker.forget()
                    pinForgotten()
                    offerPin = true
                }
                say(R.string.key_changed)
            }
        }
    }

    /**
     * Shows [work] made at once and writes it in the background, one change after another, so the user can go on.
     * Each change is made again to the newest file, so changes made on the computer stay. [done] runs on the shown tree.
     * A [background] of false waits for the file first: for a new master password, which must not be shown before it is written.
     * Another database can be on screen meanwhile: every step names [db].
     */
    private fun change(db: Db, retry: () -> Unit, work: (ByteArray, ByteArray) -> ByteArray?, next: ByteArray? = null, id: String? = null, background: Boolean = true, done: (Group) -> Unit = {}) {
        val key = Native.key(db.id) ?: return
        if (!db.file.writable) {
            waiting = retry
            return
        }
        if (!background && db.saving) return
        // Not stopped by a lock: a file must not stay half written.
        scope.launch {
            var ids = emptyList<String>()
            db.previews.withLock {
                if (background) {
                    val base = db.shownBytes ?: return@launch
                    val preview = withContext(Dispatchers.Default) { work(base, key) } ?: return@launch say(R.string.save_failed)
                    val tree = withContext(Dispatchers.Default) { if (Native.openSaved(db.id, preview, next ?: key) == null) parseTree(Native.tree(db.id)!!) else null }
                        ?: return@launch say(R.string.save_failed)
                    val old = db.root?.allEntries().orEmpty().map { it.id }.toSet()
                    ids = listOfNotNull(id) + tree.allEntries().map { it.id }.filter { it !in old }
                    db.shownBytes = preview
                    show(db, tree)
                    done(tree)
                }
                ids.forEach { db.writing[it] = (db.writing[it] ?: 0) + 1 }
                db.queued++
                db.saving = true
            }
            try {
                db.writes.withLock { write(db, work, key) }
            } finally {
                ids.forEach { val n = (db.writing[it] ?: 1) - 1; if (n <= 0) db.writing.remove(it) else db.writing[it] = n }
                db.previews.withLock {
                    if (--db.queued == 0) settle(db, background, next ?: key, done)
                }
            }
        }
    }

    /** Makes the change to the newest file and writes it. */
    private suspend fun write(db: Db, work: (ByteArray, ByteArray) -> ByteArray?, key: ByteArray) {
        val before = withTimeoutOrNull(30_000) { fetch(db).await() } ?: return fail(db, R.string.save_unreachable)
        settings.backupFolder.takeIf { it.isNotEmpty() }?.let { folder ->
            val backup = withContext(Dispatchers.IO) { runCatching { Backups.write(app, folder.toUri(), db.name.ifEmpty { "KiPass" }, before) } }
            if (backup.isFailure) say(R.string.backup_failed)
        }
        val after = withContext(Dispatchers.Default) { work(before, key) } ?: return fail(db, R.string.save_failed)
        when (withContext(Dispatchers.IO) { db.file.replace(before, after) }) {
            true -> db.written = after
            false -> fail(db, R.string.save_failed)
            null -> fail(db, R.string.save_unknown)
        }
    }

    private fun fail(db: Db, text: Int) {
        db.failed = true
        say(text)
    }

    /** All changes are written: shows the file as it is now, or reloads it if a change could not be written. */
    private suspend fun settle(db: Db, background: Boolean, key: ByteArray, done: (Group) -> Unit) {
        val last = db.written
        val bad = db.failed
        db.written = null
        db.failed = false
        db.saving = false
        if (db.root == null) return
        if (bad) {
            if (background) load(db) { Native.openSaved(db.id, it, Native.key(db.id) ?: key) }
            return
        }
        last ?: return
        say(R.string.saved)
        val tree = withContext(Dispatchers.Default) { if (Native.openSaved(db.id, last, key) == null) parseTree(Native.tree(db.id)!!) else null } ?: return
        db.shownBytes = last
        show(db, tree)
        if (!background) done(tree)
    }

    /** Replaces the tree and keeps the place in it. */
    private fun show(db: Db, tree: Group) {
        db.staleSince = null
        db.root = tree
        db.group = db.group?.let { old -> tree.lines().find { it.first.id == old.id }?.first }
        db.entry = db.entry?.let { old -> tree.allEntries().find { it.id == old.id } }
    }

    private fun say(text: Int) = Toast.makeText(app, text, Toast.LENGTH_LONG).show()

    // PIN and fingerprint

    private fun openKeys() = openDbs.mapNotNull { db -> Native.key(db.id)?.let { db.id to it } }.toMap()

    fun setPin(pin: String) {
        val keys = openKeys()
        scope.launch {
            withContext(Dispatchers.Default) { unlocker.setPin(pin, keys) }
            pinSet = true
            offerPin = false
        }
    }

    fun saveFingerprint(cipher: Cipher) {
        val keys = openKeys()
        scope.launch {
            withContext(Dispatchers.Default) { unlocker.saveFingerprint(cipher, keys) }
            fingerprintSet = true
        }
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

/** A slot for checking a file against a key without touching an open database. */
private const val SCRATCH = -1

fun now() = System.currentTimeMillis() / 1000

enum class Special(val title: Int) { CODES(R.string.one_time_codes), EXPIRED(R.string.expired_entries), BIN(R.string.recycle_bin) }
