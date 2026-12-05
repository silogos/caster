package io.github.silogos.caster.usb

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * The `cast-start` message on the wire (usb-link.md): a picture cast's is
 * what it always was, and an audio-only cast's (ADR-040) adds `video: false`
 * where the size used to be.
 */
@RunWith(RobolectricTestRunner::class)
class UsbCastStartTest {

    @Test
    fun `a picture cast states the encoder's configuration, with no video field`() {
        val json = UsbCastStart.picture(1920, 1200, 120, gameAudio = true, mic = false).toJson()
        assertEquals("cast-start", json.getString("type"))
        assertEquals(1920, json.getInt("w"))
        assertEquals(1200, json.getInt("h"))
        assertEquals(120, json.getInt("fps"))
        assertEquals("pcm16-48k-stereo", json.getString("audio"))
        assertFalse(json.getBoolean("mic"))
        assertFalse("an older receiver must read it as it always did", json.has("video"))
    }

    @Test
    fun `an audio-only cast says video false, with no size and no frame rate`() {
        val json = UsbCastStart.audioOnly(gameAudio = false, mic = true).toJson()
        assertEquals("cast-start", json.getString("type"))
        assertFalse(json.getBoolean("video"))
        assertFalse(json.has("w"))
        assertFalse(json.has("h"))
        assertFalse(json.has("fps"))
        assertTrue(json.isNull("audio"))
        assertTrue(json.getBoolean("mic"))
    }
}
