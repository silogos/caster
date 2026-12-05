# Audio-only cast (sound without a picture)

The phone sends its sound — the apps' audio, and the mic if it is on — and no picture. The Mac is the phone's sound card. Decision: [ADR-040](../decisions/ADR-040-a-cast-can-send-sound-without-a-picture.md). Architecture: [audio.md](../architecture/audio.md) §Sound without a picture; protocols: [webrtc.md](../architecture/webrtc.md) (the `session-info` row and *An audio-only cast*), [usb-link.md](../architecture/usb-link.md) (`cast-start`). Design: page "Mobile · as shipped" of `designs/mobile-app.figcraft`, page "Mobile design v9 · Audio only" and desktop frames 27–28 of `designs/desktop-signal-deck.figcraft` ([tools/design/README.md](../../tools/design/README.md)). Tracking: issue #216, PR #217. Released in v0.4.0 (2026-12-06, issue #218).

## What the user does

1. On Home, pick **Audio only** in the profile list — or switch *Audio only* on in a profile of their own, in its Audio card. The row says `sound only · low latency`, and that Android will still ask to share the screen.
2. Tap **Share audio**. Android asks for the microphone (once), then shows its screen-sharing dialog: the same one as for a screen cast. Nothing of the screen is captured.
3. On the Mac the deck goes **ON AIR** and reads **Audio only**. The sound plays on what the Audio and Mic rows say (Speaker, or Caster Audio / Caster Mic). The video window is hidden and **Open video** is disabled: "This cast has no picture."
4. **Stop sharing audio** on the phone, or Stop in its notification. The video window comes back as it was. A screen cast afterwards runs on whatever profile is picked since.

Over the cable it is the same, with **Audio only** picked as the cable's profile.

What a cast carries is a next-cast value: picking Audio only during a screen cast changes nothing until the next cast, and during an audio-only cast the profile list means the next cast.

## How it works

| Piece | Where | What it does |
|---|---|---|
| `QualityProfile.AUDIO_ONLY`, `ProfileValues.audioOnly`, `CastConfig.audioOnly` | phone, `config` | The built-in profile, last in the list: Low latency; its picture values are Balanced's and are never used. The user's own profiles carry the value too. `CastSettingsCodec` v10 stores it; a document from before reads it as off. |
| `MediaCastSession` | phone, `webrtc` | Creates the `MediaProjection` itself: no EGL context, capturer, video track or encoder. `preOpenCapture()` still runs before WebRTC opens its record. The offer has an audio section and no video section. `changeQuality` returns at once. |
| `Payloads.sessionInfo`, `SignalingClient.sendSessionInfo` | phone, `signaling` | `session-info` with `video: false` and no size. Display only: the receiver acts on nothing in it. |
| `CastService` | phone, `service` | No live-quality coordinator and no `DesktopControls`; live-quality requests are ignored. The notification and the waiting states use the audio words. |
| `nextShareStep`, `rememberShareScreenFlow` | phone, `ui/home` | RECORD_AUDIO is asked once, before the consent. Refused: no cast, and a card on Home says why. |
| `HomeScreen`, `ConnectionCard`, `QualityConsoleCard`, `ProfileEditScreen`, `AddProfileSheet` | phone, `ui` | **Share audio** / **Stop sharing audio**; the STATUS readout `audio only`; the encoder and adaptive rows and the virtual-camera card are hidden while it casts. In the editor the Audio card's *Audio only* switch hides the Picture, Behaviour and Encoder cards; their values stay saved. |
| `UsbCastStart`, `UsbCastService` | phone, `usb` | `cast-start` with `video: false`; no `UsbScreen` and no encoder. |
| `webrtc::offer_has_video`, `MediaAnswerer` | receiver | A media offer with no `m=video` line is an audio-only cast, announced when the pc connects — and taken back when it disconnects, fails or closes. |
| `usb_protocol::cast_is_audio_only`, `cast_start_info`, `UsbMedia` | receiver | Reads `cast-start`; no decoder, renderer or frame loop. |
| `video::announce_audio_only`, `audio::sound_plays` | receiver | ON AIR; the sound rule's audio-only input; the video window hidden without saving, and shown again when the cast ends. |
| `window_state.js` | receiver | `audioOnly` in the state: the card's line, the readout, the video button, the sound line and the camera row. |

## Limits

All from ADR-040:

- **Apps that opt out of audio capture are silent** (Spotify, YouTube, Netflix, most games), as in every cast. The Home card keeps its line.
- **Android still asks to share the screen**, and shows its sharing indicator: there is no audio-only consent.
- **Locking the phone ends the cast**, as it ends any cast on this device.
- **Latency is the game audio's:** 254 ms with Low latency, 321 ms with Standard (ADR-033). A sound card would be expected to be quicker.
- **An older receiver** plays the cast only while its video window is open, and shows STANDBY. Both apps ship together.
- **No live switch** between picture and sound during a cast.
- **Over Wi-Fi the Mac's display stays awake** during the cast, as in any cast: the receiver's stay-awake assertion follows the media pc, picture or not. The cable link holds none.

## Verification

**Automated (2026-12-05), all green:**

- Mobile `testDebugUnitTest`: **475 tests, 0 failures, 2 skipped** (452 before). New or extended: `CastSettingsCodecTest` (v10 round trip, a v9 document reading `audioOnly` as off, an unknown v11 refused), `QualityProfileTest` and `CableProfileTest`, `CastUiStateTest`, `EnvelopeCodecTest` (`session-info` with `video: false`), `UsbCastStartTest`, `ShareConsentTest` (a refused RECORD_AUDIO starts no cast), `HomeContentUiTest`, `QualityConsoleCardUiTest`, `ProfileScreensUiTest`.
- Receiver `cargo test --lib`: **136 passed** (133 before) — the sound rule with nothing showing the cast, `offer_has_video`, `parse_session_info` with `video: false`, the tray's line, `cast-start` with and without a picture.
- Receiver deck `node --test ui/window_state.test.mjs`: **26 passed** (20 before) — an audio-only cast on Wi-Fi and on the cable, the cast after it, a drop mid-cast, the camera row.
- `:app:assembleDebug` and `cargo build --release`.

**On the device (TB321FU, Android 16 → M1 Pro; debug 0.3.0 on both; 2026-12-05): four casts run by the product owner — who reported both links fine (08:14: "sudah aman di keduanya").** The lines below are read through `adb` and the receiver's log, without driving the phone.

*Over the cable: 37 minutes, stopped from the phone.*

- **The projection stays up with no display.** `dumpsys media_projection` held one Caster projection (`TYPE_SCREEN_CAPTURE`); `dumpsys display` showed `Display Devices: size=1` and no `VirtualDisplayDevice`, at 13 s, 37 s and 36 min. ADR-040's fallback display is not needed for this.
- **The receiver took the cast for what it is.** `audio-only cast starts over USB (ADR-040): audio "pcm16-48k-stereo", mic false`, *audio-only cast on air*, `first game-audio chunk (1920 bytes) — feeding the engine`, `audio output: External Headphones (48000 Hz, 2 ch)`; no decoder or renderer line. The link carried 1.5–1.6 Mbit/s from the first full sample on: the rate of raw PCM16 stereo at 48 kHz, the same for silence and sound. The cable logs no level, so these minutes show that the stream ran, not what it carried.
- **The phone kept its side.** `UsbCastService` in the foreground at 35 min, with the notification *Casting to the Mac · Your audio is being shared with the desktop.*, and `game audio Active` in its link line. No warning from the app in the log the phone still held, which reaches back seconds on this device.
- **Stop ends it.** The receiver logged `cast stopped by the phone` and *audio-only cast ended*; the phone released its projection (`dumpsys media_projection` shows none) and still has one display device. The video window coming back was not tried: it was closed before the cast.

*Over Wi-Fi: started by the product owner four minutes later — Terminate on the deck, Wireless mode, the phone back by its saved session.*

- **The receiver read the offer.** `the media offer is an audio-only cast: no video section`; *audio-only cast on air* when the pc connected; the `game-audio` channel opened, its first PCM chunk fed the engine, and the engine chose the DataChannel. No decoder, and no warning in the receiver's log.
- **Sound arrived, not silence.** The receiver's level lines show it: the DataChannel's first second was digital silence, and from the next one on the Opus track of the same capture carried about −19 dBFS RMS at the median, with a stereo image in its first seconds.
- **It ran for 2 h 49 min,** until the phone's connection dropped: 74 minutes of sound, and in one stretch 88 minutes of silence with the cast up, then sound again. The engine played 485 million frames of the DataChannel's PCM; 574 underruns, 15.2 s of silence in all. It ended as ADR-040 decides: *audio-only cast ended* and *display sleep allowed again* when the pc disconnected.
- **A known limit, seen:** `display kept awake for the cast` — the receiver held `PreventUserIdleDisplaySleep` for the whole of the cast. The Mac's display stays awake over Wi-Fi, picture or not; the cable holds no such assertion.
- **Not read:** the phone's `dumpsys display` during this cast. The cable was out, so `adb` could not reach the phone; a projection with no display is checked on the cable only.

*Afterwards: a screen cast over the cable, the control.*

- **Unchanged.** On the same builds, after the audio-only casts: `cast starts over USB: 1920x1200 @60 fps`, 75 minutes with Syphon publishing and OBS Virtual Camera switched on and off. Then the cable was unplugged and replugged: `video ended after 243262 frames`, the phone authenticated again with its cable key, and the cast was back 13 s later. It ran 64 minutes more, until the receiver was quit. 446,400 frames to Syphon, 49 dropped.

**Not checked before the release was asked for.** The rest of ADR-040's *Open checks* — what the Mac's volume and *Plays on* rows did with the sound was not reported either:

1. Cable: unplugged and replugged during an audio-only cast carries on. It was tried in a screen cast only.
2. RECORD_AUDIO refused: no cast, and the card on Home.
3. The projection revoked from the status chip: "The audio cast was stopped."
4. An ICE restart (`adb shell am broadcast -n io.github.silogos.caster/.debug.DebugIceRestartReceiver`): the audio carries on.
