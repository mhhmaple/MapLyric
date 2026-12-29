package com.maplyric.app.core

/** Phần tính toán của autosync, giống sync.rs của bản PC. */
object Sync {
    /** Người ta bấm chậm hơn lúc nghe thấy một chút. */
    private const val REACTION = 0.25
    const val MAX_SHIFT = 600.0

    fun key(title: String, artist: String) = "$title\n$artist".lowercase()

    fun round(seconds: Double): Double =
        Math.round(seconds.coerceIn(-MAX_SHIFT, MAX_SHIFT) * 10) / 10.0

    /** Độ lệch để câu bắt đầu ở [line] rơi đúng vào lúc người dùng bấm. */
    fun shiftFor(line: Double, position: Double): Double = round(line - (position - REACTION))
}

/**
 * App nhạc báo vị trí không đều, có app đứng yên một chỗ trong lúc phát.
 * Lớp này tự đếm giờ và chỉ theo app nhạc khi hợp lý.
 */
class Clock {
    private var key = ""
    private var known = false
    private var paused = false
    private var raw = 0.0       // số app nhạc báo
    private var position = 0.0  // vị trí thật lúc [at]
    private var at = 0L

    fun read(key: String, raw: Double, now: Long): Double {
        if (this.key != key) {
            this.key = key
            known = false
        }
        if (!known) {
            position = raw
        } else {
            val elapsed = if (paused) 0.0 else (now - at) / 1000.0
            val expected = position + elapsed
            val difference = raw - expected
            position = when {
                Math.abs(raw - this.raw) < 0.05 -> expected                // app nhạc báo đứng yên
                Math.abs(difference) < 0.75 -> expected + difference * 0.3               // làm mượt
                else -> raw                                                              // người dùng tua
            }
        }
        known = true
        paused = false
        this.raw = raw
        at = now
        return position
    }

    fun pause(now: Long) {
        if (!known || paused) return
        position += (now - at) / 1000.0
        at = now
        paused = true
    }
}
