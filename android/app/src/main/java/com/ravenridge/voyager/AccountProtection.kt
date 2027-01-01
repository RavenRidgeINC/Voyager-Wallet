package com.ravenridge.voyager

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.ProviderException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** This key protects the watch list only. It has no authority on any network. */
internal interface AccountKeys {
    fun existing(): SecretKey?
    fun create(): SecretKey
    fun delete()
}

internal object AndroidAccountKeys : AccountKeys {
    private const val ALIAS = "voyager.watch-list.v1"
    private const val PROVIDER = "AndroidKeyStore"
    private fun store() = KeyStore.getInstance(PROVIDER).apply { load(null) }
    override fun existing() = store().getKey(ALIAS, null) as SecretKey?
    override fun create(): SecretKey {
        val settings = KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setKeySize(256)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setRandomizedEncryptionRequired(true)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER).run {
            init(settings)
            generateKey()
        }
    }

    override fun delete() = store().deleteEntry(ALIAS)
}

/** Any provider failure aborts the operation. Never replace a missing decryption key. */
internal class AccountProtection(private val keys: AccountKeys) {
    private val header = "Voyager-Watch-1".toByteArray()
    private val ivBytes = 12
    private val tagBits = 128
    val overhead = header.size + ivBytes + tagBits / 8

    private fun <T> withProvider(block: () -> T): T = try {
        block()
    } catch (_: GeneralSecurityException) {
        throw IOException("Account protection unavailable")
    } catch (_: ProviderException) {
        throw IOException("Account protection unavailable")
    }

    fun seal(plain: ByteArray) = withProvider {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, keys.existing() ?: keys.create())
        val iv = cipher.iv
        if (iv.size != ivBytes) throw IOException("Unsupported nonce size")
        cipher.updateAAD(header)
        header + iv + cipher.doFinal(plain)
    }

    fun open(data: ByteArray) = withProvider {
        if (data.size < overhead || !header.contentEquals(data.copyOf(header.size))) throw IOException("Invalid file")
        val key = keys.existing() ?: throw IOException("Missing account key")
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(tagBits, data, header.size, ivBytes))
        cipher.updateAAD(header)
        val offset = header.size + ivBytes
        cipher.doFinal(data, offset, data.size - offset)
    }

    fun forget() = withProvider { keys.delete() }
}
