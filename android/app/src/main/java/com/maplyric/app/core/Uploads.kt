package com.maplyric.app.core

import org.json.JSONException
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.util.UUID

/**
 * Đưa ảnh của người dùng lên một nơi công khai, vì Discord chỉ nhận link chứ không nhận file.
 * Chỉ gọi sau khi người dùng đã đồng ý.
 */
object Uploads {
    /** [link] trả về link trong câu trả lời của trang, rỗng nếu không có. */
    class Host(
        val name: String,
        val url: String,
        val fields: Map<String, String>,
        val fileField: String,
        val link: (String) -> String = { it.trim() },
    )

    /** Không trang nào nhận ảnh; [reasons] ghi lý do của từng trang. */
    class Refused(val reasons: List<String>) : IOException(reasons.joinToString("; "))

    val HOSTS = listOf(
        // khoá công khai trên https://freeimage.host/page/api
        Host(
            "freeimage.host", "https://freeimage.host/api/1/upload",
            mapOf("key" to "6d207e02198a847aa98d0a2a901485a5", "action" to "upload", "format" to "json"), "source",
        ) { json(it)?.optJSONObject("image")?.text("url").orEmpty() },
        Host("catbox.moe", "https://catbox.moe/user/api.php", mapOf("reqtype" to "fileupload"), "fileToUpload"),
        Host("pomf.lain.la", "https://pomf.lain.la/upload.php", emptyMap(), "files[]", ::firstFile),
        Host("qu.ax", "https://qu.ax/upload", mapOf("expiry" to "-1"), "files[]", ::firstFile),
    )
    private val SINGLE_URL = Regex("""https://[^\s<>"]+""")

    private fun json(text: String): JSONObject? = try {
        JSONObject(text)
    } catch (error: JSONException) {
        null
    }

    private fun firstFile(text: String): String =
        json(text)?.optJSONArray("files")?.optJSONObject(0)?.text("url").orEmpty()

    /** Thử lần lượt từng nơi, trả về link đầu tiên mở lại được. Ném [Refused] nếu tất cả đều hỏng. */
    fun upload(
        image: ByteArray,
        log: (String) -> Unit,
        hosts: List<Host> = HOSTS,
        loads: (String) -> Boolean = ::loads,
    ): String {
        val reasons = ArrayList<String>()
        var unchecked = ""
        for (host in hosts) {
            val reason = try {
                val answer = post(host, image)
                val link = host.link(answer).replaceFirst("http://", "https://")
                if (SINGLE_URL.matches(link) && Covers.isUsable(link)) {
                    if (loads(link)) return link
                    if (unchecked.isEmpty()) unchecked = link
                    tr("ảnh đã lên nhưng không mở lại được", "uploaded, but does not load")
                } else {
                    short(answer)
                }
            } catch (error: IOException) {
                short(error.message ?: error.toString())
            }
            reasons.add("${host.name}: $reason")
            log("Tải ảnh lên ${host.name}: $reason")
        }
        // có thể chỉ mạng của máy này không vào được, Discord vẫn vào được
        if (unchecked.isNotEmpty()) return unchecked
        throw Refused(reasons)
    }

    private fun loads(link: String): Boolean = try {
        httpBytes(link, mapOf("Accept" to "image/*")).size > 100
    } catch (error: IOException) {
        false
    }

    private fun short(text: String) = text.trim().replace(Regex("""\s+"""), " ").take(80)

    fun isGif(image: ByteArray) =
        image.size > 6 && String(image, 0, 4, Charsets.ISO_8859_1) == "GIF8"

    private fun type(image: ByteArray): Pair<String, String> = when {
        isGif(image) -> "gif" to "image/gif"
        image.size > 1 && image[0] == 0x89.toByte() -> "png" to "image/png"
        else -> "jpg" to "image/jpeg"
    }

    private fun post(host: Host, image: ByteArray): String {
        val boundary = "maplyric" + UUID.randomUUID().toString().replace("-", "")
        val (extension, mime) = type(image)
        val name = UUID.randomUUID().toString().take(8) + "." + extension // không gửi tên file gốc
        val body = ByteArrayOutputStream(image.size + 1024)
        fun line(text: String) = body.write((text + "\r\n").toByteArray(Charsets.UTF_8))
        for ((key, value) in host.fields) {
            line("--$boundary")
            line("Content-Disposition: form-data; name=\"$key\"")
            line("")
            line(value)
        }
        line("--$boundary")
        line("Content-Disposition: form-data; name=\"${host.fileField}\"; filename=\"$name\"")
        line("Content-Type: $mime")
        line("")
        body.write(image)
        line("")
        line("--$boundary--")

        val connection = URL(host.url).openConnection() as HttpURLConnection
        try {
            connection.requestMethod = "POST"
            connection.doOutput = true
            connection.connectTimeout = 15_000
            connection.readTimeout = 60_000
            connection.setRequestProperty("User-Agent", Config.USER_AGENT)
            connection.setRequestProperty("Content-Type", "multipart/form-data; boundary=$boundary")
            connection.setFixedLengthStreamingMode(body.size())
            connection.outputStream.use { body.writeTo(it) }
            val code = connection.responseCode
            if (code !in 200..299) {
                val detail = connection.errorStream?.use { it.readBytes().toString(Charsets.UTF_8) }.orEmpty()
                throw IOException("HTTP $code $detail")
            }
            return connection.inputStream.use { it.readBytes().toString(Charsets.UTF_8) }
        } finally {
            connection.disconnect()
        }
    }
}
