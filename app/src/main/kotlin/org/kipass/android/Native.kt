package org.kipass.android

/** The Rust library (folder `core`). It holds the one open database in native memory. */
object Native {
    init {
        System.loadLibrary("kipass_core")
    }

    /** Null on success, otherwise WRONG_KEY, UNSUPPORTED or DAMAGED. Slow by design: the key derivation. */
    external fun open(data: ByteArray, password: ByteArray?, keyFile: ByteArray?): String?

    /** The same with a key from [key]. */
    external fun openSaved(data: ByteArray, key: ByteArray): String?

    /** The key of the open database, as secret as the master password. */
    external fun key(): ByteArray?

    /** The file [data] with the entry in the group [home] and also in [others], ids one per line; null when that is not possible. */
    external fun setGroups(data: ByteArray, key: ByteArray, entry: String, home: String, others: String, now: Long): ByteArray?
    /** The file [data] with an entry saved from the editor, as JSON (see core `save_entry`); null when that is not possible. */
    external fun saveEntry(data: ByteArray, key: ByteArray, edit: String, now: Long): ByteArray?

    /** A new random password. */
    external fun generate(): String
    external fun close()
    external fun tree(): String?
    external fun search(text: String, now: Long): String?
    external fun entry(id: String): String?
    external fun value(id: String, key: String): String?
    external fun totp(id: String, now: Long): String?
    external fun icon(id: String): ByteArray?
}
