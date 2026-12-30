package com.maplyric.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.os.Handler
import android.os.Looper
import com.maplyric.app.core.Config
import com.maplyric.app.core.Update
import com.maplyric.app.core.Updates
import com.maplyric.app.core.tr
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.Executors

/**
 * Kiểm tra bản mới trên GitHub, tải về và nhờ Android cài. Lần đầu Android luôn hỏi lại; từ Android 12,
 * các lần sau có thể tự cài ngầm vì bản đang dùng do chính MapLyric cài.
 */
object Updater {
    enum class Stage { NONE, CHECKING, CURRENT, OFFLINE, AVAILABLE, DOWNLOADING, INSTALLING, FAILED }

    private const val CHANNEL = "updates"
    private const val NOTIFICATION_ID = 2
    private const val EVERY_MS = 6 * 3600_000L
    private const val AFTER_ERROR_MS = 15 * 60_000L
    private const val MAX_BYTES = 60 * 1024 * 1024
    const val ACTION_RESULT = "com.maplyric.app.INSTALL_RESULT"

    private val worker by lazy { Executors.newSingleThreadExecutor() }
    private val main by lazy { Handler(Looper.getMainLooper()) }

    @Volatile var stage = Stage.NONE; private set
    @Volatile var found: Update? = null; private set
    @Volatile var percent = 0; private set
    @Volatile var error = ""; private set

    /** Chỉ gán từ luồng chính. */
    var listener: (() -> Unit)? = null

    @Volatile private var checkAt = 0L
    @Volatile private var quietFailed = "" // bản đã thử tự cài mà không được

    private fun move(next: Stage) {
        stage = next
        main.post { listener?.invoke() }
    }

    fun version(context: Context): String =
        context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty()

    /** Gọi thường xuyên được, chỉ kiểm tra thật khi đã tới lúc. [idle] = không phát nhạc, app không mở. */
    fun tick(context: Context, idle: Boolean) {
        val app = context.applicationContext
        if (System.currentTimeMillis() >= checkAt) check(app)
        val update = found
        if (idle && stage == Stage.AVAILABLE && update != null && quietFailed != update.version && canInstallQuietly(app)) {
            quietFailed = update.version // chỉ tự thử một lần
            install(app)
        }
    }

    fun check(context: Context) {
        if (stage == Stage.CHECKING || stage == Stage.DOWNLOADING || stage == Stage.INSTALLING) return
        val app = context.applicationContext
        checkAt = System.currentTimeMillis() + EVERY_MS
        move(Stage.CHECKING)
        worker.execute {
            try {
                found = Updates.check(version(app))
                move(if (found == null) Stage.CURRENT else Stage.AVAILABLE)
                found?.let { tell(app, it) }
            } catch (error: Exception) {
                AppLog.add("Không kiểm tra được bản mới: ${error.message ?: error}")
                checkAt = System.currentTimeMillis() + AFTER_ERROR_MS
                move(if (found == null) Stage.OFFLINE else Stage.AVAILABLE)
            }
        }
    }

    /** Mỗi bản mới chỉ báo một lần. */
    private fun tell(context: Context, update: Update) {
        val prefs = Prefs(context)
        if (prefs.notifiedVersion == update.version) return
        prefs.notifiedVersion = update.version
        val open = Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        notify(
            context,
            tr("Có MapLyric ${update.version}", "New version: MapLyric ${update.version}"),
            update.notes.firstOrNull() ?: tr("Chạm để cập nhật", "Tap to update"),
            open,
        )
    }

    fun notify(context: Context, title: String, text: String, open: Intent) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, tr("Bản cập nhật", "Updates"), NotificationManager.IMPORTANCE_DEFAULT),
        )
        val tap = PendingIntent.getActivity(
            context, 3, open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        manager.notify(
            NOTIFICATION_ID,
            Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(title)
                .setContentText(text)
                .setStyle(Notification.BigTextStyle().bigText(text))
                .setContentIntent(tap)
                .setAutoCancel(true)
                .build(),
        )
    }

    /** Android 12+ cho app tự cập nhật ngầm nếu bản đang cài cũng do nó cài. */
    private fun canInstallQuietly(context: Context): Boolean =
        Build.VERSION.SDK_INT >= 31 && Prefs(context).autoUpdate &&
            context.packageManager.canRequestPackageInstalls() &&
            context.packageManager.getInstallSourceInfo(context.packageName).installingPackageName == context.packageName

    fun install(context: Context) {
        val update = found ?: return
        if (stage == Stage.DOWNLOADING || stage == Stage.INSTALLING) return
        val app = context.applicationContext
        percent = 0
        error = ""
        move(Stage.DOWNLOADING)
        worker.execute {
            try {
                val data = download(update)
                move(Stage.INSTALLING)
                hand(app, data)
            } catch (problem: Exception) {
                AppLog.add("Lỗi cập nhật: $problem")
                fail(tr("Tải bị gián đoạn. Kiểm tra mạng rồi thử lại.", "The download was interrupted. Check the network and try again."))
            }
        }
    }

    fun fail(reason: String) {
        error = reason
        move(Stage.FAILED)
    }

    /** Người dùng bấm Huỷ ở hộp thoại của Android. */
    fun cancelled() = move(if (found == null) Stage.NONE else Stage.AVAILABLE)

    private fun download(update: Update): ByteArray {
        val connection = URL(update.url).openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 15_000
            connection.readTimeout = 30_000
            connection.setRequestProperty("User-Agent", Config.USER_AGENT)
            if (connection.responseCode != 200) throw IOException("HTTP ${connection.responseCode}")
            val size = connection.contentLength
            if (size > MAX_BYTES) throw IOException("File quá lớn")
            val data = java.io.ByteArrayOutputStream(maxOf(size, 0))
            connection.inputStream.use { input ->
                val chunk = ByteArray(32 * 1024)
                while (true) {
                    val count = input.read(chunk)
                    if (count < 0) break
                    data.write(chunk, 0, count)
                    if (data.size() > MAX_BYTES) throw IOException("File quá lớn")
                    val next = if (size > 0) (data.size() * 100L / size).toInt() else 0
                    if (next != percent) {
                        percent = next
                        move(Stage.DOWNLOADING)
                    }
                }
            }
            val bytes = data.toByteArray()
            val hash = MessageDigest.getInstance("SHA-256").digest(bytes)
                .joinToString("") { "%02x".format(it.toInt() and 0xff) }
            if (hash != update.sha256) throw IOException("Sai mã SHA-256")
            return bytes
        } finally {
            connection.disconnect()
        }
    }

    /** Đưa APK cho trình cài đặt của Android; kết quả về [UpdateReceiver]. */
    private fun hand(context: Context, data: ByteArray) {
        val installer = context.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(context.packageName)
        params.setSize(data.size.toLong())
        if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        val id = installer.createSession(params)
        installer.openSession(id).use { session ->
            session.openWrite("MapLyric.apk", 0, data.size.toLong()).use { output ->
                output.write(data)
                session.fsync(output)
            }
            val result = Intent(context, UpdateReceiver::class.java).setAction(ACTION_RESULT)
            // hệ thống điền kết quả vào intent này nên nó phải sửa được
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
            session.commit(PendingIntent.getBroadcast(context, id, result, flags).intentSender)
        }
    }
}

/** Nhận kết quả cài đặt, và chạy lại dịch vụ sau khi app vừa được cập nhật. */
class UpdateReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) {
            val prefs = Prefs(context)
            val version = Updater.version(context)
            AppLog.add("Đã cập nhật lên $version")
            if (prefs.enabled) PresenceService.start(context)
            Updater.notify(
                context,
                tr("Đã cập nhật lên MapLyric $version", "Updated to MapLyric $version"),
                tr("Chạm để mở MapLyric", "Tap to open MapLyric"),
                Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            return
        }
        if (intent.action != Updater.ACTION_RESULT) return
        when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION")
                val confirm = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
                confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                if (Updater.listener != null) { // app đang mở trên màn hình
                    context.startActivity(confirm)
                } else {
                    Updater.notify(
                        context,
                        tr("Đã tải xong bản mới", "The new version is ready"),
                        tr("Chạm để cài", "Tap to install"),
                        confirm,
                    )
                }
            }
            PackageInstaller.STATUS_SUCCESS -> Unit // app sắp bị thay, xem ACTION_MY_PACKAGE_REPLACED
            PackageInstaller.STATUS_FAILURE_ABORTED -> Updater.cancelled()
            else -> {
                AppLog.add("Android không cài được: $status ${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
                Updater.fail(
                    if (status == PackageInstaller.STATUS_FAILURE_CONFLICT || status == PackageInstaller.STATUS_FAILURE_INCOMPATIBLE) {
                        tr("Bản đang cài dùng chữ ký khác. Gỡ app rồi cài lại từ GitHub.", "The installed app has another signature. Remove it, then install again from GitHub.")
                    } else {
                        tr("Android không cài được. Hãy tự tải ở GitHub.", "Android could not install it. Download it from GitHub.")
                    },
                )
            }
        }
    }
}
