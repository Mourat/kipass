package org.kipass.android

/** The Rust library (folder `core`). It holds the one open database in native memory. */
object Native {
    init {
        System.loadLibrary("kipass_core")
    }

    /** Null on success, otherwise WRONG_KEY, UNSUPPORTED or DAMAGED. Slow by design: the key derivation. */
    external fun open(data: ByteArray, password: ByteArray?, keyFile: ByteArray?): String?
    external fun close()
    external fun tree(): String?
    external fun search(text: String, now: Long): String?
    external fun entry(id: String): String?
    external fun value(id: String, key: String): String?
    external fun totp(id: String, now: Long): String?
    external fun icon(id: String): ByteArray?
}
