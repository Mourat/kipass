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

/**
 * Keeps the key of the database on the phone, encrypted, so that a PIN or a fingerprint opens it.
 *
 * The PIN alone cannot decrypt a copy of the app's files: every guess also needs a key that never
 * leaves the security chip. After [ATTEMPTS] wrong PINs everything is deleted.
 */
class QuickUnlock(context: Context) {
    private val prefs = context.getSharedPreferences("unlock", Context.MODE_PRIVATE)
    private val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    val pinSet get() = prefs.contains("pin")
    val fingerprintSet get() = prefs.contains("fingerprint")
    val attemptsLeft get() = prefs.getInt("left", 0)

    /** Digits in the PIN, so that it is checked as soon as it is typed; 0 for a PIN saved before this was kept. */
    val pinLength get() = prefs.getInt("length", 0)

    fun setPin(pin: String, secret: ByteArray) {
        KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_HMAC_SHA256, "AndroidKeyStore").run {
            init(KeyGenParameterSpec.Builder("pin", KeyProperties.PURPOSE_SIGN).build())
            generateKey()
        }
        val salt = ByteArray(16).also(SecureRandom()::nextBytes)
        val cipher = Cipher.getInstance(AES).apply { init(Cipher.ENCRYPT_MODE, pinKey(pin, salt)) }
        prefs.edit(commit = true) {
            putString("pin", encode(salt + cipher.iv + cipher.doFinal(secret)))
            putInt("left", ATTEMPTS)
            putInt("length", pin.length)
        }
    }

    /** The database key; null if the PIN is wrong. Then [pinSet] tells whether there are attempts left. */
    fun openWithPin(pin: String): ByteArray? {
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
        if (secret != null) prefs.edit { putInt("left", ATTEMPTS); putInt("length", pin.length) } else if (left <= 1) forget()
        return secret
    }

    fun resetAttempts() = prefs.edit { if (pinSet) putInt("left", ATTEMPTS) }

    fun forget() {
        prefs.edit(commit = true) { clear() }
        runCatching { store.deleteEntry("pin") }
        runCatching { store.deleteEntry("fingerprint") }
    }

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

    fun saveFingerprint(cipher: Cipher, secret: ByteArray) =
        prefs.edit(commit = true) { putString("fingerprint", encode(cipher.iv + cipher.doFinal(secret))) }

    /** Null when the key is gone: Android deletes it after a new fingerprint is added to the phone. */
    fun cipherToOpen(): Cipher? = runCatching {
        Cipher.getInstance(AES).apply { init(Cipher.DECRYPT_MODE, store.getKey("fingerprint", null), GCMParameterSpec(128, decode("fingerprint"), 0, 12)) }
    }.onFailure { forgetFingerprint() }.getOrNull()

    fun openWithFingerprint(cipher: Cipher): ByteArray? = runCatching { decode("fingerprint").let { cipher.doFinal(it, 12, it.size - 12) } }.getOrNull()

    fun forgetFingerprint() {
        prefs.edit(commit = true) { remove("fingerprint") }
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
