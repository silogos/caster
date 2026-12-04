package io.github.silogos.caster.config

/**
 * The cast's named profiles (Phase11, [thermal.md](../../../../docs/architecture/thermal.md)):
 * one-tap presets that fix the capture long edge, fps and the sender bitrate
 * window (webrtc.md sender targets) — the thermal strategy's primary
 * mitigation, applied at cast start from this config module.
 *
 * Phase11 reconciled thermal.md's hypotheses (Cool540p30 · Balanced 720p30 ·
 * Performance 720p60) with the Phase10 presets the app shipped with:
 *540p/720p are the *short* edges of frames whose capture long edge is
 * 960/1280 px here, and the tuned windows are the Phase10 values, relabeled
 * (`light`→`cool`, `smooth`→`performance`; [CastSettingsCodec] migrates
 * stored settings). SHARP stays as the fourth, fidelity-over-thermals
 * preset — the user stays in control (thermal.md principle 2). Exact values
 * are re-tuned from Phase15 measurements; until then this table is the
 * shipped hypothesis.
 *
 * These are the **built-in profiles** (ADR-024): fixed, never edited. A user
 * who wants other values adds a profile of their own, starting from a copy
 * ([CastProfile.kt]). A quality level that matches no built-in profile is
 * named "custom" in user-facing text ([profileLabelFor]) — an auto-quality
 * step always lands on a built-in one. The last one, Audio only, sends no
 * picture at all (ADR-040).
 *
 * Each also carries its H.264 profile and pressure strategy ([toValues]
 * adds the shipped encoder defaults). Rationale: Baseline for Cool (the
 * lightest per-frame encoder work), and the pressure strategy matching each
 * profile's promise — smooth (Cool/Balanced), motion (Performance), detail
 * (Sharp).
 */
enum class QualityProfile(
    val label: String,
    val longEdgePx: Int,
    val fps: Int,
    val bitrateMinBps: Int,
    val bitrateMaxBps: Int,
    val h264HighProfile: Boolean,
    val degradation: DegradationStrategy,
    /** Audio only (ADR-040): the cast sends sound and no picture. */
    val audioOnly: Boolean = false,
    /** The profile's game-audio transport; the picture profiles ship the default. */
    val lowLatencyGameAudio: Boolean = CastConfig.DEFAULT_LOW_LATENCY_GAME_AUDIO,
) {
    /** thermal.md Cool: long sessions, warm devices, battery priority — the least added heat. */
    COOL(
        label = "cool",
        longEdgePx = 960,
        fps = 30,
        bitrateMinBps = 2_000_000,
        bitrateMaxBps = 3_000_000,
        h264HighProfile = false,
        degradation = DegradationStrategy.BALANCED,
    ),
    /** thermal.md Balanced (default): the good-enough window for most games. */
    BALANCED(
        label = CastConfig.DEFAULT_PROFILE,
        longEdgePx = 1280,
        fps = 30,
        bitrateMinBps = 4_000_000,
        bitrateMaxBps = 6_000_000,
        h264HighProfile = true,
        degradation = DegradationStrategy.BALANCED,
    ),
    /** thermal.md Performance: fast-motion games; measurably more heat. */
    PERFORMANCE(
        label = "performance",
        longEdgePx = 1280,
        fps = 60,
        bitrateMinBps = 6_000_000,
        bitrateMaxBps = 10_000_000,
        h264HighProfile = true,
        degradation = DegradationStrategy.MAINTAIN_FRAMERATE,
    ),
    /** Fidelity over thermals: most detail, most heat — the user's explicit choice. */
    SHARP(
        label = "sharp",
        longEdgePx = 1920,
        fps = 30,
        bitrateMinBps = 8_000_000,
        bitrateMaxBps = 12_000_000,
        h264HighProfile = true,
        degradation = DegradationStrategy.MAINTAIN_RESOLUTION,
    ),
    /**
     * Capture-card quality over the USB cable (ADR-034; product owner
     * 2026-11-17): 120 fps and a bitrate a cable carries easily. The cable
     * picks it by itself ([CastSettings.cableSelection]); over Wi-Fi it can be
     * picked too, and the cast lowers it when the network can't keep up.
     */
    CAPTURE(
        label = "capture",
        longEdgePx = 1920,
        fps = 120,
        bitrateMinBps = 20_000_000,
        bitrateMaxBps = 30_000_000,
        h264HighProfile = true,
        degradation = DegradationStrategy.MAINTAIN_FRAMERATE,
    ),
    /**
     * Sound without a picture (ADR-040): the desktop as the phone's sound
     * card. Raw sound on the DataChannel, which is lossless where the Opus
     * track is compressed. The picture values are never sent; they are the
     * defaults a profile of the user's own runs on if they turn Audio only
     * off again.
     */
    AUDIO_ONLY(
        label = "audio-only",
        longEdgePx = 1280,
        fps = 30,
        bitrateMinBps = 4_000_000,
        bitrateMaxBps = 6_000_000,
        h264HighProfile = true,
        degradation = DegradationStrategy.BALANCED,
        audioOnly = true,
        lowLatencyGameAudio = true,
    ),
}

/** The built-in profiles that send a picture: every one but Audio only (ADR-040). */
val PICTURE_PROFILES: List<QualityProfile> = QualityProfile.entries.filterNot { it.audioOnly }

/**
 * A profile's discrete choices and bitrate bounds — named, not magic
 * (AGENTS.md). In the user's own profile the bitrate is a range they pick:
 * the least and the most the video may use.
 */
object CastSettingChoices {
    /** Capture long-edge options ("resolution"). */
    val LONG_EDGE_CHOICES = listOf(960, 1280, 1920)

    /** Encoder frame-rate options. */
    val FPS_CHOICES = listOf(30, 60, 120)

    /** The bitrate slider's ends (bps): the lowest "least" and the highest "most" a profile may have. */
    const val BITRATE_SLIDER_MIN_BPS = 1_000_000
    const val MANUAL_BITRATE_MAX_BPS = 40_000_000

    /** A profile above either of these is tagged "Best over USB" (ADR-034): Wi-Fi rarely carries it. */
    const val BEST_OVER_USB_FPS_ABOVE = 60
    const val BEST_OVER_USB_BITRATE_ABOVE_BPS = 20_000_000

    /** The slider's step, and the smallest range it allows between its two thumbs. */
    const val BITRATE_STEP_BPS = 1_000_000
}

/**
 * The name of a quality level in user-facing text: the built-in profile's
 * when the send targets match it exactly, "custom" otherwise.
 */
fun profileLabelFor(longEdgePx: Int, fps: Int, bitrateMinBps: Int, bitrateMaxBps: Int): String =
    matchingProfile(longEdgePx, fps, bitrateMinBps, bitrateMaxBps)?.label ?: PROFILE_CUSTOM

/** The label for configs that match no preset ([profileLabelFor]). */
const val PROFILE_CUSTOM = "custom"

/**
 * The preset whose send targets match exactly, or null for a tweaked config.
 * The inverse of the preset→targets mapping — used for the display label and
 * for naming an auto-quality level in user-facing text (Phase12). Only the
 * picture profiles are matched: Audio only's picture values are never sent.
 */
fun matchingProfile(longEdgePx: Int, fps: Int, bitrateMinBps: Int, bitrateMaxBps: Int): QualityProfile? =
    PICTURE_PROFILES.firstOrNull {
        it.longEdgePx == longEdgePx && it.fps == fps &&
            it.bitrateMinBps == bitrateMinBps && it.bitrateMaxBps == bitrateMaxBps
    }
