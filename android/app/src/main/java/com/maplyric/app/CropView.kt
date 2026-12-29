package com.maplyric.app

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import com.maplyric.app.core.CropFrame
import com.maplyric.app.core.tr

/** Khung cắt vuông: kéo để dời ảnh, chụm hai ngón để phóng to. */
@SuppressLint("ViewConstructor")
class CropView(context: Context, private val image: Bitmap, private val maxSide: Int) : View(context) {
    private val frame = CropFrame(image.width, image.height)
    private val matrix = Matrix()
    private val picture = Paint(Paint.FILTER_BITMAP_FLAG)
    private val lines = Paint().apply {
        color = 0x99FFFFFF.toInt()
        strokeWidth = resources.displayMetrics.density
    }
    private var lastX = 0f
    private var lastY = 0f

    private val pinch = ScaleGestureDetector(
        context,
        object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
            override fun onScale(detector: ScaleGestureDetector): Boolean {
                frame.zoom(detector.scaleFactor, detector.focusX, detector.focusY)
                invalidate()
                return true
            }
        },
    )

    init {
        contentDescription = tr("Khung cắt ảnh", "Crop frame")
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val side = if (MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED) maxSide else minOf(width, maxSide)
        setMeasuredDimension(side, side)
    }

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        if (width > 0) frame.fit(width.toFloat())
    }

    override fun onDraw(canvas: Canvas) {
        matrix.setScale(frame.scale, frame.scale)
        matrix.postTranslate(frame.x, frame.y)
        canvas.save()
        canvas.clipRect(0, 0, width, height)
        canvas.drawBitmap(image, matrix, picture)
        canvas.restore()
        val side = width.toFloat()
        for (step in 1..2) {
            canvas.drawLine(side * step / 3, 0f, side * step / 3, side, lines)
            canvas.drawLine(0f, side * step / 3, side, side * step / 3, lines)
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        pinch.onTouchEvent(event)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                parent?.requestDisallowInterceptTouchEvent(true) // đừng để hộp thoại cuộn theo
                lastX = event.x
                lastY = event.y
            }
            MotionEvent.ACTION_MOVE -> {
                if (event.pointerCount == 1 && !pinch.isInProgress) {
                    frame.drag(event.x - lastX, event.y - lastY)
                    invalidate()
                }
                lastX = event.x
                lastY = event.y
            }
            MotionEvent.ACTION_POINTER_UP -> {
                // ngón còn lại tiếp tục kéo, tránh ảnh bị giật
                val remaining = if (event.actionIndex == 0) 1 else 0
                lastX = event.getX(remaining)
                lastY = event.getY(remaining)
            }
        }
        return true
    }

    /** Vùng trong khung tính theo điểm ảnh của một bản khác cỡ, rộng [width]: trái, trên, cạnh. */
    fun selection(width: Int): IntArray {
        val scale = width.toDouble() / image.width
        return IntArray(3) { (frame.selection()[it] * scale).toInt() }
    }

    /** Ảnh vuông [size] x [size] đúng như trong khung. */
    fun crop(size: Int): Bitmap {
        val (left, top, side) = frame.selection()
        val result = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        result.setHasAlpha(image.hasAlpha())
        Canvas(result).drawBitmap(image, Rect(left, top, left + side, top + side), Rect(0, 0, size, size), picture)
        return result
    }
}
