package org.kipass.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SitesTest {
    @Test
    fun readsTheHost() {
        assertEquals("example.com", hostOf("https://www.Example.com/login?next=a"))
        assertEquals("example.com", hostOf("example.com:8443/x"))
        assertEquals("example.com", hostOf("https://user:secret@example.com#top"))
        // What a browser opens, not what the address pretends to be.
        assertEquals("evil.org", hostOf("https://evil.org/@example.com"))
        assertEquals("evil.org", hostOf("""https://evil.org\@example.com"""))
        assertEquals(null, hostOf(""))
    }

    @Test
    fun fillsOnlyTheRightSite() {
        assertTrue(fitsSite("https://example.com/login", "example.com"))
        assertTrue(fitsSite("https://www.example.com", "login.example.com"))
        assertFalse(fitsSite("https://login.example.com", "example.com"))
        assertFalse(fitsSite("https://example.com", "badexample.com"))
        assertFalse(fitsSite("https://example.com", "example.com.evil.org"))
        assertFalse(fitsSite("com", "example.com"))
        assertFalse(fitsSite("", "example.com"))
        assertFalse(fitsSite("androidapp://io.github.foo", "io.github.foo"))
    }

    @Test
    fun fillsOnlyTheRightApp() {
        assertTrue(fitsApp("androidapp://org.example.app", "org.example.app"))
        assertFalse(fitsApp("androidapp://org.example", "org.example.app"))
        assertFalse(fitsApp("org.example.app", "org.example.app"))
        assertFalse(fitsApp("https://example.org", "org.example.app"))
    }

    @Test
    fun comparesVersions() {
        assertTrue(isNewer("0.10.0", "0.9.9") && isNewer("1.0", "0.9.9") && isNewer("0.1.1", "0.1"))
        assertFalse(isNewer("0.1.0", "0.1.0") || isNewer("0.1.0", "0.1.1") || isNewer("0.1", "0.1.0"))
    }
}
