package org.kipass.android

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Process
import android.provider.OpenableColumns
import androidx.core.content.edit
import androidx.core.net.toUri
import java.io.File

/** A database file the user chose in the system picker, and its last good copy on the phone. The first one keeps the names of the single-database versions. */
class DatabaseFile(private val context: Context, id: Int = FIRST_DATABASE) {
    private val suffix = if (id == FIRST_DATABASE) "" else "-$id"
    private val prefs = context.getSharedPreferences("database$suffix", Context.MODE_PRIVATE)
    private val resolver: ContentResolver = context.contentResolver
    private val copy = File(context.noBackupFilesDir, "database$suffix.kdbx")

    val chosen get() = prefs.contains("uri")
    val uri get() = prefs.getString("uri", null)?.toUri()
    val writable get() = uri?.let { context.checkUriPermission(it, Process.myPid(), Process.myUid(), Intent.FLAG_GRANT_WRITE_URI_PERMISSION) } == PackageManager.PERMISSION_GRANTED
    val name get() = prefs.getString("name", null).orEmpty()
    val keyFileName get() = prefs.getString("keyName", null)
    val savedAt get() = copy.lastModified()

    fun choose(uri: Uri) {
        keepAccess(uri)
        // The old copy belongs to another file.
        copy.delete()
        prefs.edit { clear().putString("uri", uri.toString()).putString("name", displayName(uri)) }
    }

    /** The chosen file, with new access or under a new address. */
    fun keep(uri: Uri) {
        keepAccess(uri)
        prefs.edit { putString("uri", uri.toString()) }
    }

    fun chooseKeyFile(uri: Uri?) {
        uri?.let(::keepAccess)
        prefs.edit { putString("keyUri", uri?.toString()).putString("keyName", uri?.let(::displayName)) }
    }

    /** The file as it is now in its storage; null when it cannot be reached. */
    fun fetch(from: Uri? = uri): ByteArray? = read(from)

    fun keyFile(): ByteArray? = read(prefs.getString("keyUri", null)?.toUri())

    fun saved(): ByteArray? = runCatching { copy.readBytes() }.getOrNull()

    /** Called only with data that has just been opened, so a half-loaded file never replaces a good copy. */
    fun save(data: ByteArray) {
        val tmp = File(copy.path + ".tmp")
        tmp.writeBytes(data)
        tmp.renameTo(copy)
    }

    /**
     * Writes [after] over the file, which held [before], and reads it back. True when it is there, false when
     * the file is as it was, null when the storage does not tell.
     * shortcut: a change made by another program in the seconds between reading and writing is lost; SAF has no lock.
     */
    fun replace(before: ByteArray, after: ByteArray): Boolean? {
        // If the phone dies in the middle, [repair] puts this copy back.
        save(before)
        prefs.edit(commit = true) { putBoolean("writing", true) }
        val sent = runCatching { put(after) }.isSuccess
        var found = fetch()
        // A cloud may need some time until it gives the new file.
        for (i in 1..10) {
            if (!sent || found.contentEquals(after)) break
            Thread.sleep(1000)
            found = fetch()
        }
        if (found != null && !found.contentEquals(after) && !found.contentEquals(before)) {
            runCatching { put(before) }
            found = fetch()
        }
        val result = if (found.contentEquals(after)) true else if (found.contentEquals(before) && !sent) false else null
        if (result == true) save(after)
        if (found.contentEquals(after) || found.contentEquals(before)) prefs.edit { remove("writing") }
        return result
    }

    /** For a file that cannot be opened: puts the good copy back, but only if a write by this app was cut off. */
    fun repair() {
        if (!prefs.getBoolean("writing", false)) return
        if (runCatching { put(saved()!!) }.isSuccess) prefs.edit { remove("writing") }
    }

    private fun put(data: ByteArray) = resolver.openOutputStream(uri!!, "wt")!!.use { it.write(data) }

    private fun read(from: Uri?): ByteArray? = runCatching {
        resolver.openInputStream(from!!)!!.use { it.readBytes() }
    }.getOrNull()

    private fun keepAccess(uri: Uri) {
        // Some providers give access only until the next restart; then the saved copy is used.
        val read = Intent.FLAG_GRANT_READ_URI_PERMISSION
        runCatching { resolver.takePersistableUriPermission(uri, read or Intent.FLAG_GRANT_WRITE_URI_PERMISSION) }
            .recoverCatching { resolver.takePersistableUriPermission(uri, read) }
    }

    private fun displayName(uri: Uri): String = runCatching {
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)!!.use { it.moveToFirst(); it.getString(0) }
    }.getOrNull() ?: uri.lastPathSegment.orEmpty()
}
