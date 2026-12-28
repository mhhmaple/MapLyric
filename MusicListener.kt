package com.maplyric.app

import android.content.ComponentName
import android.content.Context
import android.provider.Settings
import android.service.notification.NotificationListenerService

/**
 * Android chỉ cho đọc bài đang phát khi app có một NotificationListenerService được cấp quyền.
 * Lớp này không đọc nội dung thông báo nào.
 */
class MusicListener : NotificationListenerService() {
    override fun onListenerConnected() {
        // Ví dụ sau khi khởi động lại máy: bật lại nếu trước đó đang bật.
        if (Prefs(this).enabled && !AppState.snapshot.running) PresenceService.start(this)
    }

    companion object {
        fun component(context: Context) = ComponentName(context, MusicListener::class.java)

        fun isGranted(context: Context): Boolean {
            val enabled = Settings.Secure.getString(context.contentResolver, "enabled_notification_listeners")
                ?: return false
            return enabled.split(':').any { ComponentName.unflattenFromString(it) == component(context) }
        }
    }
}
