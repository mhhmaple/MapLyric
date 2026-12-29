package com.maplyric.app

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import com.maplyric.app.core.tr

/** Không có giao diện: đưa Discord lên màn hình rồi báo dịch vụ kết nối. Xem lý do ở [DiscordRpc]. */
class OpenDiscordActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val discord = packageManager.getLaunchIntentForPackage(DiscordRpc.PACKAGE)
        if (discord == null) {
            Toast.makeText(this, tr("Chưa cài app Discord", "The Discord app is not installed"), Toast.LENGTH_SHORT).show()
        } else {
            Prefs(this).enabled = true
            PresenceService.start(this, PresenceService.ACTION_CONNECT)
            startActivity(discord.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
        finish() // bắt buộc với Theme.NoDisplay
    }
}
