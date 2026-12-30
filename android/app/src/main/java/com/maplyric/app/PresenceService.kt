package com.maplyric.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import com.maplyric.app.core.Activities
import com.maplyric.app.core.Clock
import com.maplyric.app.core.Config
import com.maplyric.app.core.Covers
import com.maplyric.app.core.ExternalImages
import com.maplyric.app.core.Lrc
import com.maplyric.app.core.LyricResult
import com.maplyric.app.core.LyricsRepository
import com.maplyric.app.core.Players
import com.maplyric.app.core.Sync
import com.maplyric.app.core.Track
import com.maplyric.app.core.text
import com.maplyric.app.core.tr
import org.json.JSONObject
import java.io.File
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/** Vòng lặp chính: đọc bài đang phát, tìm lyric, đẩy lên Discord. Tương đương main() bản Python. */
class PresenceService : Service() {
    private lateinit var thread: HandlerThread
    private lateinit var handler: Handler
    private lateinit var prefs: Prefs
    private lateinit var watcher: MediaWatcher
    private lateinit var rpc: DiscordRpc
    private lateinit var lyrics: LyricsRepository
    private lateinit var workers: ExecutorService
    private lateinit var wakeLock: PowerManager.WakeLock

    private data class Song(val title: String, val artist: String)
    private data class Shown(
        val song: Song,
        val lyric: String?,
        val hasLyrics: Boolean,
        val source: String,
        val largeImage: String,
        val smallImage: String?,
        val name: String,
    )

    // Chỉ dùng trên luồng xử lý
    private var stopped = false
    private var song: Song? = null
    private var songSince = 0L
    private var result = LyricResult(emptyList(), "")
    private var loading = false
    private var request = 0
    private var retryLyricsAt = 0L
    private var searchedDuration = 0.0
    private var shown: Shown? = null
    private var shownStartMs = 0L
    private var pendingNonce = ""       // lần gửi gần nhất đang chờ Discord trả lời
    private var waitingSince = 0L
    private var accepted: Boolean? = null
    private var problem = ""
    private var simplify = 0            // xem Activities.build
    private var testUntil = 0L
    private var testSent = false
    private var notPlayingSince = 0L
    private val sentTimes = ArrayDeque<Long>()
    private var imagesFor = ""
    private var retryImagesAt = 0L
    private var images: Map<String, String> = emptyMap()
    private var coverFor: Song? = null
    private var cover = ""
    private var coverLoading = false
    private var imagesLoading = false
    private var externalFor = ""        // ảnh ngoài đang được kiểm tra
    private var externalTry = ExternalImages.FIRST
    private var externalRoute = 0
    private var externalDone = false    // đã biết chắc Discord tải được, hoặc đã hết cách
    private var checkingImage = ""
    private var imageNote = ""
    private val covers = HashMap<Song, String>() // rỗng = đã tìm mà không có
    private var notificationText = ""
    private val songClock = Clock()

    private val tick = Runnable { step() }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        prefs = Prefs(this)
        lyrics = repository(this)
        workers = Executors.newFixedThreadPool(3)
        thread = HandlerThread("maplyric").also { it.start() }
        handler = Handler(thread.looper)
        watcher = MediaWatcher(this, handler) { schedule(0) }
        rpc = DiscordRpc(this, handler, { schedule(0) }, ::onAnswer)
        wakeLock = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "MapLyric:sync")
            .also { it.setReferenceCounted(false) }

        val channel = NotificationChannel(CHANNEL, tr("MapLyric đang chạy", "MapLyric is running"), NotificationManager.IMPORTANCE_LOW)
        channel.setShowBadge(false)
        notifications().createNotificationChannel(channel)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val notification = buildNotification(tr("Đang chờ nhạc", "Waiting for music"), tr("Mở app nhạc và phát một bài", "Play a song in your music app"))
        try {
            if (Build.VERSION.SDK_INT >= 34) {
                startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
            } else {
                startForeground(NOTIFICATION_ID, notification)
            }
        } catch (error: IllegalStateException) { // Android 12+: không được bật từ nền
            AppLog.add("Android chặn chạy nền: ${error.message}")
            stopSelf()
            return START_NOT_STICKY
        }
        if (intent?.action == ACTION_STOP) {
            prefs.enabled = false
            stopSelf()
            return START_NOT_STICKY
        }
        handler.post {
            notificationText = ""
            rpc.retryNow()
            when (intent?.action) {
                ACTION_RELOAD -> song = null    // tìm lại lyric
                ACTION_REFRESH -> {             // cài đặt đổi, gửi lại
                    shown = null
                    imagesFor = ""
                    retryImagesAt = 0L
                }
                ACTION_CONNECT -> {             // Discord vừa được mở lên màn hình
                    rpc.permit(DISCORD_START_MS)
                    shown = null
                    forgetAnswer()
                }
                ACTION_RELEASE -> {
                    rpc.release()
                    shown = null
                    forgetAnswer()
                }
                ACTION_TEST -> {
                    testUntil = SystemClock.elapsedRealtime() + TEST_MS
                    testSent = false
                    forgetAnswer()
                    AppLog.add("Gửi thử lên Discord")
                }
            }
        }
        schedule(0)
        return START_STICKY
    }

    override fun onDestroy() {
        handler.post {
            stopped = true
            handler.removeCallbacks(tick)
            rpc.setActivity(null)
            rpc.disconnect()
            watcher.stop()
            if (wakeLock.isHeld) wakeLock.release()
            AppState.publish(Snapshot())
        }
        thread.quitSafely()
        workers.shutdownNow()
        super.onDestroy()
    }

    private fun schedule(delay: Long) {
        handler.removeCallbacks(tick)
        handler.postDelayed(tick, delay)
    }

    private fun step() {
        if (stopped) return
        if (testUntil > 0) {
            stepTest()
            return
        }
        val granted = watcher.ensureStarted()
        val now = if (granted) watcher.nowPlaying() else null
        val playing = if (now != null) {
            onPlaying(now)
            true
        } else {
            onSilence(granted)
        }
        Updater.tick(this, idle = song == null && Updater.listener == null)
        // gọi sau cùng: các bước trên có thể đã tự lên lịch
        schedule(if (playing) Config.POLL_INTERVAL_MS else IDLE_INTERVAL_MS)
    }

    /** Gửi một trạng thái mẫu, không cần nhạc, để biết đường tới Discord có thông không. */
    private fun stepTest() {
        val clock = SystemClock.elapsedRealtime()
        rpc.ensureConnected(prefs.clientId)
        if (!testSent && rpc.isReady) {
            testSent = remember(rpc.setActivity(Activities.test()), clock)
        }
        checkSilence(clock)
        if (clock >= testUntil) {
            testUntil = 0L
            rpc.setActivity(null)
            shown = null
            forgetAnswer()
        }
        publish(null, -1)
        schedule(Config.POLL_INTERVAL_MS)
    }

    private fun forgetAnswer() {
        pendingNonce = ""
        accepted = null
        problem = ""
    }

    private fun remember(nonce: String?, clock: Long): Boolean {
        if (nonce == null) return false
        if (pendingNonce.isEmpty()) waitingSince = clock
        pendingNonce = nonce
        sentTimes.addLast(clock)
        return true
    }

    /** Discord im lặng quá lâu sau khi gửi thì báo cho người dùng biết. */
    private fun checkSilence(clock: Long) {
        if (pendingNonce.isEmpty() || accepted == false || clock - waitingSince < ANSWER_TIMEOUT_MS) return
        accepted = false
        problem = tr("Discord không trả lời", "Discord does not answer")
        AppLog.add("Discord không trả lời lần gửi gần nhất")
    }

    private fun onAnswer(nonce: String, error: String?, activity: JSONObject?) {
        if (pendingNonce.isEmpty() || (nonce.isNotEmpty() && nonce != pendingNonce)) return
        pendingNonce = ""
        if (error == null) {
            if (accepted != true) AppLog.add("Discord đã nhận trạng thái" + if (simplify > 0) " (bản rút gọn $simplify)" else "")
            accepted = true
            problem = ""
            if (activity != null && testUntil == 0L) checkImage(activity)
        } else {
            if ("rate limit" in error.lowercase()) { // gửi lại sau, nội dung không có lỗi
                AppLog.add("Discord báo gửi quá nhanh, gửi lại sau")
                sentTimes.addLast(SystemClock.elapsedRealtime())
                shown = null
                return
            }
            accepted = false
            problem = tr("Discord từ chối", "Discord refused") + ": $error"
            AppLog.add(problem)
            if (testUntil == 0L && simplify < Activities.SIMPLEST) {
                simplify++
                shown = null // gửi lại bản đơn giản hơn
            }
        }
        schedule(0)
    }

    /** Trả về true nếu vẫn nên kiểm tra nhanh (vừa mới dừng). */
    private fun onSilence(granted: Boolean): Boolean {
        val clock = SystemClock.elapsedRealtime()
        songClock.pause(clock)
        if (notPlayingSince == 0L) notPlayingSince = clock
        val quietFor = clock - notPlayingSince
        // Lúc chuyển bài app nhạc hay ngắt chừng 1 giây, chờ chút để khỏi nháy trạng thái.
        if (song != null && quietFor < PAUSE_GRACE_MS) return true

        if (song != null) {
            if (shown != null) rpc.setActivity(null)
            shown = null
            forgetAnswer()
            song = null
            request++
            loading = false
            result = LyricResult(emptyList(), "")
        }
        if (wakeLock.isHeld) wakeLock.release()
        if (rpc.mustOpenFirst()) {
            rpc.ensureConnected(prefs.clientId) // giữ kết nối để Discord không bị tắt, xem DiscordRpc
        } else if (quietFor > DISCONNECT_AFTER_MS) {
            rpc.disconnect()
        }
        showNotification(
            if (granted) tr("Đang chờ nhạc", "Waiting for music") else tr("Thiếu quyền đọc bài hát", "Permission needed"),
            if (granted) tr("Mở app nhạc và phát một bài", "Play a song in your music app")
            else tr("Mở MapLyric để cấp quyền", "Open MapLyric to allow it"),
        )
        publish(null, -1)
        return false
    }

    private fun onPlaying(now: NowPlaying) {
        notPlayingSince = 0L
        wakeLock.acquire(WAKE_LOCK_MS) // tự nhả nếu app bị treo
        val clock = SystemClock.elapsedRealtime()
        rpc.ensureConnected(prefs.clientId)
        if (!rpc.isReady) { // nối lại xong phải gửi lại
            shown = null
            forgetAnswer()
        }
        checkSilence(clock)
        loadImages(clock)

        val current = Song(now.title, now.artist)
        if (current != song) {
            song = current
            songSince = clock
            if (accepted == false) simplify = 0 // bài mới, thử lại bản đầy đủ
            forgetAnswer()
            result = LyricResult(emptyList(), "")
            loadLyrics(current, now.duration)
        } else if ((now.duration > 0 && Math.abs(now.duration - searchedDuration) > 3) ||
            (!loading && result.failed && clock >= retryLyricsAt)
        ) {
            // app nhạc hay báo sai độ dài trong vài giây đầu, tìm lại khi đã có số đúng
            loadLyrics(current, now.duration)
        }

        if (prefs.imageMode == Prefs.IMAGE_COVER) loadCover(current, now)
        val wanted = largeImage()
        val largeImage = sendableImage(wanted)
        val smallImage = if (prefs.showSourceIcon && externalTry != ExternalImages.WITHOUT_ICON) sourceIcon(now.source) else null

        val key = Sync.key(now.title, now.artist)
        val position = songClock.read(key, now.position, clock)
        AppState.setPosition(position, clock)
        val shift = prefs.shift(key)
        // giao diện hiện câu đang hát, Discord nhận câu sắp hát để bù độ trễ
        val heard = Lrc.currentIndex(result.cues, position + shift, 0.0)
        val index = Lrc.currentIndex(result.cues, position + shift, prefs.discordDelay)
        val lyric = result.cues.getOrNull(index)?.text?.ifEmpty { null }
        val hasLyrics = result.cues.any { it.text.isNotEmpty() }
        val name = activityName(now)
        publish(now, heard, wanted, shift, name)
        val songText = Activities.songText(now.title, now.artist)
        if (lyric != null) showNotification(lyric, songText) else showNotification(now.title, now.artist)

        // Chờ lyric và ảnh bìa một chút để khỏi tốn một lượt gửi chỉ có tên bài.
        if ((loading || coverLoading || imagesLoading) && clock - songSince < LYRIC_WAIT_MS) return
        val nextCue = result.cues.getOrNull(index + 1)?.time ?: Double.MAX_VALUE
        val untilNext = nextCue - position - shift - prefs.discordDelay
        send(now, position, Shown(current, lyric, hasLyrics, now.source, largeImage, smallImage, name), untilNext, clock)
    }

    private fun send(now: NowPlaying, position: Double, next: Shown, untilNext: Double, clock: Long) {
        val startMs = System.currentTimeMillis() - (position * 1000).toLong()
        val seeked = Math.abs(startMs - shownStartMs) > SEEK_DRIFT_MS // tua bài thì sửa lại thanh thời gian
        if (next == shown && !seeked) return
        if (!rpc.isReady) return

        while (sentTimes.isNotEmpty() && clock - sentTimes.first() >= Config.RATE_WINDOW_MS) sentTimes.removeFirst()
        if (sentTimes.size >= Config.MAX_UPDATES) return
        if (sentTimes.isNotEmpty() && clock - sentTimes.last() < Config.MIN_UPDATE_INTERVAL_MS) return
        // chỉ còn một lượt gửi thì để dành cho câu sắp tới
        val last = shown
        if (last != null && last.song == next.song && sentTimes.size == Config.MAX_UPDATES - 1) {
            val minor = next.lyric == null || next.lyric == last.lyric
            if (untilNext <= (if (minor) 8.0 else 1.5)) return
        }

        val activity = Activities.build(
            Activities.Content(
                title = now.title,
                artist = now.artist,
                source = now.source,
                lyric = next.lyric,
                hasLyrics = next.hasLyrics,
                startMs = startMs,
                durationMs = (now.duration * 1000).toLong(),
                listener = prefs.listenerName,
                largeImage = next.largeImage,
                smallImage = next.smallImage,
                name = next.name,
            ),
            simplify,
        )
        if (!remember(rpc.setActivity(activity), clock)) {
            shown = null
            return
        }
        shown = next
        shownStartMs = startMs
    }

    private fun loadLyrics(target: Song, duration: Double) {
        loading = true
        searchedDuration = duration
        val id = ++request
        val explicit = prefs.preferExplicit
        val netEase = prefs.useNetEase
        workers.execute {
            val loaded = try {
                lyrics.load(target.title, target.artist, duration, explicit, netEase)
            } catch (error: Exception) {
                AppLog.add("Lỗi lấy lyric: $error")
                LyricResult(emptyList(), "", failed = true)
            }
            handler.post {
                if (id != request) return@post // đã sang bài khác
                loading = false
                result = loaded
                retryLyricsAt = SystemClock.elapsedRealtime() + LYRIC_RETRY_MS
                val count = loaded.cues.count { it.text.isNotEmpty() }
                val origin = if (loaded.origin.isEmpty()) "" else " (${loaded.origin})"
                AppLog.add("${Activities.songText(target.title, target.artist)}: $count cụm lyric$origin")
                schedule(0)
            }
        }
    }

    private fun appName(): String =
        if (prefs.customClientId.isEmpty()) DEFAULT_NAME else prefs.appName(prefs.clientId).ifEmpty { DEFAULT_NAME }

    /** Tên người dùng đặt, không có thì dùng tên ứng dụng Discord. */
    private fun activityName(now: NowPlaying): String {
        val name = Activities.fillName(prefs.activityName, now.title, now.artist, now.source)
        return if (name.isEmpty()) appName() else Activities.field(name)
    }

    /** Ứng dụng của người dùng có thể không có ảnh "spotify"; gửi tên ảnh không tồn tại sẽ ra dấu "?". */
    private fun sourceIcon(source: String): String? = images[Players.ASSETS[source]] ?: Players.LOGOS[source]

    /** Ảnh đã chọn trong ứng dụng Discord; nếu ứng dụng không có thì lấy ảnh khác, cuối cùng là để trống. */
    private fun portalImage(): String = images[prefs.imageAsset]
        ?: images[Prefs.DEFAULT_ASSET]
        ?: images.toSortedMap().entries.firstOrNull { it.key !in Players.ASSETS.values }?.value
        ?: ""

    /** Đổi ảnh muốn hiện thành ảnh nên gửi, tuỳ các lần trước Discord có tải được không. */
    private fun sendableImage(wanted: String): String {
        val external = wanted.isNotEmpty() && wanted !in images.values
        val route = if (prefs.imageMode == Prefs.IMAGE_URL) prefs.imageRoute else ExternalImages.FIRST
        if (wanted != externalFor || route != externalRoute) {
            externalFor = wanted
            externalRoute = route
            externalTry = route
            externalDone = !external
            checkingImage = ""
            imageNote = ""
        }
        if (!external) return wanted
        return if (externalTry >= ExternalImages.GIVE_UP) portalImage() else ExternalImages.variant(wanted, externalTry)
    }

    /** Discord vừa nhận trạng thái: xem nó có thật sự tải được ảnh ngoài không. */
    private fun checkImage(activity: JSONObject) {
        if (externalDone || simplify >= 2) return
        val reported = activity.optJSONObject("assets")?.text("large_image") ?: return
        if (reported == checkingImage && reported.isNotEmpty()) return
        checkingImage = reported
        if (reported.isEmpty()) {
            AppLog.add("Discord bỏ ảnh ra khỏi trạng thái (cách ${externalTry + 1})")
            nextImage()
            return
        }
        if (!ExternalImages.isStored(reported)) { // không kết luận được, giữ nguyên
            AppLog.add("Discord trả lại link ảnh: ${reported.take(120)}")
            return
        }
        val target = externalFor
        val attempt = externalTry
        handler.postDelayed({ // chờ Discord tải ảnh về
            if (target == externalFor && attempt == externalTry && !stopped) {
                workers.execute {
                    val result = ExternalImages.check(reported)
                    handler.post {
                        if (target == externalFor && attempt == externalTry) onImageChecked(result)
                    }
                }
            }
        }, IMAGE_CHECK_MS)
    }

    private fun onImageChecked(result: ExternalImages.Result) {
        when (result) {
            ExternalImages.Result.OK -> {
                externalDone = true
                AppLog.add("Discord đã tải được ảnh (cách ${externalTry + 1})")
            }
            ExternalImages.Result.BROKEN -> {
                AppLog.add("Discord không tải được ảnh (cách ${externalTry + 1})")
                nextImage()
            }
            ExternalImages.Result.UNKNOWN -> checkingImage = "" // mạng lỗi, lần gửi sau kiểm tra lại
        }
    }

    private fun nextImage() {
        externalTry++
        checkingImage = ""
        if (externalTry >= ExternalImages.GIVE_UP) {
            externalDone = true
            imageNote = tr(
                "Discord không tải được ảnh này nên đang tạm dùng ảnh trong ứng dụng Discord.",
                "Discord could not load this image, so an image of your Discord application is used for now.",
            )
            AppLog.add(imageNote)
        }
        shown = null
        schedule(0)
    }

    private fun largeImage(): String {
        val asset = portalImage()
        return when (prefs.imageMode) {
            Prefs.IMAGE_COVER -> cover.ifEmpty { asset } // không có ảnh bìa thì dùng ảnh đã chọn
            Prefs.IMAGE_URL -> prefs.imageUrl.ifEmpty { asset }
            else -> asset
        }
    }

    private fun loadCover(target: Song, now: NowPlaying) {
        if (coverFor == target) return
        coverFor = target
        coverLoading = false
        cover = if (Covers.isUsable(now.coverUrl)) now.coverUrl else covers[target].orEmpty()
        if (cover.isNotEmpty() || target in covers) return
        coverLoading = true
        val track = Track(now.title, now.artist, now.duration, now.mediaId, now.coverUrl)
        workers.execute {
            val found = try {
                Covers.find(track)
            } catch (error: Exception) {
                AppLog.add("Lỗi tìm ảnh bìa: ${error.message ?: error}")
                null
            }
            handler.post {
                if (found != null) {
                    if (covers.size > 200) covers.clear()
                    covers[target] = found
                    if (found.isEmpty()) AppLog.add("Không có ảnh bìa cho ${target.title}, dùng ảnh mặc định")
                }
                if (coverFor == target) {
                    coverLoading = false
                    cover = found.orEmpty()
                    schedule(0)
                }
            }
        }
    }

    private fun loadImages(clock: Long) {
        val clientId = prefs.clientId
        if (imagesFor == clientId || clock < retryImagesAt) return
        imagesFor = clientId
        images = prefs.images(clientId)
        imagesLoading = images.isEmpty()
        workers.execute {
            val fetched = try {
                Activities.fetchImages(clientId)
            } catch (error: Exception) {
                AppLog.add("Không tải được danh sách ảnh Discord: ${error.message ?: error}")
                handler.post {
                    imagesLoading = false
                    imagesFor = ""
                    retryImagesAt = SystemClock.elapsedRealtime() + IMAGE_RETRY_MS
                }
                return@execute
            }
            prefs.saveImages(clientId, fetched)
            val name = Activities.fetchName(clientId)
            val renamed = name.isNotEmpty() && name != prefs.appName(clientId)
            if (renamed) prefs.saveAppName(clientId, name)
            handler.post {
                imagesLoading = false
                if (imagesFor == clientId && (images != fetched || renamed)) {
                    images = fetched
                    shown = null
                }
            }
        }
    }

    private fun publish(now: NowPlaying?, index: Int, image: String = "", shift: Double = 0.0, name: String = "") {
        AppState.publish(
            Snapshot(
                running = true,
                title = now?.title.orEmpty(),
                artist = now?.artist.orEmpty(),
                source = now?.source.orEmpty(),
                durationSec = now?.duration ?: 0.0,
                loading = loading,
                origin = result.origin,
                cues = result.cues,
                index = index,
                shift = shift,
                name = name,
                needsOpen = rpc.needsOpen,
                discord = if (rpc.isReady) problem else rpc.status,
                accepted = if (rpc.isReady) accepted else false,
                testing = testUntil > 0,
                image = image,
                imageNote = imageNote,
            ),
        )
    }

    private fun notifications() = getSystemService(NotificationManager::class.java)

    private fun showNotification(title: String, text: String) {
        val key = "${rpc.needsOpen}\n$title\n$text"
        if (key == notificationText) return
        notificationText = key
        val notification = if (rpc.needsOpen) {
            buildNotification(
                tr("Chạm để mở Discord", "Tap to open Discord"),
                tr("Discord cần được mở lên thì lyric mới hiện", "Discord must be opened before lyrics can show"),
                true,
            )
        } else {
            buildNotification(title, text)
        }
        notifications().notify(NOTIFICATION_ID, notification)
    }

    private fun buildNotification(title: String, text: String, openDiscord: Boolean = false): Notification {
        val target = if (openDiscord) OpenDiscordActivity::class.java else MainActivity::class.java
        val open = PendingIntent.getActivity(
            this, if (openDiscord) 2 else 0, Intent(this, target), PendingIntent.FLAG_IMMUTABLE,
        )
        val stop = PendingIntent.getService(
            this, 1, Intent(this, PresenceService::class.java).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .addAction(
                Notification.Action.Builder(
                    Icon.createWithResource(this, R.drawable.ic_notification), tr("Tắt", "Turn off"), stop,
                ).build(),
            )
            .build()
    }

    companion object {
        private const val CHANNEL = "presence"
        private const val NOTIFICATION_ID = 1
        const val ACTION_STOP = "com.maplyric.app.STOP"
        const val ACTION_RELOAD = "com.maplyric.app.RELOAD"
        const val ACTION_REFRESH = "com.maplyric.app.REFRESH"
        const val ACTION_TEST = "com.maplyric.app.TEST"
        const val ACTION_CONNECT = "com.maplyric.app.CONNECT"
        const val ACTION_RELEASE = "com.maplyric.app.RELEASE"

        private const val DEFAULT_NAME = "MapLyric"

        private const val IMAGE_CHECK_MS = 4_000L
        private const val IDLE_INTERVAL_MS = 2_000L
        private const val PAUSE_GRACE_MS = 3_000L
        private const val DISCONNECT_AFTER_MS = 60_000L
        private const val LYRIC_WAIT_MS = 2_000L
        private const val LYRIC_RETRY_MS = 20_000L
        private const val IMAGE_RETRY_MS = 60_000L
        private const val SEEK_DRIFT_MS = 3_000L
        private const val TEST_MS = 30_000L
        private const val DISCORD_START_MS = 8_000L
        private const val ANSWER_TIMEOUT_MS = 10_000L
        private const val WAKE_LOCK_MS = 60_000L

        fun repository(context: Context): LyricsRepository {
            // Thư mục này mở được bằng cáp USB: Android/data/com.maplyric.app/files/lyrics
            val local = context.getExternalFilesDir("lyrics") ?: File(context.filesDir, "lyrics")
            return LyricsRepository(local, File(context.filesDir, "cache")) { AppLog.add(it) }
        }

        fun start(context: Context, action: String? = null) {
            try {
                context.startForegroundService(Intent(context, PresenceService::class.java).setAction(action))
            } catch (error: IllegalStateException) {
                AppLog.add("Android chặn chạy nền: ${error.message}")
            }
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, PresenceService::class.java))
        }
    }
}
