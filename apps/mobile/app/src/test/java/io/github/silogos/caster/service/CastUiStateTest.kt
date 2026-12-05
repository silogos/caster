package io.github.silogos.caster.service

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** ADR-040: a live cast says whether it sends sound and no picture. */
class CastUiStateTest {

    @Test
    fun `a live cast states whether it is audio-only, on both links and through a wait`() {
        assertTrue(CastState.Casting("Gaming PC", 5L, audioOnly = true).isAudioOnly())
        assertTrue(CastState.Interrupted("Gaming PC", CastLink.CABLE, 1L, 2L, 5L, audioOnly = true).isAudioOnly())
        assertTrue(CastState.Interrupted("Gaming PC", CastLink.WIFI, 1L, 2L, audioOnly = true).isLive())
    }

    @Test
    fun `a picture cast, and no cast at all, are not audio-only`() {
        assertFalse(CastState.Casting("Gaming PC", 5L).isAudioOnly())
        assertFalse(CastState.Interrupted("Gaming PC", CastLink.WIFI, 1L, 2L).isAudioOnly())
        assertFalse(CastState.Starting("Gaming PC").isAudioOnly())
        assertFalse(CastState.Idle.isAudioOnly())
        assertFalse(CastState.Failed("stopped").isAudioOnly())
    }
}
