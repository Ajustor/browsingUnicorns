package io.github.ajustor.browsingunicorns

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.charset.Charset
import java.nio.charset.CharacterCodingException
import java.nio.charset.CodingErrorAction

/**
 * The name a download is saved as, in place of `URLUtil.guessFileName`,
 * which swaps a name's extension for its type's (`report.pdf` sent as
 * `application/octet-stream` became `report.bin`), misses `filename*=` and
 * names `blob:` downloads after their address.
 *
 * In order: the server's [contentDisposition] (`filename*`, then
 * `filename`), the page's [hint] (an `<a download>`'s name), the address'
 * last segment. A name's extension is kept; one is only added, from
 * [mimeType] through [extensionFor], to a name without one, or put in place
 * of a server script's (`download.php?id=3` sent as a PDF).
 */
fun downloadName(
    url: String,
    contentDisposition: String?,
    mimeType: String?,
    hint: String?,
    extensionFor: (String) -> String?,
): String {
    val given = listOfNotNull(contentDisposition?.let(::dispositionName), hint)
        .map(::sanitize).firstOrNull { it.isNotEmpty() }
    val found = given ?: urlName(url)?.let(::sanitize)?.takeIf { it.isNotEmpty() } ?: "download"
    val own = extension(found)
    if (own != null && (given != null || own.lowercase() !in SCRIPT_EXTENSIONS)) return found
    val type = mimeType?.substringBefore(';')?.trim()?.lowercase()
    val ext = type?.takeIf { it.isNotEmpty() && it !in GENERIC_TYPES }?.let(extensionFor)
    if (ext.isNullOrBlank()) return found
    return (if (own == null) found else found.dropLast(own.length + 1)) + ".$ext"
}

/** Extensions of the server scripts that make files, not of the files made. */
private val SCRIPT_EXTENSIONS = setOf("php", "asp", "aspx", "ashx", "jsp", "cgi", "pl", "py", "do", "action")

/** [name]'s extension, without its dot; null if none. */
fun extension(name: String): String? {
    val dot = name.lastIndexOf('.')
    return if (dot > 0 && dot < name.length - 1) name.substring(dot + 1) else null
}

/** Types telling nothing of a file: no extension from them. */
private val GENERIC_TYPES = setOf("application/octet-stream", "binary/octet-stream", "application/unknown", "application/force-download")

/** A Content-Disposition's file name: `filename*` (RFC 6266/5987) first, then `filename`. */
internal fun dispositionName(header: String): String? {
    val params = parameters(header)
    params["filename*"]?.let { extended ->
        // charset'language'percent-encoded
        val parts = extended.split('\'', limit = 3)
        if (parts.size == 3) {
            val charset = runCatching { Charset.forName(parts[0].ifBlank { "UTF-8" }) }.getOrNull()
            if (charset != null) percentDecode(parts[2], charset)?.let { return it }
        }
    }
    val plain = params["filename"] ?: return null
    // Some servers percent-encode it anyway.
    return if (PERCENT.containsMatchIn(plain)) percentDecode(plain, Charsets.UTF_8) ?: plain else plain
}

private val PERCENT = Regex("%[0-9A-Fa-f]{2}")

/** A header's `; name=value` parameters, names lowercased, quoted values unquoted. */
private fun parameters(header: String): Map<String, String> {
    val params = mutableMapOf<String, String>()
    var i = header.indexOf(';').takeIf { it >= 0 } ?: return params
    while (i < header.length) {
        i++ // past ';'
        val eq = header.indexOf('=', i)
        val semi = header.indexOf(';', i)
        if (eq < 0 || (semi in 0 until eq)) {
            i = if (semi < 0) header.length else semi
            continue
        }
        val name = header.substring(i, eq).trim().lowercase()
        var j = eq + 1
        while (j < header.length && header[j] == ' ') j++
        val value: String
        if (j < header.length && header[j] == '"') {
            val sb = StringBuilder()
            j++
            while (j < header.length && header[j] != '"') {
                if (header[j] == '\\' && j + 1 < header.length) j++
                sb.append(header[j])
                j++
            }
            value = sb.toString()
            i = header.indexOf(';', j).let { if (it < 0) header.length else it }
        } else {
            val end = if (semi < 0) header.length else semi
            value = header.substring(j, end).trim()
            i = end
        }
        if (name.isNotEmpty() && name !in params) params[name] = value
    }
    return params
}

/** An http(s) address' last path segment, decoded; null for others (`blob:`, `data:`). */
internal fun urlName(url: String): String? {
    val scheme = url.substringBefore(':', "").lowercase()
    if (scheme != "http" && scheme != "https" && scheme != "ftp") return null
    val path = url.substringAfter("://").substringBefore('#').substringBefore('?')
    val slash = path.indexOf('/')
    if (slash < 0) return null
    val segment = path.substringAfterLast('/')
    if (segment.isEmpty()) return null
    return percentDecode(segment, Charsets.UTF_8) ?: segment
}

/** [text] with its `%XX` decoded as [charset]; null if they aren't valid in it. */
private fun percentDecode(text: String, charset: Charset): String? {
    val bytes = ByteArrayOutputStream()
    var i = 0
    while (i < text.length) {
        val c = text[i]
        if (c == '%' && i + 2 < text.length) {
            val byte = text.substring(i + 1, i + 3).toIntOrNull(16)
            if (byte != null) {
                bytes.write(byte)
                i += 3
                continue
            }
        }
        bytes.write(c.toString().toByteArray(Charsets.UTF_8))
        i++
    }
    return try {
        charset.newDecoder()
            .onMalformedInput(CodingErrorAction.REPORT)
            .onUnmappableCharacter(CodingErrorAction.REPORT)
            .decode(ByteBuffer.wrap(bytes.toByteArray()))
            .toString()
    } catch (_: CharacterCodingException) {
        null
    }
}

/**
 * [name] safe as a file name in the Downloads folder: no folders, no
 * characters file systems refuse, not hidden, not too long.
 */
internal fun sanitize(name: String): String {
    val base = name.substringAfterLast('/').substringAfterLast('\\')
    val clean = base.map { c -> if (c < ' ' || c == '\u007f' || c in "/\\:*?\"<>|") '_' else c }
        .joinToString("")
        .trim()
        .trim('.', ' ')
    if (clean.length <= MAX_NAME) return clean
    val ext = extension(clean)?.takeIf { it.length < 16 }
    return if (ext == null) clean.take(MAX_NAME) else clean.take(MAX_NAME - ext.length - 1) + "." + ext
}

private const val MAX_NAME = 200
