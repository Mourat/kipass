package org.kipass.android

import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.spec.MGF1ParameterSpec
import java.security.spec.PKCS8EncodedKeySpec
import java.security.spec.X509EncodedKeySpec
import javax.crypto.Cipher
import javax.crypto.spec.OAEPParameterSpec
import javax.crypto.spec.PSource

/**
 * Lets the app add a database key to the quick-unlock store without the PIN: keys are sealed with a public key,
 * and the matching private key is itself kept under the PIN (or the fingerprint). One PIN then opens all of them.
 */
object KeyBox {
    private const val RSA = "RSA/ECB/OAEPPadding"
    private val oaep = OAEPParameterSpec("SHA-256", "MGF1", MGF1ParameterSpec.SHA256, PSource.PSpecified.DEFAULT)

    /** Public key (X.509) and private key (PKCS#8). */
    fun newPair(): Pair<ByteArray, ByteArray> = KeyPairGenerator.getInstance("RSA").run {
        initialize(2048)
        generateKeyPair().let { it.public.encoded to it.private.encoded }
    }

    fun seal(pub: ByteArray, key: ByteArray): ByteArray = Cipher.getInstance(RSA).run {
        init(Cipher.ENCRYPT_MODE, KeyFactory.getInstance("RSA").generatePublic(X509EncodedKeySpec(pub)), oaep)
        doFinal(key)
    }

    fun unseal(priv: ByteArray, sealed: ByteArray): ByteArray = Cipher.getInstance(RSA).run {
        init(Cipher.DECRYPT_MODE, KeyFactory.getInstance("RSA").generatePrivate(PKCS8EncodedKeySpec(priv)), oaep)
        doFinal(sealed)
    }
}
