package com.maplyric.app

import android.content.Context
import com.maplyric.app.core.Config
import com.maplyric.app.core.Sync
import org.json.JSONObject

class Prefs(context: Context) {
    private val store = context.applicationContext.getSharedPreferences("maplyric", Context.MODE_PRIVATE)

    private val shifts = context.applicationContext.getSharedPreferences("sync", Context.MODE_PRIVATE)

    var enabled: Boolean
        get() = store.getBoolean("enabled", false)
        set(value) = store.edit().putBoolean("enabled", value).apply()

    var guideSeen: Boolean
        get() = store.getBoolean("guide_seen", false)
        set(value) = store.edit().putBoolean("guide_seen", value).apply()

    /** Tự cài bản mới khi Android cho phép; tắt thì chỉ báo. */
    var autoUpdate: Boolean
        get() = store.getBoolean("auto_update", true)
        set(value) = store.edit().putBoolean("auto_update", value).apply()

    /** Bản mới gần nhất đã hiện thông báo. */
    var notifiedVersion: String
        get() = store.getString("notified_version", null).orEmpty()
        set(value) = store.edit().putString("notified_version", value).apply()

    /** Discord hiện chậm hơn lúc gửi chừng này giây, nên lyric được gửi sớm hơn để bù. Dùng cho mọi bài. */
    var discordDelay: Double
        get() = Sync.round(Config.LEAD + store.getFloat("offset", 0f))
        set(value) = store.edit().putFloat("offset", (value.coerceIn(0.0, 15.0) - Config.LEAD).toFloat()).apply()

    /** Độ lệch autosync đã nhớ của một bài, giây; dương = lyric chạy sớm hơn. */
    fun shift(key: String): Double = Sync.round(shifts.getFloat(key, 0f).toDouble())

    fun saveShift(key: String, seconds: Double) = shifts.edit().putFloat(key, Sync.round(seconds).toFloat()).apply()

    /** Phần sau chữ "Listening to"; rỗng = tên mặc định. */
    var activityName: String
        get() = store.getString("activity_name", null).orEmpty()
        set(value) = store.edit().putString("activity_name", value).apply()

    var english: Boolean
        get() = store.getBoolean("english", false)
        set(value) = store.edit().putBoolean("english", value).apply()

    var preferExplicit: Boolean
        get() = store.getBoolean("explicit", true)
        set(value) = store.edit().putBoolean("explicit", value).apply()

    var useNetEase: Boolean
        get() = store.getBoolean("netease", true)
        set(value) = store.edit().putBoolean("netease", value).apply()

    var listenerName: String
        get() = store.getString("name", null) ?: ""
        set(value) = store.edit().putString("name", value).apply()

    /** Đúng những gì người dùng nhập; rỗng = dùng ứng dụng MapLyric có sẵn. */
    var customClientId: String
        get() = store.getString("client_id", null).orEmpty().let { if (it == Config.DEFAULT_CLIENT_ID) "" else it }
        set(value) = store.edit().putString("client_id", value).apply()

    val clientId: String get() = customClientId.ifEmpty { Config.DEFAULT_CLIENT_ID }

    /** Nguồn ảnh lớn: một trong các hằng IMAGE_ bên dưới. */
    var imageMode: String
        get() = store.getString("image_mode", null) ?: IMAGE_ASSET
        set(value) = store.edit().putString("image_mode", value).apply()

    /** Tên ảnh trong Discord Developer Portal. */
    var imageAsset: String
        get() = store.getString("image_asset", null) ?: DEFAULT_ASSET
        set(value) = store.edit().putString("image_asset", value).apply()

    var imageUrl: String
        get() = store.getString("image_url", null).orEmpty()
        set(value) = store.edit().putString("image_url", value).putInt("image_route", 0).apply()

    /** Cách gửi ảnh riêng cho Discord, xem ExternalImages; đổi ảnh thì về cách đầu. */
    var imageRoute: Int
        get() = store.getInt("image_route", 0)
        set(value) = store.edit().putInt("image_route", value).apply()

    var showSourceIcon: Boolean
        get() = store.getBoolean("source_icon", true)
        set(value) = store.edit().putBoolean("source_icon", value).apply()

    fun images(clientId: String): Map<String, String> {
        val saved = store.getString("images_$clientId", null) ?: return emptyMap()
        val json = runCatching { JSONObject(saved) }.getOrNull() ?: return emptyMap()
        val images = HashMap<String, String>()
        for (key in json.keys()) images[key] = json.optString(key)
        return images
    }

    /** Tên ứng dụng Discord ứng với [clientId], rỗng nếu chưa biết. */
    fun appName(clientId: String): String = store.getString("name_$clientId", null).orEmpty()

    fun saveAppName(clientId: String, name: String) = store.edit().putString("name_$clientId", name).apply()

    fun saveImages(clientId: String, images: Map<String, String>) {
        store.edit().putString("images_$clientId", JSONObject(images as Map<*, *>).toString()).apply()
    }

    companion object {
        const val IMAGE_ASSET = "asset"
        const val IMAGE_COVER = "cover"
        const val IMAGE_URL = "url"
        const val DEFAULT_ASSET = "logo"
    }
}
