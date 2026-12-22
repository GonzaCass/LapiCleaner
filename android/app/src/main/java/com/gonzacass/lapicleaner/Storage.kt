package com.gonzacass.lapicleaner

import java.io.File
import java.io.RandomAccessFile
import java.security.MessageDigest

data class Item(val path: String, val bytes: Long)
data class JunkGroup(val key: String, val items: List<Item>) { val bytes = items.sumOf { it.bytes } }
data class Usage(val name: String, val bytes: Long, val files: Int)
data class Report(val total: Long, val files: Int, val categories: List<Usage>, val folders: List<Item>, val largest: List<Item>)
data class DuplicateGroup(val size: Long, val paths: List<String>)
data class Deleted(val count: Int, val bytes: Long, val failed: Int)

/** Todo lo que mira o borra archivos. No depende de Android, así se prueba con carpetas de mentira. */
class Storage(private val root: File, private val now: () -> Long = System::currentTimeMillis) {
    private companion object {
        const val DAY = 86_400_000L
        const val HOUR = 3_600_000L
        val DATABASES = setOf("db", "db3", "sqlite", "sqlite3")
        val TEMP = setOf("tmp", "temp", "log")
        val PARTIAL = setOf("crdownload", "part", "partial", "opdownload")
        val KINDS = mapOf(
            "Fotos" to setOf("jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "bmp", "dng", "raw", "svg"),
            "Videos" to setOf("mp4", "mkv", "mov", "avi", "webm", "3gp", "m4v", "ts"),
            "Audio" to setOf("mp3", "m4a", "flac", "wav", "ogg", "opus", "aac", "amr"),
            "Documentos" to setOf("pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "csv", "epub", "odt"),
            "Comprimidos y APK" to setOf("zip", "rar", "7z", "tar", "gz", "apk", "apks", "xapk", "obb", "iso"),
        )
    }

    // Solo se puede borrar lo que mostró la última revisión: la interfaz nunca manda rutas sueltas a ciegas.
    @Volatile private var junk = emptyList<JunkGroup>()
    @Volatile private var listed = emptySet<String>()

    @Volatile private var databases = emptyList<Item>()

    /** Bases SQLite con espacio desperdiciado. Se saltean las que una app usó recién o tiene a medio escribir. */
    fun scanDatabases(): List<Item> {
        val found = ArrayList<Item>()
        walk(root) { file ->
            if (file.name.substringAfterLast('.', "").lowercase() !in DATABASES || !idle(file)) return@walk
            val free = freeBytes(file)
            if (free > 0) found += Item(file.path, free)
        }
        databases = found.sortedByDescending { it.bytes }
        return databases
    }

    private fun idle(file: File) = now() - file.lastModified() > HOUR &&
        listOf("-wal", "-journal").all { File(file.path + it).length() == 0L } && !File(file.path + "-shm").exists()

    /** El encabezado de SQLite dice cuántas páginas quedaron libres; compactar devuelve ese espacio. */
    private fun freeBytes(file: File): Long = runCatching {
        RandomAccessFile(file, "r").use { input ->
            val magic = ByteArray(16).also(input::readFully)
            if (!magic.contentEquals("SQLite format 3\u0000".toByteArray())) return 0
            val page = input.readUnsignedShort().let { if (it == 1) 65536 else it }
            input.seek(36)
            (input.readInt().toLong() and 0xffffffffL) * page
        }
    }.getOrDefault(0)

    /** [vacuum] compacta una base y tira error si no puede; SQLite deja el archivo como estaba en ese caso. */
    fun compactDatabases(vacuum: (File) -> Unit): Deleted {
        var count = 0; var bytes = 0L; var failed = 0
        for (item in databases) {
            val file = File(item.path)
            if (!file.isFile) continue
            val before = file.length()
            if (!idle(file)) { failed++; continue }
            val ok = runCatching { vacuum(file) }.isSuccess
            // Android deja un diario vacío al lado; idle() ya comprobó que no había nada pendiente.
            File(file.path + "-journal").let { if (it.length() == 0L) it.delete() }
            if (ok) { count++; bytes += (before - file.length()).coerceAtLeast(0) } else failed++
        }
        databases = emptyList()
        return Deleted(count, bytes, failed)
    }

    /** Android/data y Android/obb son privadas de cada app: el sistema no deja leerlas. */
    private fun skip(dir: File) = dir.parentFile?.let { it.name == "Android" && it.parentFile == root } == true && dir.name != "media"

    private fun walk(dir: File, visit: (File) -> Unit) {
        for (child in dir.listFiles() ?: return) {
            if (child.isDirectory) { if (!skip(child)) walk(child, visit) } else visit(child)
        }
    }

    fun scanJunk(): List<JunkGroup> {
        val groups = linkedMapOf<String, MutableList<Item>>()
        listOf("temp", "thumbs", "statuses", "empty", "apk", "trash").forEach { groups[it] = mutableListOf() }
        walk(root) { file ->
            val name = file.name.lowercase()
            val ext = name.substringAfterLast('.', "")
            val age = now() - file.lastModified()
            val parents = generateSequence(file.parentFile) { it.parentFile }.takeWhile { it != root }.map { it.name }
            val key = when {
                name.startsWith(".trashed-") -> "trash"
                // .nomedia y .database_uuid son del sistema.
                ".thumbnails" in parents && !name.startsWith(".") -> "thumbs"
                ".Statuses" in parents && !name.startsWith(".") -> "statuses"
                ext in PARTIAL && age > 3 * DAY -> "temp"
                ext in TEMP && age > DAY -> "temp"
                ext == "apk" -> "apk"
                else -> null
            }
            if (key != null) groups.getValue(key) += Item(file.path, file.length())
        }
        emptyDirs(root, 0, groups.getValue("empty"))
        junk = groups.map { (key, items) -> JunkGroup(key, items.sortedByDescending { it.bytes }) }
        return junk
    }

    /** Junta la carpeta vacía más alta de cada rama. Las carpetas principales (DCIM, Download…) no se tocan. */
    private fun emptyDirs(dir: File, depth: Int, out: MutableList<Item>): Boolean {
        val children = dir.listFiles() ?: return false
        if (dir.name == "Android" && depth == 1) return false
        val found = mutableListOf<Item>()
        var empty = true
        for (child in children) if (!child.isDirectory || !emptyDirs(child, depth + 1, found)) empty = false
        if (empty && depth >= 2) { out += Item(dir.path, 0); return true }
        out += found
        return false
    }

    fun cleanJunk(keys: Set<String>): Deleted {
        var count = 0; var bytes = 0L; var failed = 0
        for (group in junk.filter { it.key in keys }) for (item in group.items) {
            val file = File(item.path)
            if (!file.exists()) continue
            val size = if (file.isFile) file.length() else 0
            if (if (group.key == "empty") deleteEmpty(file) else file.isFile && file.delete()) { count++; bytes += size } else failed++
        }
        junk = emptyList()
        return Deleted(count, bytes, failed)
    }

    /** File.delete() falla si la carpeta tiene algo, así que nunca se lleva un archivo creado después de revisar. */
    private fun deleteEmpty(dir: File): Boolean {
        dir.listFiles()?.filter { it.isDirectory }?.forEach { deleteEmpty(it) }
        return dir.isDirectory && dir.delete()
    }

    fun report(): Report {
        val sizes = HashMap<String, Pair<Long, Int>>()
        val folders = HashMap<File, Long>()
        val all = ArrayList<Item>()
        walk(root) { file ->
            val size = file.length()
            val ext = file.name.substringAfterLast('.', "").lowercase()
            val kind = KINDS.entries.firstOrNull { ext in it.value }?.key ?: "Otros"
            val (b, n) = sizes[kind] ?: (0L to 0)
            sizes[kind] = b + size to n + 1
            file.parentFile?.let { if (it != root) folders.merge(it, size, Long::plus) }
            all += Item(file.path, size)
        }
        val largest = all.filter { it.bytes >= 1024 * 1024 }.sortedByDescending { it.bytes }.take(60)
        listed = listed + largest.map { it.path }
        return Report(
            all.sumOf { it.bytes }, all.size,
            sizes.map { (k, v) -> Usage(k, v.first, v.second) }.sortedByDescending { it.bytes },
            folders.map { Item(it.key.path, it.value) }.sortedByDescending { it.bytes }.take(12), largest,
        )
    }

    fun duplicates(minBytes: Long = 100 * 1024): List<DuplicateGroup> {
        val files = ArrayList<File>()
        walk(root) { if (it.length() >= minBytes) files += it }
        val groups = files.groupBy { it.length() }.values.filter { it.size > 1 }
            .flatMap { same -> same.groupBy { hash(it, quick = true) }.filter { it.key != null && it.value.size > 1 }.values }
            .flatMap { same -> same.groupBy { hash(it, quick = false) }.filter { it.key != null && it.value.size > 1 }.values }
            .map { same -> DuplicateGroup(same[0].length(), same.sortedBy { it.lastModified() }.map { it.path }) }
            .sortedByDescending { it.size * (it.paths.size - 1) }.take(200)
        listed = listed + groups.flatMap { it.paths }
        return groups
    }

    private fun hash(file: File, quick: Boolean): String? = runCatching {
        val digest = MessageDigest.getInstance("SHA-256")
        RandomAccessFile(file, "r").use { input ->
            val buffer = ByteArray(if (quick) 16 * 1024 else 256 * 1024)
            if (quick) {
                digest.update(buffer, 0, input.read(buffer).coerceAtLeast(0))
                input.seek((file.length() - buffer.size).coerceAtLeast(0))
                digest.update(buffer, 0, input.read(buffer).coerceAtLeast(0))
            } else while (true) { val n = input.read(buffer); if (n < 0) break; digest.update(buffer, 0, n) }
        }
        digest.digest().joinToString("") { "%02x".format(it) }
    }.getOrNull()

    fun isListed(path: String) = path in listed

    fun delete(paths: List<String>): Deleted {
        var count = 0; var bytes = 0L; var failed = 0
        for (path in paths) {
            val file = File(path)
            val size = file.length()
            if (path in listed && file.isFile && file.delete()) { count++; bytes += size } else failed++
        }
        listed = listed - paths.toSet()
        return Deleted(count, bytes, failed)
    }
}
