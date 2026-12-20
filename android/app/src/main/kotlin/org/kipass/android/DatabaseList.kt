package org.kipass.android

/**
 * The databases the app knows, by id, in the order of the list. [agents] are those made with "Create agents' database".
 * Stored as text such as "1,2*,3", where * marks an agents' database.
 */
class DatabaseList(val ids: List<Int> = emptyList(), val agents: Set<Int> = emptySet()) {
    fun nextId() = (ids.maxOrNull() ?: 0) + 1

    fun add(id: Int, agent: Boolean) = DatabaseList(ids + id, if (agent) agents + id else agents)

    fun format() = ids.joinToString(",") { if (it in agents) "$it*" else "$it" }

    companion object {
        fun parse(text: String): DatabaseList {
            val parts = text.split(",").filter { it.trimEnd('*').toIntOrNull() != null }
            return DatabaseList(parts.map { it.trimEnd('*').toInt() }, parts.filter { it.endsWith("*") }.map { it.trimEnd('*').toInt() }.toSet())
        }
    }
}
