package org.kipass.android

import android.app.Activity
import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.annotation.RequiresApi
import androidx.core.content.edit
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.Mac
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

private const val AES = "AES/GCM/NoPadding"
private const val ATTEMPTS = 3

/** The id that the one database of versions before several databases got; their stored key belongs to it. */
const val FIRST_DATABASE = 1

/**
 * Keeps the keys of the databases on the phone, encrypted, so that one PIN or one fingerprint opens all of them.
 *
 * The PIN alone cannot decrypt a copy of the app's files: every guess also needs a key that never
 * leaves the security chip. After [ATTEMPTS] wrong PINs everything is deleted.
 *
 * Each of the two ways keeps a private key under its protection ("pin", "fingerprint"), and the database keys
 * are sealed with the public key ([KeyBox]: "k.<id>", "f.<id>"), so a database opened with its password can be
 * added at any time. Without "pub" or "fpub" the blob holds the key of [FIRST_DATABASE] itself (older versions).
 */
class QuickUnlock(context: Context) {
    private val prefs = context.getSharedPreferences("unlock", Context.MODE_PRIVATE)
    private val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    val pinSet get() = prefs.contains("pin")
    val fingerprintSet get() = prefs.contains("fingerprint")
    val attemptsLeft get() = prefs.getInt("left", 0)

    /** Digits in the PIN, so that it is checked as soon as it is typed; 0 for a PIN saved before this was kept. */
    val pinLength get() = prefs.getInt("length", 0)

    /** Ids of the databases whose key the PIN opens. */
    val stored: Set<Int> get() = if (!pinSet) emptySet() else if (!prefs.contains("pub")) setOf(FIRST_DATABASE) else ids("k.")

    fun setPin(pin: String, keys: Map<Int, ByteArray>) {
        KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_HMAC_SHA256, "AndroidKeyStore").run {
            init(KeyGenParameterSpec.Builder("pin", KeyProperties.PURPOSE_SIGN).build())
            generateKey()
        }
        val (pub, priv) = KeyBox.newPair()
        val salt = ByteArray(16).also(SecureRandom()::nextBytes)
        val cipher = Cipher.getInstance(AES).apply { init(Cipher.ENCRYPT_MODE, pinKey(pin, salt)) }
        prefs.edit(commit = true) {
            prefs.all.keys.filter { it.startsWith("k.") }.forEach { remove(it) }
            putString("pub", encode(pub))
            putString("pin", encode(salt + cipher.iv + cipher.doFinal(priv)))
            putInt("left", ATTEMPTS)
            putInt("length", pin.length)
            keys.forEach { (id, key) -> putString("k.$id", encode(KeyBox.seal(pub, key))) }
        }
    }

    /** The keys by database id; null if the PIN is wrong. Then [pinSet] tells whether there are attempts left. */
    fun openWithPin(pin: String): Map<Int, ByteArray>? {
        val left = attemptsLeft
        // Counted before the check, so that stopping the app in between gives no free attempt.
        prefs.edit(commit = true) { putInt("left", left - 1) }
        val secret = if (left <= 0) null else runCatching {
            val data = decode("pin")
            Cipher.getInstance(AES).run {
                init(Cipher.DECRYPT_MODE, pinKey(pin, data.copyOf(16)), GCMParameterSpec(128, data, 16, 12))
                doFinal(data, 28, data.size - 28)
            }
        }.getOrNull()
        if (secret == null) {
            if (left <= 1) forget()
            return null
        }
        prefs.edit { putInt("left", ATTEMPTS); putInt("length", pin.length) }
        if (prefs.contains("pub")) return unsealAll("k.", secret)
        // Saved by an older version: the PIN is at hand, so it is saved again in the new form.
        return mapOf(FIRST_DATABASE to secret).also { setPin(pin, it) }
    }

    /**
     * Stores [key] of database [id] for every way that is set up. False if one of them is of the older kind and cannot take
     * it: then the key is not stored there.
     */
    fun add(id: Int, key: ByteArray): Boolean {
        prefs.getString("pub", null)?.let { seal("k.$id", it, key) }
        prefs.getString("fpub", null)?.let { seal("f.$id", it, key) }
        return (!pinSet || prefs.contains("pub")) && (!fingerprintSet || prefs.contains("fpub"))
    }

    /** The stored key of one database is no good any more. An older blob holds only one key, so all of it goes. */
    fun remove(id: Int) {
        if (pinSet && !prefs.contains("pub")) return forget()
        if (fingerprintSet && !prefs.contains("fpub")) forgetFingerprint()
        prefs.edit(commit = true) { remove("k.$id"); remove("f.$id") }
    }

    fun resetAttempts() = prefs.edit { if (pinSet) putInt("left", ATTEMPTS) }

    fun forget() {
        prefs.edit(commit = true) { clear() }
        runCatching { store.deleteEntry("pin") }
        runCatching { store.deleteEntry("fingerprint") }
    }

    private fun ids(prefix: String) = prefs.all.keys.filter { it.startsWith(prefix) }.mapNotNull { it.drop(prefix.length).toIntOrNull() }.toSet()

    private fun seal(name: String, pub: String, key: ByteArray) =
        prefs.edit(commit = true) { putString(name, encode(KeyBox.seal(Base64.decode(pub, Base64.NO_WRAP), key))) }

    private fun unsealAll(prefix: String, priv: ByteArray): Map<Int, ByteArray> =
        ids(prefix).mapNotNull { id -> runCatching { id to KeyBox.unseal(priv, decode("$prefix$id")) }.getOrNull() }.toMap()

    private fun pinKey(pin: String, salt: ByteArray): SecretKeySpec {
        // The real protection is the chip key below; more rounds take seconds on a slow phone.
        val slow = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(PBEKeySpec(pin.toCharArray(), salt, 20_000, 256)).encoded
        val mac = Mac.getInstance("HmacSHA256").apply { init(store.getKey("pin", null)) }
        return SecretKeySpec(mac.doFinal(slow), "AES")
    }

    // The fingerprint (or a face scanner that Android ranks as strong) releases a key of its own.

    fun fingerprintPossible(context: Context) = Build.VERSION.SDK_INT >= 30 &&
        context.getSystemService(BiometricManager::class.java).canAuthenticate(BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_SUCCESS

    @RequiresApi(30)
    fun cipherToSave(): Cipher {
        KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").run {
            init(
                KeyGenParameterSpec.Builder("fingerprint", KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setUserAuthenticationRequired(true)
                    .setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG)
                    .build(),
            )
            generateKey()
        }
        return Cipher.getInstance(AES).apply { init(Cipher.ENCRYPT_MODE, store.getKey("fingerprint", null)) }
    }

    fun saveFingerprint(cipher: Cipher, keys: Map<Int, ByteArray>) {
        val (pub, priv) = KeyBox.newPair()
        prefs.edit(commit = true) {
            prefs.all.keys.filter { it.startsWith("f.") }.forEach { remove(it) }
            putString("fpub", encode(pub))
            putString("fingerprint", encode(cipher.iv + cipher.doFinal(priv)))
            keys.forEach { (id, key) -> putString("f.$id", encode(KeyBox.seal(pub, key))) }
        }
    }

    /** Null when the key is gone: Android deletes it after a new fingerprint is added to the phone. */
    fun cipherToOpen(): Cipher? = runCatching {
        Cipher.getInstance(AES).apply { init(Cipher.DECRYPT_MODE, store.getKey("fingerprint", null), GCMParameterSpec(128, decode("fingerprint"), 0, 12)) }
    }.onFailure { forgetFingerprint() }.getOrNull()

    fun openWithFingerprint(cipher: Cipher): Map<Int, ByteArray>? = runCatching {
        val secret = decode("fingerprint").let { cipher.doFinal(it, 12, it.size - 12) }
        if (prefs.contains("fpub")) unsealAll("f.", secret) else mapOf(FIRST_DATABASE to secret)
    }.getOrNull()

    fun forgetFingerprint() {
        prefs.edit(commit = true) { remove("fingerprint"); remove("fpub"); prefs.all.keys.filter { it.startsWith("f.") }.forEach { remove(it) } }
        runCatching { store.deleteEntry("fingerprint") }
    }

    private fun encode(data: ByteArray) = Base64.encodeToString(data, Base64.NO_WRAP)
    private fun decode(name: String) = Base64.decode(prefs.getString(name, null)!!, Base64.NO_WRAP)
}

/** Shows the system dialog and gives the cipher back once the user is recognised. */
@RequiresApi(30)
fun askFingerprint(activity: Activity, cipher: Cipher, onDone: (Cipher) -> Unit) {
    BiometricPrompt.Builder(activity)
        .setTitle(activity.getString(R.string.app_name))
        .setAllowedAuthenticators(BIOMETRIC_STRONG)
        .setNegativeButton(activity.getString(R.string.cancel), activity.mainExecutor) { _, _ -> }
        .setConfirmationRequired(false)
        .build()
        .authenticate(
            BiometricPrompt.CryptoObject(cipher), CancellationSignal(), activity.mainExecutor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    result.cryptoObject?.cipher?.let(onDone)
                }
            },
        )
}
