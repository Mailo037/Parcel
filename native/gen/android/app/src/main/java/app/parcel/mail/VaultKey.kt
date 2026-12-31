package app.parcel.mail

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import android.util.Base64
import android.util.Log
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.AEADBadTagException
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
  private const val KEY_BYTES = 32
  private const val IV_BYTES = 12
  private const val TAG_BITS = 128

  /** The first byte of the file. */
  private const val OPEN: Byte = 0
  private const val SEALED: Byte = 1

  private var done = false

  /**
   * Hands the key to the engine, once in every process. False means that the Keystore does not answer right now.
   *
   * Only an open [window] may make a new key, and only when there is none, when the old one is lost for certain,
   * or when the person wants to [startOver]. Every mailbox then asks for its password again.
   */
  @Synchronized
  fun unlock(context: Context, window: Boolean, startOver: Boolean = false): Boolean {
    if (done) return true
    val file = AtomicFile(File(context.noBackupFilesDir, "vault.key"))
    var key: ByteArray? = null
    var lost = startOver
    var tries = if (startOver) 0 else if (window) 5 else 2
    while (key == null && tries > 0) {
      tries -= 1
      try {
        key = read(file)
      } catch (_: FileNotFoundException) {
        lost = true
        break
      } catch (error: Exception) {
        Log.w(TAG, "the Keystore did not open the key of the vault", error)
        lost = isLost(error)
        if (tries > 0) Thread.sleep(1_000)
      }
    }
    if (key == null) {
      if (!lost || !window) return false
      key = replace(context, file)
    }
    Native.unlock(context.dataDir.path, Base64.encodeToString(key, Base64.NO_WRAP))
    done = true
    return true
  }

  /** Everything else can also be a Keystore that is busy, restarting or out of order for a while. */
  private fun isLost(error: Exception): Boolean =
    error is AEADBadTagException || error is KeyPermanentlyInvalidatedException

  private fun read(file: AtomicFile): ByteArray {
    val bytes = file.readFully()
    if (bytes.size <= KEY_BYTES) throw KeyPermanentlyInvalidatedException("the file is cut off")
    if (bytes[0] == SEALED) return open(bytes)
    val key = bytes.copyOfRange(1, bytes.size)
    // The Keystore refused to work when this key was made. Maybe it does now.
    write(file, key)
    return key
  }

  private fun replace(context: Context, file: AtomicFile): ByteArray {
    // The old vault goes first. If Parcel ends right after this, the next start does the same again.
    val vault = File(context.dataDir, "vault")
    if (vault.exists() && !vault.delete()) throw IOException("the old vault can not be removed")
    val key = ByteArray(KEY_BYTES).also { SecureRandom().nextBytes(it) }
    write(file, key)
    return key
  }

  private fun write(file: AtomicFile, key: ByteArray) {
    val bytes = try {
      seal(key).also { check(open(it).contentEquals(key)) { "the Keystore gave back something else" } }
    } catch (error: Exception) {
      // The Keystore of a few phones is broken. The file still lies where no other app can read it.
      Log.w(TAG, "the Keystore can not protect the key of the vault", error)
      byteArrayOf(OPEN) + key
    }
    val stream = file.startWrite()
    stream.write(bytes)
    file.finishWrite(stream)
  }

  private fun open(bytes: ByteArray): ByteArray {
    val key = KeyStore.getInstance(STORE).apply { load(null) }.getKey(ALIAS, null) as SecretKey?
      ?: throw KeyPermanentlyInvalidatedException("the Keystore has no such key")
    val cipher = Cipher.getInstance(CIPHER)
    cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, bytes, 1, IV_BYTES))
    return cipher.doFinal(bytes, 1 + IV_BYTES, bytes.size - 1 - IV_BYTES)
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
    return byteArrayOf(SEALED) + cipher.iv + cipher.doFinal(key)
  }
}
