package com.maplyric.app.core

import java.io.IOException

/**
 * Ảnh ngoài Discord (ảnh riêng, ảnh bìa) phải được Discord tải về máy chủ của họ thì mới hiện.
 * Khi nhận, Discord trả lại mã "mp:external/..."; tải thử bản sao đó là biết ảnh có hiện được không.
 */
object ExternalImages {
    private const val PREFIX = "mp:external/"
    private const val PROXY = "https://wsrv.nl/"

    /** Các cách gửi, thử lần lượt tới khi Discord tải được ảnh. */
    const val FIRST = 0            // ảnh bìa: link gốc; ảnh khác: bản thu nhỏ qua wsrv.nl
    const val SECOND = 1           // ngược lại
    const val WITHOUT_ICON = 2     // bản thu nhỏ và bỏ icon nhỏ
    const val GIVE_UP = 3          // dùng ảnh trong ứng dụng Discord

    /** Máy chủ ảnh bìa đã nhỏ sẵn và Discord tải tốt, không cần đi vòng. */
    private val COVER_HOSTS = listOf(".dzcdn.net/", ".scdn.co/", ".spotifycdn.com/", ".mzstatic.com/")

    enum class Result { OK, BROKEN, UNKNOWN }

    /** Link chỉ hiện phần đã cắt của ảnh động; wsrv.nl cắt giùm vì Android không tự nén lại GIF được. */
    fun cropped(url: String, left: Int, top: Int, side: Int): String =
        "$PROXY?url=${encode(url)}&cx=$left&cy=$top&cw=$side&ch=$side&precrop&w=256&h=256&n=-1"

    fun variant(url: String, attempt: Int): String {
        if (url.startsWith(PROXY)) return url
        val directAttempt = if (COVER_HOSTS.any { it in url }) FIRST else SECOND
        if (attempt == directAttempt) return url
        // Thu nhỏ và cắt vuông: ảnh gốc quá lớn thì Discord không hiện được. n=-1 giữ mọi khung của GIF.
        val animated = url.substringBefore('?').endsWith(".gif", ignoreCase = true)
        val size = if (animated) "&w=256&h=256&n=-1" else "&w=512&h=512"
        val proxied = "$PROXY?url=${encode(url)}$size&fit=cover"
        return if (Covers.isUsable(proxied)) proxied else url
    }

    fun isStored(reported: String) = reported.startsWith(PREFIX)

    fun check(reported: String, get: (String) -> ByteArray = { httpBytes(it, mapOf("Accept" to "image/*")) }): Result = try {
        val bytes = get("https://media.discordapp.net/external/" + reported.removePrefix(PREFIX))
        if (bytes.size > 100) Result.OK else Result.BROKEN
    } catch (error: IOException) {
        // "HTTP 4xx/5xx" là Discord không có ảnh; lỗi khác là do mạng của máy
        if (error.message.orEmpty().startsWith("HTTP ")) Result.BROKEN else Result.UNKNOWN
    }
}
