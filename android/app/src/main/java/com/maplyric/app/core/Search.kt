package com.maplyric.app.core

import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

internal val IC = setOf(RegexOption.IGNORE_CASE)

/** optString của Android trả về chữ "null" khi giá trị là null, nên cần hàm riêng. */
fun JSONObject.text(key: String): String = if (isNull(key)) "" else optString(key, "")

fun encode(text: String): String = URLEncoder.encode(text, "UTF-8").replace("+", "%20")

/** Tải một trang bằng GET; ném IOException khi lỗi mạng hoặc HTTP khác 2xx. */
fun httpGet(url: String, headers: Map<String, String> = emptyMap()): String =
    httpBytes(url, mapOf("Accept" to "application/json") + headers).toString(Charsets.UTF_8)

private const val MAX_BODY = 12 * 1024 * 1024

fun httpBytes(url: String, headers: Map<String, String> = emptyMap()): ByteArray {
    val connection = URL(url).openConnection() as HttpURLConnection
    try {
        connection.connectTimeout = 10_000
        connection.readTimeout = 10_000
        connection.setRequestProperty("User-Agent", Config.USER_AGENT)
        for ((name, value) in headers) connection.setRequestProperty(name, value)
        val code = connection.responseCode
        if (code !in 200..299) throw IOException("HTTP $code")
        if (connection.contentLength > MAX_BODY) throw IOException("File quá lớn")
        return connection.inputStream.use { it.readBytes() }
    } finally {
        connection.disconnect()
    }
}

object Names {
    private val PARENS = Regex(
        """\s*[\(\[](?:feat\.?|ft\.?|clean|radio edit|explicit|censored|edited|remaster(?:ed)?|official.*?)[^)\]]*[\)\]]""", IC,
    )
    private val DASH = Regex("""\s*-\s*(?:clean|radio edit|explicit|censored|remaster(?:ed)?).*$""", IC)
    private val ARTIST_SPLIT = Regex("""\s*(?:,|&|\bfeat\.?\b|\bft\.?\b|\bx\b)\s*""", IC)
    private val UNSAFE = Regex("""[\\/:*?"<>|]""")

    /** Lược phần phụ như (feat. ...), (Clean), - Radio Edit để tìm rộng hơn. */
    fun cleanTitle(title: String): String =
        title.replace(PARENS, "").replace(DASH, "").trim().ifEmpty { title }

    /** Lấy nghệ sĩ chính nếu chuỗi chứa nhiều tên. */
    fun cleanArtist(artist: String): String =
        artist.split(ARTIST_SPLIT, 2)[0].trim().ifEmpty { artist }

    fun safe(title: String, artist: String): String =
        "$title - $artist".replace(UNSAFE, "_").take(120)
}

class LyricCandidate(
    val id: String,
    val track: String,
    val album: String,
    val duration: Double?,
    val synced: String,
)

object Scoring {
    private val CENSOR = Regex(
        """\*{2,}|[A-Za-z]\*+[A-Za-z]|\b[A-Za-z]\*+(?=\s|$|[^\w*])|\[(?:bleep|censored)\]|\((?:bleep|censored)\)""", IC,
    )
    private val CLEAN_META = Regex("""\b(?:clean|radio edit|censored|edited version|clean version)\b""", IC)
    private val EXPLICIT_META = Regex("""\b(?:explicit|uncensored|dirty)\b""", IC)

    private fun meta(item: LyricCandidate) = "${item.track} ${item.album}"

    /** Bản lyric có dấu hiệu Clean/Radio Edit hoặc bị che từ bằng dấu *. */
    fun isCensored(item: LyricCandidate): Boolean =
        CENSOR.containsMatchIn(item.synced) || CLEAN_META.containsMatchIn(meta(item))

    /** Điểm so sánh lần lượt từ trái sang phải, giống tuple của Python. */
    fun score(item: LyricCandidate, duration: Double, preferExplicit: Boolean): List<Double> {
        val difference = when {
            duration <= 0 || item.duration == null -> 0.0
            else -> Math.abs(item.duration - duration)
        }
        val durationOk = when {
            duration <= 0 || difference <= 5 -> 2.0
            difference <= 15 -> 1.0
            else -> 0.0
        }
        val lineCount = Lrc.SYNCED_LINE.findAll(item.synced).count().toDouble()
        if (!preferExplicit) return listOf(durationOk, -difference, lineCount)

        val censoredHits = CENSOR.findAll(item.synced).count()
        return listOf(
            durationOk,
            if (CLEAN_META.containsMatchIn(meta(item))) 0.0 else 1.0,
            if (censoredHits == 0) 1.0 else 0.0,
            -censoredHits.toDouble(),
            if (EXPLICIT_META.containsMatchIn(meta(item))) 1.0 else 0.0,
            -difference,
            lineCount,
        )
    }

    fun best(items: List<LyricCandidate>, duration: Double, preferExplicit: Boolean): LyricCandidate? {
        var best: LyricCandidate? = null
        var bestScore: List<Double> = emptyList()
        for (item in items) {
            val score = score(item, duration, preferExplicit)
            if (best == null || isGreater(score, bestScore)) {
                best = item
                bestScore = score
            }
        }
        return best
    }

    private fun isGreater(a: List<Double>, b: List<Double>): Boolean {
        for (index in a.indices) {
            // so sánh bằng toán tử thường để -0.0 và 0.0 được coi là bằng nhau
            if (a[index] > b[index]) return true
            if (a[index] < b[index]) return false
        }
        return false
    }

    /** Độ giống nhau 0..100 theo tập từ (token_set_ratio của rapidfuzz mà syncedlyrics dùng). */
    fun tokenSetRatio(first: String, second: String): Double {
        val a = first.lowercase().split(Regex("""\s+""")).filter { it.isNotEmpty() }.toSortedSet()
        val b = second.lowercase().split(Regex("""\s+""")).filter { it.isNotEmpty() }.toSortedSet()
        if (a.isEmpty() || b.isEmpty()) return 0.0
        val common = a.filter { it in b }
        val onlyA = a.filter { it !in b }.joinToString(" ")
        val onlyB = b.filter { it !in a }.joinToString(" ")
        if (common.isNotEmpty() && (onlyA.isEmpty() || onlyB.isEmpty())) return 100.0

        val commonLength = common.joinToString(" ").length
        val gap = if (commonLength > 0) 1 else 0
        val lengthA = commonLength + gap + onlyA.length
        val lengthB = commonLength + gap + onlyB.length
        val distance = onlyA.length + onlyB.length - 2 * longestCommonSubsequence(onlyA, onlyB)
        var ratio = 100.0 - 100.0 * distance / (lengthA + lengthB)
        if (commonLength > 0) {
            ratio = maxOf(
                ratio,
                100.0 - 100.0 * (gap + onlyA.length) / (commonLength + lengthA),
                100.0 - 100.0 * (gap + onlyB.length) / (commonLength + lengthB),
            )
        }
        return ratio
    }

    private fun longestCommonSubsequence(a: String, b: String): Int {
        var previous = IntArray(b.length + 1)
        for (charA in a) {
            val row = IntArray(b.length + 1)
            for (index in b.indices) {
                row[index + 1] =
                    if (charA == b[index]) previous[index] + 1 else maxOf(previous[index + 1], row[index])
            }
            previous = row
        }
        return previous[b.length]
    }
}

object LrcLib {
    /** Chuỗi LRC tốt nhất trên LRCLIB, rỗng nếu không có. Ném IOException khi lỗi mạng. */
    fun search(
        title: String,
        artist: String,
        duration: Double,
        preferExplicit: Boolean,
        get: (String) -> String = { httpGet(it) },
    ): String {
        val candidates = LinkedHashMap<String, LyricCandidate>()

        fun add(query: String) {
            for (item in parse(get("https://lrclib.net/api/search?$query"))) {
                if (item.id !in candidates) candidates[item.id] = item
            }
        }

        // bản có độ dài khác hẳn thì mốc giờ cũng lệch, nên tìm tiếp bản khớp hơn
        fun rightLength(item: LyricCandidate) =
            duration <= 0 || item.duration == null || Math.abs(item.duration - duration) <= 5

        fun needMore() = candidates.values.none { rightLength(it) && !(preferExplicit && Scoring.isCensored(it)) }

        add("track_name=${encode(title)}&artist_name=${encode(artist)}")
        if (needMore()) {
            val cleanTitle = Names.cleanTitle(title)
            val cleanArtist = Names.cleanArtist(artist)
            if (cleanTitle != title || cleanArtist != artist) {
                add("track_name=${encode(cleanTitle)}&artist_name=${encode(cleanArtist)}")
            }
            if (needMore()) add("q=${encode("$cleanTitle $cleanArtist".trim())}")
            // "Nghệ sĩ - Tên bài", kiểu đặt tên của video
            val parts = cleanTitle.split(" - ", limit = 2)
            if (parts.size == 2 && needMore()) {
                add("track_name=${encode(parts[1].trim())}&artist_name=${encode(parts[0].trim())}")
            }
        }
        return Scoring.best(candidates.values.toList(), duration, preferExplicit)?.synced ?: ""
    }

    fun parse(body: String): List<LyricCandidate> {
        val array = try {
            JSONArray(body)
        } catch (error: org.json.JSONException) {
            throw IOException("LRCLIB trả về dữ liệu lạ")
        }
        val items = ArrayList<LyricCandidate>()
        for (index in 0 until array.length()) {
            val item = array.optJSONObject(index) ?: continue
            val synced = item.text("syncedLyrics")
            if (synced.isEmpty()) continue
            val duration = item.optDouble("duration", Double.NaN)
            val track = item.text("trackName")
            val album = item.text("albumName")
            items.add(
                LyricCandidate(
                    id = item.text("id").ifEmpty { "$track|$album|$duration|${synced.hashCode()}" },
                    track = track,
                    album = album,
                    duration = if (duration.isNaN()) null else duration,
                    synced = synced,
                ),
            )
        }
        return items
    }
}

/** Nguồn dự phòng, chỉ dùng khi LRCLIB không có: mốc giờ hay lệch. */
object NetEase {
    private const val MIN_SCORE = 65.0
    private val FEAT = Regex("""\((feat.+)\)""", IC)
    private val HEADERS = mapOf("Referer" to "https://music.163.com/", "Cookie" to "os=pc; appver=2.10.13")

    fun search(
        title: String,
        artist: String,
        duration: Double,
        get: (String) -> String = { httpGet(it, HEADERS) },
    ): String {
        val term = "${Names.cleanTitle(title)} ${Names.cleanArtist(artist)}"
        val found = JSONObject(
            get("https://music.163.com/api/search/pc?limit=10&type=1&offset=0&s=${encode(term)}"),
        )
        val songs = found.optJSONObject("result")?.optJSONArray("songs") ?: return ""

        var bestId = ""
        var bestScore = -1.0
        for (index in 0 until songs.length()) {
            val song = songs.optJSONObject(index) ?: continue
            val singer = song.optJSONArray("artists")?.optJSONObject(0)?.text("name") ?: ""
            var name = "${song.text("name")} $singer".lowercase()
            if ("feat" !in term.lowercase()) name = name.replace(FEAT, "")
            val score = Scoring.tokenSetRatio(name, term)
            if (score > bestScore) {
                bestScore = score
                bestId = song.text("id")
            }
        }
        if (bestId.isEmpty() || bestScore < MIN_SCORE) return ""

        val synced = JSONObject(get("https://music.163.com/api/song/lyric?id=$bestId&lv=1"))
            .optJSONObject("lrc")?.text("lyric") ?: ""
        val last = Lrc.rawLines(synced).lastOrNull() ?: return ""
        // lời dài hơn hẳn bài hát thì gần như chắc là nhầm bản
        if (duration > 0 && last.time > duration + 5) return ""
        return synced
    }
}
