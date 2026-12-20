package org.kipass.android

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.sync.Mutex

/** A known database: its file and, while it is open, what is shown of it. Its [id] is also its slot in [Native]. */
class Db(val id: Int, val file: DatabaseFile, val agents: Boolean) {
    var name by mutableStateOf(file.name)
    var keyFileName by mutableStateOf(file.keyFileName)

    /** The tree of the open database; null while it is locked. */
    var root by mutableStateOf<Group?>(null)

    /** When the shown copy was saved, if the file itself could not be read. */
    var staleSince by mutableStateOf<Long?>(null)
    var query by mutableStateOf("")

    /** The group chosen in the side menu; null shows all entries. */
    var group by mutableStateOf<Group?>(null)
    var entry by mutableStateOf<Entry?>(null)

    /** A list of its own instead of a group: one-time codes, expired entries or the recycle bin. */
    var special by mutableStateOf<Special?>(null)
    var edit by mutableStateOf<Edit?>(null)

    /** Entries whose change is still being written to the file, with the number of such changes. */
    val writing = mutableStateMapOf<String, Int>()

    /** A change is being written to the file. */
    var saving by mutableStateOf(false)

    var fetching: Deferred<ByteArray?>? = null

    /** Bytes of the database as it is shown: the next change is shown made to them at once. */
    var shownBytes: ByteArray? = null
    val previews = Mutex()
    val writes = Mutex()
    var queued = 0
    var failed = false
    var written: ByteArray? = null

    fun goHome() {
        entry = null
        special = null
        group = null
        query = ""
    }

    fun close() {
        root = null
        goHome()
        staleSince = null
        edit = null
        fetching = null
    }
}
