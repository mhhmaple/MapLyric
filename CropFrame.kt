package com.maplyric.app.core

/**
 * Phép tính cho khung cắt vuông: ảnh được kéo và phóng to phía sau một khung cố định,
 * luôn phủ kín khung. Toạ độ tính theo điểm ảnh của khung.
 */
class CropFrame(private val imageWidth: Int, private val imageHeight: Int) {
    private var frame = 1f
    var scale = 1f
        private set
    var x = 0f          // góc trên trái của ảnh
        private set
    var y = 0f
        private set

    private val minScale get() = frame / minOf(imageWidth, imageHeight)

    /** Đặt lại: thấy nhiều nhất có thể, canh giữa. */
    fun fit(frameSize: Float) {
        frame = frameSize
        scale = minScale
        x = (frame - imageWidth * scale) / 2
        y = (frame - imageHeight * scale) / 2
    }

    fun drag(dx: Float, dy: Float) {
        x += dx
        y += dy
        clamp()
    }

    /** Phóng quanh điểm (focusX, focusY) để chỗ giữa hai ngón tay đứng yên. */
    fun zoom(factor: Float, focusX: Float, focusY: Float) {
        val next = (scale * factor).coerceIn(minScale, minScale * MAX_ZOOM)
        val ratio = next / scale
        x = focusX - (focusX - x) * ratio
        y = focusY - (focusY - y) * ratio
        scale = next
        clamp()
    }

    private fun clamp() {
        x = x.coerceIn(minOf(0f, frame - imageWidth * scale), 0f)
        y = y.coerceIn(minOf(0f, frame - imageHeight * scale), 0f)
    }

    /** Vùng ảnh nằm trong khung: trái, trên, cạnh (điểm ảnh của ảnh gốc). */
    fun selection(): IntArray {
        val side = Math.round(frame / scale).coerceIn(1, minOf(imageWidth, imageHeight))
        val left = Math.round(-x / scale).coerceIn(0, imageWidth - side)
        val top = Math.round(-y / scale).coerceIn(0, imageHeight - side)
        return intArrayOf(left, top, side)
    }

    private companion object {
        const val MAX_ZOOM = 6f
    }
}
