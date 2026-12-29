package com.maplyric.app.core

/** Một cụm lyric; text rỗng = nhạc dạo / đoạn đệm. */
data class Cue(val time: Double, val text: String)

fun utf8Length(text: String): Int = text.toByteArray(Charsets.UTF_8).size

/** Cắt chuỗi theo số byte UTF-8 mà không làm vỡ ký tự (kể cả emoji). */
fun truncateUtf8(text: String, maxBytes: Int = Config.MAX_TEXT_BYTES): String {
    if (utf8Length(text) <= maxBytes) return text
    val limit = maxBytes - 3 // chừa chỗ cho dấu "…"
    var bytes = 0
    var index = 0
    while (index < text.length) {
        val codePoint = text.codePointAt(index)
        val size = when {
            codePoint < 0x80 -> 1
            codePoint < 0x800 -> 2
            codePoint < 0x10000 -> 3
            else -> 4
        }
        if (bytes + size > limit) break
        bytes += size
        index += Character.charCount(codePoint)
    }
    return text.substring(0, index).trimEnd() + "…"
}

object Lrc {
    val SYNCED_LINE = Regex("""\[(\d+):(\d+(?:\.\d+)?)\](.*)""")
    private val LEADING_STAMP = Regex("""^\s*\[(\d+):(\d+(?:\.\d+)?)\]""")
    private val NETEASE_CREDIT = Regex("""^\s*(作词|作曲|编曲|制作人)\s*[:：]""")

    /** Đọc các dòng [mm:ss.xx]lời. Dòng có nhiều mốc giờ liền nhau được tách thành nhiều câu. */
    fun rawLines(synced: String): List<Cue> {
        val lines = ArrayList<Cue>()
        for (match in SYNCED_LINE.findAll(synced)) {
            val times = arrayListOf(seconds(match.groupValues[1], match.groupValues[2]))
            var text = match.groupValues[3]
            while (true) {
                val extra = LEADING_STAMP.find(text) ?: break
                times.add(seconds(extra.groupValues[1], extra.groupValues[2]))
                text = text.substring(extra.range.last + 1)
            }
            if (NETEASE_CREDIT.containsMatchIn(text)) continue
            for (time in times) lines.add(Cue(time, text.trim()))
        }
        return lines.sortedBy { it.time }
    }

    private fun seconds(minutes: String, seconds: String): Double =
        minutes.toInt() * 60 + seconds.toDouble()

    /** Đổi chuỗi LRC thành danh sách cụm lyric, tự chèn khúc đệm. */
    fun parse(synced: String, lengthOf: (String) -> Int = ::utf8Length): List<Cue> {
        val lines = rawLines(synced)
        val withBreaks = ArrayList<Cue>()
        for (index in lines.indices) {
            val line = lines[index]
            withBreaks.add(line)
            if (line.text.isNotEmpty() && index + 1 < lines.size &&
                lines[index + 1].time - line.time >= Config.INTERLUDE_GAP
            ) {
                withBreaks.add(Cue(line.time + Config.INTERLUDE_AFTER, ""))
            }
        }
        val groups = merge(withBreaks, lengthOf = lengthOf)

        // Bỏ các dòng trống quá ngắn: chúng tốn lượt gửi và làm câu sau bị trễ.
        val kept = ArrayList<Cue>()
        for (index in groups.indices) {
            val group = groups[index]
            if (group.text.isEmpty() && index + 1 < groups.size) {
                val previous = if (kept.isEmpty()) 0.0 else kept.last().time
                if (group.time - previous < Config.MERGE_GAP ||
                    groups[index + 1].time - group.time < Config.MERGE_GAP
                ) continue
            }
            kept.add(group)
        }
        return kept
    }

    /** Gộp các dòng lyric trong khoảng cách dưới maxGap giây bằng dấu phẩy. */
    fun merge(
        lines: List<Cue>,
        maxGap: Double = Config.MERGE_GAP,
        maxLength: Int = Config.MAX_TEXT_BYTES,
        lengthOf: (String) -> Int = ::utf8Length,
    ): List<Cue> {
        val merged = ArrayList<Cue>()
        var group: Cue? = null
        for (line in lines) {
            val text = line.text.trim()
            val current = group
            if (text.isEmpty()) {
                if (current != null) merged.add(current)
                group = null
                merged.add(Cue(line.time, ""))
                continue
            }
            if (current == null) {
                group = Cue(line.time, text)
                continue
            }
            val candidate = current.text + ", " + text
            if (line.time - current.time < maxGap && lengthOf(candidate) <= maxLength) {
                group = Cue(current.time, candidate)
            } else {
                merged.add(current)
                group = Cue(line.time, text)
            }
        }
        group?.let { merged.add(it) }
        return merged
    }

    /** Vị trí cụm lyric hiện tại, -1 nếu chưa tới câu đầu tiên. */
    fun currentIndex(cues: List<Cue>, position: Double, lead: Double = Config.LEAD): Int {
        var current = -1
        for (index in cues.indices) {
            if (cues[index].time <= position + lead) current = index else break
        }
        return current
    }
}
