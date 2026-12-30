package app.parcel.mail

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import android.util.Base64
import android.util.Log
import java.io.File
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The key of the vault that holds all passwords.
 *
 * It lies in a file, and that file can only be read with a second key that never leaves the Android Keystore.
 * The Keystore key also works while the phone is locked, otherwise no mail could arrive in the meantime.
 */
object VaultKey {
  private const val TAG = "Parcel"
  private const val STORE = "AndroidKeyStore"
  private const val ALIAS = "parcel.vault"
  private const val CIPHER = "AES/GCM/NoPadding"
  private const val IV_BYTES = 12
  private const val TAG_BITS = 128

  /** The first byte of the file. */
  private const val OPEN: Byte = 0
  private const val SEALED: Byte = 1

  private var done = false

  /**
   * Hands the key to the engine, once in every process.
   *
   * The Keystore can fail for a moment. In the background Parcel then tries again later and this returns false.
   * With a [window] the person is waiting: when the key stays unreadable, Parcel starts with a new one,
   * and every mailbox asks for its password again.
   */
  @Synchronized
  fun unlock(context: Context, window: Boolean): Boolean {
    if (done) return true
    val file = AtomicFile(File(context.noBackupFilesDir, "vault.key"))
    val saved = if (file.baseFile.exists()) read(file, if (window) 5 else 2) else null
    if (saved == null && file.baseFile.exists() && !window) return false
    val key = saved ?: create(file)
    Native.unlock(context.dataDir.path, Base64.encodeToString(key, Base64.NO_WRAP), saved == null)
    done = true
    return true
  }

  private fun read(file: AtomicFile, tries: Int): ByteArray? {
    repeat(tries) { attempt ->
      try {
        val bytes = file.readFully()
        val body = bytes.copyOfRange(1, bytes.size)
        if (bytes[0] == OPEN) return body
        val key = KeyStore.getInstance(STORE).apply { load(null) }.getKey(ALIAS, null) as SecretKey
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, body, 0, IV_BYTES))
        return cipher.doFinal(body, IV_BYTES, body.size - IV_BYTES)
      } catch (error: Exception) {
        Log.w(TAG, "the Keystore did not open the vault key", error)
        Thread.sleep(250L shl attempt)
      }
    }
    return null
  }

  private fun create(file: AtomicFile): ByteArray {
    val key = ByteArray(32).also { SecureRandom().nextBytes(it) }
    val bytes = try {
      byteArrayOf(SEALED) + seal(key)
    } catch (error: Exception) {
      // The Keystore of a few phones is broken. The file still lies where no other app can read it.
      Log.w(TAG, "the Keystore can not protect the vault key", error)
      byteArrayOf(OPEN) + key
    }
    val stream = file.startWrite()
    stream.write(bytes)
    file.finishWrite(stream)
    return key
  }

  private fun seal(key: ByteArray): ByteArray {
    val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
    val spec = KeyGenParameterSpec.Builder(ALIAS, purposes)
      .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
      .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
      .setKeySize(256)
      .build()
    val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE).apply { init(spec) }
    val cipher = Cipher.getInstance(CIPHER).apply { init(Cipher.ENCRYPT_MODE, generator.generateKey()) }
    return cipher.iv + cipher.doFinal(key)
  }
}
