package io.github.silogos.caster.ui.home

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.projection.MediaProjectionManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat

/**
 * The share consent ladder (mobile.md), in order: RECORD_AUDIO (the mic's
 * permission, asked up front so a mid-cast toggle needs no prompt) →
 * POST_NOTIFICATIONS (Android 13+, the cast notification's visibility) →
 * the per-cast projection consent. Every grant but the last is **non-fatal**:
 * a denial just moves to the next step (a video-only cast beats no cast).
 *
 * One exception, Audio only (ADR-040): a cast without a picture has nothing
 * but its sound, so RECORD_AUDIO is required there.
 */
internal enum class ShareStep { RECORD_AUDIO, NOTIFICATIONS, PROJECTION }

/**
 * The step after [after] (null = the ladder's start), skipping permissions
 * already held. A step is asked at most once per Share tap — the answer,
 * granted or denied, always advances — so a denial can never loop.
 *
 * For an audio-only cast with RECORD_AUDIO missing, the ladder asks for it
 * once and then ends (null): there is no cast to start without it.
 */
internal fun nextShareStep(
    after: ShareStep?,
    recordAudioGranted: Boolean,
    notificationsGranted: Boolean,
    audioOnly: Boolean = false,
): ShareStep? {
    if (audioOnly && !recordAudioGranted) {
        return if (after == null) ShareStep.RECORD_AUDIO else null
    }
    return ShareStep.entries.first { step ->
        (after == null || step > after) && when (step) {
            ShareStep.RECORD_AUDIO -> !recordAudioGranted
            ShareStep.NOTIFICATIONS -> !notificationsGranted
            ShareStep.PROJECTION -> true
        }
    }
}

/**
 * Wires the ladder's three launchers once (it used to be written out three
 * times in HomeScreen). Returns the Share action; [onConsent] receives the
 * projection consent result — single use, never stored.
 *
 * [audioOnly] is read when the Share action runs ("the next cast's profile,
 * read fresh"); when it holds and RECORD_AUDIO is refused, the ladder ends
 * before the screen-sharing dialog and [onAudioOnlyRefused] is called.
 */
@Composable
internal fun rememberShareScreenFlow(
    audioOnly: () -> Boolean = { false },
    onAudioOnlyRefused: () -> Unit = {},
    onConsent: (Intent) -> Unit,
): () -> Unit {
    val context = LocalContext.current
    // Set below; the permission callbacks run long after composition.
    var advance: (ShareStep?) -> Unit = {}
    val projectionLauncher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val consentData = result.data
        if (result.resultCode == Activity.RESULT_OK && consentData != null) onConsent(consentData)
    }
    val recordAudioLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        advance(ShareStep.RECORD_AUDIO)
    }
    val notificationLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        advance(ShareStep.NOTIFICATIONS)
    }
    advance = { after ->
        when (nextShareStep(after, isGranted(context, Manifest.permission.RECORD_AUDIO), notificationsGranted(context), audioOnly())) {
            ShareStep.RECORD_AUDIO -> {
                MicPermissionAsks.markAsked(context)
                recordAudioLauncher.launch(Manifest.permission.RECORD_AUDIO)
            }
            ShareStep.NOTIFICATIONS -> notificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            ShareStep.PROJECTION ->
                projectionLauncher.launch(context.getSystemService(MediaProjectionManager::class.java).createScreenCaptureIntent())
            null -> onAudioOnlyRefused()
        }
    }
    return { advance(null) }
}

private fun isGranted(context: Context, permission: String): Boolean =
    ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED

/** Below Android 13 notifications need no runtime grant. */
private fun notificationsGranted(context: Context): Boolean =
    Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || isGranted(context, Manifest.permission.POST_NOTIFICATIONS)
