package io.github.ajustor.browsingunicorns

import org.junit.Assert.assertEquals
import org.junit.Test

class DownloadNameTest {
    private val extensions = mapOf("application/pdf" to "pdf", "text/plain" to "txt", "image/png" to "png")

    private fun name(url: String, disposition: String? = null, type: String? = null, hint: String? = null) =
        downloadName(url, disposition, type, hint) { extensions[it] }

    @Test
    fun aBinaryTypeKeepsTheNamesExtension() {
        assertEquals("report.pdf", name("https://a.test/report.pdf", null, "application/octet-stream"))
        assertEquals("app.apk", name("https://a.test/f", "attachment; filename=app.apk", "application/octet-stream"))
    }

    @Test
    fun anotherTypeKeepsTheNamesExtension() {
        assertEquals("data.csv", name("https://a.test/data.csv", null, "text/plain"))
    }

    @Test
    fun theExtendedNameWins() {
        assertEquals(
            "résumé €.pdf",
            name("https://a.test/dl?id=1", "attachment; filename=\"resume.pdf\"; filename*=UTF-8''r%C3%A9sum%C3%A9%20%E2%82%AC.pdf"),
        )
    }

    @Test
    fun aDispositionWithMoreParametersOrInlineIsRead() {
        assertEquals("a b.zip", name("https://a.test/x", "inline; filename=\"a b.zip\"; size=12"))
        assertEquals("q_t.txt", name("https://a.test/x", "Attachment; FILENAME=\"q\\\"t.txt\""))
    }

    @Test
    fun aPercentEncodedPlainNameIsDecoded() {
        assertEquals("été.pdf", name("https://a.test/x", "attachment; filename=\"%C3%A9t%C3%A9.pdf\""))
    }

    @Test
    fun theAddressLastSegmentIsDecodedWithoutQuery() {
        assertEquals("mon fichier.zip", name("https://a.test/files/mon%20fichier.zip?token=x#y"))
    }

    @Test
    fun aNameWithoutExtensionGetsItsTypes() {
        assertEquals("download.pdf", name("https://a.test/download?id=3", null, "application/pdf; charset=binary"))
    }

    @Test
    fun aServerScriptsExtensionGivesWayToTheType() {
        assertEquals("download.pdf", name("https://a.test/download.php?id=3", null, "application/pdf"))
        assertEquals("download.php", name("https://a.test/download.php?id=3", null, "application/octet-stream"))
        assertEquals("get.php", name("https://a.test/x", "attachment; filename=get.php", "application/pdf"))
    }

    @Test
    fun aBinaryTypeAddsNoBin() {
        assertEquals("download", name("https://a.test/download?id=3", null, "application/octet-stream"))
    }

    @Test
    fun aBlobIsNamedByItsLink() {
        assertEquals("export.xlsx", name("blob:https://a.test/0f3c-11", null, "application/octet-stream", "export.xlsx"))
        assertEquals("download.png", name("blob:https://a.test/0f3c-11", null, "image/png"))
        assertEquals("image.png", name("data:image/png;base64,AAAA", null, "image/png", "image"))
    }

    @Test
    fun theServersNameWinsOverTheLinks() {
        assertEquals("server.pdf", name("https://a.test/x", "attachment; filename=server.pdf", null, "link.pdf"))
    }

    @Test
    fun namesCantLeaveTheFolder() {
        assertEquals("passwd", name("https://a.test/x", "attachment; filename=\"../../etc/passwd\""))
        assertEquals("a_b.txt", name("https://a.test/x", "attachment; filename=\"..\\\\a:b.txt\""))
        assertEquals("hidden", name("https://a.test/x", null, null, ".hidden"))
        assertEquals("x", name("https://a.test/x", null, null, "..."))
    }

    @Test
    fun aLongNameKeepsItsExtension() {
        val long = "a".repeat(300) + ".pdf"
        val saved = name("https://a.test/x", "attachment; filename=$long")
        assertEquals(200, saved.length)
        assertEquals(".pdf", saved.takeLast(4))
    }
}
