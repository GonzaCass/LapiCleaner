package com.gonzacass.lapicleaner

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.util.concurrent.Executors

/** Ventana con la interfaz React (web/src/mobile). Habla con Kotlin por el mismo protocolo que la app de Windows. */
class MainActivity : Activity() {
    private companion object { const val ORIGIN = "https://lapicleaner.localhost/" }

    private lateinit var web: WebView
    private val commands by lazy { Commands(this) { js("window.__lapiCacheCleared && window.__lapiCacheCleared($it)") } }
    private val pool = Executors.newFixedThreadPool(3)

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        web = WebView(this)
        web.setBackgroundColor(getColor(R.color.bg))
        web.settings.apply { javaScriptEnabled = true; domStorageEnabled = true; allowFileAccess = false; allowContentAccess = false }
        web.overScrollMode = WebView.OVER_SCROLL_NEVER
        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        web.webViewClient = object : WebViewClient() {
            // La página es solo la que viene en el APK; cualquier otra dirección se ignora.
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = !request.url.toString().startsWith(ORIGIN)
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest) = serve(request.url.toString())
        }
        web.addJavascriptInterface(this, "ipc")
        setContentView(web)
        web.loadUrl(ORIGIN)
    }

    private fun serve(url: String): WebResourceResponse {
        val path = url.removePrefix(ORIGIN).substringBefore('?')
        if (!url.startsWith(ORIGIN)) return notFound()
        if (path.startsWith("icon/")) return commands.icon(path.removePrefix("icon/"))?.let { WebResourceResponse("image/png", null, ByteArrayInputStream(it)) } ?: notFound()
        val file = path.ifEmpty { "index.html" }
        val mime = when (file.substringAfterLast('.')) { "html" -> "text/html"; "js" -> "application/javascript"; "css" -> "text/css"; else -> return notFound() }
        return runCatching { WebResourceResponse(mime, "utf-8", assets.open("ui/$file")) }.getOrElse { notFound() }
    }
    private fun notFound() = WebResourceResponse("text/plain", "utf-8", 404, "Not Found", emptyMap(), ByteArrayInputStream(ByteArray(0)))

    @JavascriptInterface
    fun postMessage(raw: String) {
        pool.execute {
            val message = JSONObject(raw)
            val reply = JSONObject().put("id", message.getInt("id"))
            try {
                reply.put("ok", true).put("data", commands.run(message.getString("cmd"), message.optJSONObject("payload") ?: JSONObject()))
            } catch (e: Exception) {
                reply.put("ok", false).put("error", e.message ?: "No se pudo completar.")
            }
            js("window.__lapiReceive($reply)")
        }
    }

    private fun js(code: String) = runOnUiThread { if (!isDestroyed) web.evaluateJavascript(code, null) }

    override fun onResume() { super.onResume(); js("window.__lapiResume && window.__lapiResume()") }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        web.evaluateJavascript("window.__lapiBack ? window.__lapiBack() : false") { if (it != "true") finish() }
    }

    override fun onDestroy() { pool.shutdown(); web.destroy(); super.onDestroy() }
}
