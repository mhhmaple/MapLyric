package com.maplyric.app

import android.app.Activity
import android.content.Context
import android.content.res.Configuration
import com.maplyric.app.core.Lang
import java.util.Locale

/** Màn hình dùng ngôn ngữ chọn trong app thay vì ngôn ngữ của máy. */
abstract class Screen : Activity() {
    override fun attachBaseContext(base: Context) {
        val configuration = Configuration(base.resources.configuration)
        configuration.setLocale(if (Lang.english) Locale.ENGLISH else Locale("vi"))
        super.attachBaseContext(base.createConfigurationContext(configuration))
    }
}
