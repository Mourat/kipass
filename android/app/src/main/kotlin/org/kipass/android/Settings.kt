package org.kipass.android

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.mutableStateOf
import androidx.core.content.edit
import kotlin.properties.ReadWriteProperty
import kotlin.reflect.KProperty

class Settings(context: Context) {
    private val prefs = context.getSharedPreferences("settings", Context.MODE_PRIVATE)

    /** 0 as in the system, 1 light, 2 dark. */
    var theme by saved(0)

    /** Seconds after leaving the app; 0 means at once. */
    var lockDelay by saved(60)

    /** Seconds without a touch while the app is open; 0 means never. */
    var lockIdle by saved(60)
    var lockOnScreenOff by saved(true)
    var checkUpdates by saved(true)

    /** Folder (a document tree address) that gets a copy of the database before each change; empty for none. */
    var backupFolder by saved("")

    /** Options of the password generator as JSON (see core `generate`). */
    var generator by saved("")

    /** The user does not want a PIN; do not ask after every unlock. */
    var pinDeclined by saved(false)

    /** The known databases (see [DatabaseList]); empty until the first one is chosen. */
    var databases by saved("")

    /** Id of the database that was on screen last. */
    var lastDatabase by saved(0)

    private fun <T : Any> saved(default: T) = Saved(prefs, default)

    private class Saved<T : Any>(val prefs: SharedPreferences, val default: T) : ReadWriteProperty<Settings, T> {
        private val state = mutableStateOf<T?>(null)

        @Suppress("UNCHECKED_CAST")
        override fun getValue(thisRef: Settings, property: KProperty<*>): T = state.value ?: prefs.all[property.name] as T? ?: default

        override fun setValue(thisRef: Settings, property: KProperty<*>, value: T) {
            state.value = value
            prefs.edit {
                when (value) {
                    is Int -> putInt(property.name, value)
                    is String -> putString(property.name, value)
                    else -> putBoolean(property.name, value as Boolean)
                }
            }
        }
    }
}
