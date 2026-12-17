package org.kipass.android

import android.content.Context
import androidx.core.content.edit

private val HOST = Regex("""^(?:[a-z][a-z0-9+.-]*://)?(?:[^/?#@\\]*@)?([^/:?#\\\s]+)""")

/** The host of a web address in lower case, without "www."; null if there is none. */
fun hostOf(url: String): String? = HOST.find(url.trim().lowercase())?.groupValues?.get(1)?.trimEnd('.')?.removePrefix("www.")?.takeIf { it.isNotEmpty() }

/**
 * Whether an entry with the address [url] belongs to the page on [site].
 * An entry for example.com is also right for login.example.com, but not the other way round:
 * the parent domain can belong to somebody else, as in name.github.io.
 */
fun fitsSite(url: String, site: String): Boolean {
    if (url.trim().startsWith("androidapp:", ignoreCase = true)) return false
    val host = hostOf(url) ?: return false
    return site == host || ('.' in host && site.endsWith(".$host"))
}

/** Addresses of the form androidapp://org.example.app, as other KeePass programs for Android write them. */
fun fitsApp(url: String, app: String) = url.trim().removePrefix("androidapp://").let { it != url.trim() && it.trimEnd('/') == app }

/** Entries that the user chose by hand for an app or a site with another address. Kept on the phone only. */
class Links(context: Context) {
    private val prefs = context.getSharedPreferences("links", Context.MODE_PRIVATE)

    fun entries(target: String): Set<String> = prefs.getStringSet(target, null).orEmpty()
    fun add(target: String, entry: String) = prefs.edit { putStringSet(target, entries(target) + entry) }
    fun clear() = prefs.edit { clear() }
}
