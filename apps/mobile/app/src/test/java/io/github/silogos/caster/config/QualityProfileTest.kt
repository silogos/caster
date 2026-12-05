package io.github.silogos.caster.config

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The built-in profiles: each carries its own label into the cast (the
 * display-only label the desktop's status line shows, webrtc.md), and a
 * quality level that matches none of them is named "custom".
 * Phase11 adds the thermal acceptance: the three thermal profiles
 * (thermal.md) must map to measurably distinct send targets.
 */
class QualityProfileTest {

    @Test
    fun `default settings map to the balanced preset label`() {
        assertEquals("balanced", CastSettings.default().toConfig().profile)
    }

    @Test
    fun `the thermal presets carry their thermal vocabulary`() {
        assertEquals("cool", QualityProfile.COOL.label)
        assertEquals("balanced", QualityProfile.BALANCED.label)
        assertEquals("performance", QualityProfile.PERFORMANCE.label)
        assertEquals("sharp", QualityProfile.SHARP.label)
    }

    /**
     * The Phase11 acceptance behind "profiles switch measurably distinct
     * encoder configs": no two of the thermal profiles (cool · balanced ·
     * performance, thermal.md) may share a whole encoder target — switching
     * between any two must change what the sender actually sends.
     */
    @Test
    fun `every thermal profile maps to a distinct encoder target`() {
        val thermal = listOf(QualityProfile.COOL, QualityProfile.BALANCED, QualityProfile.PERFORMANCE)
        val targets = thermal.map { Triple(it.longEdgePx, it.fps, it.bitrateMinBps to it.bitrateMaxBps) }
        assertEquals(thermal.size, targets.toSet().size)
        // And the distinct pairs, spelled out (no hiding behind the set):
        // cool is the smallest target, performance raises fps and the window.
        assertEquals(960, QualityProfile.COOL.longEdgePx)
        assertEquals(30, QualityProfile.COOL.fps)
        assertEquals(1280, QualityProfile.BALANCED.longEdgePx)
        assertEquals(30, QualityProfile.BALANCED.fps)
        assertEquals(1280, QualityProfile.PERFORMANCE.longEdgePx)
        assertEquals(60, QualityProfile.PERFORMANCE.fps)
    }

    @Test
    fun `every built-in profile maps to its own label`() {
        for (preset in QualityProfile.entries) {
            val config = CastSettings.default().withSelection(ProfileSelection.BuiltIn(preset)).toConfig()
            assertEquals(preset.label, config.profile)
        }
    }

    @Test
    fun `a tweaked value makes the label custom`() {
        assertEquals(
            "custom",
            profileLabelFor(longEdgePx = 1280, fps = 30, bitrateMinBps = 4_000_000, bitrateMaxBps = 5_000_000),
        )
        assertEquals(
            "custom",
            profileLabelFor(longEdgePx = 1920, fps = 30, bitrateMinBps = 4_000_000, bitrateMaxBps = 6_000_000),
        )
        assertEquals(
            "custom",
            profileLabelFor(longEdgePx = 1280, fps = 60, bitrateMinBps = 4_000_000, bitrateMaxBps = 6_000_000),
        )
    }

    @Test
    fun `a manual window that happens to equal a preset window is that preset, not custom`() {
        assertEquals(
            "sharp",
            profileLabelFor(longEdgePx = 1920, fps = 30, bitrateMinBps = 8_000_000, bitrateMaxBps = 12_000_000),
        )
    }

    @Test
    fun `toConfig carries the audio defaults through`() {
        val config = CastSettings.default().copy(gameAudio = false, mic = true).toConfig()
        assertEquals(false, config.gameAudio)
        assertEquals(true, config.mic)
        assertEquals(CastConfig.DEGRADATION_BALANCED, config.degradationPreference)
    }

    @Test
    fun `toConfig carries a profile's auto-quality choice through`() {
        assertEquals(true, CastSettings.default().toConfig().autoQuality)
        val off = QualityProfile.BALANCED.toValues().copy(autoQuality = false)
        assertEquals(false, CastSettings.default().withProfileAdded("Fixed", off).toConfig().autoQuality)
    }

    /** Phase12: the inverse mapping — naming an auto-quality level for the user. */
    @Test
    fun `matchingProfile inverts the preset targets`() {
        for (preset in PICTURE_PROFILES) {
            assertEquals(
                preset,
                matchingProfile(preset.longEdgePx, preset.fps, preset.bitrateMinBps, preset.bitrateMaxBps),
            )
        }
        assertNull(matchingProfile(longEdgePx = 1280, fps = 30, bitrateMinBps = 4_000_000, bitrateMaxBps = 5_000_000))
    }

    /** ADR-040: the built-in Audio only profile sends sound and no picture, on raw sound. */
    @Test
    fun `Audio only casts no picture and uses the raw-sound channel`() {
        val values = QualityProfile.AUDIO_ONLY.toValues()
        assertTrue(values.audioOnly)
        assertTrue(values.lowLatencyGameAudio)
        assertTrue(values.isValid)
        val config = CastSettings.default().withSelection(ProfileSelection.BuiltIn(QualityProfile.AUDIO_ONLY)).toConfig()
        assertEquals("audio-only", config.profile)
        assertEquals(true, config.audioOnly)
        assertEquals(true, config.lowLatencyGameAudio)
    }

    /**
     * Its picture values are placeholders that are never sent, so they name
     * no picture profile: a cast running on them is not "audio-only".
     */
    @Test
    fun `Audio only is never the name of a picture`() {
        val audioOnly = QualityProfile.AUDIO_ONLY.toValues()
        assertEquals(
            QualityProfile.BALANCED,
            matchingProfile(audioOnly.longEdgePx, audioOnly.fps, audioOnly.bitrateMinBps, audioOnly.bitrateMaxBps),
        )
        assertFalse(QualityProfile.AUDIO_ONLY in PICTURE_PROFILES)
        assertEquals(QualityProfile.entries.size - 1, PICTURE_PROFILES.size)
    }
}
