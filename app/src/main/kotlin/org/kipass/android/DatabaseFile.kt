package org.kipass.android

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.core.content.edit
import androidx.core.net.toUri
import java.io.File

/** The database file the user chose in the system picker, and its last good copy on the phone. */
class DatabaseFile(context: Context) {
    private val prefs = context.getSharedPreferences("database", Context.MODE_PRIVATE)
    private val resolver: ContentResolver = context.contentResolver
    private val copy = File(context.noBackupFilesDir, "database.kdbx")

    val chosen get() = prefs.contains("uri")
    val name get() = prefs.getString("name", null).orEmpty()
    val keyFileName get() = prefs.getString("keyName", null)
    val savedAt get() = copy.lastModified()

    fun choose(uri: Uri) {
        keepAccess(uri)
        // The old copy belongs to another file.
        copy.delete()
        prefs.edit { clear().putString("uri", uri.toString()).putString("name", displayName(uri)) }
    }

    fun chooseKeyFile(uri: Uri?) {
        uri?.let(::keepAccess)
        prefs.edit { putString("keyUri", uri?.toString()).putString("keyName", uri?.let(::displayName)) }
    }

    /** The file as it is now in its storage; null when it cannot be reached. */
    fun fetch(): ByteArray? = read("uri")

    fun keyFile(): ByteArray? = read("keyUri")

    fun saved(): ByteArray? = runCatching { copy.readBytes() }.getOrNull()

    /** Called only with data that has just been opened, so a half-loaded file never replaces a good copy. */
    fun save(data: ByteArray) {
        val tmp = File(copy.path + ".tmp")
        tmp.writeBytes(data)
        tmp.renameTo(copy)
    }

    private fun read(key: String): ByteArray? = runCatching {
        resolver.openInputStream(prefs.getString(key, null)!!.toUri())!!.use { it.readBytes() }
    }.getOrNull()

    private fun keepAccess(uri: Uri) {
        // Some providers give access only until the next restart; then the saved copy is used.
        runCatching { resolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
    }

    private fun displayName(uri: Uri): String = runCatching {
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)!!.use { it.moveToFirst(); it.getString(0) }
    }.getOrNull() ?: uri.lastPathSegment.orEmpty()
}
