package com.maplyric.app.core

import org.json.JSONArray
import org.json.JSONObject

/** Bản mới hơn bản đang cài, đã có file trong một release. */
class Update(val version: String, val url: String, val sha256: String, val notes: List<String>)

/**
 * version.json trong kho ghi phiên bản mới nhất và mã SHA-256 của từng file. Chỉ báo có bản mới khi
 * một release thật sự có file mang đúng mã đó, để không mời cài bản đang đăng dở hoặc đăng nhầm file.
 */
object Updates {
    const val REPO = "https://github.com/mhhmaple/MapLyric"
    const val LATEST = "$REPO/releases/latest"
    private const val DOWNLOADS = "$REPO/releases/download/"
    private const val VERSION_FILE = "https://raw.githubusercontent.com/mhhmaple/MapLyric/main/version.json"
    private const val RELEASES = "https://api.github.com/repos/mhhmaple/MapLyric/releases?per_page=10"

    /** null = đang dùng bản mới nhất. Ném IOException hoặc JSONException khi không kiểm tra được. */
    fun check(mine: String, get: (String) -> String = { httpGet(it) }): Update? {
        val versions = JSONObject(get(VERSION_FILE))
        val entry = versions.optJSONObject("android") ?: return null
        val version = entry.text("version").trim()
        val sha256 = entry.text("sha256").lowercase()
        if (sha256.length != 64 || !isNewer(version, mine)) return null
        val url = findFile(JSONArray(get(RELEASES)), sha256) ?: return null
        val notes = versions.optJSONObject("notes")?.optJSONArray(if (Lang.english) "en" else "vi") ?: JSONArray()
        return Update(version, url, sha256, (0 until notes.length()).map { notes.optString(it) }.filter { it.isNotEmpty() })
    }

    fun isNewer(version: String, mine: String): Boolean {
        val a = numbers(version) ?: return false
        val b = numbers(mine) ?: return false
        for (index in 0..2) if (a[index] != b[index]) return a[index] > b[index]
        return false
    }

    private fun numbers(version: String): List<Int>? =
        version.trim().split('.').map { it.toIntOrNull() ?: return null }.takeIf { it.size == 3 }

    private fun findFile(releases: JSONArray, sha256: String): String? {
        for (index in 0 until releases.length()) {
            val assets = releases.optJSONObject(index)?.optJSONArray("assets") ?: continue
            for (item in 0 until assets.length()) {
                val asset = assets.optJSONObject(item) ?: continue
                val url = asset.text("browser_download_url")
                if (asset.text("digest") == "sha256:$sha256" && url.startsWith(DOWNLOADS)) return url
            }
        }
        return null
    }
}
