package com.maplyric.app.core

/** Các hằng số giữ nguyên từ bản Python. */
object Config {
    const val DEFAULT_CLIENT_ID = "722347787085283418"

    // Đồng bộ lyric
    const val POLL_INTERVAL_MS = 500L
    const val LEAD = 1.5              // hiển thị lyric sớm hơn timestamp (giây)
    const val MERGE_GAP = 4.0         // gộp các câu lyric trong khoảng cách dưới 4 giây
    const val INSTRUMENTAL_TEXT = "♪♪♪"

    /** Discord giới hạn 128 BYTE UTF-8 (không phải 128 ký tự), nên chữ có dấu tốn 2-3 byte. */
    const val MAX_TEXT_BYTES = 128

    // Giới hạn gửi an toàn phía app
    const val MAX_UPDATES = 5
    const val RATE_WINDOW_MS = 20_000L
    const val MIN_UPDATE_INTERVAL_MS = 1_500L

    const val INTERLUDE_GAP = 11.0    // hai câu cách nhau từ ngần này giây thì coi là có đoạn đệm
    const val INTERLUDE_AFTER = 6.0   // giữ câu cũ thêm bao lâu rồi mới chuyển sang nhạc dạo

    /** true: nút Join; false: nút mở trang tìm bài hát (Discord không cho dùng cả hai). */
    const val JOIN = false

    const val USER_AGENT = "MapLyric-Android/1.6"
}
