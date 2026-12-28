package com.maplyric.app.core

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
    class Host(val name: String, val url: String, val fields: Map<String, String>, val fileField: String)

    val HOSTS = listOf(
        Host("catbox.moe", "https://catbox.moe/user/api.php", mapOf("reqtype" to "fileupload"), "fileToUpload"),
        Host("x0.at", "https://x0.at/", emptyMap(), "file"),
    )
    private val SINGLE_URL = Regex("""https://[^\s<>"]+""")

    /** Trả về link ảnh. Thử lần lượt từng nơi, ném IOException nếu tất cả đều hỏng. */
    fun upload(image: ByteArray, log: (String) -> Unit, hosts: List<Host> = HOSTS): String {
        for (host in hosts) {
            try {
                val answer = post(host, image).trim()
                if (SINGLE_URL.matches(answer) && Covers.isUsable(answer)) return answer
                log("${host.name} không nhận ảnh: ${answer.take(120)}")
            } catch (error: IOException) {
                log("Lỗi tải ảnh lên ${host.name}: ${error.message ?: error}")
            }
        }
        throw IOException("Không nơi nào nhận ảnh")
    }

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
            if (code !in 200..299) throw IOException("HTTP $code")
            return connection.inputStream.use { it.readBytes().toString(Charsets.UTF_8) }
        } finally {
            connection.disconnect()
        }
    }
}
