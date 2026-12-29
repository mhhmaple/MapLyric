package com.maplyric.app

import android.content.ComponentName
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.view.View
import android.widget.Toast
import com.maplyric.app.core.tr

/** Màn hình hướng dẫn, tự mở ở lần chạy đầu tiên. */
class GuideActivity : Screen() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_guide)

        click(R.id.open_discord) {
            open(Intent(this, OpenDiscordActivity::class.java))
        }
        click(R.id.open_autostart) {
            if (AUTOSTART.none { open(Intent().setComponent(it)) }) openAppInfo(packageName)
        }
        click(R.id.open_app_info) { openAppInfo(packageName) }
        click(R.id.open_discord_info) { openAppInfo(DiscordRpc.PACKAGE) }
    }

    private fun openAppInfo(target: String) {
        val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$target"))
        if (!open(intent)) toast(tr("Không mở được, hãy vào Cài đặt > Ứng dụng", "Could not open it, go to Settings > Apps"))
    }

    private fun open(intent: Intent): Boolean = try {
        startActivity(intent)
        true
    } catch (error: Exception) { // không có màn hình này hoặc hãng máy chặn
        false
    }

    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()
    private fun click(id: Int, action: () -> Unit) = findViewById<View>(id).setOnClickListener { action() }

    private companion object {
        /** Màn hình "Tự khởi chạy" riêng của từng hãng. */
        val AUTOSTART = listOf(
            ComponentName("com.miui.securitycenter", "com.miui.permcenter.autostart.AutoStartManagementActivity"),
            ComponentName("com.coloros.safecenter", "com.coloros.safecenter.permission.startup.StartupAppListActivity"),
            ComponentName("com.vivo.permissionmanager", "com.vivo.permissionmanager.activity.BgStartUpManagerActivity"),
        )
    }
}
