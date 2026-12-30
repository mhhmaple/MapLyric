package com.maplyric.app.core

import org.json.JSONArray
import org.json.JSONObject

/** Dựng khung JSON SET_ACTIVITY, cùng định dạng với Discord RPC trên máy tính. */
object Activities {
    private const val TYPE_LISTENING = 2
    private const val DISPLAY_DETAILS = 2

    class Content(
        val title: String,
        val artist: String,
        val source: String,      // xem Players
        val lyric: String?,      // null = nhạc dạo / đoạn đệm / không có lyric
        val hasLyrics: Boolean,
        val startMs: Long,
        val durationMs: Long,
        val listener: String,
        val largeImage: String,  // URL; rỗng = để Discord tự hiện icon của ứng dụng
        val smallImage: String?, // null = không hiện icon app nhạc
        val name: String,        // dòng "Listening to ..."
    )

    fun songText(title: String, artist: String) = if (artist.isEmpty()) title else "$title - $artist"

    /** Discord từ chối chữ ngắn hơn 2 ký tự nên câu 1 ký tự được thêm nốt nhạc. */
    fun field(text: String): String = truncateUtf8(if (text.length < 2) "$text ♪" else text)

    /** Tên sau chữ "Listening to"; {song}, {artist}, {app} được điền theo bài. */
    fun fillName(template: String, title: String, artist: String, source: String): String =
        template.replace("{song}", title).replace("{artist}", artist).replace("{app}", source).trim()

    /** Mức rút gọn cao nhất: chỉ còn tên, loại và hai dòng chữ. */
    const val SIMPLEST = 3

    /**
     * @param simplify 0 = đầy đủ; 1 = bỏ nút; 2 = bỏ thêm ảnh; 3 = bỏ thêm thanh thời gian.
     * Dùng khi Discord từ chối bản đầy đủ, để ít nhất vẫn hiện được lyric.
     */
    fun build(content: Content, simplify: Int = 0): JSONObject {
        val song = songText(content.title, content.artist)
        // Có lyric: dòng 1 là lyric, dòng 2 là tên bài. Nhạc dạo: dòng 1 là tên bài, dòng 2 là ♪♪♪.
        val details = content.lyric ?: song
        val state = when {
            content.lyric != null -> song
            content.hasLyrics -> Config.INSTRUMENTAL_TEXT
            else -> null
        }
        val url = Players.searchUrl(content.source, encode("${content.title} ${content.artist}".trim()))

        val timestamps = JSONObject().put("start", content.startMs)
        if (content.durationMs > 0) timestamps.put("end", content.startMs + content.durationMs)

        val hover = if (content.listener.isEmpty()) tr("Đang nghe trên", "Listening on") + " ${content.source}"
        else content.listener + tr(" đang nghe trên ", " is listening on ") + content.source
        val activity = JSONObject()
            .put("name", content.name)
            .put("type", TYPE_LISTENING)
            .put("status_display_type", DISPLAY_DETAILS)
            .put("details", field(details))
        if (state != null) activity.put("state", field(state))
        if (simplify < 3) activity.put("timestamps", timestamps)
        if (simplify < 2 && content.largeImage.isNotEmpty()) {
            val assets = JSONObject().put("large_image", content.largeImage)
            if (content.smallImage != null) {
                assets.put("small_image", content.smallImage).put("small_text", field(hover))
            }
            activity.put("assets", assets)
        }
        if (simplify >= 1) return activity
        if (Config.JOIN) {
            activity.put("party", JSONObject().put("id", "maplyric-party").put("size", JSONArray().put(1).put(6)))
            activity.put("secrets", JSONObject().put("join", "maplyric-join"))
        } else if (url.length <= 512) {
            val button = JSONObject().put("label", "Listening to ${content.source}".take(32)).put("url", url)
            // Discord cho tối đa hai nút
            val project = JSONObject().put("label", tr("MapLyric trên GitHub", "MapLyric on GitHub")).put("url", Updates.REPO)
            activity.put("buttons", JSONArray().put(button).put(project))
        }
        return activity
    }

    /** Trạng thái thử, đơn giản nhất có thể. */
    fun test(): JSONObject = JSONObject()
        .put("name", "MapLyric")
        .put("type", TYPE_LISTENING)
        .put("details", tr("Gửi thử từ MapLyric", "Test from MapLyric"))
        .put("state", tr("Thấy dòng này là đã kết nối được", "If you see this, it works"))

    /** activity = null để xoá trạng thái. App Android gửi pid 0 giống Social SDK. */
    fun frame(activity: JSONObject?, nonce: String): String = JSONObject()
        .put("cmd", "SET_ACTIVITY")
        .put("args", JSONObject().put("pid", 0).put("activity", activity ?: JSONObject.NULL))
        .put("nonce", nonce)
        .toString()

    /** Tên ứng dụng trên Developer Portal, rỗng nếu không lấy được. */
    fun fetchName(clientId: String): String = try {
        JSONObject(httpGet("https://discord.com/api/v10/applications/$clientId/rpc")).text("name")
    } catch (error: Exception) {
        ""
    }

    /**
     * Discord trên Android không tự đổi key ảnh ("logo") thành hình như trên máy tính, chỉ nhận URL,
     * nên lấy danh sách ảnh của ứng dụng qua API công khai rồi đổi key sang URL.
     */
    fun fetchImages(clientId: String): Map<String, String> {
        val array = JSONArray(httpGet("https://discord.com/api/v10/oauth2/applications/$clientId/assets"))
        val images = HashMap<String, String>()
        for (index in 0 until array.length()) {
            val item = array.optJSONObject(index) ?: continue
            val id = item.text("id")
            if (id.isNotEmpty()) {
                images[item.text("name")] = "https://cdn.discordapp.com/app-assets/$clientId/$id.png"
            }
        }
        return images
    }
}
