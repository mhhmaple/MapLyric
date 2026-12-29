package com.maplyric.app

import android.app.Application
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import com.maplyric.app.core.Cue
import com.maplyric.app.core.Lang
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class App : Application() {
    override fun onCreate() {
        super.onCreate()
        Lang.english = Prefs(this).english
        AppLog.open(File(filesDir, "log.txt"))
        val crashFile = File(filesDir, "crash.txt")
        if (crashFile.exists()) {
            AppLog.add("Lần chạy trước app bị lỗi:\n" + runCatching { crashFile.readText() }.getOrDefault("?"))
            crashFile.delete()
        }
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            runCatching { crashFile.writeText(error.stackTraceToString().take(6000)) }
            previous?.uncaughtException(thread, error)
        }
    }
}

/** Nhật ký ngắn để xem và sao chép ngay trong app; lưu ra file để còn lại sau khi app bị tắt. */
object AppLog {
    private const val MAX_LINES = 200
    private val lines = ArrayDeque<String>()
    private var file: File? = null

    @Synchronized
    fun open(target: File) {
        val saved = runCatching { target.readLines() }.getOrDefault(emptyList()).takeLast(MAX_LINES / 2)
        for (line in saved.asReversed()) lines.addFirst(line)
        runCatching { target.writeText(saved.joinToString("") { it + "\n" }) }
        file = target
        add("--- Mở app ---")
    }

    @Synchronized
    fun add(message: String) {
        val time = SimpleDateFormat("HH:mm:ss", Locale.US).format(Date())
        lines.addLast("$time  $message")
        file?.let { runCatching { it.appendText("$time  $message\n") } }
        while (lines.size > MAX_LINES) lines.removeFirst()
        android.util.Log.i("MapLyric", message)
    }

    @Synchronized
    fun text(): String = lines.joinToString("\n")
}

/** Trạng thái dịch vụ công bố cho giao diện. */
data class Snapshot(
    val running: Boolean = false,
    val title: String = "",
    val artist: String = "",
    val source: String = "",
    val durationSec: Double = 0.0,
    val loading: Boolean = false,
    val origin: String = "",
    val cues: List<Cue> = emptyList(),
    /** Câu đang được hát. */
    val index: Int = -1,
    /** Độ lệch autosync của bài này, giây. */
    val shift: Double = 0.0,
    /** Tên hiện sau chữ "Listening to". */
    val name: String = "",
    val discord: String = "",
    /** null = chưa có câu trả lời, true = Discord đã nhận, false = có vấn đề (xem [discord]). */
    val accepted: Boolean? = null,
    val testing: Boolean = false,
    /** Phải mở Discord lên trước thì mới kết nối được. */
    val needsOpen: Boolean = false,
    /** Ảnh lớn đang gửi lên Discord, rỗng khi không có nhạc. */
    val image: String = "",
    val imageNote: String = "",
) {
    val hasSong get() = title.isNotEmpty()
    val hasLyrics get() = cues.any { it.text.isNotEmpty() }
}

object AppState {
    private val main = Handler(Looper.getMainLooper())

    @Volatile
    var snapshot = Snapshot()
        private set

    // Vị trí đổi liên tục nên để riêng, khỏi vẽ lại giao diện mỗi nửa giây.
    @Volatile
    private var mark = Pair(0.0, 0L)

    fun setPosition(seconds: Double, at: Long) {
        mark = Pair(seconds, at)
    }

    /** Vị trí bài hát ngay lúc này, giây. */
    fun position(): Double = mark.let { (seconds, at) -> seconds + (SystemClock.elapsedRealtime() - at) / 1000.0 }

    /** Chỉ gán từ luồng chính. */
    var listener: ((Snapshot) -> Unit)? = null

    fun publish(next: Snapshot) {
        if (next == snapshot) return
        snapshot = next
        main.post { listener?.invoke(snapshot) }
    }
}
