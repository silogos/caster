package io.github.silogos.caster.config

import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/**
 * Versioned JSON codec for persisted cast settings — pure, so the
 * persistence behaviors (round-trip, corrupt storage, unknown values,
 * migration) are plain-JVM unit-testable; [CastSettingsStore] is a thin
 * wrapper. Follows the repo's storage convention: any document this build
 * can't fully validate degrades to defaults, logged by the caller — a cast
 * must never run on guessed values.
 *
 * **v10** adds a profile's `audioOnly` (ADR-040): the cast sends sound and
 * no picture. A document without the field reads as a picture cast, so v7,
 * v8 and v9 read as they are.
 *
 * **v9** added the cable's profile (`cable`, ADR-034). **v7** has the profile
 * shape. **v8** lived for a day (ADR-025's first form): it had one `struggle`
 * field where a profile has `degradationStrategy` and `autoQuality`; it maps
 * back ([STRUGGLE_V8]).
 *
 * **v1–v6** stored one flat set of values (a preset pick overwrote it; the
 * rest was an unnamed "Custom" state). They are still accepted and migrate
 * without losing a value: a flat set that equals a built-in profile selects
 * that profile; anything else becomes the user's first profile, "Custom 1",
 * selected. Two flat fields have no successor and are dropped: `bitrateAuto`
 * (a profile's window is simply its window) and `bitrateMode` (the setting
 * never took effect and is gone). The flat ladder itself: v1 → v2 was the
 * Phase11 preset relabels ([LEGACY_PROFILE_LABELS]), v2 → v3 added
 * `autoQuality`, v3 → v4 the encoder choices, v4 → v5 `micDevice`, v5 → v6
 * `lowLatencyGameAudio` — each with the default that was shipped then.
 */
object CastSettingsCodec {

    /** Storage format version; an unknown one is "not ours" → defaults. */
    const val VERSION = 10

    /** Older profile formats still read (see the class comment). */
    const val PROFILES_V7 = 7
    const val PROFILES_V8 = 8
    const val PROFILES_V9 = 9

    /** v8's one choice → the pressure strategy's label and the auto-quality switch it stood for. */
    private val STRUGGLE_V8 = mapOf(
        "smooth" to ("framerate" to true),
        "sharp" to ("resolution" to true),
        "balanced" to ("balanced" to true),
        "fixed" to ("balanced" to false),
    )

    /** The flat formats (see the class comment). */
    const val FIRST_FLAT_VERSION = 1
    const val LAST_FLAT_VERSION = 6

    /**
     * Phase11 preset relabels (`light`→`cool`, `smooth`→`performance`) —
     * v1 documents keep their stored label, translated here. The send
     * values are identical, so this is a rename, never a guess.
     */
    private val LEGACY_PROFILE_LABELS = mapOf(
        "light" to "cool",
        "smooth" to "performance",
    )

    /** How the selected profile is written: `builtin:<label>` or `custom:<id>`. */
    private const val SELECTED_BUILT_IN = "builtin:"
    private const val SELECTED_CUSTOM = "custom:"

    // encodeDefaults: the document carries every field explicitly — a version's
    // shape stays readable and future migration ladders strip what they know.
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        // A field another version had (v8's `struggle`) is left out, not written as null.
        explicitNulls = false
    }

    /** Every document starts with its version; the rest depends on it. */
    @Serializable
    private data class Versioned(val v: Int)

    /** Enums travel as labels (not names), so renaming a constant can't silently change what users stored. */
    @Serializable
    private data class StoredValues(
        val longEdgePx: Int,
        val fps: Int,
        val bitrateMinBps: Int,
        val bitrateMaxBps: Int,
        /** Absent in v8 documents, which had [struggle] instead of these two. */
        val degradationStrategy: String? = null,
        val autoQuality: Boolean? = null,
        val struggle: String? = null,
        val encoderImpl: String,
        val preferredCodec: String,
        val h264HighProfile: Boolean,
        val encoderFpsLimit: Int? = null,
        val lowLatencyGameAudio: Boolean,
        /** Absent before v10 → a picture cast. */
        val audioOnly: Boolean = false,
    )

    @Serializable
    private data class StoredProfile(val id: Int, val name: String, val values: StoredValues)

    @Serializable
    private data class Stored(
        val v: Int,
        val selected: String,
        val profiles: List<StoredProfile>,
        val gameAudio: Boolean,
        val mic: Boolean,
        val micDevice: String,
        /** The cable's profile (ADR-034), written like [selected]. Absent before it existed → Capture. */
        val cable: String? = null,
    )

    /** A v1–v6 document. Fields a version did not have yet take the default shipped with it. */
    @Serializable
    private data class FlatStored(
        val v: Int,
        val profile: String,
        val longEdgePx: Int,
        val fps: Int,
        val bitrateMinBps: Int,
        val bitrateMaxBps: Int,
        val gameAudio: Boolean,
        val mic: Boolean,
        val micDevice: String = MicDeviceSource.BUILTIN.label,
        val autoQuality: Boolean = CastConfig.DEFAULT_AUTO_QUALITY,
        val lowLatencyGameAudio: Boolean = CastConfig.DEFAULT_LOW_LATENCY_GAME_AUDIO,
        val encoderImpl: String = EncoderImplementation.HARDWARE.label,
        val h264HighProfile: Boolean = true,
        val preferredCodec: String = PreferredVideoCodec.H264.label,
        val degradationStrategy: String = DegradationStrategy.BALANCED.label,
        val encoderFpsLimit: Int? = null,
    )

    fun encode(settings: CastSettings): String = json.encodeToString(
        Stored(
            v = VERSION,
            selected = settings.selection.toStored(),
            profiles = settings.customProfiles.map { StoredProfile(it.id, it.name, it.values.toStored()) },
            gameAudio = settings.gameAudio,
            mic = settings.mic,
            micDevice = settings.micDevice.label,
            cable = settings.cableSelection.toStored(),
        ),
    )

    private fun ProfileSelection.toStored(): String = when (this) {
        is ProfileSelection.BuiltIn -> SELECTED_BUILT_IN + profile.label
        is ProfileSelection.Custom -> SELECTED_CUSTOM + id
    }

    /** `builtin:<label>` / `custom:<id>` back to a selection; null when it names no profile. */
    private fun parseSelection(stored: String, profiles: List<CustomProfile>): ProfileSelection? = when {
        stored.startsWith(SELECTED_BUILT_IN) -> {
            val label = stored.removePrefix(SELECTED_BUILT_IN)
            QualityProfile.entries.firstOrNull { it.label == label }?.let { ProfileSelection.BuiltIn(it) }
        }
        stored.startsWith(SELECTED_CUSTOM) -> {
            val id = stored.removePrefix(SELECTED_CUSTOM).toIntOrNull()
            if (id != null && profiles.any { it.id == id }) ProfileSelection.Custom(id) else null
        }
        else -> null
    }

    /** Null on anything this build can't fully validate — caller falls back to defaults. */
    fun decode(document: String): CastSettings? = try {
        when (json.decodeFromString<Versioned>(document).v) {
            VERSION, PROFILES_V7, PROFILES_V8, PROFILES_V9 -> decodeCurrent(json.decodeFromString(document))
            in FIRST_FLAT_VERSION..LAST_FLAT_VERSION -> decodeFlat(json.decodeFromString(document))
            else -> null
        }
    } catch (_: SerializationException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    }

    private fun decodeCurrent(stored: Stored): CastSettings? {
        if (stored.profiles.size > CustomProfileRules.MAX_PROFILES) return null
        val profiles = stored.profiles.map { profile ->
            if (profile.id <= 0 || CustomProfileRules.cleanName(profile.name) != profile.name) return null
            CustomProfile(profile.id, profile.name, profile.values.toValues() ?: return null)
        }
        if (profiles.map { it.id }.toSet().size != profiles.size) return null
        val selection = parseSelection(stored.selected, profiles) ?: return null
        // A document from before the cable profile reads Capture; one naming a
        // profile this build doesn't have falls back to Capture too (the cable
        // choice must never cost the user their whole settings).
        val cable = stored.cable?.let { parseSelection(it, profiles) } ?: ProfileSelection.BuiltIn(QualityProfile.CAPTURE)
        return CastSettings(
            selection = selection,
            customProfiles = profiles,
            gameAudio = stored.gameAudio,
            mic = stored.mic,
            micDevice = MicDeviceSource.fromLabel(stored.micDevice) ?: return null,
            cableSelection = cable,
        )
    }

    private fun decodeFlat(stored: FlatStored): CastSettings? {
        // The flat formats named the last preset picked; an unknown name is "not ours".
        val label = if (stored.v == FIRST_FLAT_VERSION) {
            LEGACY_PROFILE_LABELS[stored.profile] ?: stored.profile
        } else {
            stored.profile
        }
        if (QualityProfile.entries.none { it.label == label }) return null
        val values = StoredValues(
            longEdgePx = stored.longEdgePx,
            fps = stored.fps,
            bitrateMinBps = stored.bitrateMinBps,
            bitrateMaxBps = stored.bitrateMaxBps,
            degradationStrategy = stored.degradationStrategy,
            autoQuality = stored.autoQuality,
            encoderImpl = stored.encoderImpl,
            preferredCodec = stored.preferredCodec,
            h264HighProfile = stored.h264HighProfile,
            encoderFpsLimit = stored.encoderFpsLimit,
            lowLatencyGameAudio = stored.lowLatencyGameAudio,
        ).toValues() ?: return null
        val settings = CastSettings(
            selection = ProfileSelection.BuiltIn(CustomProfileRules.FALLBACK),
            gameAudio = stored.gameAudio,
            mic = stored.mic,
            micDevice = MicDeviceSource.fromLabel(stored.micDevice) ?: return null,
        )
        val builtIn = QualityProfile.entries.firstOrNull { it.toValues() == values }
        return if (builtIn !== null) {
            settings.copy(selection = ProfileSelection.BuiltIn(builtIn))
        } else {
            settings.withProfileAdded(CustomProfileRules.nextName(emptyList()), values)
        }
    }

    private fun ProfileValues.toStored() = StoredValues(
        longEdgePx = longEdgePx,
        fps = fps,
        bitrateMinBps = bitrateMinBps,
        bitrateMaxBps = bitrateMaxBps,
        degradationStrategy = degradationStrategy.label,
        autoQuality = autoQuality,
        encoderImpl = encoderImpl.label,
        preferredCodec = preferredCodec.label,
        h264HighProfile = h264HighProfile,
        encoderFpsLimit = encoderFpsLimit,
        lowLatencyGameAudio = lowLatencyGameAudio,
        audioOnly = audioOnly,
    )

    /** Null for an unknown label or a value this build does not offer. */
    private fun StoredValues.toValues(): ProfileValues? {
        // v8 named one choice; everything else names the two settings.
        val fromStruggle = struggle?.let { STRUGGLE_V8[it] ?: return null }
        val pressure = degradationStrategy ?: fromStruggle?.first
        val auto = autoQuality ?: fromStruggle?.second
        val values = ProfileValues(
            longEdgePx = longEdgePx,
            fps = fps,
            bitrateMinBps = bitrateMinBps,
            bitrateMaxBps = bitrateMaxBps,
            degradationStrategy = DegradationStrategy.fromLabel(pressure ?: return null) ?: return null,
            autoQuality = auto ?: return null,
            encoderImpl = EncoderImplementation.fromLabel(encoderImpl) ?: return null,
            preferredCodec = PreferredVideoCodec.fromLabel(preferredCodec) ?: return null,
            h264HighProfile = h264HighProfile,
            encoderFpsLimit = encoderFpsLimit,
            lowLatencyGameAudio = lowLatencyGameAudio,
            audioOnly = audioOnly,
        )
        return values.takeIf { it.isValid }
    }
}
