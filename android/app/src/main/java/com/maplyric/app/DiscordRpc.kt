package com.maplyric.app

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Binder
import android.os.Handler
import android.os.IBinder
import android.os.Parcel
import android.os.RemoteException
import android.os.SystemClock
import com.maplyric.app.core.Activities
import com.maplyric.app.core.text
import com.maplyric.app.core.tr
import org.json.JSONObject
import java.util.UUID

/**
 * Nói chuyện với app Discord trên cùng điện thoại, tương đương pypresence trên máy tính.
 *
 * App Discord mở một bound service cho Rich Presence không cần đăng nhập (Social SDK 1.10+).
 * Khung JSON giống hệt Discord RPC trên desktop, chỉ khác là đi qua Binder thay vì named pipe.
 * Ba giao diện Binder (mã giao dịch theo thứ tự khai báo):
 *   IDiscordRpcService     1: connect(long applicationId, String version, callback) -> connection
 *   IDiscordRpcConnection  1: sendFrame(String)   2: disconnect()
 *   IDiscordRpcCallback    1: onFrame(String)     2: onClose(int code, String reason)
 *
 * Discord 358 trở lên có lỗi: nếu tiến trình Discord do app khác đánh thức từ nền (chính là việc bindService làm)
 * thì nó vẫn trả lời "đã nhận" nhưng không hiện gì, và mở Discord sau đó cũng không cứu được. Vì vậy với các bản
 * này chỉ kết nối sau khi người dùng đã mở Discord ([permit]), rồi giữ kết nối luôn để Discord không bị tắt.
 * Xem https://github.com/kawaiiDango/pano-scrobbler/issues/1085
 *
 * Mọi hàm chạy trên luồng của [handler].
 */
class DiscordRpc(
    private val context: Context,
    private val handler: Handler,
    private val onChange: () -> Unit,
    /** Discord trả lời một lần gửi; error = null nghĩa là đã nhận. */
    private val onAnswer: (nonce: String, error: String?, activity: JSONObject?) -> Unit,
) {
    private var link: Link? = null
    private var retryAt = 0L
    private var permitAt = 0L        // 0 = Discord chưa được mở đúng cách
    private var alwaysOpenFirst = false

    /** true khi phải chờ người dùng mở Discord. */
    var needsOpen = false
        private set

    var isReady = false
        private set
    var status = tr("Chưa kết nối", "Not connected")
        private set

    fun ensureConnected(clientId: String) {
        val current = link
        if (current != null) {
            if (current.clientId == clientId) return
            disconnect()
        } else if (SystemClock.elapsedRealtime() < retryAt) {
            return
        }
        if (!checkOpened()) return

        val applicationId = clientId.toLongOrNull()
        if (applicationId == null || applicationId <= 0) {
            return fail(null, tr("Client ID không hợp lệ", "Client ID is not valid"), RETRY_SLOW_MS)
        }
        val service = findService(context)
            ?: return fail(null, missingReason(context), RETRY_SLOW_MS)

        setStatus(tr("Đang kết nối…", "Connecting…"), false)
        val next = Link(clientId, applicationId, service.applicationInfo.uid)
        link = next
        val intent = Intent(SERVICE).setComponent(ComponentName(service.packageName, service.name))
        val bound = try {
            // BIND_IMPORTANT giữ app Discord ở mức ưu tiên cao để nó còn mạng khi chạy nền
            context.bindService(intent, next, Context.BIND_AUTO_CREATE or Context.BIND_IMPORTANT)
        } catch (error: SecurityException) {
            false
        }
        if (!bound) return fail(next, tr("Discord không cho kết nối", "Discord does not allow the connection"), RETRY_SLOW_MS)
        handler.postDelayed(next.timeout, READY_TIMEOUT_MS)
    }

    fun mustOpenFirst() = alwaysOpenFirst || majorVersion(context) >= FIRST_BROKEN_VERSION

    private fun checkOpened(): Boolean {
        needsOpen = false
        if (!mustOpenFirst() || findService(context) == null) return true
        if (permitAt == 0L) {
            needsOpen = true
            setStatus(tr("Cần mở Discord để kết nối", "Open Discord to connect"), false)
            return false
        }
        if (SystemClock.elapsedRealtime() < permitAt) {
            setStatus(tr("Đang chờ Discord khởi động…", "Waiting for Discord to start…"), false)
            return false
        }
        return true
    }

    /** Gọi ngay sau khi Discord được mở lên màn hình; chờ [delay] cho nó khởi động xong rồi mới kết nối. */
    fun permit(delay: Long) {
        disconnect()
        permitAt = SystemClock.elapsedRealtime() + delay
        needsOpen = false
        setStatus(tr("Đang chờ Discord khởi động…", "Waiting for Discord to start…"), false)
    }

    /** Buông Discord ra để người dùng buộc dừng nó; không tự nối lại cho tới khi có [permit]. */
    fun release() {
        disconnect()
        alwaysOpenFirst = true
        permitAt = 0L
    }

    /** Gửi trạng thái; null = xoá. Trả về mã lần gửi, hoặc null nếu chưa gửi được. */
    fun setActivity(activity: JSONObject?): String? {
        val current = link ?: return null
        val connection = current.connection ?: return null
        if (!isReady) return null
        val nonce = UUID.randomUUID().toString()
        return try {
            sendFrame(connection, Activities.frame(activity, nonce))
            nonce
        } catch (error: Exception) { // RemoteException hoặc lỗi do Discord ném lại
            fail(current, tr("Mất kết nối Discord", "Lost the connection to Discord"), RETRY_FAST_MS)
            null
        }
    }

    fun disconnect() {
        link?.close()
        link = null
        retryAt = 0L
        setStatus(tr("Chưa kết nối", "Not connected"), false)
    }

    /** Thử lại ngay ở lần kiểm tra kế tiếp. */
    fun retryNow() {
        retryAt = 0L
    }

    private fun setStatus(text: String, ready: Boolean) {
        val changed = text != status || ready != isReady
        status = text
        isReady = ready
        if (changed) onChange()
    }

    private fun fail(source: Link?, reason: String, retryAfter: Long) {
        if (source != null && source !== link) return // kết nối cũ, bỏ qua
        link?.close()
        link = null
        retryAt = SystemClock.elapsedRealtime() + retryAfter
        if (reason != status) AppLog.add("Discord: $reason")
        setStatus(reason, false)
    }

    private inner class Link(
        val clientId: String,
        private val applicationId: Long,
        private val discordUid: Int,
    ) : Binder(), ServiceConnection {
        var connection: IBinder? = null
        private var closed = false
        val timeout = Runnable {
            if (link === this) permitAt = 0L
            fail(this, tr("Discord không phản hồi, sẽ thử lại", "Discord does not respond, trying again"), RETRY_FAST_MS)
        }

        // --- ServiceConnection: gọi trên luồng chính, chuyển về luồng xử lý ---

        override fun onServiceConnected(name: ComponentName?, service: IBinder?) {
            handler.post {
                if (closed) return@post
                if (service == null) {
                    fail(this, tr("Discord không cho kết nối", "Discord does not allow the connection"), RETRY_SLOW_MS)
                    return@post
                }
                try {
                    val opened = connect(service, applicationId, this)
                    if (opened == null) fail(this, tr("Discord từ chối kết nối", "Discord refused the connection"), RETRY_SLOW_MS)
                    else connection = opened
                } catch (error: Exception) {
                    fail(this, tr("Lỗi kết nối Discord: ${error.message ?: error.javaClass.simpleName}", "Discord connection error: ${error.message ?: error.javaClass.simpleName}"), RETRY_SLOW_MS)
                }
            }
        }

        override fun onServiceDisconnected(name: ComponentName?) = lost()
        override fun onBindingDied(name: ComponentName?) = lost()
        override fun onNullBinding(name: ComponentName?) = lost()

        private fun lost() {
            handler.post {
                if (link === this) permitAt = 0L // tiến trình Discord đã tắt
                fail(this, tr("Discord đã bị tắt", "Discord was closed"), RETRY_FAST_MS)
            }
        }

        // --- IDiscordRpcCallback: gọi trên luồng Binder ---

        override fun getInterfaceDescriptor(): String = CALLBACK

        override fun onTransact(code: Int, data: Parcel, reply: Parcel?, flags: Int): Boolean {
            if (code != FIRST && code != SECOND) return super.onTransact(code, data, reply, flags)
            if (getCallingUid() != discordUid) throw SecurityException("Không phải Discord")
            data.enforceInterface(CALLBACK)
            if (code == FIRST) {
                val frame = data.readString().orEmpty()
                handler.post { onFrame(frame) }
            } else {
                val closeCode = data.readInt()
                val reason = data.readString().orEmpty()
                handler.post { onClosed(closeCode, reason) }
            }
            reply?.writeNoException()
            return true
        }

        private fun onFrame(frame: String) {
            if (closed) return
            val message = runCatching { JSONObject(frame) }.getOrNull() ?: return
            when (message.text("evt")) {
                "READY" -> {
                    handler.removeCallbacks(timeout)
                    AppLog.add("Đã kết nối Discord ${versionName(context)}.")
                    setStatus(tr("Đã kết nối", "Connected"), true)
                }
                "ERROR" -> {
                    val detail = message.optJSONObject("data")
                    val text = "${detail?.text("code").orEmpty()} ${detail?.text("message").orEmpty()}".trim()
                    // Trước READY là Discord từ chối app; sau READY chỉ là một lần cập nhật bị lỗi.
                    if (isReady) onAnswer(message.text("nonce"), text.ifEmpty { tr("không rõ lý do", "no reason given") }, null)
                    else fail(this, tr("Discord từ chối: $text", "Discord refused: $text"), RETRY_SLOW_MS)
                }
                else -> if (message.text("cmd") == "SET_ACTIVITY") onAnswer(message.text("nonce"), null, message.optJSONObject("data"))
            }
        }

        private fun onClosed(code: Int, reason: String) {
            if (closed) return
            if (code == INVALID_CLIENT_ID) fail(this, tr("Client ID không đúng (4000)", "Client ID is wrong (4000)"), RETRY_SLOW_MS)
            else fail(this, tr("Discord ngắt kết nối ($code $reason)", "Discord disconnected ($code $reason)").replace(" )", ")"), RETRY_FAST_MS)
        }

        fun close() {
            if (closed) return
            closed = true
            handler.removeCallbacks(timeout)
            connection?.let { runCatching { disconnect(it) } }
            connection = null
            runCatching { context.unbindService(this) }
        }
    }

    companion object {
        const val PACKAGE = "com.discord"
        private const val SERVICE = "com.discord.socialsdk.rpc.IDiscordRpcService"
        private const val CONNECTION = "com.discord.socialsdk.rpc.IDiscordRpcConnection"
        private const val CALLBACK = "com.discord.socialsdk.rpc.IDiscordRpcCallback"
        private const val FIRST = IBinder.FIRST_CALL_TRANSACTION
        private const val SECOND = IBinder.FIRST_CALL_TRANSACTION + 1
        private const val VERSION = "1"
        private const val INVALID_CLIENT_ID = 4000

        private const val FIRST_BROKEN_VERSION = 358

        private const val READY_TIMEOUT_MS = 20_000L
        private const val RETRY_FAST_MS = 5_000L
        private const val RETRY_SLOW_MS = 30_000L

        fun findService(context: Context): ServiceInfo? =
            context.packageManager.resolveService(Intent(SERVICE).setPackage(PACKAGE), 0)
                ?.serviceInfo?.takeIf { it.exported }

        fun versionName(context: Context): String = try {
            context.packageManager.getPackageInfo(PACKAGE, 0).versionName.orEmpty()
        } catch (error: PackageManager.NameNotFoundException) {
            ""
        }

        /** "359.24 - Stable" -> 359; 0 nếu không rõ. */
        fun majorVersion(context: Context): Int =
            versionName(context).trim().takeWhile { it in '0'..'9' }.toIntOrNull() ?: 0

        fun missingReason(context: Context): String = try {
            context.packageManager.getPackageInfo(PACKAGE, 0)
            tr("Bản Discord quá cũ, hãy cập nhật", "Discord is too old, please update it")
        } catch (error: PackageManager.NameNotFoundException) {
            tr("Chưa cài app Discord", "The Discord app is not installed")
        }

        private fun connect(service: IBinder, applicationId: Long, callback: IBinder): IBinder? =
            call(service, SERVICE, FIRST, {
                it.writeLong(applicationId)
                it.writeString(VERSION)
                it.writeStrongBinder(callback)
            }, { it.readStrongBinder() })

        private fun sendFrame(connection: IBinder, frame: String) =
            call(connection, CONNECTION, FIRST, { it.writeString(frame) }, { })

        private fun disconnect(connection: IBinder) =
            call(connection, CONNECTION, SECOND, { }, { })

        private fun <T> call(
            target: IBinder,
            descriptor: String,
            code: Int,
            write: (Parcel) -> Unit,
            read: (Parcel) -> T,
        ): T {
            val data = Parcel.obtain()
            val reply = Parcel.obtain()
            try {
                data.writeInterfaceToken(descriptor)
                write(data)
                if (!target.transact(code, data, reply, 0)) throw RemoteException("Discord không hiểu lệnh")
                reply.readException()
                return read(reply)
            } finally {
                reply.recycle()
                data.recycle()
            }
        }
    }
}
