package com.hhst.youtubelite.ui.about

import android.content.ClipData
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.webkit.WebView
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.core.content.FileProvider
import com.hhst.youtubelite.R
import com.hhst.youtubelite.diagnostics.AppLog
import com.hhst.youtubelite.diagnostics.DiagnosticOutcome
import com.hhst.youtubelite.diagnostics.Documents
import com.hhst.youtubelite.extractor.Extractor
import com.hhst.youtubelite.extractor.MemCache
import com.hhst.youtubelite.ui.theme.AppTheme
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import org.koin.java.KoinJavaComponent.get

class AboutActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState); enableEdgeToEdge()
        setContent { AppTheme {
            val scope = rememberCoroutineScope()
            var status by rememberSaveable { mutableStateOf("") }
            var pendingArchive by rememberSaveable { mutableStateOf<String?>(null) }
            var updateManifest by remember { mutableStateOf<UpdateManifest?>(null) }
            var busy by remember { mutableStateOf(pendingArchive != null) }
            val saveLauncher = rememberLauncherForActivityResult(
                ActivityResultContracts.CreateDocument("application/zip"),
            ) { uri ->
                val archive = pendingArchive?.let(::File)
                pendingArchive = null
                val operation = AppLog.operation(AppLog.Category.STORAGE, "diagnostics_save")
                if (uri == null) {
                    operation.finish(DiagnosticOutcome.CANCELLED, "file_picker_cancelled")
                    busy = false
                    status = getString(R.string.about_save_cancelled)
                } else {
                    scope.launch {
                        val result = runCatching {
                            withContext(Dispatchers.IO) {
                                checkNotNull(archive) { "Missing diagnostic archive" }
                                Documents.save(archive) { contentResolver.openOutputStream(uri, "w") }
                            }
                        }
                        operation.finish(if (result.isSuccess) DiagnosticOutcome.SUCCESS else DiagnosticOutcome.FAILURE,
                            if (result.isSuccess) "diagnostics_saved" else "file_write_failed", result.exceptionOrNull())
                        status = getString(if (result.isSuccess) R.string.about_save_done else R.string.about_save_failed)
                        busy = false
                    }
                }
            }
            val version = packageManager.getPackageInfo(packageName, 0).versionName.orEmpty()
            fun action(name: String, work: suspend () -> String) {
                if (busy) return
                busy = true; status = getString(R.string.about_working)
                scope.launch {
                    val operation = AppLog.operation(AppLog.Category.APP, name)
                    status = runCatching { work().also { operation.finish(DiagnosticOutcome.SUCCESS) } }.getOrElse {
                        operation.finish(if (it is CancellationException) DiagnosticOutcome.CANCELLED else DiagnosticOutcome.FAILURE, "operation_failed", it)
                        getString(R.string.about_operation_failed)
                    }
                    busy = false
                }
            }
            AboutScreen(applicationInfo.loadLabel(packageManager).toString(), version, { finish() }, busy, status,
                onSource = { openUrl(SOURCE) },
                onUpdate = { action("check_update") {
                    val manifest = withContext(Dispatchers.IO) {
                        val request = Request.Builder().url(UpdateManifest.LATEST_URL)
                            .header("Accept", "application/json").build()
                        get<OkHttpClient>(OkHttpClient::class.java).newCall(request).execute().use { response ->
                            check(response.isSuccessful) { "HTTP ${response.code}" }
                            val body = response.body?.string() ?: error("Empty update manifest")
                            UpdateManifest.parse(body) ?: error("update_manifest_payload")
                        }
                    }
                    val updateAvailable = !StableVersion.isDevelopment(version) &&
                        StableVersion.isNewer(version, manifest.version)
                    updateManifest = manifest.takeIf { updateAvailable }
                    when {
                        StableVersion.isDevelopment(version) ->
                            getString(R.string.about_development_version, manifest.version)
                        updateAvailable ->
                            getString(R.string.about_update_available, manifest.version)
                        else -> getString(R.string.about_up_to_date, manifest.version)
                    }
                } },
                updateLabel = updateManifest?.let { manifest ->
                    getString(
                        R.string.about_download_update,
                        manifest.version,
                        formatMegabytes(manifest.size),
                    )
                },
                onInstallUpdate = {
                    val manifest = updateManifest
                    if (manifest != null) {
                        action("download_update") {
                            downloadAndInstallUpdate(
                                manifest,
                                onVerifying = {
                                    status = getString(R.string.about_update_verifying)
                                },
                                onProgress = { percent ->
                                    status = getString(R.string.about_update_downloading, percent)
                                },
                            )
                        }
                    }
                },
                onRelease = { openUrl("$SOURCE/releases/latest") },
                onClear = { action("clear_cache") {
                    // clearCache removes HTTP cache only; cookies and WebStorage keep the account.
                    WebView(this@AboutActivity).let { it.clearCache(true); it.destroy() }
                    withContext(Dispatchers.IO) {
                        val repositories = get<com.hhst.youtubelite.data.media.ContentRepositories>(
                            com.hhst.youtubelite.data.media.ContentRepositories::class.java)
                        // Cache owners cleared individually; playback SimpleCache, downloads,
                        // local library, account and queue data are deliberately not
                        // touched: SimpleCache may be in use and the rest is user data.
                        com.hhst.youtubelite.core.YoutubeThumbnail.clearMemory()
                        get<com.hhst.youtubelite.dearrow.DeArrowService>(com.hhst.youtubelite.dearrow.DeArrowService::class.java).clear()
                        repositories.avatars.clear()
                        repositories.watch.clearMemory()
                        repositories.snapshots?.clear()
                        get<MemCache>(MemCache::class.java).clear()
                        val kv = get<com.hhst.youtubelite.core.PreferenceStore>(com.hhst.youtubelite.core.PreferenceStore::class.java)
                        kv.keys().filter { it.startsWith("extractor:metadata:") || it.startsWith("extractor:stream:") || it.startsWith("extractor:segment:") }.forEach(kv::remove)
                        listOf("gallery", "thumbnails").forEach { File(cacheDir, it).deleteRecursively() }
                        AppLog.event(AppLog.Category.STORAGE, "cache_cleared", mapOf(
                            "owners" to "image_memory,display_decoration,avatar_directory,page_snapshots,mem_cache,watch_cache,gallery_files"))
                    }
                    getString(R.string.about_cache_cleared)
                } },
                onExport = { action("export_share") {
                    val archive = withContext(Dispatchers.IO) {
                        AppLog.export(this@AboutActivity)
                    }
                    val uri = FileProvider.getUriForFile(this@AboutActivity, "$packageName.download.fileprovider", archive)
                    startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).apply {
                        type = "application/zip"; putExtra(Intent.EXTRA_STREAM, uri)
                        clipData = ClipData.newRawUri("diagnostics", uri)
                        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    }, getString(R.string.about_export_logs)))
                    getString(R.string.about_export_ready)
                } },
                onSave = {
                    if (!busy) {
                        busy = true
                        status = getString(R.string.about_working)
                        scope.launch {
                            val result = runCatching {
                                withContext(Dispatchers.IO) { AppLog.export(this@AboutActivity) }
                            }
                            result.onSuccess { archive ->
                                pendingArchive = archive.absolutePath
                                runCatching { saveLauncher.launch(archive.name) }.onFailure { failure ->
                                    AppLog.event(AppLog.Category.STORAGE, "diagnostics_picker_failed", failure = failure)
                                    pendingArchive = null
                                    busy = false
                                    status = getString(R.string.about_save_failed)
                                }
                            }.onFailure { failure ->
                                AppLog.event(AppLog.Category.STORAGE, "diagnostics_export_failed", failure = failure)
                                busy = false
                                status = getString(R.string.about_save_failed)
                            }
                        }
                    }
                })
        } }
    }
    /**
     * Downloads the manifest's APK into the FileProvider-covered cache
     * `download/` dir, verifies size + SHA-256, and only then hands it to
     * the system installer. Returns the status string for the About screen.
     */
    private suspend fun downloadAndInstallUpdate(
        manifest: UpdateManifest,
        onVerifying: () -> Unit = {},
        onProgress: (Int) -> Unit,
    ): String {
        val installAllowed = Build.VERSION.SDK_INT < 26 ||
            packageManager.canRequestPackageInstalls()
        if (!installAllowed) {
            startActivity(
                Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES)
                    .setData(Uri.parse("package:$packageName")),
            )
            return getString(R.string.about_update_install_permission)
        }
        val file = File(
            File(cacheDir, "download").apply { mkdirs() },
            "Litube-${manifest.version}.apk",
        )
        file.delete()
        withContext(Dispatchers.IO) {
            val request = Request.Builder().url(manifest.apkUrl).build()
            get<OkHttpClient>(OkHttpClient::class.java).newCall(request).execute().use { response ->
                check(response.isSuccessful) { "HTTP ${response.code}" }
                val body = response.body ?: error("Empty update download")
                val total = body.contentLength().takeIf { it > 0 } ?: manifest.size
                body.byteStream().use { input ->
                    file.outputStream().use { output ->
                        val buffer = ByteArray(64 * 1024)
                        var downloaded = 0L
                        var lastPercent = -1
                        while (true) {
                            val read = input.read(buffer)
                            if (read < 0) break
                            output.write(buffer, 0, read)
                            downloaded += read
                            val percent = (downloaded * 100 / total).toInt().coerceIn(0, 100)
                            if (percent != lastPercent) {
                                lastPercent = percent
                                onProgress(percent)
                            }
                        }
                    }
                }
            }
        }
        onVerifying()
        val bytes = withContext(Dispatchers.IO) { file.readBytes() }
        if (!manifest.matches(bytes)) {
            file.delete()
            return getString(R.string.about_update_hash_mismatch)
        }
        val uri = FileProvider.getUriForFile(this, "$packageName.download.fileprovider", file)
        startActivity(
            Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, "application/vnd.android.package-archive")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),
        )
        return getString(R.string.about_update_opening_installer)
    }

    private fun openUrl(url: String) {
        runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
            .onFailure { Toast.makeText(this, R.string.application_not_found, Toast.LENGTH_SHORT).show() }
    }
    companion object { private const val SOURCE = "https://github.com/dwicao/Litube-rust" }
}

private fun formatMegabytes(bytes: Long): String =
    String.format(java.util.Locale.US, "%.1f MB", bytes / 1_000_000.0)
