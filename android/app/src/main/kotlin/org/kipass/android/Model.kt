package org.kipass.android

import org.json.JSONArray
import org.json.JSONObject

/** A standard KeePass icon [id], or a picture [custom] of the database; [own] names it when it is one of the KiPass set. */
data class IconRef(val id: Int, val custom: String?, val own: String? = null)

/** [tag] marks entries that are also in this group; [tagged] has all entries by tag. */
class Group(val id: String, val name: String, val icon: IconRef, val groups: List<Group>, val entries: List<Entry>, val tag: String, private val tagged: Map<String, List<Entry>>) {
    fun has(e: Entry) = e in entries || tag in e.tags

    /** This group and all groups inside it with their depth, from top to bottom. */
    fun lines(depth: Int = 0): List<Pair<Group, Int>> = listOf(this to depth) + groups.flatMap { it.lines(depth + 1) }

    fun allEntries(): List<Entry> = entries + groups.flatMap { it.allEntries() }

    /** The entries of this group and the groups inside it, by title. */
    val sorted: List<Entry> by lazy { (allEntries() + groups.flatMap { it.sorted } + tagged[tag].orEmpty()).distinct().sortedBy { it.title.lowercase() } }

    /** The recycle bin; set on the root only. */
    var bin: Group? = null
}

/** Older version of an entry. */
class Version(val modified: Long?, val title: String, val user: String, val url: String, val samePassword: Boolean)

fun parseHistory(json: String): List<Version> = JSONArray(json).let { a ->
    a.map { a.getJSONObject(it).run { Version(time("modified"), getString("title"), getString("user"), getString("url"), getBoolean("samePassword")) } }
}

class Entry(val id: String, val title: String, val user: String, val url: String, val icon: IconRef, val tags: List<String>, val expiry: Long?, val totp: Boolean)

class Field(val key: String, val value: String, val secret: Boolean, val empty: Boolean)

class Details(
    val path: List<String>,
    val fields: List<Field>,
    val tags: List<String>,
    val attachments: List<String>,
    val created: Long?,
    val modified: Long?,
    val expiry: Long?,
    val hasTotp: Boolean,
)

class Totp(val code: String, val left: Int, val period: Int)

private fun <T> JSONArray.map(f: (Int) -> T): List<T> = (0 until length()).map(f)
private fun JSONObject.text(key: String): String? = if (isNull(key)) null else getString(key)
private fun JSONObject.time(key: String): Long? = if (isNull(key)) null else getLong(key)
private fun JSONObject.strings(key: String): List<String> = getJSONArray(key).let { a -> a.map { a.getString(it) } }
private fun JSONObject.objects(key: String): List<JSONObject> = getJSONArray(key).let { a -> a.map { a.getJSONObject(it) } }

/** The root group without the recycle bin. */
fun parseTree(json: String): Group {
    val o = JSONObject(json)
    val bin = o.text("bin")
    val own = o.optJSONObject("icons")
    fun JSONObject.icon() = text("custom").let { c -> IconRef(getInt("icon"), c, c?.let { own?.optString(it)?.ifEmpty { null } }) }
    val tagged = HashMap<String, MutableList<Entry>>()
    var binGroup: Group? = null
    // Entries in the bin do not count for the categories of their tags.
    fun group(g: JSONObject, deleted: Boolean = false): Group = Group(
        g.getString("id"),
        g.getString("name"),
        g.icon(),
        g.objects("groups").mapNotNull { c -> if (c.getString("id") == bin) { binGroup = group(c, true); null } else group(c, deleted) },
        g.objects("entries").map {
            Entry(it.getString("id"), it.getString("title"), it.getString("user"), it.getString("url"), it.icon(), it.strings("tags"), it.time("expiry"), it.getBoolean("totp"))
                .also { e -> if (!deleted) e.tags.forEach { t -> tagged.getOrPut(t) { mutableListOf() } += e } }
        },
        g.getString("tag"),
        if (deleted) emptyMap() else tagged,
    )
    return group(o.getJSONObject("root")).also { it.bin = binGroup }
}

fun parseDetails(json: String): Details = JSONObject(json).run {
    Details(
        strings("path"),
        objects("fields").map { Field(it.getString("key"), it.getString("value"), it.getBoolean("secret"), it.getBoolean("empty")) },
        strings("tags"),
        strings("attachments"),
        time("created"),
        time("modified"),
        time("expiry"),
        getBoolean("totp"),
    )
}
