package org.kipass.android

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document.COLUMN_DISPLAY_NAME
import android.provider.DocumentsContract.Document.COLUMN_DOCUMENT_ID
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Copies of the database, still encrypted, in a folder the user chose. The newest [KEEP] of each database stay. */
object Backups {
    private const val KEEP = 10

    fun write(context: Context, folder: Uri, name: String, data: ByteArray) {
        val r = context.contentResolver
        val dir = DocumentsContract.buildDocumentUriUsingTree(folder, DocumentsContract.getTreeDocumentId(folder))
        val base = name.removeSuffix(".kdbx")
        // The time in the name sorts the copies; the format keeps the name valid on every storage.
        val stamp = SimpleDateFormat("yyyy-MM-dd HH-mm-ss", Locale.ROOT).format(Date())
        val file = DocumentsContract.createDocument(r, dir, "application/octet-stream", "$base $stamp.kdbx") ?: error("no file")
        r.openOutputStream(file, "w")!!.use { it.write(data) }

        val children = DocumentsContract.buildChildDocumentsUriUsingTree(folder, DocumentsContract.getDocumentId(dir))
        val copies = mutableListOf<Pair<String, String>>()
        r.query(children, arrayOf(COLUMN_DOCUMENT_ID, COLUMN_DISPLAY_NAME), null, null, null)?.use { c ->
            while (c.moveToNext()) {
                val n = c.getString(1)
                if (n.startsWith("$base ") && n.endsWith(".kdbx") && n.length == base.length + 25) copies += c.getString(0) to n
            }
        }
        copies.sortedByDescending { it.second }.drop(KEEP).forEach { DocumentsContract.deleteDocument(r, DocumentsContract.buildDocumentUriUsingTree(folder, it.first)) }
    }
}
