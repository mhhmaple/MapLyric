package com.maplyric.app

import android.content.Context
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.os.Handler
import android.os.SystemClock

class NowPlaying(
    val title: String,
    val artist: String,
    val position: Double,  // giây
    val duration: Double,  // giây, 0 nếu không rõ
    val source: String,
    val coverUrl: String,  // link ảnh bìa do app nhạc cung cấp, thường là rỗng
    val mediaId: String,   // mã bài, Spotify dùng dạng "spotify:track:..."
)

/** Theo dõi phiên phát của Spotify và Apple Music. Mọi hàm chạy trên luồng của [handler]. */
class MediaWatcher(
    private val context: Context,
    private val handler: Handler,
    private val onChange: () -> Unit,
) {
    private inner class Tracked(val controller: MediaController, val source: String) : MediaController.Callback() {
        var title = ""
        var artist = ""
        var duration = 0.0
        var coverUrl = ""
        var mediaId = ""
        var state: PlaybackState? = null

        fun read() {
            readMetadata(controller.metadata)
            state = controller.playbackState
        }

        private fun readMetadata(metadata: MediaMetadata?) {
            title = (metadata?.getString(MediaMetadata.METADATA_KEY_TITLE)
                ?: metadata?.getString(MediaMetadata.METADATA_KEY_DISPLAY_TITLE)).orEmpty().trim()
            artist = (metadata?.getString(MediaMetadata.METADATA_KEY_ARTIST)
                ?: metadata?.getString(MediaMetadata.METADATA_KEY_ALBUM_ARTIST)).orEmpty().trim()
            duration = maxOf(0L, metadata?.getLong(MediaMetadata.METADATA_KEY_DURATION) ?: 0L) / 1000.0
            mediaId = metadata?.getString(MediaMetadata.METADATA_KEY_MEDIA_ID).orEmpty()
            coverUrl = COVER_KEYS.mapNotNull { metadata?.getString(it) }
                .firstOrNull { it.startsWith("https://") }.orEmpty()
        }

        override fun onMetadataChanged(metadata: MediaMetadata?) {
            readMetadata(metadata)
            onChange()
        }

        override fun onPlaybackStateChanged(playbackState: PlaybackState?) {
            state = playbackState
            onChange()
        }

        override fun onSessionDestroyed() {
            controller.unregisterCallback(this)
            tracked.remove(this)
            onChange()
        }
    }

    private val manager = context.getSystemService(MediaSessionManager::class.java)
    private val tracked = ArrayList<Tracked>()
    private var started = false
    private var lastRefresh = 0L

    private val sessionsListener = MediaSessionManager.OnActiveSessionsChangedListener { controllers ->
        track(controllers.orEmpty())
        onChange()
    }

    /** Trả về false nếu chưa có quyền truy cập thông báo. */
    fun ensureStarted(): Boolean {
        if (!MusicListener.isGranted(context)) {
            stop()
            return false
        }
        if (started) return true
        return try {
            val component = MusicListener.component(context)
            manager.addOnActiveSessionsChangedListener(sessionsListener, component, handler)
            started = true
            track(manager.getActiveSessions(component))
            true
        } catch (error: SecurityException) {
            stop()
            false
        }
    }

    private fun track(controllers: List<MediaController>) {
        val wanted = controllers.mapNotNull { controller ->
            SOURCES[controller.packageName]?.let { controller to it }
        }
        val tokens = wanted.map { it.first.sessionToken }
        for (item in tracked.filter { it.controller.sessionToken !in tokens }) {
            item.controller.unregisterCallback(item)
            tracked.remove(item)
        }
        for ((controller, source) in wanted) {
            if (tracked.any { it.controller.sessionToken == controller.sessionToken }) continue
            val item = Tracked(controller, source)
            controller.registerCallback(item, handler)
            item.read()
            tracked.add(item)
        }
    }

    fun nowPlaying(): NowPlaying? {
        val now = SystemClock.elapsedRealtime()
        if (now - lastRefresh > REFRESH_MS) { // phòng khi app nhạc quên báo thay đổi
            lastRefresh = now
            for (item in tracked) item.state = item.controller.playbackState
        }
        val item = tracked.firstOrNull {
            it.state?.state == PlaybackState.STATE_PLAYING && it.title.isNotEmpty()
        } ?: return null
        val state = item.state ?: return null

        // Vị trí chỉ được cập nhật thỉnh thoảng nên cộng thêm thời gian đã trôi qua.
        var position = state.position / 1000.0
        if (state.lastPositionUpdateTime > 0) {
            position += (now - state.lastPositionUpdateTime) / 1000.0 * state.playbackSpeed
        }
        position = maxOf(0.0, position)
        if (item.duration > 0) position = minOf(position, item.duration)
        return NowPlaying(item.title, item.artist, position, item.duration, item.source, item.coverUrl, item.mediaId)
    }

    fun stop() {
        for (item in tracked) item.controller.unregisterCallback(item)
        tracked.clear()
        if (started) manager.removeOnActiveSessionsChangedListener(sessionsListener)
        started = false
    }

    companion object {
        private const val REFRESH_MS = 5_000L
        private val COVER_KEYS = listOf(
            MediaMetadata.METADATA_KEY_ALBUM_ART_URI,
            MediaMetadata.METADATA_KEY_ART_URI,
            MediaMetadata.METADATA_KEY_DISPLAY_ICON_URI,
        )
        private val SOURCES = mapOf(
            "com.spotify.music" to "Spotify",
            "com.spotify.lite" to "Spotify",
            "com.apple.android.music" to "Apple Music",
        )
    }
}
