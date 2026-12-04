package io.github.lin8x.fashionablyquick

// UnifiedPush: the relay wakes this phone through the person's distributor (ntfy, NextPush...).
// Pushes are empty ("something arrived"); this shows one notification that opens the app, which
// then syncs. The endpoint is given to the relay by the app (PUT /v1/push).

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import org.unifiedpush.android.connector.FailedReason
import org.unifiedpush.android.connector.MessagingReceiver
import org.unifiedpush.android.connector.data.PushEndpoint
import org.unifiedpush.android.connector.data.PushMessage

class PushReceiver : MessagingReceiver() {
  companion object {
    private const val PREFS = "fashionablyquick-push"
    private const val CHANNEL = "sync"
    /** The plugin's pending pushRegister call. */
    @Volatile var waiting: ((String) -> Unit)? = null

    fun current(context: Context): String? = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("endpoint", null)

    fun forget(context: Context) {
      context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().remove("endpoint").apply()
    }
  }

  override fun onNewEndpoint(context: Context, endpoint: PushEndpoint, instance: String) {
    context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString("endpoint", endpoint.url).apply()
    waiting?.invoke(endpoint.url)
    waiting = null
  }

  override fun onMessage(context: Context, message: PushMessage, instance: String) {
    val nm = context.getSystemService(NotificationManager::class.java)
    nm.createNotificationChannel(NotificationChannel(CHANNEL, context.getString(R.string.push_channel), NotificationManager.IMPORTANCE_DEFAULT))
    val open = PendingIntent.getActivity(
      context, 0,
      Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
      PendingIntent.FLAG_IMMUTABLE,
    )
    val n = NotificationCompat.Builder(context, CHANNEL)
      .setSmallIcon(R.mipmap.ic_launcher)
      .setContentTitle(context.getString(R.string.app_name))
      .setContentText(context.getString(R.string.push_body))
      .setContentIntent(open)
      .setAutoCancel(true)
      .build()
    try {
      nm.notify(1, n)
    } catch (_: SecurityException) {
      // Notifications are off for the app.
    }
  }

  override fun onRegistrationFailed(context: Context, reason: FailedReason, instance: String) {
    waiting = null
  }

  override fun onUnregistered(context: Context, instance: String) {
    forget(context)
  }
}
