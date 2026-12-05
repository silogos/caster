package io.github.silogos.caster.ui.home

import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import io.github.silogos.caster.config.CastSettings
import io.github.silogos.caster.config.ProfileSelection
import io.github.silogos.caster.config.QualityProfile
import io.github.silogos.caster.service.CastState
import io.github.silogos.caster.service.ConnectedDesktop
import io.github.silogos.caster.service.VcCapability
import io.github.silogos.caster.service.VirtualCameraUiState
import io.github.silogos.caster.ui.theme.CasterTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * Home renders every cast state and routes the transport button to the
 * right action (Compose on Robolectric — mobile review 2026-11-09, group G).
 */
@RunWith(RobolectricTestRunner::class)
class HomeContentUiTest {

    @get:Rule
    val compose = createComposeRule()

    private var shares = 0
    private var stops = 0

    private fun show(
        castState: CastState,
        settings: CastSettings = CastSettings.default(),
        encoderInUse: String? = null,
        vcState: VirtualCameraUiState = VirtualCameraUiState(),
    ) {
        compose.setContent {
            CasterTheme {
                HomeContent(
                    castState = castState,
                    connection = ConnectedDesktop.State.Connected("Gaming PC"),
                    settings = settings,
                    onShareScreen = { shares++ },
                    onStopShareScreen = { stops++ },
                    encoderInUse = encoderInUse,
                    vcState = vcState,
                )
            }
        }
    }

    @Test
    fun `connected and idle - standby, and the transport button shares the screen`() {
        show(CastState.Idle)
        compose.onNodeWithText("Standby", ignoreCase = true).assertExists()
        compose.onNodeWithText("Share screen").performScrollTo().performClick()
        assertEquals(1, shares)
        assertEquals(0, stops)
    }

    @Test
    fun `starting reads STARTING`() {
        show(CastState.Starting("Gaming PC"))
        compose.onNodeWithText("Starting", ignoreCase = true).assertExists()
    }

    @Test
    fun `casting - on air, and the transport button stops only the share`() {
        show(CastState.Casting("Gaming PC", startedAtMillis = System.currentTimeMillis()))
        compose.onNodeWithText("On air", ignoreCase = true).assertExists()
        compose.onNodeWithText("Stop share screen").performScrollTo().performClick()
        assertEquals(1, stops)
        assertEquals(0, shares)
    }

    @Test
    fun `a failed cast reads FAULT and shows its plain-words message`() {
        val message = "Couldn't connect to the desktop. Make sure both devices are on the same Wi-Fi network."
        show(CastState.Failed(message))
        compose.onNodeWithText("Fault", ignoreCase = true).assertExists()
        compose.onNodeWithText(message).assertExists()
    }

    // ---- Audio only (ADR-040) ----

    @Test
    fun `with Audio only selected, the button shares audio`() {
        show(CastState.Idle, settings = CastSettings.default().withSelection(ProfileSelection.BuiltIn(QualityProfile.AUDIO_ONLY)))
        compose.onNodeWithText("Share audio").performScrollTo().performClick()
        assertEquals(1, shares)
        compose.onNodeWithText("Share screen").assertDoesNotExist()
    }

    @Test
    fun `an audio-only cast stops with its own words, and shows none of the picture's rows`() {
        show(
            CastState.Casting("Gaming PC", startedAtMillis = System.currentTimeMillis(), audioOnly = true),
            encoderInUse = "c2.qti.avc.encoder",
            vcState = VirtualCameraUiState(capability = VcCapability.Ready),
        )
        compose.onNodeWithText("On air", ignoreCase = true).assertExists()
        compose.onNodeWithText("audio only").assertExists()
        compose.onNodeWithText("Stop sharing audio").performScrollTo().performClick()
        assertEquals(1, stops)
        compose.onNodeWithText("Stop share screen").assertDoesNotExist()
        compose.onNodeWithText("Encoder: c2.qti.avc.encoder").assertDoesNotExist()
        compose.onNodeWithText("Virtual camera").assertDoesNotExist()
    }

    @Test
    fun `a screen cast still shows the encoder and the virtual camera`() {
        show(
            CastState.Casting("Gaming PC", startedAtMillis = System.currentTimeMillis()),
            encoderInUse = "c2.qti.avc.encoder",
            vcState = VirtualCameraUiState(capability = VcCapability.Ready),
        )
        compose.onNodeWithText("Encoder: c2.qti.avc.encoder").assertExists()
        compose.onNodeWithText("Virtual camera").assertExists()
    }
}
