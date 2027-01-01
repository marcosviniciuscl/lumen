package app.lumen.remote

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Slideshow
import androidx.compose.material.icons.filled.Videocam
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.delay
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

@Composable
fun MediaTab(client: LumenClient) {
    val state by client.state.collectAsStateWithLifecycle()
    var phone by rememberSaveable { mutableStateOf(true) }
    var playing by rememberSaveable { mutableStateOf(false) }
    val s = state

    if (playing && s != null) {
        NowPlayingScreen(client, s) { playing = false }
        return
    }

    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.padding(16.dp, 12.dp, 16.dp, 0.dp).fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(C.s1).padding(4.dp),
        ) {
            listOf(true to "Do celular", false to "Do computador").forEach { (v, label) ->
                Box(
                    Modifier.weight(1f).height(42.dp).clip(RoundedCornerShape(11.dp))
                        .background(if (phone == v) C.s3 else Color.Transparent).clickable { phone = v },
                    contentAlignment = Alignment.Center,
                ) { Text(label, fontWeight = if (phone == v) FontWeight.Bold else FontWeight.Normal, color = if (phone == v) C.tx else C.mu) }
            }
        }
        // Algo no ar: parar aqui mesmo; tocar na faixa abre o controle.
        s?.let(::stopMedia)?.let { StopStrip(client, it, Modifier.padding(16.dp, 10.dp, 16.dp, 0.dp)) { playing = true } }
        if (phone) PhoneGallery(client) { playing = true } else ComputerMedia(client)
    }
}

// ---------- Do celular ----------

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun PhoneGallery(client: LumenClient, onPlaying: () -> Unit) {
    val ctx = LocalContext.current
    val resolver = ctx.contentResolver
    var kind by rememberSaveable { mutableStateOf(PhoneKind.Images) }
    var granted by remember(kind) { mutableStateOf(canReadGallery(ctx, kind)) }
    var reload by remember { mutableIntStateOf(0) }
    var list by remember(kind) { mutableStateOf<List<PhoneMedia>?>(null) }
    var selected by remember(kind) { mutableStateOf<List<PhoneMedia>>(emptyList()) }
    val known by client.uploads.known.collectAsStateWithLifecycle()
    val jobs by client.uploads.jobs.collectAsStateWithLifecycle()
    val pres by client.uploads.presentation.collectAsStateWithLifecycle()
    val status by client.status.collectAsStateWithLifecycle()

    val askPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        granted = canReadGallery(ctx, kind)
        reload++
    }
    // PowerPoint ou PDF: o computador converte, guarda na mídia e projeta.
    val pickPresentation = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) sendPresentation(ctx, client, uri)
    }
    // Arquivos fora da galeria (pasta Download, Drive...).
    val pickFiles = rememberLauncherForActivityResult(ActivityResultContracts.GetMultipleContents()) { uris ->
        // PowerPoint/PDF escolhido aqui também vai (como apresentação).
        val files = uris.mapNotNull { u -> describe(ctx, u).also { if (it == null) sendPresentation(ctx, client, u, quiet = true) } }
        if (files.isNotEmpty()) {
            client.uploads.add(resolver, files, if (files.size == 1) Uploads.Then.Project else Uploads.Then.AddAndProject)
            onPlaying()
        }
    }

    LaunchedEffect(kind, granted, reload) {
        if (!granted) return@LaunchedEffect
        list = loadPhoneMedia(resolver, kind)
    }
    // O computador pode ter recebido ou apagado arquivos: confere ao abrir e ao reconectar.
    LaunchedEffect(list, status) {
        val l = list ?: return@LaunchedEffect
        if (status == LumenClient.Status.Online) client.uploads.refreshKnown(l)
    }
    // Voltou ao app (pode ter tirado fotos novas).
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle) {
        var first = true
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            if (!first) { granted = canReadGallery(ctx, kind); reload++ }
            first = false
        }
    }

    fun tap(m: PhoneMedia) {
        if (selected.isNotEmpty()) {
            selected = if (m in selected) selected - m else selected + m
            return
        }
        client.uploads.add(resolver, listOf(m), Uploads.Then.Project)
        onPlaying()
    }

    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(16.dp, 12.dp, 16.dp, 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            PhoneKind.entries.forEach { k ->
                Chip(kind == k, k.label) { kind = k }
            }
            Chip(false, "Apresentação", Icons.Filled.Slideshow) { pickPresentation.launch(PRESENTATION_MIMES) }
            Chip(false, "Arquivos", Icons.Filled.FolderOpen) { pickFiles.launch("*/*") }
        }

        if (!granted) {
            Column(Modifier.fillMaxWidth().padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(
                    "Para mostrar ${kind.label.lowercase()} deste celular aqui, o Lumen precisa de permissão para ler a galeria. Nada sai do celular sem você tocar.",
                    color = C.mu,
                )
                Button(onClick = { askPermission.launch(galleryPermissions(kind)) }) { Text("Permitir acesso") }
            }
            return@Column
        }

        Box(Modifier.weight(1f)) {
            val l = list
            when {
                l == null -> CircularProgressIndicator(Modifier.align(Alignment.Center))
                l.isEmpty() -> Empty("Nenhum arquivo em ${kind.label.lowercase()} neste celular.")
                kind == PhoneKind.Audios -> LazyColumn(contentPadding = PaddingValues(16.dp, 0.dp, 16.dp, 16.dp)) {
                    items(l, key = { it.uri.toString() }) { m ->
                        val job = jobs.lastOrNull { it.file.uri == m.uri && it.status != Uploads.Status.Done }
                        AudioRow(m, known.containsKey(m.key), m in selected, job,
                            Modifier.combinedClickable(onClick = { tap(m) }, onLongClick = { selected = selected + m }))
                    }
                }
                else -> LazyVerticalGrid(
                    GridCells.Adaptive(108.dp),
                    contentPadding = PaddingValues(16.dp, 0.dp, 16.dp, 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (partialGallery(ctx, kind)) {
                        item(span = { GridItemSpan(maxLineSpan) }) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text("Você liberou só alguns arquivos.", color = C.mu, fontSize = 13.sp, modifier = Modifier.weight(1f))
                                TextButton(onClick = { askPermission.launch(galleryPermissions(kind)) }) { Text("Escolher mais") }
                            }
                        }
                    }
                    items(l, key = { it.uri.toString() }) { m ->
                        val job = jobs.lastOrNull { it.file.uri == m.uri && it.status != Uploads.Status.Done }
                        Tile(m, known.containsKey(m.key), m in selected, job,
                            Modifier.combinedClickable(onClick = { tap(m) }, onLongClick = { selected = selected + m }))
                    }
                    item(span = { GridItemSpan(maxLineSpan) }) {
                        Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(14.dp).background(C.ok, CircleShape))
                            Text("  = já está no computador (abre na hora)", color = C.mu, fontSize = 13.sp)
                        }
                    }
                    item(span = { GridItemSpan(maxLineSpan) }) {
                        Text("Toque para pôr no telão. Segure para escolher vários, só enviar ou projetar um vídeo sem copiar.", color = C.dim, fontSize = 12.sp)
                    }
                }
            }
        }

        pres?.let { PresentationCard(it) { client.uploads.clearPresentation() } }

        if (selected.isNotEmpty()) {
            val already = selected.count { known.containsKey(it.key) }
            val total = selected.sumOf { it.size }
            val noun = when (kind) {
                PhoneKind.Images -> if (selected.size == 1) "foto selecionada" else "fotos selecionadas"
                PhoneKind.Videos -> if (selected.size == 1) "vídeo selecionado" else "vídeos selecionados"
                PhoneKind.Audios -> if (selected.size == 1) "música selecionada" else "músicas selecionadas"
            }
            Column(
                Modifier.padding(12.dp).fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(C.s1)
                    .border(2.dp, C.pr, RoundedCornerShape(18.dp)).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("${selected.size} $noun · ${fmtSize(total)}", fontWeight = FontWeight.Bold, fontSize = 16.sp)
                        Text("✓ já no computador: $already · enviar: ${selected.size - already}", color = C.mu, fontSize = 13.sp)
                    }
                    TextButton(onClick = { selected = emptyList() }) { Text("Cancelar") }
                }
                // Um vídeo só: dá para projetar sem copiar.
                selected.singleOrNull()?.takeIf { it.kind == "video" && !known.containsKey(it.key) }?.let { m ->
                    Button(
                        onClick = {
                            PhoneVideo.project(ctx, client, m)
                            selected = emptyList()
                            onPlaying()
                        },
                        modifier = Modifier.fillMaxWidth().height(42.dp),
                        contentPadding = PaddingValues(horizontal = 6.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = C.s3, contentColor = C.tx),
                    ) { Text("Projetar direto do celular", maxLines = 1) }
                    Text("Sem copiar para o computador. Fique no Wi-Fi até o vídeo acabar.", color = C.mu, fontSize = 12.sp)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    // Fica na Mídia do computador; o telão não muda.
                    Button(
                        onClick = {
                            val n = selected.count { !known.containsKey(it.key) }
                            client.uploads.add(resolver, selected, Uploads.Then.Keep)
                            client.reportError(
                                when (n) {
                                    0 -> "Já está na Mídia do computador"
                                    1 -> "Enviando para a Mídia do computador, sem projetar"
                                    else -> "Enviando $n arquivos para a Mídia do computador, sem projetar"
                                },
                            )
                            selected = emptyList()
                        },
                        modifier = Modifier.weight(1f).height(42.dp),
                        contentPadding = PaddingValues(horizontal = 6.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = C.s3, contentColor = C.tx),
                    ) { Text("Só enviar", maxLines = 1) }
                    Button(
                        onClick = {
                            client.uploads.add(resolver, selected, Uploads.Then.AddToService)
                            client.reportError(if (selected.size == 1) "Vai para o fim do culto" else "${selected.size} itens vão para o fim do culto")
                            selected = emptyList()
                        },
                        modifier = Modifier.weight(1f).height(42.dp),
                        contentPadding = PaddingValues(horizontal = 6.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = C.s3, contentColor = C.tx),
                    ) { Text("+ Ao culto", maxLines = 1) }
                    Button(
                        onClick = {
                            client.uploads.add(resolver, selected, if (selected.size == 1) Uploads.Then.Project else Uploads.Then.AddAndProject)
                            selected = emptyList()
                            onPlaying()
                        },
                        modifier = Modifier.weight(1.15f).height(42.dp),
                        contentPadding = PaddingValues(horizontal = 6.dp),
                    ) {
                        Icon(Icons.Filled.PlayArrow, null, Modifier.size(20.dp))
                        Text(" Projetar", maxLines = 1)
                    }
                }
            }
        }
    }
}

@Composable
private fun Chip(on: Boolean, label: String, icon: androidx.compose.ui.graphics.vector.ImageVector? = null, onClick: () -> Unit) {
    FilterChip(
        selected = on, onClick = onClick,
        label = { Text(label, fontSize = 14.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Normal) },
        leadingIcon = icon?.let { { Icon(it, null, Modifier.size(18.dp)) } },
        colors = FilterChipDefaults.filterChipColors(selectedContainerColor = C.pr.copy(alpha = 0.2f), selectedLabelColor = C.prL),
    )
}

/** Uma foto ou vídeo da galeria. */
@Composable
private fun Tile(m: PhoneMedia, known: Boolean, selected: Boolean, job: Uploads.Job?, modifier: Modifier) {
    Box(
        Modifier.aspectRatio(1f).clip(RoundedCornerShape(12.dp))
            .then(if (selected) Modifier.border(3.dp, C.pr, RoundedCornerShape(12.dp)) else Modifier)
            .then(modifier),
    ) {
        PhoneThumb(m, Modifier.fillMaxSize())
        if (m.kind == "video") {
            Icon(Icons.Filled.PlayArrow, null, tint = Color.White, modifier = Modifier.align(Alignment.BottomStart).padding(4.dp).size(22.dp))
            if (m.durationMs > 0) {
                Text(
                    fmtTime(m.durationMs), color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.Bold,
                    modifier = Modifier.align(Alignment.BottomEnd).padding(5.dp)
                        .background(Color.Black.copy(alpha = 0.6f), RoundedCornerShape(99.dp)).padding(horizontal = 7.dp, vertical = 1.dp),
                )
            }
        }
        if (known) Badge(C.ok, Color.Black, Modifier.align(Alignment.TopStart))
        if (selected) Badge(C.pr, Color.White, Modifier.align(Alignment.TopEnd))
        job?.let { j -> UploadOverlay(j) }
    }
}

@Composable
private fun Badge(bg: Color, fg: Color, modifier: Modifier) {
    Box(modifier.padding(6.dp).size(24.dp).background(bg, CircleShape), contentAlignment = Alignment.Center) {
        Icon(Icons.Filled.Check, null, tint = fg, modifier = Modifier.size(16.dp))
    }
}

@Composable
private fun UploadOverlay(j: Uploads.Job) {
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.5f)), contentAlignment = Alignment.Center) {
        when (j.status) {
            Uploads.Status.Failed -> Text("falhou", color = C.live, fontWeight = FontWeight.Bold)
            Uploads.Status.Waiting -> Text("na fila", color = Color.White, fontSize = 12.sp)
            else -> CircularProgressIndicator(progress = { j.progress }, color = C.prL, trackColor = Color.White.copy(alpha = 0.2f))
        }
    }
}

@Composable
private fun AudioRow(m: PhoneMedia, known: Boolean, selected: Boolean, job: Uploads.Job?, modifier: Modifier) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 3.dp).clip(RoundedCornerShape(12.dp))
            .background(if (selected) C.pr.copy(alpha = 0.18f) else C.s1).then(modifier).padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(40.dp).background(C.s3, RoundedCornerShape(10.dp)), contentAlignment = Alignment.Center) {
            Icon(Icons.Filled.MusicNote, null, tint = C.prL)
        }
        Column(Modifier.weight(1f)) {
            Text(m.name.substringBeforeLast('.'), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                listOfNotNull(m.durationMs.takeIf { it > 0 }?.let { fmtTime(it) }, fmtSize(m.size)).joinToString(" · "),
                color = C.mu, fontSize = 12.sp,
            )
        }
        when {
            job?.status == Uploads.Status.Sending -> Text("${(job.progress * 100).toInt()}%", color = C.prL, fontWeight = FontWeight.Bold)
            job?.status == Uploads.Status.Waiting -> Text("na fila", color = C.mu, fontSize = 12.sp)
            job?.status == Uploads.Status.Failed -> Text("falhou", color = C.live, fontSize = 12.sp)
            known -> Icon(Icons.Filled.Check, "Já no computador", tint = C.ok)
        }
        if (selected) Icon(Icons.Filled.Check, null, tint = C.prL)
    }
}

private val PRESENTATION_EXTS = setOf("pptx", "ppt", "pps", "ppsx", "odp", "key", "pdf")
private val PRESENTATION_MIMES = arrayOf(
    "application/pdf",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.openxmlformats-officedocument.presentationml.slideshow",
    "application/vnd.ms-powerpoint",
    "application/vnd.oasis.opendocument.presentation",
)

/** Nome (com extensão) e tamanho de um arquivo escolhido. */
private fun nameAndSize(ctx: android.content.Context, uri: Uri): Pair<String, Long> {
    var name = "arquivo"
    var size = -1L
    ctx.contentResolver.query(uri, null, null, null, null)?.use { c ->
        if (c.moveToFirst()) {
            val n = c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
            val sz = c.getColumnIndex(android.provider.OpenableColumns.SIZE)
            if (n >= 0) c.getString(n)?.let { name = it }
            if (sz >= 0 && !c.isNull(sz)) size = c.getLong(sz)
        }
    }
    if (!name.contains('.')) {
        val mime = ctx.contentResolver.getType(uri).orEmpty()
        android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)?.let { name = "$name.$it" }
    }
    return name to size
}

/** Manda um PowerPoint/PDF. `quiet`: arquivo de outro tipo é ignorado sem aviso. */
private fun sendPresentation(ctx: android.content.Context, client: LumenClient, uri: Uri, quiet: Boolean = false) {
    val (name, size) = nameAndSize(ctx, uri)
    if (name.substringAfterLast('.').lowercase() !in PRESENTATION_EXTS) {
        if (!quiet) client.reportError("Use PowerPoint (.pptx, .ppt, .odp) ou PDF.")
        return
    }
    client.uploads.sendPresentation(ctx.contentResolver, uri, name, size)
}

/** Andamento do envio de uma apresentação (fica até tocar em OK). */
@Composable
private fun PresentationCard(j: Uploads.PresJob, onClose: () -> Unit) {
    Column(
        Modifier.padding(12.dp, 0.dp, 12.dp, 12.dp).fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(C.s1).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Filled.Slideshow, null, tint = C.prL, modifier = Modifier.size(20.dp))
            Text("  ${j.name}", fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            if (j.done != null || j.error != null) TextButton(onClick = onClose) { Text("OK") }
        }
        val done = j.done
        when {
            j.error != null -> Text(j.error, color = C.live, fontSize = 13.sp)
            done != null -> Text(
                "Pronta: ${done.slides.size} slides, indo para o telão (se o computador pedir, o operador aprova). " +
                    "Próximo ou o volume passam os slides. Fica guardada em Do computador › Apresentações.",
                color = C.mu, fontSize = 13.sp,
            )
            j.converting -> {
                Text("Convertendo no computador… pode levar alguns segundos.", color = C.mu, fontSize = 13.sp)
                LinearProgressIndicator(Modifier.fillMaxWidth())
            }
            else -> {
                Text("Enviando… ${(j.progress * 100).toInt()}%", color = C.mu, fontSize = 13.sp)
                LinearProgressIndicator(progress = { j.progress }, modifier = Modifier.fillMaxWidth())
            }
        }
    }
}

/** Nome, tamanho e tipo de um arquivo escolhido fora da galeria. */
private fun describe(ctx: android.content.Context, uri: Uri): PhoneMedia? {
    var name = "arquivo"
    var size = -1L
    ctx.contentResolver.query(uri, null, null, null, null)?.use { c ->
        if (c.moveToFirst()) {
            val n = c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
            val sz = c.getColumnIndex(android.provider.OpenableColumns.SIZE)
            if (n >= 0) c.getString(n)?.let { name = it }
            if (sz >= 0 && !c.isNull(sz)) size = c.getLong(sz)
        }
    }
    val mime = ctx.contentResolver.getType(uri).orEmpty()
    if (!name.contains('.')) {
        android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)?.let { name = "$name.$it" }
    }
    val kind = when {
        mime.startsWith("image/") -> "image"
        mime.startsWith("video/") -> "video"
        mime.startsWith("audio/") -> "audio"
        else -> when (name.substringAfterLast('.').lowercase()) {
            "jpg", "jpeg", "png", "webp", "gif", "bmp", "avif" -> "image"
            "mp4", "m4v", "webm", "mov", "mkv", "ogv" -> "video"
            "mp3", "wav", "ogg", "oga", "m4a", "aac", "flac", "opus" -> "audio"
            else -> null
        }
    }
    if (kind == null) {
        return null
    }
    var duration = 0L
    if (kind != "image") runCatching {
        val r = android.media.MediaMetadataRetriever()
        try {
            r.setDataSource(ctx, uri)
            duration = r.extractMetadata(android.media.MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0
        } finally {
            r.release()
        }
    }
    return PhoneMedia(uri, kind, name, size, duration)
}

// ---------- Do computador ----------

@Composable
private fun ComputerMedia(client: LumenClient) {
    val scope = rememberCoroutineScope()
    val state by client.state.collectAsStateWithLifecycle()
    val filters = listOf(
        "videos" to "Vídeos", "images" to "Imagens", "audios" to "Áudios", "presentations" to "Apresentações",
    )
    var filter by rememberSaveable { mutableStateOf("videos") }
    var query by rememberSaveable { mutableStateOf("") }
    var list by remember { mutableStateOf<List<MediaItem>>(emptyList()) }
    var presentations by remember { mutableStateOf<List<Presentation>>(emptyList()) }
    val isPres = filter == "presentations"
    LaunchedEffect(filter, query) {
        delay(200)
        while (true) {
            if (isPres) {
                runCatching { client.query<List<Presentation>>("list_presentations", buildJsonObject { put("query", query) }) }
                    .onSuccess { presentations = it }
            } else {
                runCatching { client.query<List<MediaItem>>("list_media", buildJsonObject { put("filter", filter); put("query", query) }) }
                    .onSuccess { list = it }
            }
            // Miniaturas novas (geradas no computador) aparecem sozinhas.
            delay(8000)
        }
    }

    Column(Modifier.fillMaxSize()) {
        val cams = state?.cameras.orEmpty()
        if (cams.isNotEmpty()) {
            Row(
                Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(16.dp, 12.dp, 16.dp, 0.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                cams.forEach { c ->
                    val onAir = state?.liveCamera == c.id
                    FilterChip(
                        selected = onAir,
                        onClick = { client.send(if (onAir) cmd("hide_camera") else cmd("show_camera", "id" to c.id)) },
                        leadingIcon = { Icon(Icons.Filled.Videocam, null, Modifier.size(18.dp)) },
                        label = { Text(if (onAir) "${c.name} · no telão" else "${c.name} · projetar", fontSize = 12.sp) },
                    )
                }
            }
        }
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(16.dp, 12.dp, 16.dp, 0.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            filters.forEach { (id, label) ->
                FilterChip(selected = filter == id, onClick = { filter = id }, label = { Text(label, fontSize = 12.sp) })
            }
        }
        SearchField(query, { query = it }, "Buscar pelo nome")
        if (isPres && presentations.isEmpty()) Empty("Nenhuma apresentação ainda. Envie um PowerPoint ou PDF em Do celular › Apresentação.")
        else if (!isPres && list.isEmpty()) Empty("Nada aqui ainda. Projete algo do celular ou importe no Lumen do computador.")
        if (isPres) LazyVerticalGrid(
            GridCells.Adaptive(150.dp),
            contentPadding = PaddingValues(16.dp, 0.dp, 16.dp, 16.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(presentations, key = { it.id }) { p ->
                val first = p.slides.firstOrNull()
                Column(Modifier.clip(RoundedCornerShape(12.dp)).background(C.s1).clickable { client.send(cmd("show_presentation", "id" to p.id)) }) {
                    Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).background(Color.Black), contentAlignment = Alignment.Center) {
                        val img = first?.image
                        if (img != null) NetImage(mediaUrl(client.host, img), Modifier.fillMaxSize(), ContentScale.Fit)
                        else Text(first?.text.orEmpty(), color = Color.White, fontSize = 10.sp, maxLines = 4, modifier = Modifier.padding(8.dp))
                    }
                    Text(p.title, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(8.dp, 8.dp, 8.dp, 0.dp))
                    Text("${p.slides.size} slides", color = C.mu, fontSize = 11.sp, modifier = Modifier.padding(8.dp, 0.dp, 8.dp, 8.dp))
                }
            }
        } else LazyVerticalGrid(
            GridCells.Adaptive(150.dp),
            contentPadding = PaddingValues(16.dp, 0.dp, 16.dp, 16.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(list, key = { it.id }) { m ->
                Column(
                    Modifier.clip(RoundedCornerShape(12.dp)).background(C.s1).clickable {
                        client.act(scope) {
                            if (filter == "backgrounds") send(cmd("set_media_layer", "media_id" to m.id))
                            // Projetado na hora: entra no culto com o selo "na hora" (sai num dia novo).
                            else addAndProject(cmd("add_media", "media_id" to m.id, "adhoc" to true))
                        }
                    },
                ) {
                    Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).background(C.s3), contentAlignment = Alignment.Center) {
                        val file = if (m.kind == "image") m.file else m.thumb
                        if (file != null) NetImage(mediaUrl(client.host, file), Modifier.fillMaxSize())
                        else Icon(kindIcon(m.kind), null, tint = C.mu)
                        if (m.durationMs > 0) {
                            Text(fmtTime(m.durationMs), color = Color.White, fontSize = 11.sp,
                                modifier = Modifier.align(Alignment.BottomEnd).padding(4.dp).background(Color.Black.copy(alpha = 0.6f), RoundedCornerShape(4.dp)).padding(horizontal = 4.dp))
                        }
                    }
                    Text(m.name, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(8.dp))
                }
            }
        }
    }
}
