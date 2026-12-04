package io.github.lin8x.fashionablyquick

// FashionablyQuick's Android services for the Rust side (native/src/android.rs):
// - the master key wrapped by a non-exportable AES-256-GCM key in the Android Keystore
//   (StrongBox-backed where the phone has it), optionally a key that only works after a
//   fingerprint, face or screen-lock check (BiometricPrompt with a CryptoObject);
// - which app installed this one, opening F-Droid or Obtainium, and handing a verified APK to the
//   system installer;
// - UnifiedPush registration (PushReceiver) and scheduled backups (BackupWorker).

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.fragment.app.FragmentActivity
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import java.io.File
import java.util.concurrent.TimeUnit
import org.unifiedpush.android.connector.UnifiedPush
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

@InvokeArg
class BytesArgs {
  lateinit var data: String
  var biometric: Boolean = false
  var reason: String = ""
}

@InvokeArg
class PathArgs {
  lateinit var path: String
}

@InvokeArg
class PackageArgs {
  lateinit var packageName: String
}

@InvokeArg
class ScheduleArgs {
  var hours: Long = 0
  var wifiOnly: Boolean = false
  var chargingOnly: Boolean = false
}

@TauriPlugin
class FqPlugin(private val activity: Activity) : Plugin(activity) {
  private val alias = "fashionablyquick-master-key-wrap"
  private val biometricAlias = "fashionablyquick-master-key-wrap-biometric"
  private val authenticators =
    if (Build.VERSION.SDK_INT >= 30) BiometricManager.Authenticators.BIOMETRIC_STRONG or BiometricManager.Authenticators.DEVICE_CREDENTIAL
    else BiometricManager.Authenticators.BIOMETRIC_STRONG

  private fun keyStore() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

  private fun generate(strongBox: Boolean, biometric: Boolean = false): SecretKey {
    val spec = KeyGenParameterSpec.Builder(if (biometric) biometricAlias else alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
      .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
      .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
      .setKeySize(256)
      .setRandomizedEncryptionRequired(true)
    if (biometric) {
      // Every use needs a fresh check; enrolling a new fingerprint invalidates the key.
      spec.setUserAuthenticationRequired(true).setInvalidatedByBiometricEnrollment(true)
      if (Build.VERSION.SDK_INT >= 30) {
        spec.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG or KeyProperties.AUTH_DEVICE_CREDENTIAL)
      } else {
        @Suppress("DEPRECATION") spec.setUserAuthenticationValidityDurationSeconds(-1)
      }
    }
    if (strongBox && Build.VERSION.SDK_INT >= 28) spec.setIsStrongBoxBacked(true)
    val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
    gen.init(spec.build())
    return gen.generateKey()
  }

  private fun wrappingKey(biometric: Boolean = false): SecretKey {
    val name = if (biometric) biometricAlias else alias
    (keyStore().getEntry(name, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
    return try {
      generate(true, biometric)
    } catch (e: Exception) {
      // No StrongBox on this phone: the TEE-backed keystore.
      generate(false, biometric)
    }
  }

  /** Runs [use] with a cipher that a fingerprint, face or screen-lock check unlocked. */
  private fun authenticated(invoke: Invoke, cipher: Cipher, reason: String, use: (Cipher) -> Unit) {
    val fa = activity as? FragmentActivity ?: return invoke.reject("biometric: no activity")
    fa.runOnUiThread {
      val prompt = BiometricPrompt(fa, ContextCompat.getMainExecutor(fa), object : BiometricPrompt.AuthenticationCallback() {
        override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
          try {
            use(result.cryptoObject?.cipher ?: cipher)
          } catch (e: Exception) {
            invoke.reject("keystore: ${e.message}")
          }
        }
        override fun onAuthenticationError(code: Int, message: CharSequence) {
          invoke.reject("unlock-cancelled: $message")
        }
      })
      val info = BiometricPrompt.PromptInfo.Builder()
        .setTitle("FashionablyQuick")
        .setSubtitle(reason)
        .setAllowedAuthenticators(authenticators)
      if (Build.VERSION.SDK_INT < 30) info.setNegativeButtonText(activity.getString(android.R.string.cancel))
      prompt.authenticate(info.build(), BiometricPrompt.CryptoObject(cipher))
    }
  }

  @Command
  fun seal(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(BytesArgs::class.java)
      val cipher = Cipher.getInstance("AES/GCM/NoPadding")
      cipher.init(Cipher.ENCRYPT_MODE, wrappingKey(args.biometric))
      val finish = { c: Cipher ->
        val out = c.iv + c.doFinal(Base64.decode(args.data, Base64.NO_WRAP))
        invoke.resolve(JSObject().put("data", Base64.encodeToString(out, Base64.NO_WRAP)))
      }
      if (args.biometric) authenticated(invoke, cipher, args.reason, finish) else finish(cipher)
    } catch (e: Exception) {
      invoke.reject("keystore: ${e.message}")
    }
  }

  @Command
  fun open(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(BytesArgs::class.java)
      val raw = Base64.decode(args.data, Base64.NO_WRAP)
      val cipher = Cipher.getInstance("AES/GCM/NoPadding")
      cipher.init(Cipher.DECRYPT_MODE, wrappingKey(args.biometric), GCMParameterSpec(128, raw, 0, 12))
      val finish = { c: Cipher ->
        val plain = c.doFinal(raw, 12, raw.size - 12)
        invoke.resolve(JSObject().put("data", Base64.encodeToString(plain, Base64.NO_WRAP)))
      }
      if (args.biometric) authenticated(invoke, cipher, args.reason, finish) else finish(cipher)
    } catch (e: android.security.keystore.KeyPermanentlyInvalidatedException) {
      invoke.reject("biometric-invalidated: ${e.message}")
    } catch (e: Exception) {
      invoke.reject("keystore: ${e.message}")
    }
  }

  @Command
  fun forget(invoke: Invoke) {
    for (name in listOf(alias, biometricAlias)) {
      try {
        keyStore().deleteEntry(name)
      } catch (_: Exception) {
      }
    }
    invoke.resolve()
  }

  @Command
  fun biometricAvailable(invoke: Invoke) {
    val ok = BiometricManager.from(activity).canAuthenticate(authenticators) == BiometricManager.BIOMETRIC_SUCCESS
    invoke.resolve(JSObject().put("available", ok))
  }

  /** Opens the system installer for a verified APK (the person confirms there). */
  @Command
  fun installApk(invoke: Invoke) {
    try {
      val src = File(invoke.parseArgs(PathArgs::class.java).path)
      val dir = File(activity.cacheDir, "updates").apply { mkdirs() }
      val apk = File(dir, "FashionablyQuick.apk")
      src.copyTo(apk, overwrite = true)
      if (Build.VERSION.SDK_INT >= 26 && !activity.packageManager.canRequestPackageInstalls()) {
        // First time: Android asks to allow installs from FashionablyQuick.
        activity.startActivity(Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${activity.packageName}")))
        return invoke.reject("install-permission: allow installs from FashionablyQuick, then choose Install again")
      }
      val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", apk)
      activity.startActivity(
        Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
          .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK),
      )
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject("install: ${e.message}")
    }
  }

  /** Opens another app (F-Droid or Obtainium) so it can update this one. */
  @Command
  fun openApp(invoke: Invoke) {
    val pkg = invoke.parseArgs(PackageArgs::class.java).packageName
    val intent = activity.packageManager.getLaunchIntentForPackage(pkg)
      ?: Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=${activity.packageName}")).setPackage(pkg)
    try {
      activity.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject("open: ${e.message}")
    }
  }

  /** UnifiedPush: uses the person's distributor (ntfy, NextPush...) and waits for the endpoint. */
  @Command
  fun pushRegister(invoke: Invoke) {
    activity.runOnUiThread {
      UnifiedPush.tryUseCurrentOrDefaultDistributor(activity) { ok ->
        if (!ok) {
          invoke.reject("no-distributor: install a UnifiedPush distributor such as ntfy")
        } else {
          PushReceiver.waiting = { endpoint -> invoke.resolve(JSObject().put("endpoint", endpoint)) }
          PushReceiver.current(activity)?.let { PushReceiver.waiting = null; invoke.resolve(JSObject().put("endpoint", it)) }
            ?: UnifiedPush.register(activity)
        }
      }
    }
  }

  @Command
  fun pushUnregister(invoke: Invoke) {
    UnifiedPush.unregister(activity)
    PushReceiver.forget(activity)
    invoke.resolve()
  }

  /** Schedules (or with hours = 0 cancels) background backups. */
  @Command
  fun scheduleBackups(invoke: Invoke) {
    val args = invoke.parseArgs(ScheduleArgs::class.java)
    val wm = WorkManager.getInstance(activity)
    if (args.hours <= 0) {
      wm.cancelUniqueWork(BackupWorker.NAME)
      return invoke.resolve()
    }
    val constraints = Constraints.Builder()
      .setRequiredNetworkType(if (args.wifiOnly) NetworkType.UNMETERED else NetworkType.NOT_REQUIRED)
      .setRequiresCharging(args.chargingOnly)
      .setRequiresBatteryNotLow(true)
      .build()
    val work = PeriodicWorkRequestBuilder<BackupWorker>(args.hours, TimeUnit.HOURS).setConstraints(constraints).build()
    wm.enqueueUniquePeriodicWork(BackupWorker.NAME, ExistingPeriodicWorkPolicy.UPDATE, work)
    invoke.resolve()
  }

  @Command
  fun installer(invoke: Invoke) {
    val pm = activity.packageManager
    val name = try {
      if (Build.VERSION.SDK_INT >= 30) pm.getInstallSourceInfo(activity.packageName).installingPackageName
      else @Suppress("DEPRECATION") pm.getInstallerPackageName(activity.packageName)
    } catch (_: Exception) {
      null
    }
    invoke.resolve(JSObject().put("package", name ?: ""))
  }
}
