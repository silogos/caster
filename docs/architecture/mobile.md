# Mobile Application Architecture (Android)

Status: Phases 1–12 (implemented; the cast session — `webrtc`/`capture`/`config`/`service` — is service-owned since Phase6, [features/cast-session.md](../features/cast-session.md); game audio on the `media` PC since Phase 7, [features/game-audio.md](../features/game-audio.md); the mic on its own `mic` PC since Phase 8, [features/microphone.md](../features/microphone.md); the configuration-owner settings UI (home page) + persistence since Phase 10, [features/cast-settings.md](../features/cast-settings.md); thermal profiles + read-only monitoring since Phase 11, [features/thermal.md](../features/thermal.md); stats/thermal-driven auto quality since Phase 12, [features/adaptive-quality.md](../features/adaptive-quality.md); the pairing screens polished in Phase 13, [features/pairing.md](../features/pairing.md); sound without a picture since [ADR-040](../decisions/ADR-040-a-cast-can-send-sound-without-a-picture.md), [features/audio-only-cast.md](../features/audio-only-cast.md)).

## Role

The Android app is the **sender and the configuration owner**. It captures screen, game audio, and microphone; encodes and sends them via WebRTC; and owns every cast setting.

## Technology choices

| Choice | Value | Why |
|---|---|---|
| Language | Kotlin | Platform APIs (`MediaProjection`, `AudioPlaybackCapture`, FGS, HW codecs) are the critical path; anything cross-platform would wrap them in native modules anyway. |
| UI | Jetpack Compose + Material 3 | Small surface (pairing, status, settings); modern default. |
| Async | Coroutines + Flow | Natural fit for session state and service ↔ UI event streams. |
| minSdk | **29 (Android 10)** | `AudioPlaybackCapture` requires API 29; making it the floor keeps one clean audio architecture. |
| WebRTC | `io.getstream:stream-webrtc-android` | Actively published prebuilt of Google's libwebrtc; same `org.webrtc` API; no native build step. [ADR-001](../decisions/ADR-001-tech-stack.md) |
| QR scanning | CameraX + ML Kit barcode (bundled) | Decided in Phase 3: fully on-device (bundled model, no network dependency), best scanning reliability; +~4 MB APK. |

Exact dependency versions are pinned when the project is created in Phase 1.

## Planned module layout

Small, explicit modules — no giant `CastManager` (see AGENTS.md):

```text
io.github.silogos.caster/
├── ui/            # Compose screens: Scan (the launch screen), Home (the connected hub: the profile list + audio), Profiles (edit one, add one — ADR-024)
├── pairing/       # QR scan, payload parsing, pairing state machine, saved-session store (SavedDesktops + TrustVault, ADR-006)
├── hotspot/       # Hotspot pairing mode (ADR-011): pure HotspotMachine + the LocalOnlyHotspot platform wrapper (HotspotControl)
├── signaling/     # WebSocket client, protocol envelope, message types
├── webrtc/        # PeerConnectionFactory setup, the two PeerConnections, track wiring, encoder-factory policy
├── capture/       # MediaProjection virtual display + video frame source
├── audio/         # PlaybackCapture ADM (game audio), mic capture
├── service/       # CastService (the cast's FGS) + its per-concern helpers + ConnectedDesktop (the desktop-relationship holder: Saved/Connected, ADR-006)
├── config/        # Cast settings (built-in and the user's own profiles, persistence, the one CastConfig conversion)
├── thermal/       # Thermal status monitoring (read-only diagnostics; Phase11)
├── adaptive/      # Auto-quality policy machine: stats + thermal in, announced level changes out (Phase12)
└── diagnostics/   # Structured logging facade
```

Dependency direction: `ui` and `service` drive the session; `pairing`, `signaling`, `webrtc`, `capture`, `audio`, `thermal`, `adaptive`, `config` are independent of UI. `adaptive` is pure policy (no Android, no WebRTC types) — `service` feeds it samples and applies its announcements to `webrtc`. `signaling` knows nothing about media; `webrtc` knows nothing about sockets.

## Session architecture

- **`CastService`** is a **foreground service** (type `mediaProjection`, plus `microphone` while the mic session is on — `CastForegroundTypes`) that owns the whole cast session: MediaProjection, the peer connections, **and the pairing signaling connection** (handed over by the pairing machine at cast start — Phase6). The Activity is only UI; the cast survives the app being backgrounded while a game runs, the scan screen being left, and the task being removed. The mic type is added/removed at the mic toggle because Android11+ silences a backgrounded app's microphone unless its FGS declares the type (found live on Android16 — [features/microphone.md](../features/microphone.md)). For exactly the cast's lifetime the service also holds a **WifiLock** (`WIFI_MODE_FULL_LOW_LATENCY`, acquired at cast start, released on every teardown path — issue #86/ADR-009): the radio stays out of aggressive power-save while the app is backgrounded during a game, the platform half of surviving transient mid-game UDP outages (the media session's ICE-restart ladder is the other half).
- **`CastService` is a lifecycle shell, not a "CastManager"** (AGENTS.md; split 2026-11-09, mobile review group E). It owns the session/socket handover, the foreground-type declaration and the one idempotent teardown, and delegates each concern to a small helper that lives for exactly the cast: `MicController` (the `mic` pc, live device pick, plug/unplug settle), `LiveQualityCoordinator` (the live quality readout, the auto-quality policy and the user's live pick — JVM-tested), `DesktopControls` (virtual camera + audio routing over proto 2), `CastThermalWatch`, `CastWifiLock` and `CastNotifications`. The helpers publish into the service's `StateFlow`s, so the UI-facing API (`CastService.state`, `requestX(...)`) did not change. Why helpers and not separate services: one FGS must own the projection and the socket for the cast's whole lifetime (Android 14 ordering, the stop policy below); splitting the *code* keeps that single owner.
- **Ordering constraint (Android 14+):** the service enters the foreground *before* `createVirtualDisplay`/projection starts, and the media-projection consent result is obtained *before* the service starts. Implemented: consent → handover → foreground → projection.
- **A cast with sound and no picture** ([ADR-040](../decisions/ADR-040-a-cast-can-send-sound-without-a-picture.md), [audio.md](audio.md) §Sound without a picture). A profile says so with `audioOnly` (`ProfileValues`, `CastConfig`): the built-in **Audio only** profile, or the user's own. `MediaCastSession` then creates the `MediaProjection` itself — the consent is still Android's screen-sharing dialog — with no EGL context, capturer, video track or encoder, and negotiates the `media` pc with its audio track alone. Auto quality and live quality do not run, `DesktopControls` is not bound, and `changeQuality` returns at once. Over the cable `UsbCastService` builds no `UsbScreen` and no encoder, and `UsbCastStart` writes `cast-start` with `video: false`. RECORD_AUDIO is required: `nextShareStep` asks for it once before the consent, and a refusal shows a card instead of a cast.
- **Stop policy (redesigned, designs/mobile-app.html; persistent session since ADR-006):** there are two distinct exits. **"Stop share screen"** stops only the cast (video, mic, thermal, auto-quality, FGS) and hands the pairing socket back to **`ConnectedDesktop`** — an app-scoped holder; no `bye` is sent, and the Home hub shows the connected state so the next Share needs no new scan. **"Disconnect"** is connection-level only (refined 2026-10-30): it stops the cast and closes the connection with a plain `bye user-ended` — the saved session survives (the desktop keeps its no-input stage; the next Connect is one tap). **"Terminate"** is the session-level exit: `bye {reason: "forget"}` + the saved-desktop store cleared on both sides — the next pairing is a fresh QR scan. Cast-only failures (projection revoked, pipeline errors) keep the connection; desktop-gone failures (bye, connection lost) drop the *socket* but keep the *saved session* — `ConnectedDesktop` lands in `Saved` and Home shows the one-tap **Connect** hero button (the Disconnect slot morphs into Connect; the QR-less resume is `PairingClient.startSaved` + `hello {resume}`). The service still stops on every exit — no background process holds a socket beyond `ConnectedDesktop`'s process-lifetime holder, and every lifecycle edge funnels through one idempotent teardown. (The Phase6 rule "ending a cast ends the pairing" is superseded; a *system kill* still ends the cast but the saved session survives it — a relaunch offers Connect.)
- Session state is exposed to the UI as a `StateFlow` (`Idle` / `Starting` / `Casting` / `Failed`), rendered by both the home and scan screens — not via callbacks scattered across classes.
- **Home's UI structure (v3 port, designs/mobile-app.html):** the app bar is the console's nameplate + annunciator — the brand mark (lit amber while on air), the launcher name in mono caps, and the machine's state word (`STANDBY` / `STARTING` / `ON AIR` / `FAULT`; ON AIR carries the screen's only blinking tally). The hero is the destination plate (desktop name + Disconnect, wordless otherwise). The **quality console** — one card directly under the transport button in *both* states, a list of profiles (the built-in ones, Audio only last, then the user's own, then *Add profile*; [ADR-024](../decisions/ADR-024-custom-profiles.md)) — is where quality lives: idle a pick selects the profile for the next cast; casting it steers the **running** cast through `CastService.requestSetLiveQuality` → the same live path the adaptive policy uses (`MediaCastSession.changeQuality`), with auto quality *reset* onto the new values (the controller is rebuilt with them as its ceiling) and the persisted settings untouched — "until the cast ends". (An audio-only cast has no picture to steer: there the list means the next cast, ADR-040.) The card's **STATUS** zone (casting only) carries the readout header — amber timecode + shorthand quality (`720p30 · 3–6M`, from `CastService.liveQuality`, published even when auto quality is off) — over the thermal/adaptive lamps. The gear opens the **Advanced-only** settings screen (always expanded; the auto-quality master switch is its first block, as an On/Off chip pair).
- **Accessibility contract (mobile review 2026-11-09, group F; spec: `designs/mobile-ux-a11y.figcraft`):**
  - **Switches.** A switch row (`IconListRow(checked, onCheckedChange)`) is one toggleable node with `Role.Switch`, so TalkBack reads its title, subline and state together; the drawn switch has no node of its own.
  - **Tabs and chips.** Tabs are `selectable` with `Role.Tab`, and chips are selectable Surfaces with `Role.RadioButton`, so both announce which one is selected. Icon buttons describe their action ("Back"), not the screen.
  - **Size.** Compose already gives every clickable a 48dp touch area, so a 40dp chip or icon button meets Material's guideline. Text and transport buttons use a minimum height rather than a fixed one: the old fixed 40dp squeezed a 14sp label to 24dp at 200% font. Both rules are measured with native text metrics in `AccessibilityUiTest`.
  - **The mic row follows the real state, casting or not.** With the mic switched on and RECORD_AUDIO missing, the row is drawn **off** with its reason. Android has no "permanently denied" query: `shouldShowRequestPermissionRationale` is false both before the first ask and once Android stops asking (Android 11+: the second denial). A persisted "has asked" flag (`MicPermission.kt`) tells the two apart, and once Android stops asking the row offers **Open settings** (app info). Returning with the grant restores the ordinary row and, mid-cast, starts the mic. Known limitation: on Android 11+, dismissing the dialog without answering also leaves no rationale, so the row can offer settings one step early.
- **Consent mode pitfall (Android 14+):** the projection dialog defaults to *Share one app*; a single-app share ends the moment that app leaves the foreground. Users must choose *Share full screen*. Handled cleanly (it is a normal projection-revoked stop), and since Phase13 the scan screen carries a UX affordance: a hint under the cast trigger — "When your phone asks what to share, choose 'Share full screen'."

### The link is chosen first (ADR-037)

`link/LinkMode` is the one owner of the mode. A saved pairing decides it at launch (its link wins: `CableTrust` → Cable, `SavedDesktops` → Wireless); before pairing, the user's choice is kept (`caster.link`) so a plug-in that launches the app finds it in Cable mode; with neither, the app opens on the choice and nothing runs. `MainActivity` draws the screen from `LinkMode.mode` / `paired`: the choice → Scan (Wireless, with Back) or the cable guide (Cable) → Home.

| Mode | Runs | Never runs |
|---|---|---|
| **Wireless** | the Wi-Fi pairing; signaling and WebRTC only on Connect / Share (`CastService`) | the accessory: `UsbLink.attachFrom` returns, and the `.CableEntry` activity-alias carrying `USB_ACCESSORY_ATTACHED` is disabled, so Android doesn't even offer "Open Caster?" |
| **Cable** | the accessory (`UsbLink`, `UsbCastService`) | any signaling socket, WebRTC or WifiLock |

One pairing at a time: `LinkMode.paired` removes the other link's pairing. Terminate (either link) ends the pairing and returns to the choice. Home's top is **one connection card and one big button** (`ConnectionCard.kt`), drawn from `linkUi()` (`LinkUi.kt`, pure, `LinkUiTest`): which computer, over which link, Connected / Not connected / Reconnecting (with ADR-036's countdown), a hint, the footer (Disconnect for Wireless; a red Terminate; none while a cast runs or waits), and the next step (Connect, Share, Share greyed for an unplugged cable, Stop). It reads only the active link's state, so the card can't mix the two links. The profile list follows the pairing's link (Cable: the cable's profile, CABLE). The old hero and `UsbLinkCard` / `CastWaitingCard` are gone.

### The cast over a USB cable (ADR-034)

A separate, small path in the `usb` package. It is not a mode of `CastService`, because that service is built around the WebRTC session:
- `UsbLink` owns the accessory link between casts, like `ConnectedDesktop` owns the signaling connection. It opens the accessory in Cable mode only, refuses a receiver whose accessory version string is not `2`, stores the cable pairing (`pairing/CableTrust`, sealed by the `TrustVault`, excluded from backup) when the computer allows the phone, and forgets it on Terminate or the computer's `bye forget`.
- `UsbHandshake` (pure) runs link v2's handshake: `auth` with the stored cable key, or enrolment — `CableKey` (ECDH P-256 with `KeyPairGenerator("EC")` / `KeyAgreement("ECDH")`, HKDF-SHA256) makes the key, the phone proves it, and the computer's user allows. Its tests pin the receiver's vectors.
- `UsbCastService` (FGS `mediaProjection`) owns one cable cast: `UsbVideoEncoder`, which drives MediaCodec directly (a picture cast only), `UsbGameAudioCapture`, which reads playback capture as 10 ms PCM16, and `UsbMicCapture`.

`UsbVideoEncoder`'s drain thread is the only thread that touches the codec once it runs: it copies each access unit straight into one link frame (one copy, `UsbFrame.framed`), and on its way out it stops and releases the codec. `stop()` only releases the VirtualDisplay and signals the thread, so a cable pulled mid-cast can never release the codec under a call in flight. Whichever ends first — `stop()` or the loop itself (link gone, codec error) — owns the end, so `onStopped` fires at most once. The video write is still synchronous on that thread and shares the link's write lock with audio and control; whether that costs frames at 120 fps is unmeasured.

**A cast outlives its link** ([ADR-036](../decisions/ADR-036-a-cast-survives-a-five-minute-drop.md)). Over the cable, `UsbCastService` owns the cast's one VirtualDisplay (`UsbScreen`, created once per projection as Android 14+ requires; an audio-only cast has none to keep — only its audio stops, ADR-040). When the link closes mid-cast, the encoder, game audio and mic stop and the display has no surface (nothing captured), while the projection, the display and the mic's service type stay. `UsbCastDrop` (pure) decides: the same `desktopId` Ready again within `CastDropWindow.MS` (5 min) puts a new encoder's surface on the same display and resends `cast-start`; another desktop or the window running out ends the cast. Over Wi-Fi the same window bounds the ICE ladder and, during a cast, the socket's reconnects (webrtc.md). Both paths show `CastState.Interrupted` on Home (`RECONNECTING`, a countdown, Stop) and in the notification.

`UsbMicCapture` follows ADR-004: source `MIC`, the chosen input at its own rate, resampled to the link's 48 kHz mono. Adaptive quality, thermal steering and live quality changes do not exist on this path yet. Wire format: [usb-link.md](usb-link.md).

## Permissions

| Permission | Purpose | When requested |
|---|---|---|
| `INTERNET` | WebSocket + WebRTC | Install time |
| `FOREGROUND_SERVICE` + `FOREGROUND_SERVICE_MEDIA_PROJECTION` + `FOREGROUND_SERVICE_MICROPHONE` | Cast keeps running while a game is foreground; the microphone type is required on Android11+ for a backgrounded app's mic (added/removed at the mic toggle) | Install time (manifest) |
| `POST_NOTIFICATIONS` | Cast-in-progress notification (required for FGS visibility) | Runtime, before first cast |
| `RECORD_AUDIO` | Playback-capture AudioRecord + the WebRTC ADM's initial mic record (Phase7), and microphone capture itself on the `mic` PC (Phase 8 — off by default, toggled live during the cast) | Runtime, before first cast (non-fatal: denial = video-only cast + mic needs-permission state). Required for an audio-only cast: a denial starts no cast (ADR-040) |
| `CAMERA` | QR code scanning only | Runtime, at scan screen |
| `ACCESS_FINE_LOCATION` (≤ Android 12) / `NEARBY_WIFI_DEVICES` (13+, `neverForLocation`) | Hotspot pairing mode (ADR-011): `startLocalOnlyHotspot` is gated on location below 13 and on the nearby-devices permission from 13 | Runtime, when the user starts a hotspot from the unreachable-failure card |

`MediaProjection` consent is a system dialog per session, not a manifest permission.

## Android constraints future implementers must know

- **Consent dialog per session.** Every `MediaProjection` requires the system dialog; Android 14+ additionally can revoke projection when the app is backgrounded in specific ways, and each consent grants a single session (no "remember"). The UX must present this as normal ("Allow casting to start"), never as an error.
- **Projection callbacks.** The app must handle `MediaProjection.Callback#onStop` (user revoked from status bar / system timeout) as a first-class stop path.
- **Rotation.** Screen rotation changes the captured surface dimensions mid-stream; the capture pipeline must reconfigure the video source without dropping the session. The stock `ScreenCapturerAndroid` does **not** do this by itself (found live in the Phase14 device session) — `MediaCastSession` listens to the default display's change events and re-applies the format live from the display's current bounds (`capture/StepFormat`, JVM-tested), no-opping on unrelated display events and 180° turns. Since Phase17 rotation is the *only* path that resizes the VirtualDisplay: an adaptive quality step cannot downscale an aspect flip, but a plain resolution step is done inside libwebrtc (`VideoSource.adaptOutputFormat` — a GL scale before the encoder), so the capture pipeline is untouched (see [features/adaptive-quality.md](../features/adaptive-quality.md) for why — the Phase16-measured step-gap cost of the resize path).
- **AudioPlaybackCapture policy** is per-app on the device — and **opt-out is the platform default for apps targeting API 29+**: only apps that set `allowAudioPlaybackCapture="true"` (or target ≤28) can be captured; opted-out apps produce silence, not errors. See [audio.md](audio.md) and the Phase7 verification record — the honest "This app's audio can't be captured" UI state covers this.
- **Hardware encoders** vary by SoC; H.264 is preferred with VP8 fallback negotiated in the offer (see [webrtc.md](webrtc.md)). The encoder is user-configurable per profile (the user's own; the built-in ones carry the defaults — [ADR-024](../decisions/ADR-024-custom-profiles.md)): **Hardware** (SoC video hardware first, libwebrtc software fallback — the default) or **Software** (MediaCodec software codecs only, so the video hardware stays free for a game — the risk-register R5 escape hatch), plus the H.264 profile toggle (High on by default), the degradation strategy and an encoder-side fps cap. All are next-cast settings, persisted through [CastSettingsCodec] (v7). **A stalled encoder is re-created** ([ADR-022](../decisions/ADR-022-video-encoder-stall-recovery.md)): libwebrtc's MediaCodec encoder refuses every frame once three are waiting for output, so a codec that swallows three frames freezes the picture for good (found live on a tablet at thermal SEVERE). `webrtc/EncoderStallRecovery.kt` wraps each MediaCodec encoder; one that has refused frames for 3 s without emitting any is released and initialized again with the same settings, on the encoder thread, and the cast's audio is untouched.

## Known limitations

- One cast session at a time (v1 non-goal: multi-desktop).
- Game audio cannot be captured on Android < 10 — impossible by design given minSdk 29 makes the whole app 10+.
- The consent dialog cannot be pre-granted or skipped, even for repeated casts — nor for an audio-only cast, which still goes through Android's screen-sharing consent and indicator although no screen pixel is captured (ADR-040).
- Casting while the phone is in extreme battery-saver/thermal states may be throttled by the OS; surfaced via the thermal strategy ([thermal.md](thermal.md)).

## Verification approach (per phase)

- Phase 1: builds, installs, launches (emulator + device).
- Phase 3+: protocol-level unit tests for pairing payload parsing; instrumentation tests for scanner.
- Phase 5/6/7/8: real-device manual matrix defined in the roadmap; emulators cannot validate HW encoding, real game audio, or thermals.
