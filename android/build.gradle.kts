plugins {
    id("com.android.application") version "9.5.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.5.0" apply false
}

buildscript {
    dependencies {
        // The Kotlin compiler must have the version of the Compose plugin.
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.5.0")
    }
}
