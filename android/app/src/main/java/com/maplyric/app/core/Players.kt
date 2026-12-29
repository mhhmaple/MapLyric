package com.maplyric.app.core

/** Các app nhạc được hỗ trợ. */
object Players {
    /** Tên gói -> tên hiển thị. Thứ tự trong [ORDER] quyết định app nào được ưu tiên khi nhiều app cùng phát. */
    val PACKAGES = mapOf(
        "com.spotify.music" to "Spotify",
        "com.spotify.lite" to "Spotify",
        "com.apple.android.music" to "Apple Music",
        "com.google.android.apps.youtube.music" to "YouTube Music",
        "com.esound" to "eSound",
        "com.soundcloud.android" to "SoundCloud",
        "deezer.android.app" to "Deezer",
        "com.aspiro.tidal" to "TIDAL",
        "com.zing.mp3" to "Zing MP3",
        "ht.nct" to "NhacCuaTui",
    )
    val ORDER = PACKAGES.values.distinct()

    /** Tên ảnh trong ứng dụng Discord của người dùng. */
    val ASSETS = mapOf(
        "Spotify" to "spotify",
        "Apple Music" to "applemusic",
        "eSound" to "esound",
        "YouTube Music" to "youtube-music",
        "SoundCloud" to "soundcloud",
        "Deezer" to "deezer",
        "TIDAL" to "tidal",
    )

    private const val DISCORD = "https://cdn.discordapp.com/app-assets/${Config.DEFAULT_CLIENT_ID}"

    /** https://github.com/homarr-labs/dashboard-icons */
    private const val ICONS =
        "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons@a3b1928ca23eb004d33577c7473474aeb0d58bef/png"

    /** Logo có sẵn, cho ứng dụng Discord không có ảnh tên tương ứng. */
    val LOGOS = mapOf(
        "Spotify" to "$DISCORD/1586734013026930748.png",
        "Apple Music" to "$DISCORD/1586733725826154696.png",
        "eSound" to "$DISCORD/1587308648529399950.png",
        "YouTube Music" to "$ICONS/youtube-music.png",
        "SoundCloud" to "$ICONS/soundcloud.png",
        "Deezer" to "$ICONS/deezer.png",
        "TIDAL" to "$ICONS/tidal.png",
    )

    fun searchUrl(source: String, query: String): String = when (source) {
        "Apple Music" -> "https://music.apple.com/us/search?term=$query"
        "Spotify" -> "https://open.spotify.com/search/$query"
        else -> "https://music.youtube.com/search?q=$query"
    }
}
