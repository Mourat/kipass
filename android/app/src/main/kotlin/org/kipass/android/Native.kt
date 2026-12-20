package org.kipass.android

/**
 * The Rust library (folder `core`). It holds the open databases in native memory, one slot each. Functions that
 * name no slot work on the selected one ([select]).
 */
object Native {
    init {
        System.loadLibrary("kipass_core")
    }

    /** Opens [data] in [slot]. Null on success, otherwise WRONG_KEY, UNSUPPORTED or DAMAGED. Slow by design: the key derivation. */
    external fun open(slot: Int, data: ByteArray, password: ByteArray?, keyFile: ByteArray?): String?

    /** The same with a key from [key]. */
    external fun openSaved(slot: Int, data: ByteArray, key: ByteArray): String?

    /** The key of the database in [slot], as secret as the master password. */
    external fun key(slot: Int): ByteArray?

    /** The database in [slot] is the one the functions below work on. */
    external fun select(slot: Int)

    /** The file [data] with the entry in the group [home] and also in [others], ids one per line; null when that is not possible. */
    external fun setGroups(data: ByteArray, key: ByteArray, entry: String, home: String, others: String, now: Long): ByteArray?
    /** The file [data] with an entry saved from the editor, as JSON (see core `save_entry`); null when that is not possible. */
    external fun saveEntry(data: ByteArray, key: ByteArray, edit: String, now: Long): ByteArray?

    /** The file without the entry or the group ([group] true), which go to the recycle bin named [bin]; null when not possible. */
    external fun delete(data: ByteArray, key: ByteArray, id: String, group: Boolean, bin: String, now: Long): ByteArray?

    /** The file with a new group [name] in [parent] ([id] empty) or with the group [id] renamed; [icon] is JSON or empty to keep it. */
    external fun saveGroup(data: ByteArray, key: ByteArray, id: String, parent: String, name: String, icon: String, now: Long): ByteArray?

    /** The file with entries for all accounts of a Google Authenticator export address in [group]. */
    external fun importCodes(data: ByteArray, key: ByteArray, group: String, uri: String, now: Long): ByteArray?

    /** "found skipped" accounts in a Google Authenticator export address; null if it is not one. */
    external fun codesIn(uri: String): String?

    /** JSON object of the fields for one-time codes from a QR code text or a key; null if it is neither. */
    external fun otpFields(text: String): String?
    /** Names of the KiPass icons that fit a title or a web address, best first, one per line. */
    external fun suggestIcons(text: String): String?
    external fun attachment(id: String, name: String): ByteArray?

    /** A new password from generator options as JSON (see core `generate`); null when no character is allowed. */
    external fun generate(options: String): String?
    /** Rough strength of a password in bits. */
    external fun quality(password: String): Long
    /** The key for a master password and an optional key file. */
    external fun makeKey(password: String, keyFile: ByteArray?): ByteArray?
    /** The file encrypted with [newKey]. */
    external fun changeKey(data: ByteArray, key: ByteArray, newKey: ByteArray, now: Long): ByteArray?
    /** A new agents' database: its file and the code (UTF-8) that opens it. */
    external fun createAgents(): Array<ByteArray>?
    /** A new empty database file. */
    external fun create(name: String, password: String): ByteArray?
    external fun duplicate(data: ByteArray, key: ByteArray, id: String, suffix: String, now: Long): ByteArray?
    external fun moveEntry(data: ByteArray, key: ByteArray, id: String, target: String, now: Long): ByteArray?
    external fun emptyBin(data: ByteArray, key: ByteArray, now: Long): ByteArray?
    /** The file with the older version [index] of the entry (as [history] lists them) put back. */
    external fun restore(data: ByteArray, key: ByteArray, id: String, index: Long, now: Long): ByteArray?
    /** Older versions of an entry as JSON, newest first. */
    external fun history(id: String): String?
    /** Closes all databases. */
    external fun close()

    /** Closes the database in [slot]. */
    external fun release(slot: Int)
    external fun tree(slot: Int): String?
    external fun search(text: String, now: Long): String?
    external fun entry(id: String): String?
    external fun value(id: String, key: String): String?
    external fun totp(id: String, now: Long): String?
    external fun icon(id: String): ByteArray?
}
