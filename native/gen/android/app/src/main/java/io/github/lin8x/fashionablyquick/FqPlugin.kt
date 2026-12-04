package io.github.lin8x.fashionablyquick

// FashionablyQuick's Android services for the Rust side (native/src/keys.rs, install.rs):
// the master key wrapped by a non-exportable AES-256-GCM key in the Android Keystore
// (StrongBox-backed where the phone has it), and which app installed this one (so updates hand
// over to F-Droid or Obtainium).

import android.app.Activity
import android.os.Build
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
}

@TauriPlugin
class FqPlugin(private val activity: Activity) : Plugin(activity) {
  private val alias = "fashionablyquick-master-key-wrap"

  private fun keyStore() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

  private fun generate(strongBox: Boolean): SecretKey {
    val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
      .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
      .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
      .setKeySize(256)
      .setRandomizedEncryptionRequired(true)
    if (strongBox && Build.VERSION.SDK_INT >= 28) spec.setIsStrongBoxBacked(true)
    val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
    gen.init(spec.build())
    return gen.generateKey()
  }

  private fun wrappingKey(): SecretKey {
    (keyStore().getEntry(alias, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
    return try {
      generate(true)
    } catch (e: Exception) {
      // No StrongBox on this phone: the TEE-backed keystore.
      generate(false)
    }
  }

  @Command
  fun seal(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(BytesArgs::class.java)
      val cipher = Cipher.getInstance("AES/GCM/NoPadding")
      cipher.init(Cipher.ENCRYPT_MODE, wrappingKey())
      val out = cipher.iv + cipher.doFinal(Base64.decode(args.data, Base64.NO_WRAP))
      invoke.resolve(JSObject().put("data", Base64.encodeToString(out, Base64.NO_WRAP)))
    } catch (e: Exception) {
      invoke.reject("keystore: ${e.message}")
    }
  }

  @Command
  fun open(invoke: Invoke) {
    try {
      val raw = Base64.decode(invoke.parseArgs(BytesArgs::class.java).data, Base64.NO_WRAP)
      val cipher = Cipher.getInstance("AES/GCM/NoPadding")
      cipher.init(Cipher.DECRYPT_MODE, wrappingKey(), GCMParameterSpec(128, raw, 0, 12))
      val plain = cipher.doFinal(raw, 12, raw.size - 12)
      invoke.resolve(JSObject().put("data", Base64.encodeToString(plain, Base64.NO_WRAP)))
    } catch (e: Exception) {
      invoke.reject("keystore: ${e.message}")
    }
  }

  @Command
  fun forget(invoke: Invoke) {
    try {
      keyStore().deleteEntry(alias)
    } catch (_: Exception) {
    }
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
