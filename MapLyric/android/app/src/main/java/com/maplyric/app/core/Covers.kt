package com.maplyric.app.core

import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.text.Normalizer

class Track(
    val title: String,
    val artist: String,
    val duration: Double,
    val mediaId: String,   // Spotify đặt "spotify:track:..." ở đây
    val artUri: String,
)

/**
 * Tìm link công khai của ảnh album. Discord chỉ nhận link https chứ không nhận ảnh nằm trong máy,
 * nên không dùng được ảnh mà app nhạc gửi kèm.
 */
object Covers {
    const val MAX_URL_LENGTH = 256
    private const val MIN_TITLE = 75.0
    private const val MIN_ARTIST = 60.0
    private val SPOTIFY_TRACK = Regex("""spotify:track:([A-Za-z0-9]{10,40})""")
    private val MARKS = Regex("""\p{Mn}+""")
    private val PUNCTUATION = Regex("""[^\p{L}\p{N}]+""")

    fun isUsable(url: String) = url.startsWith("https://") && url.length <= MAX_URL_LENGTH

    /**
     * Link ảnh, rỗng nếu không nguồn nào có. Ném IOException nếu không thấy mà có nguồn bị lỗi mạng.
     */
    fun find(track: Track, get: (String) -> String = { httpGet(it) }): String {
        if (isUsable(track.artUri)) return track.artUri
        var failure: Exception? = null
        for (source in listOf(::fromSpotify, ::fromDeezer, ::fromApple)) {
            try {
                val url = source(track, get)
                if (isUsable(url)) return url
            } catch (error: Exception) { // nguồn này lỗi thì thử nguồn sau
                failure = error
            }
        }
        if (failure != null) throw IOException(failure.message ?: failure.toString())
        return ""
    }

    private fun fromSpotify(track: Track, get: (String) -> String): String {
        val id = SPOTIFY_TRACK.find(track.mediaId)?.groupValues?.get(1) ?: return ""
        return JSONObject(get("https://open.spotify.com/oembed?url=https://open.spotify.com/track/$id"))
            .text("thumbnail_url")
    }

    private fun term(track: Track) =
        encode("${Names.cleanTitle(track.title)} ${Names.cleanArtist(track.artist)}".trim())

    private fun fromDeezer(track: Track, get: (String) -> String): String {
        val found = JSONObject(get("https://api.deezer.com/search?limit=10&q=${term(track)}"))
        return best(track, found.optJSONArray("data")) { item ->
            Found(
                item.text("title"),
                item.optJSONObject("artist")?.text("name").orEmpty(),
                item.optDouble("duration", 0.0),
                item.optJSONObject("album")?.text("cover_big").orEmpty(),
            )
        }
    }

    private fun fromApple(track: Track, get: (String) -> String): String {
        val found = JSONObject(
            get("https://itunes.apple.com/search?media=music&entity=song&limit=10&country=VN&term=${term(track)}"),
        )
        return best(track, found.optJSONArray("results")) { item ->
            Found(
                item.text("trackName"),
                item.text("artistName"),
                item.optDouble("trackTimeMillis", 0.0) / 1000,
                item.text("artworkUrl100").replace("100x100bb", "512x512bb"),
            )
        }
    }

    private class Found(val title: String, val artist: String, val duration: Double, val url: String)

    /** Chọn bài khớp nhất; thà không có ảnh còn hơn lấy nhầm ảnh bài khác. */
    private fun best(track: Track, items: JSONArray?, read: (JSONObject) -> Found): String {
        if (items == null) return ""
        val title = plain(Names.cleanTitle(track.title))
        val artist = plain(track.artist)
        var bestUrl = ""
        var bestScore = 0.0
        for (index in 0 until items.length()) {
            val found = read(items.optJSONObject(index) ?: continue)
            if (found.url.isEmpty()) continue
            val titleScore = Scoring.tokenSetRatio(plain(Names.cleanTitle(found.title)), title)
            val artistScore = if (artist.isEmpty()) 100.0 else Scoring.tokenSetRatio(plain(found.artist), artist)
            if (titleScore < MIN_TITLE || artistScore < MIN_ARTIST) continue
            val sameLength = track.duration <= 0 || Math.abs(found.duration - track.duration) <= 5
            val score = titleScore + artistScore + if (sameLength) 50 else 0
            if (score > bestScore) {
                bestScore = score
                bestUrl = found.url
            }
        }
        return bestUrl
    }

    /** Bỏ dấu và ký tự đặc biệt: Deezer ghi "Ngot" cho "Ngọt". */
    fun plain(text: String): String = Normalizer.normalize(text, Normalizer.Form.NFD)
        .replace(MARKS, "").replace('đ', 'd').replace('Đ', 'D')
        .replace(PUNCTUATION, " ").trim().lowercase()
}
