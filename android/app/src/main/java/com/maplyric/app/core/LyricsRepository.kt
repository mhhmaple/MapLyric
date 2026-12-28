package com.maplyric.app.core

import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.security.MessageDigest

/** failed = lỗi mạng, nên thử lại; cues rỗng mà không failed = thật sự không có lyric. */
class LyricResult(val cues: List<Cue>, val origin: String, val failed: Boolean = false)

/** Thứ tự: file .lrc của bạn, cache, LRCLIB, NetEase. */
class LyricsRepository(
    private val localDir: File,
    private val cacheDir: File,
    private val log: (String) -> Unit,
) {
    private fun key(title: String, artist: String, duration: Double) =
        // thêm thời lượng để bản remix/live không dùng chung cache
        "$title|$artist|${Math.rint(duration).toLong()}"

    private fun cacheFile(key: String): File {
        val digest = MessageDigest.getInstance("SHA-1").digest(key.toByteArray(Charsets.UTF_8))
        return File(cacheDir, digest.joinToString("") { "%02x".format(it.toInt() and 0xff) } + ".json")
    }

    fun localFile(title: String, artist: String) = File(localDir, Names.safe(title, artist) + ".lrc")

    private fun readText(file: File): String = try {
        file.readText(Charsets.UTF_8).removePrefix("\uFEFF")
    } catch (error: IOException) {
        ""
    }

    fun load(
        title: String,
        artist: String,
        duration: Double,
        preferExplicit: Boolean,
        useNetEase: Boolean,
    ): LyricResult {
        val local = readText(localFile(title, artist))
        if (local.isNotBlank()) return LyricResult(Lrc.parse(local), "file .lrc")

        val cache = cacheFile(key(title, artist, duration))
        val cached = try {
            JSONObject(readText(cache)).text("synced")
        } catch (error: JSONException) {
            ""
        }
        if (cached.isNotEmpty()) return LyricResult(Lrc.parse(cached), "cache")

        var failed = false
        var origin = "LRCLIB"
        var synced = try {
            LrcLib.search(title, artist, duration, preferExplicit)
        } catch (error: Exception) {
            log("Lỗi LRCLIB: ${error.message ?: error}")
            failed = true
            ""
        }
        if (synced.isEmpty() && useNetEase) {
            origin = "NetEase"
            synced = try {
                NetEase.search(title, artist, duration)
            } catch (error: Exception) {
                log("Lỗi NetEase: ${error.message ?: error}")
                ""
            }
        }
        if (synced.isEmpty()) return LyricResult(emptyList(), "", failed)

        try {
            cacheDir.mkdirs()
            cache.writeText(
                JSONObject().put("song", "$title - $artist").put("synced", synced).toString(),
                Charsets.UTF_8,
            )
        } catch (error: IOException) {
            log("Không ghi được cache: ${error.message}")
        }
        return LyricResult(Lrc.parse(synced), origin)
    }

    fun importLocal(title: String, artist: String, text: String): Boolean {
        if (Lrc.rawLines(text.removePrefix("\uFEFF")).none { it.text.isNotEmpty() }) return false
        localDir.mkdirs()
        localFile(title, artist).writeText(text, Charsets.UTF_8)
        return true
    }

    /** Xoá file .lrc đã nhập và cache của bài để tìm lại từ đầu. */
    fun forget(title: String, artist: String, duration: Double) {
        localFile(title, artist).delete()
        cacheFile(key(title, artist, duration)).delete()
    }
}
