package org.kipass.android

import org.json.JSONArray
import org.json.JSONObject

class IconRef(val id: Int, val custom: String?)

/** [tag] marks entries that are also in this group; [tagged] has all entries by tag. */
class Group(val id: String, val name: String, val icon: IconRef, val groups: List<Group>, val entries: List<Entry>, val tag: String, private val tagged: Map<String, List<Entry>>) {
    fun has(e: Entry) = e in entries || tag in e.tags

    /** This group and all groups inside it with their depth, from top to bottom. */
    fun lines(depth: Int = 0): List<Pair<Group, Int>> = listOf(this to depth) + groups.flatMap { it.lines(depth + 1) }

    fun allEntries(): List<Entry> = entries + groups.flatMap { it.allEntries() }

    /** The entries of this group and the groups inside it, by title. */
    val sorted: List<Entry> by lazy { (allEntries() + groups.flatMap { it.sorted } + tagged[tag].orEmpty()).distinct().sortedBy { it.title.lowercase() } }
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
private fun JSONObject.icon() = IconRef(getInt("icon"), text("custom"))

/** The root group without the recycle bin. */
fun parseTree(json: String): Group {
    val o = JSONObject(json)
    val bin = o.text("bin")
    val tagged = HashMap<String, MutableList<Entry>>()
    fun group(g: JSONObject): Group = Group(
        g.getString("id"),
        g.getString("name"),
        g.icon(),
        g.objects("groups").filter { it.getString("id") != bin }.map(::group),
        g.objects("entries").map {
            Entry(it.getString("id"), it.getString("title"), it.getString("user"), it.getString("url"), it.icon(), it.strings("tags"), it.time("expiry"), it.getBoolean("totp"))
                .also { e -> e.tags.forEach { t -> tagged.getOrPut(t) { mutableListOf() } += e } }
        },
        g.getString("tag"),
        tagged,
    )
    return group(o.getJSONObject("root"))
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
