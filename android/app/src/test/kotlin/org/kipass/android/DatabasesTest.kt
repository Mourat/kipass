package org.kipass.android

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DatabasesTest {
    @Test
    fun listKeepsOrderAndAgentsThroughText() {
        val list = DatabaseList().add(1, false).add(2, true).add(5, false)
        assertEquals("1,2*,5", list.format())
        val back = DatabaseList.parse(list.format())
        assertEquals(listOf(1, 2, 5), back.ids)
        assertEquals(setOf(2), back.agents)
        assertEquals(6, back.nextId())
        assertTrue(DatabaseList.parse("").ids.isEmpty())
        assertEquals(1, DatabaseList.parse("").nextId())
    }

    @Test
    fun oneKeyPairOpensManyKeysAddedAtDifferentTimes() {
        val (pub, priv) = KeyBox.newPair()
        val keyA = ByteArray(32) { it.toByte() }
        val keyB = ByteArray(32) { (it * 3).toByte() }
        // Sealed without the private key, as when a database is opened with its password later.
        val a = KeyBox.seal(pub, keyA)
        val b = KeyBox.seal(pub, keyB)
        assertArrayEquals(keyA, KeyBox.unseal(priv, a))
        assertArrayEquals(keyB, KeyBox.unseal(priv, b))
    }
}
