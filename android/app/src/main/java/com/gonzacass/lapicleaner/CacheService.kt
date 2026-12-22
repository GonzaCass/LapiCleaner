package com.gonzacass.lapicleaner

import android.accessibilityservice.AccessibilityService
import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView

/** Textos exactos de los únicos dos botones que se pueden tocar. El idioma sale de los propios Ajustes del teléfono. */
class Labels(private val clear: Set<String>, private val storage: Set<String>) {
    fun isClear(text: CharSequence?) = norm(text) in clear
    fun isStorage(text: CharSequence?) = norm(text) in storage

    companion object {
        private val CLEAR = listOf("clear cache", "borrar caché", "borrar memoria caché", "eliminar caché", "vaciar caché", "limpiar caché", "limpar cache")
        private val STORAGE = listOf("storage", "storage & cache", "storage usage", "almacenamiento", "almacenamiento y caché", "uso de almacenamiento", "uso del almacenamiento", "armazenamento", "armazenamento e cache")
        fun norm(text: CharSequence?) = text?.toString()?.trim()?.lowercase().orEmpty()
        fun of(clear: List<String>, storage: List<String>) = Labels((CLEAR + clear.map(::norm)).filter { it.isNotEmpty() }.toSet(), (STORAGE + storage.map(::norm)).filter { it.isNotEmpty() }.toSet())

        @SuppressLint("DiscouragedApi")
        fun read(context: Context): Labels {
            val res = runCatching { context.packageManager.getResourcesForApplication(SETTINGS) }.getOrNull()
            fun text(vararg names: String) = names.mapNotNull { name -> res?.getIdentifier(name, "string", SETTINGS)?.takeIf { it != 0 }?.let { runCatching { res.getString(it) }.getOrNull() } }
            return of(text("clear_cache_btn_text"), text("storage_settings_for_app", "storage_label"))
        }
        const val SETTINGS = "com.android.settings"
    }
}

/**
 * Vacía la caché app por app desde los Ajustes: Android no le da a ninguna app otra forma de hacerlo sin root.
 * Solo actúa mientras corre una limpieza pedida desde LapiCleaner, y solo sobre la pantalla de Ajustes.
 */
class CacheService : AccessibilityService() {
    data class Result(val done: Int, val failed: Int, val stopped: Boolean)

    companion object {
        @Volatile var instance: CacheService? = null
            private set
        private const val TICK = 150L
        private const val LIMIT = 9000L
    }

    private val handler = Handler(Looper.getMainLooper())
    private lateinit var labels: Labels
    private var queue = emptyList<Pair<String, String>>()
    private var finish: ((Result) -> Unit)? = null
    private var index = 0
    private var done = 0
    private var failed = 0
    private var started = 0L
    private var seen = 0L
    private var clicked = 0L
    private var moved = 0L
    private var overlay: View? = null
    private var status: TextView? = null
    private var settings = Labels.SETTINGS

    override fun onServiceConnected() { instance = this }
    override fun onUnbind(intent: Intent?): Boolean { stop(); instance = null; return super.onUnbind(intent) }
    override fun onInterrupt() = Unit
    override fun onAccessibilityEvent(event: AccessibilityEvent?) = Unit

    fun turnOff() { stop(); instance = null; disableSelf() }

    /** [apps] son pares de paquete y nombre. */
    fun clear(apps: List<Pair<String, String>>, onFinish: (Result) -> Unit) = handler.post {
        if (finish != null) return@post
        labels = Labels.read(this)
        settings = details("").resolveActivity(packageManager)?.packageName ?: Labels.SETTINGS
        queue = apps; finish = onFinish; index = 0; done = 0; failed = 0
        showOverlay()
        openCurrent()
    }

    private fun details(name: String) = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$name"))
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK or Intent.FLAG_ACTIVITY_NO_ANIMATION or Intent.FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS)

    private fun openCurrent() {
        val (name, label) = queue.getOrNull(index) ?: return end(false)
        status?.text = "Vaciando caché: ${index + 1} de ${queue.size}\n$label"
        started = SystemClock.uptimeMillis(); seen = 0; clicked = 0; moved = started
        if (runCatching { startActivity(details(name)) }.isFailure) return next(false)
        // Pausa para no tocar la pantalla de la app anterior mientras abre la nueva.
        handler.postDelayed(::tick, 700)
    }

    private fun next(ok: Boolean) { if (ok) done++ else failed++; index++; openCurrent() }

    private fun tick() {
        if (finish == null) return
        val now = SystemClock.uptimeMillis()
        if (now - started > LIMIT) return next(false)
        val root = rootInActiveWindow
        if (root != null && root.packageName?.toString() == settings) {
            val button = find(root) { labels.isClear(it.text) }
            when {
                clicked > 0 -> if (button?.let(::usable) == false || now - clicked > 2000) return next(true)
                button != null -> {
                    if (seen == 0L) seen = now
                    if (usable(button)) { if (target(button)?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true) clicked = now }
                    // Aparece apagado mientras calcula el tamaño; si sigue así, no había nada para borrar.
                    else if (now - seen > 2500) return next(true)
                }
                now - moved > 500 -> {
                    moved = now
                    val entry = find(root) { labels.isStorage(it.text) && target(it) != null }
                    if (entry != null) { target(entry)?.performAction(AccessibilityNodeInfo.ACTION_CLICK); moved = now + 700 }
                    else find(root) { it.isScrollable }?.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)
                }
            }
        }
        handler.postDelayed(::tick, TICK)
    }

    private fun usable(node: AccessibilityNodeInfo) = node.isEnabled && target(node)?.isEnabled == true
    private fun target(node: AccessibilityNodeInfo): AccessibilityNodeInfo? = generateSequence(node) { it.parent }.take(5).firstOrNull { it.isClickable }
    private fun find(node: AccessibilityNodeInfo?, match: (AccessibilityNodeInfo) -> Boolean): AccessibilityNodeInfo? {
        if (node == null) return null
        if (node.isVisibleToUser && match(node)) return node
        for (i in 0 until node.childCount) find(node.getChild(i), match)?.let { return it }
        return null
    }

    fun stop() { if (finish != null) end(true) }

    private fun end(stopped: Boolean) {
        handler.removeCallbacksAndMessages(null)
        overlay?.let { runCatching { getSystemService(WindowManager::class.java).removeView(it) } }
        overlay = null; status = null
        val callback = finish; finish = null
        goHome()
        // Si justo se estaba abriendo otra pantalla de Ajustes, esa queda arriba: se insiste una vez.
        handler.postDelayed({ if (finish == null && rootInActiveWindow?.packageName?.toString() == settings) goHome() }, 900)
        callback?.invoke(Result(done, failed, stopped))
    }

    private fun goHome() {
        runCatching { startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT or Intent.FLAG_ACTIVITY_SINGLE_TOP)) }
    }

    /** Cartel con el avance y el botón para frenar, siempre a la vista. */
    private fun showOverlay() {
        val dp = resources.displayMetrics.density
        fun px(v: Int) = (v * dp).toInt()
        val text = TextView(this).apply { setTextColor(Color.WHITE); textSize = 15f; maxLines = 3 }
        val stop = Button(this).apply { this.text = "Detener"; setOnClickListener { stop() } }
        val box = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL; setPadding(px(18), px(12), px(12), px(12))
            background = GradientDrawable().apply { setColor(Color.rgb(24, 24, 27)); cornerRadius = 18 * dp; setStroke(px(1), Color.rgb(139, 92, 246)) }
            addView(text, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)); addView(stop)
        }
        val params = WindowManager.LayoutParams(resources.displayMetrics.widthPixels - px(32), WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY, WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE, PixelFormat.TRANSLUCENT)
            .apply { gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL; y = px(40) }
        status = text
        overlay = box.takeIf { runCatching { getSystemService(WindowManager::class.java).addView(it, params) }.isSuccess }
    }
}
