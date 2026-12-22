package com.gonzacass.lapicleaner

import android.Manifest
import android.app.Activity
import android.app.ActivityManager
import android.app.AppOpsManager
import android.app.usage.StorageStatsManager
import android.app.usage.UsageStatsManager
import android.content.ContentUris
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.database.DatabaseErrorHandler
import android.database.sqlite.SQLiteDatabase
import android.graphics.Bitmap
import android.graphics.Canvas
import android.net.Uri
import android.os.BatteryManager
import android.os.Build
import android.os.Environment
import android.os.Process
import android.os.SystemClock
import android.os.storage.StorageManager
import android.provider.MediaStore
import android.provider.Settings
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

class Commands(private val activity: Activity, private val onCache: (JSONObject) -> Unit) {
    companion object {
        private const val RELEASES = "https://github.com/GonzaCass/LapiCleaner/releases/latest"
        private const val RELEASES_API = "https://api.github.com/repos/GonzaCass/LapiCleaner/releases/latest"
    }

    private val pm = activity.packageManager
    private val storage = Storage(Environment.getExternalStorageDirectory())
    private val self = Uri.parse("package:${activity.packageName}")

    fun run(cmd: String, args: JSONObject): Any = when (cmd) {
        "Overview" -> overview()
        "RequestFiles" -> requestFiles()
        "RequestUsage" -> open(Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS, self), Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS))
        "JunkScan" -> { needFiles(); JSONArray(storage.scanJunk().map { g -> JSONObject().put("key", g.key).put("bytes", g.bytes).put("count", g.items.size).put("samples", items(g.items.take(40))) }) }
        "JunkClean" -> { needFiles(); deleted(storage.cleanJunk(args.getJSONArray("keys").strings().toSet())) }
        "Databases" -> { needFiles(); items(storage.scanDatabases()) }
        "CompactDatabases" -> { needFiles(); deleted(storage.compactDatabases(::vacuum)) }
        "StorageReport" -> { needFiles(); storage.report().let { r ->
            JSONObject().put("total", r.total).put("files", r.files).put("folders", items(r.folders)).put("largest", items(r.largest))
                .put("categories", JSONArray(r.categories.map { JSONObject().put("name", it.name).put("bytes", it.bytes).put("files", it.files) }))
        } }
        "Duplicates" -> { needFiles(); JSONArray(storage.duplicates().map { JSONObject().put("size", it.size).put("paths", JSONArray(it.paths)) }) }
        "DeleteFiles" -> { needFiles(); val paths = args.getJSONArray("paths").strings(); deleted(storage.delete(paths)).also { forget(paths) } }
        "OpenFile" -> openFile(args.getString("path"))
        "Apps" -> apps()
        "Uninstall" -> open(Intent(Intent.ACTION_DELETE, Uri.parse("package:${args.getString("package")}")))
        "AppInfo" -> open(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${args.getString("package")}")))
        "CacheApps" -> cacheApps()
        "ClearCache" -> clearCache(args.getJSONArray("packages").strings().toSet())
        "CacheServiceOn" -> open(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
        "CacheServiceOff" -> { CacheService.instance?.turnOff(); true }
        "CheckForUpdates" -> checkForUpdates()
        "OpenReleases" -> open(Intent(Intent.ACTION_VIEW, Uri.parse(RELEASES)))
        else -> error("Comando desconocido.")
    }

    // ---------- Teléfono ----------
    private fun overview(): JSONObject {
        val stats = activity.getSystemService(StorageStatsManager::class.java)
        val memory = ActivityManager.MemoryInfo().also { activity.getSystemService(ActivityManager::class.java).getMemoryInfo(it) }
        val battery = activity.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        fun b(key: String) = battery?.getIntExtra(key, -1) ?: -1
        return JSONObject()
            .put("model", "${Build.MANUFACTURER.replaceFirstChar(Char::uppercase)} ${Build.MODEL}").put("android", Build.VERSION.RELEASE)
            .put("storageTotal", stats.getTotalBytes(StorageManager.UUID_DEFAULT)).put("storageFree", stats.getFreeBytes(StorageManager.UUID_DEFAULT))
            .put("ramTotal", memory.totalMem).put("ramFree", memory.availMem).put("uptime", SystemClock.elapsedRealtime() / 1000)
            .put("battery", if (b(BatteryManager.EXTRA_SCALE) > 0) b(BatteryManager.EXTRA_LEVEL) * 100 / b(BatteryManager.EXTRA_SCALE) else -1)
            .put("batteryTemp", b(BatteryManager.EXTRA_TEMPERATURE) / 10.0)
            .put("charging", b(BatteryManager.EXTRA_PLUGGED) > 0).put("batteryHealth", b(BatteryManager.EXTRA_HEALTH))
            .put("files", hasFiles()).put("usage", hasUsage()).put("cacheService", CacheService.instance != null).put("version", BuildConfig.VERSION_NAME)
            .put("cache", if (hasUsage()) runCatching { stats.queryStatsForUser(StorageManager.UUID_DEFAULT, Process.myUserHandle()).cacheBytes }.getOrNull() ?: JSONObject.NULL else JSONObject.NULL)
    }

    // ---------- Permisos ----------
    private fun hasFiles() = if (Build.VERSION.SDK_INT >= 30) Environment.isExternalStorageManager()
        else activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED

    private fun hasUsage(): Boolean {
        val ops = activity.getSystemService(AppOpsManager::class.java)
        @Suppress("DEPRECATION")
        return ops.checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), activity.packageName) == AppOpsManager.MODE_ALLOWED
    }
    private fun needFiles() = check(hasFiles()) { "Falta el permiso para acceder a los archivos." }

    private fun requestFiles(): Boolean {
        if (Build.VERSION.SDK_INT >= 30) return open(Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, self), Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
        activity.runOnUiThread { activity.requestPermissions(arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE), 2) }
        return true
    }

    /** Abre la primera pantalla que exista: algunos fabricantes sacan las específicas. */
    private fun open(vararg intents: Intent): Boolean {
        for (intent in intents) if (runCatching { activity.startActivity(intent) }.isSuccess) return true
        error("Este teléfono no tiene esa pantalla.")
    }

    // ---------- Caché ----------
    private fun cacheOf(name: String): Long = runCatching {
        activity.getSystemService(StorageStatsManager::class.java).queryStatsForPackage(StorageManager.UUID_DEFAULT, name, Process.myUserHandle()).cacheBytes
    }.getOrDefault(0)

    private fun cacheApps(): JSONArray {
        check(hasUsage()) { "Falta el permiso de acceso a datos de uso." }
        return JSONArray(pm.getInstalledApplications(0).filter { it.packageName != activity.packageName }
            .map { it to cacheOf(it.packageName) }.filter { it.second >= 512 * 1024 }.sortedByDescending { it.second }
            .map { (app, cache) -> JSONObject().put("package", app.packageName).put("name", app.loadLabel(pm).toString()).put("cache", cache) })
    }

    private fun clearCache(names: Set<String>): Boolean {
        val service = checkNotNull(CacheService.instance) { "Activá el permiso de accesibilidad de LapiCleaner." }
        val apps = pm.getInstalledApplications(0).filter { it.packageName in names }.map { it.packageName to it.loadLabel(pm).toString() }
        check(apps.isNotEmpty()) { "Elegí al menos una app." }
        val before = apps.associate { it.first to cacheOf(it.first) }
        service.clear(apps) { result ->
            // Se mide de verdad: lo que cuenta es cuánto bajó, no cuántos botones se tocaron.
            val freed = before.entries.sumOf { (name, bytes) -> (bytes - cacheOf(name)).coerceAtLeast(0) }
            onCache(JSONObject().put("bytes", freed).put("count", result.done).put("failed", result.failed).put("stopped", result.stopped))
        }
        return true
    }

    // ---------- Apps ----------
    private fun apps(): JSONArray {
        val usage = hasUsage()
        val stats = activity.getSystemService(StorageStatsManager::class.java)
        val now = System.currentTimeMillis()
        val used = if (usage) activity.getSystemService(UsageStatsManager::class.java).queryAndAggregateUsageStats(now - 730L * 86_400_000, now) else emptyMap()
        return JSONArray(pm.getInstalledApplications(0).filter { it.packageName != activity.packageName }.mapNotNull { app ->
            val system = app.flags and ApplicationInfo.FLAG_SYSTEM != 0
            if (system && pm.getLaunchIntentForPackage(app.packageName) == null) return@mapNotNull null
            val size = if (usage) runCatching { stats.queryStatsForPackage(app.storageUuid, app.packageName, Process.myUserHandle()) }.getOrNull() else null
            JSONObject().put("package", app.packageName).put("name", app.loadLabel(pm).toString()).put("system", system)
                .put("size", size?.let { it.appBytes + it.dataBytes } ?: 0L).put("cache", size?.cacheBytes ?: 0L)
                .put("lastUsed", used[app.packageName]?.lastTimeUsed?.takeIf { it > 0 } ?: JSONObject.NULL)
        })
    }

    fun icon(packageName: String): ByteArray? = runCatching {
        val drawable = pm.getApplicationIcon(packageName)
        val bitmap = Bitmap.createBitmap(96, 96, Bitmap.Config.ARGB_8888)
        drawable.setBounds(0, 0, 96, 96); drawable.draw(Canvas(bitmap))
        ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }.getOrNull()

    // ---------- Archivos ----------
    private fun openFile(path: String): Boolean {
        check(storage.isListed(path)) { "Ese archivo no está en la lista." }
        val files = MediaStore.Files.getContentUri("external")
        @Suppress("DEPRECATION")
        val uri = activity.contentResolver.query(files, arrayOf(MediaStore.Files.FileColumns._ID, MediaStore.Files.FileColumns.MIME_TYPE), "${MediaStore.Files.FileColumns.DATA}=?", arrayOf(path), null)
            ?.use { if (it.moveToFirst()) ContentUris.withAppendedId(files, it.getLong(0)) to it.getString(1) else null } ?: error("Android todavía no registró este archivo.")
        val view = Intent(Intent.ACTION_VIEW).setDataAndType(uri.first, uri.second ?: "*/*").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        check(runCatching { activity.startActivity(view) }.isSuccess) { "No hay una app para abrir este archivo." }
        return true
    }

    /** Sin el manejador propio, Android borra la base si la encuentra dañada; sin NO_LOCALIZED_COLLATORS le agrega una tabla. */
    private fun vacuum(file: File) {
        val keep = DatabaseErrorHandler { error("La base está dañada.") }
        SQLiteDatabase.openDatabase(file.path, null, SQLiteDatabase.OPEN_READWRITE or SQLiteDatabase.NO_LOCALIZED_COLLATORS, keep).use { db ->
            db.rawQuery("PRAGMA quick_check(1)", null).use { check(it.moveToFirst() && it.getString(0) == "ok") { "La base está dañada." } }
            db.execSQL("VACUUM")
        }
    }

    /** Saca lo borrado de la galería. */
    private fun forget(paths: List<String>) = android.media.MediaScannerConnection.scanFile(activity, paths.filter { !File(it).exists() }.toTypedArray(), null, null)

    private fun items(list: List<Item>) = JSONArray(list.map { JSONObject().put("path", it.path).put("bytes", it.bytes) })
    private fun deleted(d: Deleted) = JSONObject().put("count", d.count).put("bytes", d.bytes).put("failed", d.failed)
    private fun JSONArray.strings() = (0 until length()).map(::getString)

    // ---------- Actualizaciones ----------
    private fun checkForUpdates(): JSONObject {
        val connection = URL(RELEASES_API).openConnection() as HttpURLConnection
        connection.connectTimeout = 8000; connection.readTimeout = 8000
        connection.setRequestProperty("User-Agent", "LapiCleaner")
        val release = try { JSONObject(connection.inputStream.bufferedReader().use { it.readText() }) } finally { connection.disconnect() }
        val latest = release.getString("tag_name").removePrefix("v")
        val assets = release.getJSONArray("assets")
        val apk = (0 until assets.length()).any { assets.getJSONObject(it).getString("name").endsWith(".apk") }
        fun code(v: String) = v.split(".").map { it.toIntOrNull() ?: 0 }.let { (it.getOrElse(0) { 0 } * 10000) + (it.getOrElse(1) { 0 } * 100) + it.getOrElse(2) { 0 } }
        return JSONObject().put("latest", latest).put("available", apk && code(latest) > code(BuildConfig.VERSION_NAME))
    }
}
