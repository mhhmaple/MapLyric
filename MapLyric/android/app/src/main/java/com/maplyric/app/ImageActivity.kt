package com.maplyric.app

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import com.maplyric.app.core.Activities
import com.maplyric.app.core.ExternalImages
import com.maplyric.app.core.Uploads
import com.maplyric.app.core.httpBytes
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/** Chọn ảnh hiện trên trạng thái Discord. */
class ImageActivity : Activity() {
    private lateinit var prefs: Prefs
    private lateinit var workers: ExecutorService
    private var images: Map<String, String> = emptyMap()
    private var previewed: String? = null
    private val stateListener: (Snapshot) -> Unit = { renderPreview() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_image)
        prefs = Prefs(this)
        workers = Executors.newFixedThreadPool(3)
        images = prefs.images(prefs.clientId)

        findViewById<View>(R.id.preview).clipToOutline = true
        radio(R.id.mode_cover).setOnClickListener { choose(Prefs.IMAGE_COVER) }
        radio(R.id.mode_asset).setOnClickListener { choose(Prefs.IMAGE_ASSET) }
        radio(R.id.mode_url).setOnClickListener {
            if (prefs.imageUrl.isNotEmpty()) {
                choose(Prefs.IMAGE_URL)
            } else {
                render() // chưa có ảnh thì chưa đổi
                pickImage()
            }
        }
        click(R.id.use_url) { useUrl() }
        click(R.id.pick_image) { pickImage() }
        click(R.id.next_route) { tryNextRoute() }
        click(R.id.reload_assets) { loadAssets() }
        click(R.id.open_portal) {
            val page = Uri.parse("https://discord.com/developers/applications")
            try {
                startActivity(Intent(Intent.ACTION_VIEW, page))
            } catch (error: Exception) {
                toast("Máy không có trình duyệt")
            }
        }
        val icon = findViewById<Switch>(R.id.source_icon)
        icon.isChecked = prefs.showSourceIcon
        icon.setOnClickListener {
            prefs.showSourceIcon = icon.isChecked
            apply()
        }
        if (savedInstanceState == null) urlInput().setText(prefs.imageUrl)

        renderAssets()
        loadAssets()
        render()
    }

    override fun onStart() {
        super.onStart()
        AppState.listener = stateListener
        renderPreview()
    }

    override fun onStop() {
        if (AppState.listener === stateListener) AppState.listener = null
        super.onStop()
    }

    override fun onDestroy() {
        workers.shutdownNow()
        super.onDestroy()
    }

    private fun choose(mode: String) {
        prefs.imageMode = mode
        apply()
    }

    /** Lưu xong thì gửi lại lên Discord ngay. */
    private fun apply() {
        render()
        if (prefs.enabled) PresenceService.start(this, PresenceService.ACTION_REFRESH)
    }

    private fun render() {
        val mode = prefs.imageMode
        radio(R.id.mode_cover).isChecked = mode == Prefs.IMAGE_COVER
        radio(R.id.mode_asset).isChecked = mode == Prefs.IMAGE_ASSET
        radio(R.id.mode_url).isChecked = mode == Prefs.IMAGE_URL
        renderPreview()
    }

    /** App không phải lúc nào cũng biết Discord có hiện được ảnh không, nên cho người dùng tự đổi cách gửi. */
    private fun tryNextRoute() {
        prefs.imageRoute = (prefs.imageRoute + 1) % ExternalImages.GIVE_UP
        toast("Đang thử cách ${prefs.imageRoute + 1}/${ExternalImages.GIVE_UP}, chờ khoảng 10 giây rồi xem lại Discord")
        apply()
    }

    private fun renderPreview() {
        findViewById<View>(R.id.next_route).visibility =
            if (prefs.imageMode == Prefs.IMAGE_URL && prefs.imageUrl.isNotEmpty()) View.VISIBLE else View.GONE
        val asset = images[prefs.imageAsset] ?: images[Prefs.DEFAULT_ASSET].orEmpty()
        val sending = AppState.snapshot.image
        val url = when (prefs.imageMode) {
            Prefs.IMAGE_COVER -> sending.ifEmpty { asset }
            Prefs.IMAGE_URL -> prefs.imageUrl
            else -> asset
        }
        findViewById<TextView>(R.id.preview_note).text = when {
            prefs.imageMode == Prefs.IMAGE_COVER && sending.isEmpty() -> "Phát một bài để xem ảnh bìa"
            prefs.imageMode == Prefs.IMAGE_COVER && sending == asset -> "Đang tìm, hoặc bài này không có ảnh bìa"
            else -> AppState.snapshot.imageNote
        }
        if (url == previewed) return
        previewed = url
        val view = findViewById<ImageView>(R.id.preview)
        view.setImageDrawable(null)
        if (url.startsWith("https://")) {
            load(url, PREVIEW_PX) { if (previewed == url) view.setImageBitmap(it) }
        }
    }

    private fun loadAssets() {
        val clientId = prefs.clientId
        val note = findViewById<TextView>(R.id.assets_note)
        note.text = "Đang tải…"
        workers.execute {
            val result = runCatching { Activities.fetchImages(clientId) }
            onUi {
                val fetched = result.getOrNull()
                note.text = when {
                    fetched == null -> "Không tải được danh sách ảnh, kiểm tra mạng rồi bấm “Tải lại”."
                    fetched.isEmpty() -> "Ứng dụng này chưa có ảnh nào."
                    else -> ""
                }
                if (fetched != null) {
                    prefs.saveImages(clientId, fetched)
                    images = fetched
                    renderAssets()
                    renderPreview()
                }
            }
        }
    }

    private fun renderAssets() {
        val row = findViewById<LinearLayout>(R.id.assets)
        row.removeAllViews()
        for ((name, url) in images.toSortedMap()) {
            val cell = layoutInflater.inflate(R.layout.item_asset, row, false)
            val picture = cell.findViewById<ImageView>(R.id.asset_image)
            cell.findViewById<TextView>(R.id.asset_name).text = name
            picture.clipToOutline = true
            cell.isSelected = name == prefs.imageAsset
            cell.contentDescription = "Ảnh $name"
            cell.setOnClickListener {
                prefs.imageAsset = name
                // Ở chế độ ảnh bìa, đây là ảnh dự phòng nên giữ nguyên chế độ.
                if (prefs.imageMode == Prefs.IMAGE_URL) prefs.imageMode = Prefs.IMAGE_ASSET
                for (index in 0 until row.childCount) row.getChildAt(index).isSelected = false
                cell.isSelected = true
                apply()
            }
            row.addView(cell)
            load(url, THUMB_PX) { picture.setImageBitmap(it) }
        }
    }

    private fun pickImage() {
        val intent = Intent(Intent.ACTION_GET_CONTENT).setType("image/*").addCategory(Intent.CATEGORY_OPENABLE)
        try {
            startActivityForResult(intent, REQUEST_IMAGE)
        } catch (error: Exception) {
            toast("Máy không có trình chọn ảnh")
        }
    }

    @Deprecated("API cũ nhưng không cần thêm thư viện")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        val uri = data?.data
        if (requestCode != REQUEST_IMAGE || resultCode != RESULT_OK || uri == null) return
        val note = findViewById<TextView>(R.id.url_note)
        note.text = "Đang mở ảnh…"
        workers.execute {
            var gif: ByteArray? = null
            val picture = try {
                val bytes = contentResolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: throw IOException("Không đọc được file")
                if (Uploads.isGif(bytes)) gif = bytes
                upright(bytes)
            } catch (error: Throwable) { // kể cả OutOfMemoryError với ảnh quá lớn
                AppLog.add("Lỗi mở ảnh: $error")
                null
            }
            val animation = gif
            onUi {
                note.text = getString(R.string.image_url_hint)
                when {
                    picture == null -> note.text = "Không mở được ảnh này."
                    animation == null -> cropAndUpload(picture)
                    animation.size > MAX_GIF_BYTES ->
                        note.text = "GIF này nặng quá. Hãy chọn GIF nhỏ hơn 8 MB."
                    else -> confirmGif(picture, animation)
                }
            }
        }
    }

    /** Cắt ảnh rồi tải lên. Ảnh sẽ thành công khai nên phải báo rõ trước mỗi lần tải. */
    private fun cropAndUpload(picture: Bitmap) {
        val screen = resources.displayMetrics
        val crop = CropView(this, picture, minOf(screen.widthPixels, screen.heightPixels / 2))
        uploadDialog("Cắt ảnh", crop, "Kéo để chọn vùng, chụm hai ngón để phóng to.\n\n$PUBLIC_NOTICE") {
            val square = crop.crop(UPLOAD_PX)
            workers.execute {
                val output = ByteArrayOutputStream()
                val format = if (square.hasAlpha()) Bitmap.CompressFormat.PNG else Bitmap.CompressFormat.JPEG
                square.compress(format, 90, output)
                onUi { upload(output.toByteArray()) }
            }
        }
    }

    /** GIF giữ nguyên file để còn chuyển động, phần thừa được cắt đều hai bên khi hiện. */
    private fun confirmGif(picture: Bitmap, animation: ByteArray) {
        val view = ImageView(this)
        view.setImageBitmap(picture)
        view.adjustViewBounds = true
        view.maxHeight = resources.displayMetrics.heightPixels / 3
        uploadDialog("Tải GIF này lên?", view, "GIF không cắt tay được, app sẽ tự lấy phần giữa.\n\n$PUBLIC_NOTICE") {
            upload(animation)
        }
    }

    private fun uploadDialog(title: String, content: View, message: String, accept: () -> Unit) {
        val margin = (20 * resources.displayMetrics.density).toInt()
        val box = LinearLayout(this)
        box.orientation = LinearLayout.VERTICAL
        box.gravity = Gravity.CENTER_HORIZONTAL
        box.setPadding(margin, margin / 2, margin, 0)
        val wrap = LinearLayout.LayoutParams.WRAP_CONTENT
        box.addView(content, LinearLayout.LayoutParams(wrap, wrap))
        val text = TextView(this)
        text.text = message
        text.textSize = 14f
        text.setPadding(0, margin / 2, 0, 0)
        box.addView(text)
        val scroll = ScrollView(this)
        scroll.addView(box)
        val dialog = AlertDialog.Builder(this)
            .setTitle(title)
            .setView(scroll)
            .setPositiveButton("Tải lên") { _, _ -> accept() }
            .setNegativeButton("Huỷ", null)
            .create()
        dialog.setCanceledOnTouchOutside(false) // kéo quá tay ra ngoài không làm mất ảnh
        dialog.show()
    }

    private fun upload(image: ByteArray) {
        val note = findViewById<TextView>(R.id.url_note)
        val button = findViewById<View>(R.id.pick_image)
        note.text = "Đang tải lên…"
        button.isEnabled = false
        workers.execute {
            val url = try {
                Uploads.upload(image, { AppLog.add(it) })
            } catch (error: IOException) {
                ""
            }
            onUi {
                button.isEnabled = true
                if (url.isEmpty()) {
                    note.text = "Chưa tải lên được. Thử lại sau, hoặc đưa ảnh lên Developer Portal rồi chọn ở mục phía trên."
                } else {
                    note.text = "Đã đổi sang ảnh của bạn."
                    urlInput().setText(url)
                    prefs.imageUrl = url
                    choose(Prefs.IMAGE_URL)
                }
            }
        }
    }

    /** Mở ảnh và xoay đúng chiều chụp. Nén lại sau đó cũng xoá vị trí chụp và thông tin máy ảnh. */
    private fun upright(bytes: ByteArray): Bitmap? {
        val source = decode(bytes, CROP_PX) ?: return null
        val rotation = when (
            runCatching {
                ExifInterface(ByteArrayInputStream(bytes))
                    .getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
            }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)
        ) {
            ExifInterface.ORIENTATION_ROTATE_90 -> 90f
            ExifInterface.ORIENTATION_ROTATE_180 -> 180f
            ExifInterface.ORIENTATION_ROTATE_270 -> 270f
            else -> return source
        }
        val matrix = Matrix()
        matrix.postRotate(rotation)
        return Bitmap.createBitmap(source, 0, 0, source.width, source.height, matrix, true)
    }

    private fun useUrl() {
        val url = urlInput().text.toString().trim()
        val note = findViewById<TextView>(R.id.url_note)
        val problem = when {
            !url.startsWith("https://") -> "Link phải bắt đầu bằng https://"
            url.length > 256 -> "Link dài quá, Discord chỉ nhận tối đa 256 ký tự."
            else -> ""
        }
        note.text = problem.ifEmpty { "Đang kiểm tra ảnh…" }
        if (problem.isNotEmpty()) return
        load(url, PREVIEW_PX) { bitmap ->
            if (bitmap == null) {
                note.text = "Không mở được ảnh từ link này. Hãy dùng link trực tiếp tới file ảnh, không phải trang web chứa ảnh."
            } else {
                note.text = if ("/attachments/" in url && "discord" in url) {
                    "Đã đổi. Lưu ý: link ảnh gửi trong Discord sẽ hết hạn sau một thời gian."
                } else {
                    "Đã đổi ảnh."
                }
                prefs.imageUrl = url
                choose(Prefs.IMAGE_URL)
            }
        }
    }

    /** Tải ảnh ở luồng phụ; trả null nếu không tải hoặc không giải mã được. */
    private fun load(url: String, size: Int, done: (Bitmap?) -> Unit) {
        workers.execute {
            val bitmap = runCatching {
                decode(httpBytes(url, mapOf("Accept" to "image/*")), size)
            }.getOrNull()
            onUi { done(bitmap) }
        }
    }

    /** Giải mã thu nhỏ sẵn để ảnh lớn không làm đầy bộ nhớ; cạnh ngắn vẫn ít nhất [size] nếu ảnh gốc đủ lớn. */
    private fun decode(bytes: ByteArray, size: Int): Bitmap? {
        val options = BitmapFactory.Options()
        options.inJustDecodeBounds = true
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
        var sample = 1
        while (
            minOf(options.outWidth, options.outHeight) / (sample * 2) >= size ||
            options.outWidth.toLong() * options.outHeight / (sample * sample) > MAX_PIXELS
        ) sample *= 2
        options.inJustDecodeBounds = false
        options.inSampleSize = sample
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
    }

    private fun onUi(action: () -> Unit) = runOnUiThread {
        if (!isDestroyed) action()
    }

    private fun urlInput(): EditText = findViewById(R.id.url)
    private fun radio(id: Int): RadioButton = findViewById(id)
    private fun click(id: Int, action: () -> Unit) = findViewById<View>(id).setOnClickListener { action() }
    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()

    private companion object {
        const val PREVIEW_PX = 400
        const val THUMB_PX = 160
        const val UPLOAD_PX = 512
        const val CROP_PX = 1024          // nét hơn ảnh tải lên để còn phóng to khi cắt
        const val MAX_PIXELS = 12_000_000L
        const val PUBLIC_NOTICE = "Discord chỉ hiện ảnh có link công khai nên ảnh sẽ được đưa lên catbox.moe " +
            "(hoặc x0.at). Ai có link đều xem được và bạn không tự xoá được, đừng dùng ảnh riêng tư."
        const val MAX_GIF_BYTES = 8 * 1024 * 1024
        const val REQUEST_IMAGE = 20
    }
}
