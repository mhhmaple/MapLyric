package com.maplyric.app

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.text.InputType
import android.view.View
import android.view.WindowManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import com.maplyric.app.core.Config
import java.util.Locale

class MainActivity : Activity() {
    private lateinit var prefs: Prefs

    /** Bài lúc bấm "Nhập file .lrc", vì chọn file xong có thể đã sang bài khác. */
    private var importTitle = ""
    private var importArtist = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        prefs = Prefs(this)
        importTitle = savedInstanceState?.getString("import_title").orEmpty()
        importArtist = savedInstanceState?.getString("import_artist").orEmpty()

        toggle(R.id.enabled).setOnClickListener { setEnabledByUser(toggle(R.id.enabled).isChecked) }
        click(R.id.media_grant) { openListenerSettings() }
        click(R.id.media_blocked) { explainRestricted() }
        click(R.id.battery_allow) { requestBattery() }
        click(R.id.discord_store) { openDiscordStore() }
        click(R.id.offset_earlier) { changeOffset(0.5f) }
        click(R.id.offset_later) { changeOffset(-0.5f) }
        click(R.id.import_lrc) { pickLrc() }
        click(R.id.reload) { reloadLyrics() }
        click(R.id.edit_name) { editName() }
        click(R.id.edit_client) { editClientId() }
        click(R.id.edit_image) { startActivity(Intent(this, ImageActivity::class.java)) }
        click(R.id.view_log) { showLog() }
        click(R.id.open_guide) { startActivity(Intent(this, GuideActivity::class.java)) }
        click(R.id.send_test) { sendTest() }
        click(R.id.connect) { startActivity(Intent(this, OpenDiscordActivity::class.java)) }
        click(R.id.repair) { explainRepair() }
        if (!prefs.guideSeen) {
            prefs.guideSeen = true
            startActivity(Intent(this, GuideActivity::class.java))
        }

        toggle(R.id.explicit).setOnClickListener {
            prefs.preferExplicit = toggle(R.id.explicit).isChecked
            toast("Áp dụng cho bài chưa có trong cache")
        }
        toggle(R.id.netease).setOnClickListener { prefs.useNetEase = toggle(R.id.netease).isChecked }
    }

    private val stateListener: (Snapshot) -> Unit = { render(it) }

    override fun onStart() {
        super.onStart()
        AppState.listener = stateListener
    }

    override fun onResume() {
        super.onResume()
        // Đang bật mà dịch vụ bị hệ thống tắt thì mở app sẽ chạy lại.
        if (prefs.enabled && !AppState.snapshot.running) PresenceService.start(this)
        renderSettings()
        render(AppState.snapshot)
    }

    override fun onStop() {
        // màn hình khác có thể đã đăng ký trước khi màn hình này dừng
        if (AppState.listener === stateListener) AppState.listener = null
        super.onStop()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("import_title", importTitle)
        outState.putString("import_artist", importArtist)
    }

    // --- Hiển thị ---

    private fun renderSettings() {
        toggle(R.id.explicit).isChecked = prefs.preferExplicit
        toggle(R.id.netease).isChecked = prefs.useNetEase
        label(R.id.name_value).text = prefs.listenerName.ifEmpty { "Đang để trống" }
        label(R.id.client_value).text = prefs.customClientId.ifEmpty { "Đang để trống, dùng ứng dụng MapLyric có sẵn" }
        label(R.id.image_value).text = when (prefs.imageMode) {
            Prefs.IMAGE_COVER -> "Ảnh bìa của bài đang phát"
            Prefs.IMAGE_URL -> "Ảnh riêng của bạn"
            else -> "Ảnh “${prefs.imageAsset}”"
        }
        val offset = prefs.offset
        label(R.id.offset_value).text = when {
            offset > 0 -> String.format(Locale.US, "Hiện sớm hơn %.1f giây", offset)
            offset < 0 -> String.format(Locale.US, "Hiện trễ hơn %.1f giây", -offset)
            else -> "Mặc định"
        }

        val needMedia = !MusicListener.isGranted(this)
        val needBattery = !getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(packageName)
        val needDiscord = DiscordRpc.findService(this) == null
        show(R.id.setup_media, needMedia)
        show(R.id.media_blocked, needMedia && Build.VERSION.SDK_INT >= 33)
        show(R.id.setup_battery, needBattery)
        show(R.id.setup_discord, needDiscord)
        show(R.id.setup, needMedia || needBattery || needDiscord)
        if (needDiscord) label(R.id.discord_missing).text = DiscordRpc.missingReason(this)
    }

    private fun render(state: Snapshot) {
        toggle(R.id.enabled).isChecked = prefs.enabled
        show(R.id.song_tools, state.hasSong)

        label(R.id.song).text = state.title
        label(R.id.song_info).text = listOf(state.artist, state.source, state.origin.let { if (it.isEmpty()) "" else "lyric: $it" })
            .filter { it.isNotEmpty() }.joinToString("  ·  ")
        show(R.id.song, state.hasSong)
        show(R.id.song_info, state.hasSong)

        val current = state.cues.getOrNull(state.index)?.text.orEmpty()
        val now = when {
            !state.running -> "Đang tắt"
            state.testing -> "Đang gửi thử"
            !MusicListener.isGranted(this) -> "Chưa đọc được nhạc"
            !state.hasSong -> "Phát một bài trên Spotify hoặc Apple Music"
            state.loading -> "Đang tìm lyric…"
            !state.hasLyrics -> "Bài này không có lyric đồng bộ"
            current.isEmpty() -> Config.INSTRUMENTAL_TEXT
            else -> current
        }
        setIfChanged(R.id.lyric_now, now)
        val previous = if (state.hasLyrics) state.cues.take(maxOf(0, state.index)).lastOrNull { it.text.isNotEmpty() } else null
        val next = if (state.hasLyrics) state.cues.drop(state.index + 1).firstOrNull { it.text.isNotEmpty() } else null
        setIfChanged(R.id.lyric_previous, previous?.text.orEmpty())
        setIfChanged(R.id.lyric_next, next?.text.orEmpty())

        show(R.id.connect, state.running && state.needsOpen)
        val status = label(R.id.discord_status)
        status.text = when {
            !state.running -> "Gạt công tắc phía trên để bắt đầu"
            state.needsOpen -> "Discord bản mới phải được mở lên thì trạng thái mới hiện."
            !state.hasSong && !state.testing -> "Discord sẽ được cập nhật khi có nhạc"
            state.accepted == true && state.testing -> "Discord đã nhận. Mở hồ sơ Discord của bạn trong 30 giây để xem."
            state.accepted == true -> "Discord đã nhận trạng thái này"
            state.discord.isNotEmpty() -> state.discord
            else -> "Đang chờ Discord trả lời…"
        }
        status.setTextColor(getColor(if (state.accepted == true) R.color.stage_accent else R.color.stage_soft))
    }

    // --- Thao tác ---

    private fun setEnabledByUser(on: Boolean) {
        prefs.enabled = on
        if (!on) {
            PresenceService.stop(this)
            return
        }
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        }
        PresenceService.start(this)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        // Dịch vụ đã chạy trước khi được phép hiện thông báo, nên gọi lại để thông báo xuất hiện.
        if (prefs.enabled) PresenceService.start(this)
    }

    private fun explainRepair() {
        AlertDialog.Builder(this)
            .setTitle("Discord không hiện trạng thái?")
            .setMessage(
                "Discord bản 358 trở lên hay bị kẹt: báo đã nhận nhưng không hiện gì. Cách gỡ:\n\n" +
                    "1. Bấm “Cài đặt Discord” bên dưới, rồi bấm “Buộc dừng”.\n" +
                    "2. Quay lại MapLyric, bấm “Mở Discord và kết nối”.\n" +
                    "3. Chờ khoảng 10 giây rồi phát nhạc.\n\n" +
                    "Sau đó đừng vuốt tắt Discord khỏi danh sách ứng dụng gần đây.",
            )
            .setPositiveButton("Cài đặt Discord") { _, _ ->
                prefs.enabled = true
                PresenceService.start(this, PresenceService.ACTION_RELEASE)
                open(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${DiscordRpc.PACKAGE}")))
            }
            .setNegativeButton("Đóng", null)
            .show()
    }

    private fun sendTest() {
        if (AppState.snapshot.needsOpen) {
            toast("Bấm “Mở Discord và kết nối” trước đã")
            return
        }
        if (!prefs.enabled) {
            toast("Bật công tắc MapLyric trước đã")
            return
        }
        PresenceService.start(this, PresenceService.ACTION_TEST)
        findViewById<ScrollView>(R.id.page).smoothScrollTo(0, 0)
    }

    private fun openListenerSettings() {
        if (Build.VERSION.SDK_INT >= 30) {
            val detail = Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS).putExtra(
                Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME,
                MusicListener.component(this).flattenToString(),
            )
            if (open(detail)) return
        }
        if (!open(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))) openAppInfo()
    }

    private fun explainRestricted() {
        AlertDialog.Builder(this)
            .setTitle("Mở khoá công tắc")
            .setMessage(
                "Android 13 trở lên khoá quyền này với app cài từ file APK. Cách mở:\n\n" +
                    "1. Bấm “Cấp quyền” và thử gạt công tắc một lần để Android hiện thông báo bị chặn.\n" +
                    "2. Quay lại đây, mở Thông tin ứng dụng.\n" +
                    "3. Bấm dấu ⋮ ở góc trên bên phải, chọn “Cho phép cài đặt bị hạn chế”.\n" +
                    "4. Bấm “Cấp quyền” lần nữa.",
            )
            .setPositiveButton("Thông tin ứng dụng") { _, _ -> openAppInfo() }
            .setNegativeButton("Đóng", null)
            .show()
    }

    private fun openAppInfo() {
        open(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
    }

    @SuppressLint("BatteryLife")
    private fun requestBattery() {
        val direct = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))
        if (!open(direct)) open(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
    }

    private fun openDiscordStore() {
        if (!open(Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=${DiscordRpc.PACKAGE}")))) {
            open(Intent(Intent.ACTION_VIEW, Uri.parse("https://play.google.com/store/apps/details?id=${DiscordRpc.PACKAGE}")))
        }
    }

    private fun changeOffset(delta: Float) {
        prefs.offset = (prefs.offset + delta).coerceIn(-15f, 15f)
        renderSettings()
    }

    private fun pickLrc() {
        val song = AppState.snapshot
        if (!song.hasSong) return
        importTitle = song.title
        importArtist = song.artist
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType("*/*") // .lrc không có kiểu MIME chuẩn
        try {
            startActivityForResult(intent, REQUEST_LRC)
        } catch (error: ActivityNotFoundException) {
            toast("Máy không có trình chọn file")
        }
    }

    @Deprecated("API cũ nhưng không cần thêm thư viện")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        val uri = data?.data
        if (requestCode != REQUEST_LRC || resultCode != RESULT_OK || uri == null || importTitle.isEmpty()) return
        val saved = try {
            val bytes = contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: ByteArray(0)
            bytes.size <= MAX_LRC_BYTES &&
                PresenceService.repository(this).importLocal(importTitle, importArtist, bytes.toString(Charsets.UTF_8))
        } catch (error: Exception) {
            AppLog.add("Lỗi nhập .lrc: $error")
            false
        }
        if (saved) {
            toast("Đã lưu lyric cho $importTitle")
            if (prefs.enabled) PresenceService.start(this, PresenceService.ACTION_RELOAD)
        } else {
            toast("File này không có lyric dạng [mm:ss.xx]")
        }
    }

    private fun reloadLyrics() {
        val song = AppState.snapshot
        if (!song.hasSong) return
        AlertDialog.Builder(this)
            .setTitle("Tìm lại lyric?")
            .setMessage("Xoá lyric đang lưu của “${song.title}” (kể cả file .lrc bạn đã nhập) và tìm lại trên mạng.")
            .setPositiveButton("Tìm lại") { _, _ ->
                PresenceService.repository(this).forget(song.title, song.artist, song.durationSec)
                PresenceService.start(this, PresenceService.ACTION_RELOAD)
            }
            .setNegativeButton("Huỷ", null)
            .show()
    }

    private fun editName() = editText(getString(R.string.option_name), null, prefs.listenerName, InputType.TYPE_CLASS_TEXT) {
        prefs.listenerName = it.trim().take(40)
        true
    }

    private fun editClientId() =
        editText(getString(R.string.option_client), getString(R.string.client_help), prefs.customClientId, InputType.TYPE_CLASS_NUMBER) {
            val id = it.trim()
            val valid = id.isEmpty() || (id.length in 17..20 && id.toLongOrNull() != null)
            if (valid) prefs.customClientId = id else toast("Client ID gồm 17 đến 20 chữ số, hoặc để trống")
            valid
        }

    private fun editText(title: String, message: String?, value: String, type: Int, save: (String) -> Boolean) {
        val input = EditText(this)
        input.inputType = type
        input.setText(value)
        input.hint = "Để trống cũng được"
        input.setSelection(value.length)
        val box = FrameLayout(this)
        val margin = (20 * resources.displayMetrics.density).toInt()
        box.setPadding(margin, margin / 2, margin, 0)
        box.addView(input)
        val dialog = AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(message)
            .setView(box)
            .setPositiveButton("Lưu") { _, _ ->
                if (save(input.text.toString())) {
                    renderSettings()
                    if (prefs.enabled) PresenceService.start(this, PresenceService.ACTION_REFRESH)
                }
            }
            .setNegativeButton("Huỷ", null)
            .create()
        dialog.window?.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE)
        dialog.show()
        input.requestFocus()
    }

    private fun showLog() {
        val content = AppLog.text().ifEmpty { "Chưa có gì." }
        val text = TextView(this)
        text.text = content
        text.textSize = 13f
        text.setTextIsSelectable(true)
        val margin = (20 * resources.displayMetrics.density).toInt()
        text.setPadding(margin, margin / 2, margin, margin / 2)
        val scroll = ScrollView(this)
        scroll.addView(text)
        AlertDialog.Builder(this)
            .setTitle("Nhật ký")
            .setView(scroll)
            .setPositiveButton("Sao chép") { _, _ ->
                val version = packageManager.getPackageInfo(packageName, 0).versionName
                val device = "MapLyric $version, Discord ${DiscordRpc.versionName(this)}\n" +
                    "${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}"
                getSystemService(ClipboardManager::class.java)
                    .setPrimaryClip(ClipData.newPlainText("MapLyric", "$device\n$content"))
                toast("Đã sao chép nhật ký")
            }
            .setNegativeButton("Đóng", null)
            .show()
    }

    // --- Tiện ích ---

    private fun open(intent: Intent): Boolean = try {
        startActivity(intent)
        true
    } catch (error: Exception) { // ActivityNotFoundException hoặc SecurityException tuỳ hãng máy
        false
    }

    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()
    private fun label(id: Int): TextView = findViewById(id)
    private fun toggle(id: Int): Switch = findViewById(id)
    private fun click(id: Int, action: () -> Unit) = findViewById<View>(id).setOnClickListener { action() }
    private fun show(id: Int, visible: Boolean) {
        findViewById<View>(id).visibility = if (visible) View.VISIBLE else View.GONE
    }

    private fun setIfChanged(id: Int, text: String) {
        val view = label(id)
        if (view.text.toString() != text) view.text = text
    }

    private companion object {
        const val REQUEST_LRC = 10
        const val MAX_LRC_BYTES = 512 * 1024
    }
}
