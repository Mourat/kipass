package org.kipass.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class UpdaterTest {
    @Test
    fun picksTheNewestAndroidRelease() {
        val json = """[
            {"tag_name": "v0.3.0"},
            {"tag_name": "android-v0.2.0", "draft": true},
            {"tag_name": "android-v0.1.9", "prerelease": true},
            {"tag_name": "android-v0.1.8"},
            {"tag_name": "android-v0.1.7"}
        ]"""
        assertEquals("0.1.8", newestAndroid(json))
    }

    @Test
    fun noAndroidRelease() {
        assertNull(newestAndroid("""[{"tag_name": "v0.2.4"}, {"tag_name": "windows-v0.1.0"}]"""))
    }
}
