package com.maplyric.app.core

/** Ngôn ngữ của app. Chữ trong bố cục lấy từ res/values và res/values-en, chữ trong code dùng [tr]. */
object Lang {
    @Volatile
    var english = false

    /** 2.0 -> "2,0" trong tiếng Việt, "2.0" trong tiếng Anh. */
    fun number(value: Double): String {
        val text = String.format(java.util.Locale.US, "%.1f", value)
        return if (english) text else text.replace('.', ',')
    }

    /** "sớm hơn 2,0 giây" */
    fun shift(seconds: Double): String {
        val amount = number(Math.abs(seconds))
        return when {
            seconds > 0 -> tr("sớm hơn $amount giây", "$amount s earlier")
            seconds < 0 -> tr("trễ hơn $amount giây", "$amount s later")
            else -> tr("giữ nguyên bản gốc", "original timing")
        }
    }
}

fun tr(vi: String, en: String): String = if (Lang.english) en else vi
