package io.github.lin8x.fashionablyquick

// Scheduled backups while the app is closed (WorkManager, with the person's Wi-Fi and charging
// choices). The worker unwraps the master key with the Android Keystore and hands it to the Rust
// side (native/src/backup_job.rs), which makes the encrypted backup and sends it on. With a
// passphrase or fingerprint lock the key can't be used unattended, so nothing runs; the app
// still catches up when it's opened.

import android.content.Context
import android.security.keystore.KeyProperties
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

object Native {
  init {
    System.loadLibrary("fashionablyquick_lib")
  }

  @JvmStatic external fun runDueBackup(dataDir: String, key: ByteArray): String
}

class BackupWorker(context: Context, params: WorkerParameters) : Worker(context, params) {
  companion object {
    const val NAME = "fashionablyquick-backups"
  }

  override fun doWork(): Result {
    val dir = applicationContext.dataDir
    val sealed = File(dir, "master-key.aks")
    if (!sealed.exists()) return Result.success()
    val key = try {
      unwrap(sealed.readBytes())
    } catch (e: Exception) {
      return Result.retry()
    }
    return try {
      val outcome = Native.runDueBackup(dir.absolutePath, key)
      if (outcome.startsWith("error")) Result.retry() else Result.success()
    } finally {
      key.fill(0)
    }
  }

  private fun unwrap(raw: ByteArray): ByteArray {
    val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    val entry = ks.getEntry("fashionablyquick-master-key-wrap", null) as KeyStore.SecretKeyEntry
    val cipher = Cipher.getInstance("AES/GCM/NoPadding")
    cipher.init(Cipher.DECRYPT_MODE, entry.secretKey as SecretKey, GCMParameterSpec(128, raw, 0, 12))
    return cipher.doFinal(raw, 12, raw.size - 12)
  }
}
