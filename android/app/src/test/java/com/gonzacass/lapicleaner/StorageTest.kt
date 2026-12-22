package com.gonzacass.lapicleaner

import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class StorageTest {
    @get:Rule val tmp = TemporaryFolder()
    private val now = 1_800_000_000_000L
    private lateinit var root: File
    private lateinit var storage: Storage

    @Before fun setup() { root = tmp.root; storage = Storage(root) { now } }

    private fun file(path: String, bytes: Int = 10, days: Int = 30, fill: Byte = 1) = File(root, path).apply {
        parentFile!!.mkdirs(); writeBytes(ByteArray(bytes) { fill }); setLastModified(now - days * 86_400_000L)
    }
    private fun List<JunkGroup>.names(key: String) = first { it.key == key }.items.map { File(it.path).name }.toSet()

    @Test fun classifiesOnlyJunk() {
        file("Download/viejo.tmp"); file("Download/nuevo.tmp", days = 0)
        file("Download/bajando.crdownload", days = 1); file("Download/cortado.crdownload", days = 5)
        file("Download/app.apk"); file("DCIM/.thumbnails/1.jpg"); file("DCIM/.thumbnails/.nomedia"); file("DCIM/.thumbnails/.database_uuid"); file("DCIM/Camera/foto.jpg")
        file("DCIM/Camera/.trashed-1700-foto.jpg"); file("Android/media/com.whatsapp/WhatsApp/Media/.Statuses/e.mp4")
        file("Android/data/otra.app/cache/x.tmp"); file("Documents/informe.pdf")
        val r = storage.scanJunk()
        assertEquals(setOf("viejo.tmp", "cortado.crdownload"), r.names("temp"))
        assertEquals(setOf("app.apk"), r.names("apk")); assertEquals(setOf("1.jpg"), r.names("thumbs"))
        assertEquals(setOf(".trashed-1700-foto.jpg"), r.names("trash")); assertEquals(setOf("e.mp4"), r.names("statuses"))
    }

    @Test fun cleansOnlyChosenGroups() {
        val temp = file("Download/a.tmp", 500); val apk = file("Download/a.apk"); val photo = file("DCIM/Camera/a.jpg")
        storage.scanJunk()
        assertEquals(Deleted(1, 500, 0), storage.cleanJunk(setOf("temp")))
        assertFalse(temp.exists()); assertTrue(apk.exists()); assertTrue(photo.exists())
        assertEquals("sin revisar de nuevo no se borra nada", 0, storage.cleanJunk(setOf("apk")).count)
        assertTrue(apk.exists())
    }

    @Test fun emptyFoldersKeepMainOnesAndNewFiles() {
        File(root, "Download").mkdirs(); File(root, "Pictures/Vieja/Adentro").mkdirs(); File(root, "Music/Otra").mkdirs(); File(root, "Android/data/x").mkdirs()
        assertEquals(setOf("Vieja", "Otra"), storage.scanJunk().names("empty"))
        val late = file("Music/Otra/tema.mp3")
        val result = storage.cleanJunk(setOf("empty"))
        assertEquals(1, result.count); assertEquals(1, result.failed)
        assertTrue(late.exists()); assertFalse(File(root, "Pictures/Vieja").exists()); assertTrue(File(root, "Pictures").exists())
    }

    /** Encabezado SQLite: páginas de 4096 y [free] páginas libres. */
    private fun database(path: String, free: Int, days: Int = 30) = file(path, 4096 * 4, days).apply {
        val bytes = readBytes(); "SQLite format 3\u0000".toByteArray().copyInto(bytes)
        bytes[16] = 0x10; bytes[17] = 0; for (i in 0..3) bytes[36 + i] = (free shr (24 - 8 * i)).toByte()
        writeBytes(bytes); setLastModified(now - days * 86_400_000L)
    }

    @Test fun compactsOnlyIdleDatabasesWithFreeSpace() {
        database("App/notas.db", 3); file("App/notas.db-journal", 0); database("App/justa.db", 0); database("App/recien.db", 2, days = 0)
        database("App/abierta.db", 2); file("App/abierta.db-wal"); file("App/falsa.db", 5000)
        assertEquals(listOf("notas.db" to 3 * 4096L), storage.scanDatabases().map { File(it.path).name to it.bytes })
        val touched = mutableListOf<String>()
        assertEquals(Deleted(1, 4096, 0), storage.compactDatabases { touched += it.name; it.writeBytes(it.readBytes().copyOf(4096 * 3)) })
        assertEquals(listOf("notas.db"), touched)
        assertEquals("sin revisar de nuevo no se toca nada", 0, storage.compactDatabases { fail() }.count)
    }

    @Test fun countsDatabasesThatCouldNotBeCompacted() {
        val db = database("App/rota.db", 1); val before = db.readBytes()
        storage.scanDatabases()
        assertEquals(Deleted(0, 0, 1), storage.compactDatabases { error("dañada") })
        assertArrayEquals(before, db.readBytes())
    }

    /** El servicio nunca puede tocar «Desinstalar», «Forzar detención» ni «Borrar datos». */
    @Test fun labelsMatchOnlyTheTwoAllowedButtons() {
        val labels = Labels.of(listOf("Cache leeren"), listOf("Speicher und Cache"))
        for (ok in listOf("Clear cache", " Borrar caché ", "CACHE LEEREN")) assertTrue(ok, labels.isClear(ok))
        for (ok in listOf("Storage & cache", "Almacenamiento", "Speicher und Cache")) assertTrue(ok, labels.isStorage(ok))
        for (bad in listOf("Clear storage", "Clear data", "Borrar datos", "Borrar almacenamiento", "Uninstall", "Desinstalar", "Force stop", "Forzar detención", "Disable", "", null)) {
            assertFalse("$bad", labels.isClear(bad)); assertFalse("$bad", labels.isStorage(bad))
        }
    }

    @Test fun findsRealDuplicatesOnly() {
        file("A/uno.bin", 200_000, days = 9); file("B/dos.bin", 200_000, days = 2); file("B/distinto.bin", 200_000, fill = 2)
        val r = storage.duplicates()
        assertEquals(1, r.size); assertEquals(listOf("uno.bin", "dos.bin"), r[0].paths.map { File(it).name })
    }

    @Test fun refusesPathsThatWereNotListed() {
        val f = file("Documents/importante.pdf", 2_000_000)
        assertEquals(Deleted(0, 0, 1), storage.delete(listOf(f.path))); assertTrue(f.exists())
        assertEquals(1, storage.report().files)
        assertEquals(1, storage.delete(listOf(f.path)).count); assertFalse(f.exists())
    }
}
