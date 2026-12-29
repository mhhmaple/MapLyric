package com.maplyric.app

import android.os.Bundle
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.AbsListView
import android.widget.BaseAdapter
import android.widget.ListView
import android.widget.TextView
import com.maplyric.app.core.Cue
import com.maplyric.app.core.Lang
import com.maplyric.app.core.Sync
import com.maplyric.app.core.tr

/** Căn lyric: autosync, chỉnh tay từng bài và độ trễ của Discord. */
class SyncActivity : Screen() {
    private enum class Mode { IDLE, PICKING, DONE }

    private lateinit var prefs: Prefs
    private lateinit var list: ListView
    private val lines = Lines()
    private var mode = Mode.IDLE
    private var key = ""
    private var before = 0.0        // độ lệch trước khi autosync, để hoàn tác
    private var touchedAt = 0L      // người dùng vừa tự cuộn thì đừng giật danh sách về
    private var centered = -1
    private val stateListener: (Snapshot) -> Unit = { render(it) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_sync)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        prefs = Prefs(this)
        list = findViewById(R.id.lines)
        list.adapter = lines
        list.setOnItemClickListener { _, _, position, _ -> pick(position) }
        list.setOnScrollListener(object : AbsListView.OnScrollListener {
            override fun onScrollStateChanged(view: AbsListView, state: Int) {
                if (state == AbsListView.OnScrollListener.SCROLL_STATE_TOUCH_SCROLL) touchedAt = SystemClock.elapsedRealtime()
            }

            override fun onScroll(view: AbsListView, first: Int, visible: Int, total: Int) = Unit
        })

        click(R.id.autosync) { change(Mode.PICKING) }
        click(R.id.pick_cancel) { change(Mode.IDLE) }
        click(R.id.done_ok) { change(Mode.IDLE) }
        click(R.id.done_again) { change(Mode.PICKING) }
        click(R.id.done_undo) {
            prefs.saveShift(key, before)
            change(Mode.IDLE)
        }
        click(R.id.minus_half) { shiftBy(-0.5) }
        click(R.id.minus_tenth) { shiftBy(-0.1) }
        click(R.id.plus_tenth) { shiftBy(0.1) }
        click(R.id.plus_half) { shiftBy(0.5) }
        click(R.id.shift_reset) {
            prefs.saveShift(key, 0.0)
            renderControls()
        }
        click(R.id.delay_minus) { delayBy(-0.5) }
        click(R.id.delay_plus) { delayBy(0.5) }
    }

    override fun onStart() {
        super.onStart()
        AppState.listener = stateListener
        render(AppState.snapshot)
    }

    override fun onStop() {
        if (AppState.listener === stateListener) AppState.listener = null
        super.onStop()
    }

    private fun pick(position: Int) {
        val cue = lines.cues.getOrNull(position)
        if (mode != Mode.PICKING || cue == null) return
        before = prefs.shift(key)
        prefs.saveShift(key, Sync.shiftFor(cue.time, AppState.position()))
        touchedAt = 0L
        lines.active = position
        change(Mode.DONE)
    }

    private fun shiftBy(seconds: Double) {
        prefs.saveShift(key, prefs.shift(key) + seconds)
        renderControls()
    }

    private fun delayBy(seconds: Double) {
        prefs.discordDelay = prefs.discordDelay + seconds
        renderControls()
    }

    private fun change(next: Mode) {
        mode = next
        lines.picking = next == Mode.PICKING
        lines.notifyDataSetChanged()
        centered = -1
        renderControls()
    }

    private fun render(state: Snapshot) {
        val song = Sync.key(state.title, state.artist)
        if (song != key) { // sang bài khác
            key = song
            touchedAt = 0L
            if (mode != Mode.IDLE) change(Mode.IDLE)
        }
        label(R.id.sync_song).text = if (state.hasSong) state.title else tr("Căn lyric", "Lyric timing")
        val cues = if (state.hasLyrics) state.cues else emptyList()
        if (cues != lines.cues || state.index != lines.active) {
            lines.cues = cues
            lines.active = state.index
            lines.notifyDataSetChanged()
        }
        show(R.id.lines, cues.isNotEmpty())
        show(R.id.sync_empty, cues.isEmpty())
        label(R.id.sync_empty).text = when {
            !state.running -> tr("Bật MapLyric ở màn hình chính trước đã", "Turn MapLyric on in the main screen first")
            !state.hasSong -> tr("Phát một bài để căn lyric", "Play a song to adjust its lyrics")
            state.loading -> tr("Đang tìm lyric…", "Looking for lyrics…")
            else -> tr("Bài này không có lyric đồng bộ", "This song has no synced lyrics")
        }
        center(state.index)
        renderControls()
    }

    /** Giữ câu đang hát ở giữa, trừ lúc người dùng đang chọn câu hoặc tự cuộn. */
    private fun center(index: Int) {
        if (index < 0 || index == centered || mode == Mode.PICKING) return
        if (touchedAt > 0 && SystemClock.elapsedRealtime() - touchedAt < HANDS_OFF_MS) return
        val first = centered < 0
        centered = index
        list.post {
            val offset = list.height / 2 - (32 * resources.displayMetrics.density).toInt()
            if (first) list.setSelectionFromTop(index, offset) else list.smoothScrollToPositionFromTop(index, offset)
        }
    }

    private fun renderControls() {
        val ready = lines.cues.isNotEmpty()
        show(R.id.controls, mode == Mode.IDLE)
        show(R.id.pick_panel, mode == Mode.PICKING)
        show(R.id.done_panel, mode == Mode.DONE)

        val shift = prefs.shift(key)
        val text = Lang.shift(shift)
        label(R.id.done_text).text = tr(
            "Lyric $text. App nhớ cho bài này, lần sau tự khớp.",
            "Lyrics now run $text. MapLyric remembers this for the song.",
        )
        label(R.id.shift_value).text = text
        show(R.id.shift_reset, shift != 0.0)
        label(R.id.delay_value).text = Lang.number(prefs.discordDelay) + tr(" giây", " s")
        for (id in intArrayOf(R.id.autosync, R.id.minus_half, R.id.minus_tenth, R.id.plus_tenth, R.id.plus_half)) {
            val button = findViewById<View>(id)
            button.isEnabled = ready
            button.alpha = if (ready) 1f else 0.4f
        }
        label(R.id.minus_half).text = "−" + Lang.number(0.5)
        label(R.id.minus_tenth).text = "−" + Lang.number(0.1)
        label(R.id.plus_tenth).text = "+" + Lang.number(0.1)
        label(R.id.plus_half).text = "+" + Lang.number(0.5)
    }

    private inner class Lines : BaseAdapter() {
        var cues: List<Cue> = emptyList()
        var active = -1
        var picking = false

        override fun getCount() = cues.size
        override fun getItem(position: Int): Any = cues[position]
        override fun getItemId(position: Int) = position.toLong()

        override fun getView(position: Int, reused: View?, parent: ViewGroup): View {
            val view = (reused ?: layoutInflater.inflate(R.layout.item_lyric, parent, false)) as TextView
            view.text = cues[position].text.ifEmpty { "•  •  •" }
            val current = position == active && !picking
            view.textSize = if (current) 21f else 17f
            view.setTextColor(
                getColor(if (current) R.color.stage_accent else if (picking) R.color.stage_ink else R.color.stage_soft),
            )
            val left = view.paddingLeft
            val top = view.paddingTop
            if (picking) view.setBackgroundResource(R.drawable.lyric_pick) else view.background = null
            view.setPadding(left, top, left, top) // đổi nền có thể làm mất lề
            return view
        }
    }

    private fun label(id: Int): TextView = findViewById(id)
    private fun click(id: Int, action: () -> Unit) = findViewById<View>(id).setOnClickListener { action() }
    private fun show(id: Int, visible: Boolean) {
        findViewById<View>(id).visibility = if (visible) View.VISIBLE else View.GONE
    }

    private companion object {
        const val HANDS_OFF_MS = 5_000L
    }
}
