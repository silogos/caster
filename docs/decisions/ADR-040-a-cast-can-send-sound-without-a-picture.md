# ADR-040: A cast can send sound without a picture

- **Status:** accepted (2026-12-06, product owner: "sudah aman di keduanya"). They chose the direction and approved the plan on 2026-12-05, ran both links on the device the same day, and asked for the release the next morning. Amends [ADR-029](ADR-029-sound-follows-syphon-and-a-chosen-output.md) (sound follows the picture) and extends [ADR-024](ADR-024-custom-profiles.md) (what a profile holds). Tracking: issue #216; [roadmap](../development/roadmap.md) Feature 2026-12a.

## Context

The product owner asked for a DAC version (2026-12-05: "buatkan versi dac, jadi mobile hanya mengirim suara saja"): the phone sends only its sound, and the desktop is its sound card.

Caster always sent the screen. Nothing ran without a picture:

- **Phone, Wi-Fi.** `MediaCastSession.negotiate()` returned without a video track, and the `MediaProjection` was created inside `ScreenCapturer`, together with the VirtualDisplay.
- **Phone, cable.** `cast-start` always declared `w`, `h` and `fps`, and the cast built a `UsbScreen` and a video encoder.
- **Receiver.** A cast was live only once a video frame arrived. Sound played only while the video window, Syphon or the OBS camera was on (ADR-029).

So an offer with audio and no video was already accepted on the Mac, and its sound reached the engine, but the deck stayed on STANDBY and the sound waited for a video window that then showed NO INPUT.

**Platform facts that bound the design.**

1. `AudioPlaybackCapture` needs a live `MediaProjection`. It does not need a VirtualDisplay. The only way to get one is Android's screen-sharing consent (`createScreenCaptureIntent()`); there is no audio-only consent, and the status-bar sharing indicator stays on.
2. Capture is opt-out per app ([ADR-003](ADR-003-two-audio-track-architecture.md), [audio.md](../architecture/audio.md)). Spotify, YouTube and Netflix stay silent. The product owner accepted this on 2026-12-05: the mode is for apps that allow capture.
3. This OS build stops a projection at screen lock ([reliability.md](../features/reliability.md), case L2). Nothing at app level can keep a cast running past that.

## Decision

1. **Audio-only is a value of a profile, in the one app.** `ProfileValues.audioOnly` joins the values a profile fixes (ADR-024: a profile is everything that shapes a cast). A fixed built-in profile, **Audio only**, joins the list after Capture; the user's own profiles can choose it in their Audio card. It is not a second app.
2. **The same cast, minus the picture.** The `media` pc, the playback-capture ADM, the `game-audio` DataChannel and the mic's own pc are unchanged. What does not exist in an audio-only cast: the video track, the encoder, the VirtualDisplay, the rotation listener, auto quality, live quality and the virtual camera. The thermal readout stays.
3. **The projection exists without a VirtualDisplay.** No screen pixel is captured, composited or sent. The order that keeps stereo capture clean is kept: the projection goes live, `preOpenCapture()` opens the capture record, then WebRTC opens its own record. If a device stops a projection that has no display, the fallback is a minimal display; that finding goes here.
4. **RECORD_AUDIO is required.** A screen cast survives a denied permission as video-only (the consent ladder's rule). An audio-only cast has nothing else to send, so a denial ends the ladder before the screen-sharing dialog, with a simple message. A session that finds no audio track fails instead of negotiating an empty pc. Game audio switched off keeps its meaning: the track stays and is muted.
5. **What a cast carries is a next-cast value.** Picking Audio only during a screen cast selects it for the next cast and steers nothing. During an audio-only cast the profile list means "for the next cast", as it does when idle.
6. **The receiver recognises the cast from what arrives, never from a display-only message.** Over Wi-Fi the media offer has no `m=video` line; over the cable `cast-start` carries `video: false`. Sound and ON AIR follow that. `session-info` keeps its contract: the desktop shows it and acts on nothing in it.
7. **An audio-only cast always plays** (amends ADR-029 decision 1). The window, Syphon and the camera are left out of the rule for it, because there is no picture for them to show. Each track's own on/off, volume and Plays on still apply. When such a cast goes on air, the receiver hides its video window (it has nothing to show) and disables **Open video** with "This cast has no picture." A window that was open is shown again when the cast ends or waits for its link: the cast does not change the user's window, and the saved preference is not touched.
8. **The protocol changes by optional fields only.** `session-info` gains `video` and `cast-start` gains `video`; absent means a picture cast, which is every older phone. On an audio-only cast the size and frame rate are omitted. The envelope `v`, the negotiated `proto` and `LINK_VERSION` stay: a field an older peer can ignore does not make it refuse the link. `usb-link.md` says so in its versioning rule, as `pairing.md` already does.
9. **Built-in defaults.** Audio only uses Low latency: raw PCM16 on the DataChannel, which is lossless where the Opus track is compressed (ADR-033).

| Option | Verdict |
|---|---|
| A second app, "Caster DAC", or a product flavor | Rejected by the product owner. It needs a second application id, a second release and a second pairing, against ADR-026's one product version. |
| A live switch that drops the picture mid-cast | Not in this change. It needs the projection and the track set to change under a running cast. A follow-up if it is wanted. |
| `w`/`h`/`fps` of `0` instead of a `video` field | Rejected: a magic value, and an old receiver would print "0×0 · 0 fps". |
| A `proto` or `LINK_VERSION` bump | Rejected. Both refuse an older peer, which would end every cable pairing for a field that peer can ignore. |
| Gate audio-only on a new `proto` | Rejected. The receiver answers proto 1 only, and the phone's proto 2 means the virtual camera; a third number would claim that too. |
| Keep a 1×1 VirtualDisplay from the start | Not while it is unproven that one is needed. It costs a composition a frame and captures screen pixels for nothing. Decision 3 names the fallback. |
| A bit-perfect or hi-res output mode | Not in this change. The playout is the game audio's, with its ±1 % rate control (ADR-020). |

## Consequences and risks

- **Privacy and battery.** In Audio only no screen pixel is captured, and the video encoder never runs.
- **Android still asks to share the screen,** and shows its sharing indicator. The profile's line says so, so the dialog does not read as the wrong mode.
- **Locking the phone ends the cast,** as it ends any cast on this device.
- **Opted-out apps are silent,** as in every cast. The row keeps saying "This app's audio can't be captured."
- **An older receiver with a newer phone** plays an audio-only cast only while its video window is open, and shows STANDBY. Both apps are released together (ADR-026), and the protocols decide compatibility, so there is no gate.
- **Latency is the game audio's:** 254 ms measured with Low latency and 321 ms with Standard (ADR-033). A sound card would be expected to be quicker; most of that is inside Android's playback capture and out of the app's reach.

## Open checks

*Results, 2026-12-05: TB321FU (Android 16) → M1 Pro, debug build 0.3.0 on both sides. Four casts were run by the product owner and read through `adb` and the receiver's log. The last word on sound is theirs (08:14: "sudah aman di keduanya"). The three unchecked lines were not run before the release was asked for.*

- [x] A projection with no VirtualDisplay **stays up** on the TB321FU (Android 16): over the cable, for 37 minutes, until the phone stopped it. `dumpsys media_projection` held one Caster projection of `TYPE_SCREEN_CAPTURE`; `dumpsys display` showed one display device and no `VirtualDisplayDevice` at 13 s, 37 s and 36 min; `UsbCastService` was the foreground service at 35 min. The receiver logged the `cast-start` as audio-only, *audio-only cast on air* and the first game-audio chunk feeding the engine, and no decoder. The fallback of decision 3 is not needed for this.
- [x] Wi-Fi: **the receiver takes the offer for what it is, and sound reaches the output.** *The media offer is an audio-only cast: no video section*; *audio-only cast on air* when the pc connected; the `game-audio` channel opened and its PCM fed the engine, which chose the DataChannel. The level lines show what arrived: digital silence for the first second, then sound — the Opus track of the same capture at about −19 dBFS RMS at the median, a stereo image in its first seconds. The cast ran for 2 h 49 min, until the phone's connection dropped: 74 minutes of sound and, in one stretch, 88 minutes of silence with the cast up; 574 underruns, 15.2 s of silence in all, and no warning in the receiver's log. It ended as decided: *audio-only cast ended* and *display sleep allowed again* when the pc disconnected. `Display kept awake for the cast` for the whole time: the known limit. Not read: the phone's `dumpsys display` during this cast, because the cable was out and `adb` could not reach it. The projection without a display is checked on the cable only.
- [x] Cable: **Stop** ends the cast. Stopped from the phone at minute 37: the receiver logged *cast stopped by the phone* and *audio-only cast ended*, and the phone released its projection. The window that comes back was not tried: it was closed before the cast.
- [x] **Heard on both links.** The product owner, after both casts (2026-12-05, 08:14): "sudah aman di keduanya" — fine on both. The receiver's lines agree for Wi-Fi. The cable path logs no level, so for it this report is the evidence.
- [x] A screen cast is unchanged. Over the cable, on the same builds, after the audio-only casts: 1920×1200 at 60 fps for 75 minutes, Syphon publishing and OBS Virtual Camera tried; then the cable was unplugged and replugged, and the cast was back 13 s later and ran 64 minutes more, until the receiver was quit. 446,400 frames to Syphon, 49 dropped.
- [ ] Cable: unplug and replug within the window **during an audio-only cast**. The replug happened in a screen cast only (the line above).
- [ ] A denied RECORD_AUDIO starts no cast and shows the message. Not tried.
- [ ] A revoked projection ends the cast with the audio message. Not tried.
- [ ] An ICE restart keeps the audio running. Not tried.
