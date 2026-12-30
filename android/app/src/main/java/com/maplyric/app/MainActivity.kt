package com.maplyric.app

import android.Manifest
import android.annotation.SuppressLint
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
import android.view.ViewGroup
import android.view.WindowManager
import android.view.animation.DecelerateInterpolator
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import com.maplyric.app.core.Config
import com.maplyric.app.core.Lang
import com.maplyric.app.core.Sync
import com.maplyric.app.core.Updates
import com.maplyric.app.core.tr

class MainActivity : Screen() {
    private lateinit var prefs: Prefs

    /** Bài lúc bấm "Nhập file .lrc", vì chọn file xong có thể đã sang bài khác. */
    private var importTitle = ""
    private var importArtist = ""

    /** Bản mới mà người dùng đã bấm "Để sau". */
    private var laterVersion = ""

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
        click(R.id.open_sync) { startActivity(Intent(this, SyncActivity::class.java)) }
        click(R.id.open_sync_stage) { startActivity(Intent(this, SyncActivity::class.java)) }
        click(R.id.import_lrc) { pickLrc() }
        click(R.id.reload) { reloadLyrics() }
        click(R.id.edit_activity) { editActivity() }
        click(R.id.edit_name) { editName() }
        click(R.id.edit_client) { editClientId() }
        click(R.id.edit_image) { startActivity(Intent(this, ImageActivity::class.java)) }
        click(R.id.view_log) { showLog() }
        click(R.id.open_guide) { startActivity(Intent(this, GuideActivity::class.java)) }
        click(R.id.send_test) { sendTest() }
        click(R.id.connect) { startActivity(Intent(this, OpenDiscordActivity::class.java)) }
        click(R.id.repair) { explainRepair() }
        click(R.id.github) { openLink(Updates.REPO) }
        click(R.id.update_install) { Updater.install(this) }
        click(R.id.update_browser) { openLink(Updates.LATEST) }
        click(R.id.update_later) {
            laterVersion = Updater.found?.version.orEmpty()
            renderUpdate()
        }
        click(R.id.check_update) {
            laterVersion = ""
            Updater.check(this)
        }
        if (savedInstanceState == null) enter()
        if (!prefs.guideSeen) {
            prefs.guideSeen = true
            startActivity(Intent(this, GuideActivity::class.java))
        }

        toggle(R.id.explicit).setOnClickListener {
            prefs.preferExplicit = toggle(R.id.explicit).isChecked
            toast(tr("Áp dụng cho bài chưa có trong cache", "Applies to songs that are not saved yet"))
        }
        toggle(R.id.netease).setOnClickListener { prefs.useNetEase = toggle(R.id.netease).isChecked }
        toggle(R.id.auto_update).setOnClickListener { prefs.autoUpdate = toggle(R.id.auto_update).isChecked }
        toggle(R.id.english).setOnClickListener {
            prefs.english = toggle(R.id.english).isChecked
            Lang.english = prefs.english
            if (prefs.enabled) PresenceService.start(this, PresenceService.ACTION_REFRESH)
            recreate()
        }
    }

    private val stateListener: (Snapshot) -> Unit = { render(it) }
    private val updateListener: () -> Unit = { renderUpdate() }

    /** Mở app: từng khối trượt lên rồi hiện dần. */
    private fun enter() {
        val blocks = findViewById<ScrollView>(R.id.page).getChildAt(0) as ViewGroup
        val distance = 32 * resources.displayMetrics.density
        for (index in 0 until blocks.childCount) {
            val block = blocks.getChildAt(index)
            block.alpha = 0f
            block.translationY = distance
            block.animate().alpha(1f).translationY(0f)
                .setStartDelay(80L + 70L * minOf(index, 6))
                .setDuration(420L)
                .setInterpolator(DecelerateInterpolator(2f))
                .start()
        }
    }

    override fun onStart() {
        super.onStart()
        AppState.listener = stateListener
        Updater.listener = updateListener
        Updater.tick(this, idle = false)
    }

    override fun onResume() {
        super.onResume()
        // Đang bật mà dịch vụ bị hệ thống tắt thì mở app sẽ chạy lại.
        if (prefs.enabled && !AppState.snapshot.running) PresenceService.start(this)
        renderSettings()
        render(AppState.snapshot)
        renderUpdate()
    }

    override fun onStop() {
        if (Updater.listener === updateListener) Updater.listener = null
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
        toggle(R.id.auto_update).isChecked = prefs.autoUpdate
        label(R.id.name_value).text = prefs.listenerName.ifEmpty { tr("Đang để trống", "Empty") }
        label(R.id.client_value).text = prefs.customClientId.ifEmpty { tr("Đang để trống, dùng ứng dụng MapLyric có sẵn", "Empty, uses the built-in MapLyric application") }
        label(R.id.image_value).text = when (prefs.imageMode) {
            Prefs.IMAGE_COVER -> tr("Ảnh bìa của bài đang phát", "Cover of the current song")
            Prefs.IMAGE_URL -> tr("Ảnh riêng của bạn", "Your own image")
            else -> tr("Ảnh “${prefs.imageAsset}”", "Image “${prefs.imageAsset}”")
        }
        label(R.id.activity_value).text = prefs.activityName.ifEmpty { tr("Đang để trống", "Empty") }
        toggle(R.id.english).isChecked = prefs.english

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

    private fun renderUpdate() {
        val stage = Updater.stage
        val update = Updater.found
        val busy = stage == Updater.Stage.DOWNLOADING || stage == Updater.Stage.INSTALLING
        val failed = stage == Updater.Stage.FAILED
        show(R.id.update_panel, update != null && (busy || update.version != laterVersion))
        show(R.id.update_progress, stage == Updater.Stage.DOWNLOADING)
        show(R.id.update_actions, !busy)
        show(R.id.update_browser, failed)
        show(R.id.update_later, !failed) // ba nút không vừa một hàng
        label(R.id.update_title).text = when {
            stage == Updater.Stage.DOWNLOADING -> tr("Đang tải bản ", "Downloading version ") + update?.version
            stage == Updater.Stage.INSTALLING -> tr("Đang cài, chờ Android một chút", "Installing, this takes a moment")
            failed -> tr("Chưa cập nhật được", "The update did not work")
            else -> tr("Có bản mới ", "New version ") + update?.version
        }
        val text = if (failed) Updater.error else update?.notes.orEmpty().take(5).joinToString("\n") { "•  $it" }
        label(R.id.update_text).text = text
        show(R.id.update_text, !busy && text.isNotEmpty())
        findViewById<ProgressBar>(R.id.update_progress).progress = Updater.percent
        label(R.id.version_value).text = tr("Đang dùng bản ", "This is version ") + Updater.version(this) + when (stage) {
            Updater.Stage.CHECKING -> tr(", đang kiểm tra…", ", checking…")
            Updater.Stage.CURRENT -> tr(", mới nhất", ", the newest")
            Updater.Stage.OFFLINE -> tr(", không kiểm tra được, xem lại mạng", ", could not check, look at the network")
            else -> update?.let { tr(", đã có bản ", ", newest is ") + it.version }.orEmpty()
        }
    }

    private fun openLink(url: String) {
        if (!open(Intent(Intent.ACTION_VIEW, Uri.parse(url)))) toast(tr("Máy không có trình duyệt", "No browser on this phone"))
    }

    private fun render(state: Snapshot) {
        toggle(R.id.enabled).isChecked = prefs.enabled
        show(R.id.song_tools, state.hasSong)

        label(R.id.song).text = state.title
        label(R.id.song_info).text = listOf(state.artist, state.source, state.origin.let { if (it.isEmpty()) "" else "lyric: $it" })
            .filter { it.isNotEmpty() }.joinToString("  ·  ")
        show(R.id.song, state.hasSong)
        show(R.id.song_info, state.hasSong)
        label(R.id.activity_name).text = "Listening to ${state.name}"
        show(R.id.activity_name, state.hasSong)
        show(R.id.open_sync_stage, state.hasLyrics)
        val shift = if (state.hasSong) prefs.shift(Sync.key(state.title, state.artist)) else 0.0
        setIfChanged(
            R.id.sync_value,
            when {
                !state.hasSong -> tr("Autosync và chỉnh độ trễ", "Autosync and delay")
                shift == 0.0 -> tr("Bài này: giữ nguyên bản gốc", "This song: original timing")
                else -> tr("Bài này: ", "This song: ") + Lang.shift(shift)
            },
        )

        val current = state.cues.getOrNull(state.index)?.text.orEmpty()
        val now = when {
            !state.running -> tr("Đang tắt", "Turned off")
            state.testing -> tr("Đang gửi thử", "Sending a test")
            !MusicListener.isGranted(this) -> tr("Chưa đọc được nhạc", "Cannot read the music yet")
            !state.hasSong -> tr("Mở app nhạc và phát một bài", "Play a song in your music app")
            state.loading -> tr("Đang tìm lyric…", "Looking for lyrics…")
            !state.hasLyrics -> tr("Bài này không có lyric đồng bộ", "This song has no synced lyrics")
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
            !state.running -> tr("Gạt công tắc phía trên để bắt đầu", "Turn on the switch above to start")
            state.needsOpen -> tr("Discord bản mới phải được mở lên thì trạng thái mới hiện.", "Recent Discord versions must be opened before the status can show.")
            !state.hasSong && !state.testing -> tr("Discord sẽ được cập nhật khi có nhạc", "Discord is updated when music plays")
            state.accepted == true && state.testing -> tr("Discord đã nhận. Mở hồ sơ Discord của bạn trong 30 giây để xem.", "Discord accepted. Open your Discord profile within 30 seconds to see it.")
            state.accepted == true -> tr("Discord đã nhận trạng thái này", "Discord accepted this status")
            state.discord.isNotEmpty() -> state.discord
            else -> tr("Đang chờ Discord trả lời…", "Waiting for Discord to answer…")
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
            .setTitle(tr("Discord không hiện trạng thái?", "Discord shows nothing?"))
            .setMessage(
                tr(
                    "Discord bản 358 trở lên hay bị kẹt: báo đã nhận nhưng không hiện gì. Cách gỡ:\n\n" +
                        "1. Bấm “Cài đặt Discord” bên dưới, rồi bấm “Buộc dừng”.\n" +
                        "2. Quay lại MapLyric, bấm “Mở Discord và kết nối”.\n" +
                        "3. Chờ khoảng 10 giây rồi phát nhạc.\n\n" +
                        "Sau đó đừng vuốt tắt Discord khỏi danh sách ứng dụng gần đây.",
                    "Discord 358 and later often gets stuck: it accepts the status but shows nothing. To fix it:\n\n" +
                        "1. Tap “Discord settings” below, then “Force stop”.\n" +
                        "2. Come back to MapLyric and tap “Open Discord and connect”.\n" +
                        "3. Wait about 10 seconds, then play music.\n\n" +
                        "After that, do not swipe Discord away from recent apps.",
                ),
            )
            .setPositiveButton(tr("Cài đặt Discord", "Discord settings")) { _, _ ->
                prefs.enabled = true
                PresenceService.start(this, PresenceService.ACTION_RELEASE)
                open(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${DiscordRpc.PACKAGE}")))
            }
            .setNegativeButton(tr("Đóng", "Close"), null)
            .show()
    }

    private fun sendTest() {
        if (AppState.snapshot.needsOpen) {
            toast(tr("Bấm “Mở Discord và kết nối” trước đã", "Tap “Open Discord and connect” first"))
            return
        }
        if (!prefs.enabled) {
            toast(tr("Bật công tắc MapLyric trước đã", "Turn MapLyric on first"))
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
            .setTitle(tr("Mở khoá công tắc", "Unlock the switch"))
            .setMessage(
                tr(
                    "Android 13 trở lên khoá quyền này với app cài từ file APK. Cách mở:\n\n" +
                        "1. Bấm “Cấp quyền” và thử gạt công tắc một lần để Android hiện thông báo bị chặn.\n" +
                        "2. Quay lại đây, mở Thông tin ứng dụng.\n" +
                        "3. Bấm dấu ⋮ ở góc trên bên phải, chọn “Cho phép cài đặt bị hạn chế”.\n" +
                        "4. Bấm “Cấp quyền” lần nữa.",
                    "Android 13 and later blocks this permission for apps installed from an APK. To unlock it:\n\n" +
                        "1. Tap “Allow” and try the switch once so Android shows that it is blocked.\n" +
                        "2. Come back here and open App info.\n" +
                        "3. Tap ⋮ in the top right corner and choose “Allow restricted settings”.\n" +
                        "4. Tap “Allow” again.",
                ),
            )
            .setPositiveButton(tr("Thông tin ứng dụng", "App info")) { _, _ -> openAppInfo() }
            .setNegativeButton(tr("Đóng", "Close"), null)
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
            toast(tr("Máy không có trình chọn file", "No file picker on this phone"))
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
            toast(tr("Đã lưu lyric cho $importTitle", "Saved lyrics for $importTitle"))
            if (prefs.enabled) PresenceService.start(this, PresenceService.ACTION_RELOAD)
        } else {
            toast(tr("File này không có lyric dạng [mm:ss.xx]", "This file has no [mm:ss.xx] lyrics"))
        }
    }

    private fun reloadLyrics() {
        val song = AppState.snapshot
        if (!song.hasSong) return
        AlertDialog.Builder(this)
            .setTitle(tr("Tìm lại lyric?", "Search again?"))
            .setMessage(tr("Xoá lyric đang lưu của “${song.title}” (kể cả file .lrc bạn đã nhập) và tìm lại trên mạng.", "Delete the saved lyrics of “${song.title}”, including an imported .lrc file, and search online again."))
            .setPositiveButton(tr("Tìm lại", "Search")) { _, _ ->
                PresenceService.repository(this).forget(song.title, song.artist, song.durationSec)
                PresenceService.start(this, PresenceService.ACTION_RELOAD)
            }
            .setNegativeButton(tr("Huỷ", "Cancel"), null)
            .show()
    }

    private fun editActivity() = editText(
        getString(R.string.option_activity), getString(R.string.activity_help), prefs.activityName, InputType.TYPE_CLASS_TEXT,
    ) {
        prefs.activityName = it.trim().take(100)
        true
    }

    private fun editName() = editText(getString(R.string.option_name), null, prefs.listenerName, InputType.TYPE_CLASS_TEXT) {
        prefs.listenerName = it.trim().take(40)
        true
    }

    private fun editClientId() =
        editText(getString(R.string.option_client), getString(R.string.client_help), prefs.customClientId, InputType.TYPE_CLASS_NUMBER) {
            val id = it.trim()
            val valid = id.isEmpty() || (id.length in 17..20 && id.toLongOrNull() != null)
            if (valid) prefs.customClientId = id else toast(tr("Client ID gồm 17 đến 20 chữ số, hoặc để trống", "A Client ID has 17 to 20 digits, or leave it empty"))
            valid
        }

    private fun editText(title: String, message: String?, value: String, type: Int, save: (String) -> Boolean) {
        val input = EditText(this)
        input.inputType = type
        input.setText(value)
        input.hint = tr("Để trống cũng được", "Can be left empty")
        input.setSelection(value.length)
        val box = FrameLayout(this)
        val margin = (20 * resources.displayMetrics.density).toInt()
        box.setPadding(margin, margin / 2, margin, 0)
        box.addView(input)
        val dialog = AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(message)
            .setView(box)
            .setPositiveButton(tr("Lưu", "Save")) { _, _ ->
                if (save(input.text.toString())) {
                    renderSettings()
                    if (prefs.enabled) PresenceService.start(this, PresenceService.ACTION_REFRESH)
                }
            }
            .setNegativeButton(tr("Huỷ", "Cancel"), null)
            .create()
        dialog.window?.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE)
        dialog.show()
        input.requestFocus()
    }

    private fun showLog() {
        val content = AppLog.text().ifEmpty { tr("Chưa có gì.", "Nothing yet.") }
        val text = TextView(this)
        text.text = content
        text.textSize = 13f
        text.setTextIsSelectable(true)
        val margin = (20 * resources.displayMetrics.density).toInt()
        text.setPadding(margin, margin / 2, margin, margin / 2)
        val scroll = ScrollView(this)
        scroll.addView(text)
        AlertDialog.Builder(this)
            .setTitle(tr("Nhật ký", "Log"))
            .setView(scroll)
            .setPositiveButton(tr("Sao chép", "Copy")) { _, _ ->
                val version = packageManager.getPackageInfo(packageName, 0).versionName
                val device = "MapLyric $version, Discord ${DiscordRpc.versionName(this)}\n" +
                    "${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}"
                getSystemService(ClipboardManager::class.java)
                    .setPrimaryClip(ClipData.newPlainText("MapLyric", "$device\n$content"))
                toast(tr("Đã sao chép nhật ký", "Log copied"))
            }
            .setNegativeButton(tr("Đóng", "Close"), null)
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
