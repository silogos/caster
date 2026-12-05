# Implementation Roadmap

Development is incremental: each phase = **plan → implement → test → document → user review**. A phase starts only after the previous one is approved. Every phase lists its acceptance criteria; a feature is not "done" because it compiles (see AGENTS.md and the Definition of Done below).

Current status: **Phase 14 implemented — awaiting review (the acceptance — a clean, correctly-proportioned, smooth OBS Window Capture over a 30+ min session — needs OBS, a real device, and the phone in hand; see [features/obs-streaming.md](../features/obs-streaming.md)).** Fix branch off phase-14 (`fix/mic-coexistence`): the cast mic no longer breaks the casted game's voice chat and stays clean while the game's voice chat captures concurrently ([ADR-004](../decisions/ADR-004-mic-capture-coexistence.md), [microphone.md](../features/microphone.md)) — **verified on device 2026-09-23**; review together with Phase 14.

> **Update 2026-11-19 (the release list brought up to date 2026-12-06):** the line above is the September state. Development has since run as off-phase features, fixes and releases (v0.2.0, v0.2.1, v0.3.0, v0.4.0), listed below in order. The latest is the audio-only cast (Feature 2026-12a, ADR-040), released in v0.4.0. The Electron receiver is gone ([ADR-035](../decisions/ADR-035-machine-identifiers-carry-caster.md)); the receiver is `apps/desktop-native`. Phase 14's acceptance was written for OBS **Window Capture** of the Electron window; on the native receiver OBS takes the picture through **Syphon** (Feature 2026-11x below, checked in OBS), so what Phase 14 still owes is a 30+ min OBS session over Syphon with Caster Audio and Caster Mic. Phase 15 (reliability matrices, thermal T1–T4) is still open.

> **Phase tracking on GitHub:** each phase has a corresponding issue (labeled `phase`) at `silogos/caster` — issue #1 = Phase 0 through #17 = Phase 16, #44 = Phase 17, #46 = Phase 18. Open issues are remaining work; a phase's issue is closed with a completion comment (commit hash + verification summary) when it passes review. This file remains the source of truth; the issues mirror it.

---

## Phase 0 — Project Architecture ✅
**Scope:** repo skeleton; architecture docs ([architecture/overview.md](../architecture/overview.md) and siblings); ADRs 001–003 ([decisions/](../decisions)); this roadmap; risk register. No application code.
**Accept:** structure matches the spec (`apps/`, `docs/`, root files); docs are consistent and cover why/what/constraints/limitations; risks identified with mitigations and validation phases.

## Phase 1 — Initialize Mobile Application ✅
**Scope:** `/apps/mobile`: Gradle (Kotlin DSL) project, application id `io.github.silogos.caster`, minSdk 29, Compose UI with the minimal home screen (title, `[Start Cast]`, status "Not connected"), pinned dependency versions, `development/mobile.md`.
**Not in scope:** WebRTC, MediaProjection, any audio, pairing, desktop communication.
**Accept:** build succeeds; installs and launches on emulator/device; commit `chore: initialize mobile app`. *(Verified 2026-09-19: build + 3 unit tests green; installed and launched on API 36 emulator, home screen renders per spec — [mobile.md](mobile.md).)*

## Phase 2 — Initialize Desktop Application
**Scope:** `/apps/desktop`: electron-vite + TypeScript scaffold; dark UI showing app title, "Waiting for mobile device…", a QR rendered from **static test data**; main/renderer split per [desktop.md](../architecture/desktop.md); `development/desktop.md`; root package scripts wired.
**Not in scope:** real pairing data, WebSocket server, WebRTC.
**Accept:** builds, launches, QR renders and is scannable with any QR reader; window behaves correctly; commit `chore: initialize desktop app`. *(Verified 2026-09-20: typecheck + 3 unit tests green; production build launches, dark pairing screen renders; QR decoded both from the generated data URL and from the running window's screenshot — [desktop.md](desktop.md).)*

## Phase 3 — Pairing Protocol
**Scope:** QR payload v1 generation + display on desktop ([pairing.md](../architecture/pairing.md)); camera scanning + payload parsing on mobile; WebSocket connect; `hello/challenge/auth/auth-ok` handshake (HMAC); session expiry/regeneration. Test handshake only — no media.
**Accept:** desktop generates QR → mobile scans → mobile extracts payload → connects → desktop recognizes the phone (shows its name/state). Unit tests for payload parse/validate + HMAC handshake (loopback). Commit `feat: add qr pairing`. *(Implemented 2026-09-20: desktop vitest 20/20 (incl. loopback ws handshake), mobile unit tests 15/15, cross-platform HMAC vector; live QR verified via CDP — see [features/pairing.md](../features/pairing.md). Real-device camera scan verified 2026-09-20 on a Lenovo TB321FU / Android 16 — see [features/pairing.md](../features/pairing.md).)*

## Phase 4 — Local Signaling
**Scope:** full envelope + message set (`sdp-*`, `ice`, `ping/pong`, `bye`, `error`) per [webrtc.md](../architecture/webrtc.md); connection lifecycle, heartbeat, disconnect/reconnect rules; version negotiation. Verified with **loopback protocol tests** — two endpoints exchanging recorded SDP blobs, no real media.
**Accept:** protocol tests pass; reconnect-within-TTL and expiry paths exercised; mDNS/host-candidate behavior on LAN validated (risk R4). Commit `feat: add local signaling`. *(Implemented 2026-09-20: desktop vitest 31/31 incl. 11 loopback protocol tests, mobile 29/29, live check against the production desktop app — heartbeat, backoff ladder, reconnect-within-TTL, expiry stop, bye both ways; R4 plumbing validated, on-LAN mDNS resolution deferred to Phase 5 with rationale — see [features/signaling.md](../features/signaling.md).)*

## Phase 5 — WebRTC Video Proof of Concept ✅
**Scope:** smallest media pipeline: MediaProjection → video source → `media` PC → desktop `<video>`. Conservative config: 720p/30fps/4–6 Mbps, H.264 HW with VP8 fallback. Includes basic `getStats` logging.
**Accept (measured, on device):** connection succeeds; latency eyeballed/measured acceptable; quality acceptable; survives rotation; documents behavior when backgrounded. Findings written into `features/screen-capture.md`. Commit `feat: add webrtc video`. *(Implemented 2026-09-20: desktop vitest 48/48, mobile 43/43, and verified live on device (Lenovo TB321FU / Android 16 → macOS) — camera-scanned QR → real cast of YouTube/PUBG at ~4–6 Mbps, RTT 5–10 ms, ≈0.3% decoder drops; backgrounding via FGS verified. Honest gaps: glass-to-glass latency not formally measured; rotation validated only partially (settings-forced rotation doesn't move the sensor libwebrtc keys off) — both flagged for Phase 6/15. A minimal CastService FGS shipped *early* because Android 14+ requires it before projection — rationale in [features/screen-capture.md](../features/screen-capture.md).)*

## Phase 6 — Foreground Service + Stable Screen Capture
**Scope:** move capture into `CastService` (FGS type `mediaProjection`); Android14+ ordering; notification; full lifecycle matrix — screen locked, app backgrounded, rotation, service stopped, permission revoked (`onStop` callback), network loss, desktop closed; resource release.
**Accept:** cast continues during gameplay; every lifecycle edge ends in a clean state (no leaked projections/displays); documented in `architecture/mobile.md` + `features/cast-session.md`. Commit `feat: add android screen capture` (service rework). *(Implemented 2026-09-20: the service now owns the whole session (signaling handed over at cast start, cast survives leaving the scan screen/app), richer `CastState` on home+scan, notification with Stop action, first-class failure taxonomy (revoked/desktop-ended/connection-lost), start-validation against dead handovers (bug found live). JVM tests 46/46. Live-verified on device: camera-scan pairing → running FGS with the new notification; projection-revoked path ended casts cleanly (`bye` twice). The remaining lifecycle matrix needs the device in hand — cases + expectations tabulated in [features/cast-session.md](../features/cast-session.md); the device was in active personal use during the verification window and remote driving was deliberately halted.)*

## Phase 7 — Internal/Game Audio
**Scope:** **validation spike first** (ADR-003): custom playback-capture ADM over the `media` PC. Then the feature: `AudioPlaybackCaptureConfiguration`, usage filter, silent-input detection + UI state, mute/unmute.
**Accept:** game audio audible on desktop; opted-out apps detected and surfaced honestly; mute works; behavior on disconnect clean; `features/game-audio.md` with findings. Commit `feat: add playback audio capture`. *(Implemented 2026-09-20: the spike disproved the "custom ADM" wording — no public PCM-injection API in the pinned prebuilt (ADR-003 addendum) — so the stock ADM's mic record is substituted at recording start. Live on device: audio track in the offer, honest "This app's audio can't be captured" verified against the platform's **opt-out default** (YouTube, most games — the big product finding), mute wiring, three live-found bugs fixed (reflection class-init crash, the desktop's muted `<video>`, the scan-screen navigation dead end). Remaining: one audible test-tone listen on the fixed desktop build + the Phase15 audio matrix. JVM tests 55/55, desktop 48/48.)*

## Phase 8 — Microphone Audio
**Scope:** `mic` PC (factory B) with `JavaAudioDeviceModule`; permission flow; mic toggle; simultaneous operation with game audio.
**Accept:** mic audible as an independent stream; independent of game-audio state; permission-denied path graceful. Commit `feat: add microphone capture`. *(Implemented 2026-09-20: `MicCastSession` built/torn down on demand by a live on/off toggle (mic off by default — privacy, and the media PC is never renegotiated); every mic failure is mic-local; the desktop answers the mic pc on its own answerer and renders it to a separate `<audio>` element (the Phase9 mixer is next). Live on device: mic offers answered through a full off→on toggle cycle, mic stream rendered at the receiver, mic pc connected independently while game audio streamed loud on the media pc, new mic UI observed on both screens. Remaining: the audible mic listen (the room was quiet during measurement — stream live but silent) + runtime permission-denial on device goes to the Phase15 matrix. JVM tests 58/58, desktop 53/53. Fix 2026-09-23 ([ADR-004](../decisions/ADR-004-mic-capture-coexistence.md)): the cast mic's `VOICE_COMMUNICATION` capture is privacy-sensitive by default and silenced the casted game's voice chat — fixed in three device rounds: privacy-insensitive twin record → 16 kHz shared-path rate + builtin-mic routing → the source itself moved to `MIC` (the game voice chat's own source); a reverse-case platform silence surfaces as `MicState.Silenced`. JVM 138/138; the matrix's main item verified on device 2026-09-23 (PUBG voice chat + clean cast mic, round 3) — the reverse-direction silence case and echo sanity remain for Phase 15.)*

## Phase 9 — Desktop Audio Mixer
**Scope:** `MediaStreamAudioSourceNode → GainNode ×2 → destination`; independent, persisted volume sliders; no extra processing.
**Accept:** independent volume/mute per stream; levels persist across launches; no distortion/clipping at sensible defaults; drift check over a long session. Commit `feat: add desktop audio mixer`. *(Implemented 2026-09-20: `AudioMixer` is the receiver's only audible path — the `<video>` element is muted (it renders video only; the old element playback would double the game audio next to the graph); the mic stream is held by a muted keep-alive `<audio>` element because Chromium stops pulling an element-less MediaStream while the window is hidden (found live: minimized → mic silent). Two live-found mic bugs fixed during the listen: the desktop keep-alive above, and the mobile `microphone` FGS type — Android11+ silences a backgrounded app's mic without it (mic went silent when the app was backgrounded; `CastForegroundTypes` adds/removes the type at the mic toggle, mobile JVM 62/62). Unity-gain defaults; levels persisted in renderer `localStorage`, restored on launch; corrupt storage degrades to defaults. Desktop 67/67 (14 new mixer tests), build green; live CDP check drove the sliders/mute and verified persistence across a relaunch. Remaining: the audible live-cast listen (independence heard, clipping, long-session drift) — [features/audio-mixer.md](../features/audio-mixer.md).)*

## Phase 10 — Mobile Cast Configuration
**Scope:** settings screen on mobile (quality profile, resolution, FPS, bitrate/auto, game-audio & mic toggles) per [overview.md](../architecture/overview.md) ownership rules; sender-side `RTCRtpSender` parameter application; changes take effect on next cast (or live if cheap).
**Accept:** settings demonstrably change the sent stream (bitrate/resolution visible in stats); desktop exposes **no** cast settings; settings persist. Commit `feat: add mobile cast settings`. *(Implemented 2026-09-20: the home page is the settings hub — header = connection state + Start/Stop button, content = "This cast" live controls (while casting) + "Share screen" & "Audio" settings (a review-time restructure; no separate settings screen). Every change persists immediately (SharedPreferences, versioned JSON, corrupt → defaults) and the cast-start path reads the store fresh — "next cast" semantics; four named presets (balanced/sharp/smooth/light) plus tweakable resolution/fps, auto-or-manual bitrate (manual floor = half the ceiling); the derived profile label rides the display-only `session-info` ("custom" when tweaked past a preset). Desktop untouched — no cast settings exist there (Phase9's mixer is receiver/environment control). Sender stats now log frame size next to bitrate, so a settings change is visible in the ~1 Hz line. JVM tests 83/83, build green, UI + persistence verified on an emulator; remaining: the live-cast proof on the real device — [features/cast-settings.md](../features/cast-settings.md).)*

## Phase 11 — Thermal Profiles
**Scope:** profile definitions ([thermal.md](../architecture/thermal.md)); profile → sender parameters; thermal status monitoring + diagnostics logging; **read-only** thermal state (no auto-degradation yet).
**Accept:** profiles switch measurably distinct encoder configs; thermal ladder visible in diagnostics; docs updated with any tuned values. Commit `feat: add thermal profiles`. *(Implemented 2026-09-20: the Phase10 presets became the thermal vocabulary — `light`→`cool`, `smooth`→`performance`, values unchanged (thermal.md's hypotheses, tuned to the shipped windows); the profile→sender-parameters chain is the existing preset→CastConfig→capturer/sender path, now covered by a distinctness test. New `thermal` module: pure `ThermalMonitor` (ladder state machine, JVM-tested incl. a mirror guard against `PowerManager`'s own constants) + `ThermalSource` (platform listener API29, headroom API30+, battery temperature, 10 s samples). Read-only everywhere: the "This cast" section shows a plain-words thermal line, transitions + headroom + battery go to logcat (Phase15's trail); nothing changes cast parameters. Stored settings v1 documents migrate via the codec (v2, legacy label translation). Mobile JVM 94/94, `assembleDebug` green. Remaining: on-device profile-switch stats check + a live thermal-ladder read — [features/thermal.md](../features/thermal.md).)*

## Phase 12 — Auto Quality / Adaptive Streaming ✅
**Scope (only after the system is stable):** stats-driven adaptation with hysteresis and user notification; inputs: dropped frames, RTT, packet loss, encoder stress, thermal status.
**Accept:** controlled step-downs/ups without oscillation; user can disable; every transition logged and user-visible. Commit `feat: add adaptive quality`. *(Implemented 2026-09-20: pure `adaptive/AdaptiveQualityController` policy machine (thermal.md's policy, named holds/dwell constants) fed by ~1 Hz sender stats — drops, RTT, and newly extracted receiver loss — plus the Phase11 thermal ladder; sustained MODERATE+ (120 s) or stream trouble (30 s) walks the preset ladder one rung at a time with a 90 s dwell; recovery needs 180 clean seconds and never exceeds the user's ceiling, thermal descents recover only via the new "Restore quality" button. Steps apply live without renegotiation (`changeQuality`: capture format + sender window) and are announced four ways: log line, cast-notification text, fresh display-only `session-info`, plain-words line in "This cast". "Automatic quality" switch in the settings (persisted, settings v3 with a key-migration fix for the Phase11 codec bump). Mobile JVM 121/121 (20-case policy acceptance matrix), `assembleDebug` green, desktop 74/74 untouched. Remaining: the on-device step-down/recovery/disable checks — [features/adaptive-quality.md](../features/adaptive-quality.md).)*

## Phase 13 — Production Pairing UX ✅
**Scope:** polished pairing screens on both sides per the spec mockups (desktop QR hero + "Scan with your Android device"; mobile scan → "Desktop found / Connected → START CAST"); minimal-step happy path; friendly error states.
**Accept:** first-time user flow completes in ≤ 3 actions; all failure modes from `pairing.md` show their mapped messages. Commit UX phase. *(Implemented 2026-09-20: desktop waiting screen is a QR hero (small brand line, "Scan with your Android device", validity hint) with the state swaps in a pure, tested `heroView` — paired shows a check + "Connected to \<phone\>" + "Start casting from your phone." (regenerate hidden while paired — regenerating would kill the live session, a trap the old UI left armed), session error shows a warning + "Try again". Mobile: a decoded QR enters `Connecting` immediately ("Desktop found", previously no feedback until a socket opened), Connected shows a check + Start Cast + the Android-14+ "Share full screen" consent hint (the mobile.md affordance, due since Phase13), every pairing failure mode renders as icon + mapped message over the still-live scanner. Happy path = Start Cast → scan → Start Cast; OS dialogs counted as part of their step, not separate actions. Desktop typecheck + vitest 77/77 (3 new hero tests) + production build; live CDP walk of the production app — QR decoded from the screen, scripted phone did the real HMAC handshake → paired hero → `bye` → fresh QR hero. Mobile JVM 126/126 (4 new ScanViewModel behaviors), `assembleDebug` green. Remaining: the real-device walk — [features/pairing.md](../features/pairing.md).)*

## Phase 14 — OBS / Streaming Workflow ✅
**Scope:** receiver window hardening: stable size/aspect, letterboxing that follows rotation, controls out of the video rect, dark background, smooth rendering; optional `session-info` overlay off-cast. *(Partially landed early, review-time after Phase9: full-window video, hover-revealed overlay + settings modal, and — initially — the window following the stream's aspect on cast start/rotation; see [architecture/desktop.md](../architecture/desktop.md) §Window design. Remaining: the 30+ min OBS session hardening, manual-resize letterbox polish, the off-cast overlay.)*
**Accept:** OBS Window Capture produces a clean, correctly-proportioned, smooth feed over a 30+ min session. Commit receiver-window phase. *(Implemented 2026-09-20: the "30+ min hardening" piece the code can do — `powerSaveBlocker` (`prevent-display-sleep`) held for exactly the cast's lifetime, verified at the OS level (`pmset`: assertion on during a cast, off after); the off-cast overlay is the optional session-info window — a second, frameless, always-on-top BrowserWindow outside the captured rect (the status line moved to a pure, tested `sessionInfoLine.ts` rendered in both windows; preference off by default, persisted, checkbox + the window's ✕ share one pushed state). The letterbox default was decided by the first live device session: a portrait 800×1280 cast made the auto-reshaping window fight the user's own sizing (the old fit button logged ~20 clicks in 20 s) — so the window's shape is now the user's, the video `contain`-letterboxes (full width or full height, black bars, follows rotation), and the old snap survives as the explicit "Match window to video" button. Also fixed: a Phase13 leftover — duplicate `id="hint"`/`id="regenerate"` elements on the pairing stage. Desktop typecheck + vitest 83/83 (6 new) + production build (two renderer pages); 14/14 live CDP checks incl. the overlay lifecycle, re-verified on the letterbox-default build. Also live-found and fixed in the review window: the desktop now re-asserts the video fill imperatively on every window-size change, and the rotation symptom (portrait start → rotate to landscape → stream small and centered with blank space) turned out to be mobile-side — the stock ScreenCapturerAndroid does not follow device rotation at all (an instrumented session proved the stream never flipped), so the capturer now re-applies its format live from the display's current bounds (CaptureSize.followDisplay, JVM-tested; mobile 132/132). The first re-test exposed a second live crash — the stock capturer's format change re-creates the virtual display, forbidden on Android 14+ — so the project now owns capture/ScreenCapturer.kt (pinned-class port) that resizes the single display in place; the user's on-device portrait→landscape walk passed with it (2026-09-21). Remaining: the 30+ min OBS Window Capture session itself — [features/obs-streaming.md](../features/obs-streaming.md).)*

## Phase 15 — Reliability Testing
**Scope:** full manual+instrumented matrices: network (weak Wi-Fi, loss, reconnects, IP changes), Android lifecycle (all Phase 6 edges + app/service killed), audio (blocked capture, permissions, mute), desktop (closed/restarted, QR regenerated, multiple pairing attempts), thermal measurement protocol per profile on real hardware.
**Accept:** results recorded (pass/fail per case) in docs; no silent failures; thermal numbers replace hypotheses in `thermal.md`. Commits: fixes as they surface.

## Phase 16 — Performance Optimization
**Scope:** profile-guided optimization only (capture, encode, network, decode, render, audio, service overhead). Each optimization tied to a measurement before/after.
**Accept:** documented before/after for each accepted change; no speculative rewrites. *(Batc  shipped 2026-09-24: full profiling instrumentation + both-ends analysis workbench; the profiles' fps placebo found live and fixed via the encoder cap ( 0 fps step kept encodin 1 fps; after the fix the step really halves t 0 fps, ~4.6× lighter encoder work — [features/performance.md](../features/performance.md)); the jitterBufferTarget latency candidate measured and rejected with data; T7's thermal staircase observed live, timings exact. Desktop115/115, mobile JVM153/153. Remaining for the phase: T8 glass-to-glass photo measurement, T1–T4 thermal protocol on the fixed build, N7 retune data.)*

## Phase 17 — Adaptive Steps via Video-Source Adaptation
**Scope:** the adaptive-quality rung mechanism, re-mechanized from Phase16's rig finding: every step resized the VirtualDisplay (`changeCaptureFormat` — a capture-thread stall + surface-buffer reallocation, measured as freeze bursts and a 913 ms jitter-buffer spike around resolution steps). The display now stays at the cast-start **ceiling** size; a step downscales inside libwebrtc (`VideoSource.adaptOutputFormat` — a GL scale before the encoder, the same live fps target at the source adapter, with the Phase16 encoder cap unchanged). Rotation keeps the resize path (an aspect flip cannot be downscaled); the decision lives in the pure, JVM-tested `capture/StepFormat` rule.
**Accept:** steps no longer touch the VirtualDisplay (rotation still does, now to the ceiling size); live before/after on the rig around equivalent step windows (freeze bursts, jitter-buffer spike, keyframes/PLI, sender drops) per the phase rule — no change ships on a hypothesis; rung dims verified honored on all presets, esp. Sharp/MAINTAIN_RESOLUTION (fallback to the resize path for MR configs if libwebrtc ignores the pixel cap — documented with data). Commit `feat: adaptive quality steps via video-source adaptation, no display resize`. *(Batch 1 shipped 2026-09-27: `capture/StepFormat` (pure resolve rule, 10 JVM tests) + `MediaCastSession` — `changeQuality` adapts the source, `applyCaptureFormat` becomes the unified StepFormat decision, `CaptureSize.followDisplay` superseded and removed; encoder-cap and sender-window mechanisms untouched, no protocol change. Mobile JVM 157/157, `assembleDebug` green; desktop untouched. **Measured on device the same day** (rig TB321FU/Android 16, SEVERE pre-warm, ~21 min cast, both trails analyzed): 4 adaptive transitions through the new mechanism — jitter-buffer spike GONE (old path: 913 ms at a step; new: p50 flat/falling across all three measured step windows), exactly +1 keyframe per clean step, no PLI/NACK/drop growth, the fps-only step touches nothing, sender 0 drops over ~38 k frames, the `adaptive step → source WxH (capture untouched)` signature observed live — record with numbers in [features/adaptive-quality.md](../features/adaptive-quality.md). **The MAINTAIN_RESOLUTION (Sharp) pixel-cap check is closed** (second session, same day: a Sharp-ceiling cast ran the full staircase through the same mechanism — frame size dropped at every step, +1 keyframe each, no PLI/drop growth, buffer flat-or-falling p50 124→118→85→84 ms; the resize fallback is not needed). All Phase 17 acceptance items are measured.)*

## Phase 18 — Encode Cost as an Adaptive Signal
**Scope:** the auto-quality policy's encoder-stress input gains the *leading* signal. Today only the dropped-frame fraction fires (a late signal that never fired on the healthy Phase16/17 rig — 0 drops); the Phase16 instrumentation's per-frame encode cost is its leading counterpart. The policy now also watches **encoder utilization** — the fraction of wall time spent encoding, from the ~1 Hz `totalEncodeTime` deltas — and steps down on a sustained overload before anything drops.
**Accept:** sustained utilization ≥ 0.85 (`ENCODER_UTILIZATION_BAD`, a re-tunable hypothesis) alone steps down after `NET_HOLD_MS` with zero drops and a perfect network; hysteresis holds (isolated bad ticks never fire); content pacing does not misfire (a 30 fps game under a 60 fps rung encodes expensive frames with wall time to spare — utilization ≈ 0.6 — and must never trigger); counter resets produce no fake burst; null encode time is a no-op; recovery waits for the cost to settle; recorded-data validation baked into tests (healthy rig 0.42–0.68 never fires; the fps-placebo era's ~1.83 fires). Mobile JVM + `assembleDebug` green; no protocol change, desktop untouched. Commit `feat: encode utilization as an adaptive quality signal`. *(Batch 1 shipped 2026-09-27: the delta computed in the pure, JVM-tested controller (`StreamSample.totalEncodeTimeSeconds` in, per-tick utilization out — the reset guard tested like the frame counters'); `CastService` only forwards the cumulative field; deliberately utilization rather than the plan's per-frame-cost-vs-budget shape — a budget comparison misfires on content pacing (the common 30 fps-game-under-60 fps-rung case), see [features/adaptive-quality.md](../features/adaptive-quality.md). 7 new controller tests; mobile JVM 164/164, `assembleDebug` green. **On-device check measured the same day** (~25 min, two casts of a demanding 3D game, auto quality ON, custom 1920/60 ceiling; record in the issue): the utilization signal fired on real overload — witnessed at utilization 1.59–1.90 (`custom → sharp`) and 1.18 (`performance → balanced`), the other two rung changes attributable by elimination since drops/loss/RTT never crossed thresholds — and correctly stayed silent through minutes of 30 fps content under the 60 fps rung at 0.44–0.48 (the exact case a budget-based threshold would have misfired on, live-validated). Bonus finding: the utilization-driven descents measurably restored smoothness (receiver jitter buffer 110 → 189 ms during a 1920/60 overload window, back to a stable ~118 ms after settling at balanced).)*

## Feature 2026-10 — Broadcast-console v3: tabbed quality console + live quality control ✅
*(Not a numbered phase: a design iteration of the #64 broadcast console, shipped off-phase like its predecessor. The HTML prototype — [designs/mobile-app.html](../../designs/mobile-app.html) — remained the source of truth; its header comments are the port contract.)*
**Shipped 2026-10-29:** the Home hub's "This cast"/"Share screen" split is replaced by **one tabbed quality console (PRESET | CUSTOM) present in both idle and casting states** — idle edits persist as next-cast settings, casting edits apply **live**. The top bar is now the console's nameplate (brand chip + `CASTER` + annunciator STANDBY/STARTING/ON AIR/FAULT + gear); the hero is name + Disconnect only; a **STATUS zone** (casting only) carries the elapsed timecode (amber mono) and the honest live readout (`1080p60 · 4–6M`, from the new `liveQuality` flow). Settings is **Advanced-only**; "Automatic quality" became On/Off chips there. Live control rides the existing Phase17 `changeQuality` (no protocol change, desktop untouched) via `CastService` `ACTION_SET_LIVE_QUALITY`; a user live pick **rebases** the adaptive controller (ceiling = the new level, adaptation keeps running) — the user's call, implemented as a rebuild. The adaptive policy was relaxed per user request — twice: `NET_HOLD_MS` 30→60→120 s, `THERMAL_HOLD_MS` 120→180 s, `DWELL_MS` 90→180→300 s, `DROPPED_FRACTION_BAD` 0.05→0.08→0.10, `PACKET_LOSS_FRACTION_BAD` 0.05→0.08, `RTT_BAD_MS` 100→150, `ENCODER_UTILIZATION_BAD` 0.85→0.90→0.95 (the second pass after the first real gaming session) — see [features/adaptive-quality.md](../features/adaptive-quality.md). Mobile JVM 196/196 (new: `ReadoutFormatTest`, `AnnunciatorMappingTest`; adaptive tests recalibrated), `assembleDebug` green. **Verified on the real device the same day** (TB321FU/Android 16): scan → pair → cast a live 3D game with game audio **and** mic (receiver line: `Connected to TB321FU — 1920×1200 · 60 fps · custom · game audio · mic`, video sharp in the receiver window); the user's own live dials in CUSTOM (bitrate slider, 1920↔960 chips) moved the STATUS readout (`1080p60 · 4–6M` → `6–12M` → `540p60 · 6–12M`) and the desktop's session-info label — the live path end-to-end. Remaining for user review: the ON AIR bar and Advanced screen as visuals (bar was scrolled off-screen in the captured shots), live PRESET row tap (same code path as the verified dials), long-run thermal staircase on the relaxed constants.

---

## Feature 2026-10b — Persistent Pairing Session (reconnect without QR) ✅
*(Not a numbered phase: a user-requested feature shipped off-phase like the broadcast-console v3; Phase 19 stays earmarked for #53.)*
**Scope:** one QR pairing establishes a persistent session on both sides ([ADR-006](../decisions/ADR-006-persistent-trust-sessions.md)); HKDF-derived trustKey (never transmitted), `hello {resume}` handshake, `bye forget` revocation, phone-side Keystore-sealed store + one-tap **Connect** hero, desktop-side trust store + "No input video" startup stage with Disconnect; QR payload `v` and `proto` stay 1 (documented optional fields only). Trust ends only via Disconnect — everything else (kills, drops, restarts, stopped casts) keeps it.
**Accept:** desktop vitest + mobile JVM green incl. cross-platform HKDF vectors and loopback resume/revocation/rotation tests; on device: pair → relaunch desktop → phone reconnects with one tap and no QR; Disconnect on either side returns both to the QR flow; notification Stop keeps the session. Commit `feat: persistent pairing session — reconnect without qr`. *(Implemented 2026-10-30: desktop 136/136 + build, mobile JVM 207/207 + `assembleDebug`; the on-device matrix is pending the phone in hand — [features/pairing.md](../features/pairing.md) §Persistent pairing session.)*

---

## Feature 2026-11 — Virtual Camera (Windows + macOS) ✅ implemented — awaiting manual review (macOS: phone in hand; Windows: rig)
*(Not a numbered phase: a user-requested feature shipped off-phase like the broadcast console and the persistent pairing session; accepts the draft [proposals/virtual-camera.md](../proposals/virtual-camera.md) as [ADR-007](../decisions/ADR-007-virtual-camera.md). Tracking: issue #69.)*
**Scope:** the desktop re-publishes the incoming cast as a **system webcam** (softcam DirectShow filter, MIT, via koffi FFI — zero custom native code), toggled **from the phone** over proto-2 `vc-*` signaling messages (`vc-query/start/stop` m→d, `vc-status {available, needsRegistration, active}` d→m; envelope v stays 1, old peers degrade to no-UI). User refinements baked in: **game-grade output — no fps cap, follows the cast 1:1** (30/60/120); **no preview while active** — frames come from `MediaStreamTrackProcessor` (decode-side, works minimized), R/B-swapped on the GPU by a WebGL shader, raw-BGRA IPC, `scSendFrame` (main process does zero per-pixel work); the receiver window swaps to a **VC-active placeholder** (the no-input stage's language) with the mixer still reachable. One-time UAC registration (`softcam_installer.exe`, registry-CLSID detection, honest declined-UAC state). Camera deleted on every exit path (no DLL leak). Platform map decided with the user: **Windows softcam (this feature) · macOS Syphon OBS/VJ-only (shipped 2026-10-31 — a vendored native helper built with the BSD-3 framework from source; the discovery-runloop finding is in the ADR addendum) · Linux PipeWire kernel-free (follow-up)** — akvirtualcamera (GPL) evaluated and rejected; all sit behind the same `vc/VirtualCameraController` seam.
**Accept:** desktop vitest + mobile JVM green (protocol loopback incl. proto gating, state machine, dims, registration runner, frame pump, placeholder view); `dist:win` cross-build packages DLL+koffi; on Windows x64: UAC once → cast appears as a camera in OBS (60 fps game feed), minimized window keeps publishing, rotation letterboxes, every teardown path removes the camera, numbers recorded. *(Implemented 2026-10-30 — verification record in [features/virtual-camera.md](../features/virtual-camera.md).)*

---

## Feature 2026-11b — Desktop tray lifecycle (close-to-tray) ✅ implemented — superseded (Electron receiver removed, ADR-035)
*(2026-11-19: this manual matrix will not run; the Electron receiver is gone. The tray's on-device check now belongs to the native receiver's port, Feature 2026-11h below.)*
*(Not a numbered phase: user-requested via issue #94, shipped off-phase like its siblings; decides [ADR-010](../decisions/ADR-010-desktop-tray-lifecycle.md). Also corrects the ADR-007 addendum that still claimed the reverted 2026-10-31 tray attempt had shipped.)*
**Scope:** the tray, not the window, owns the desktop app's lifetime — closing the receiver **hides** it (signaling server + trust store alive, so the saved phone's one-tap Connect always lands — ADR-006's promise finished); a cast starting against a tray-only desktop **auto-opens** the window; **close-mid-cast keeps the cast** (decode, mixer, vcam — the vcam workflow made explicit); tray menu = status line (session-info vocabulary) + Open window + Forget phone (`bye forget`, one path with the no-input Disconnect) + Virtual camera checkbox + Launch at login (off by default, macOS/Windows) + Quit; **every quit path walks the clean `bye desktop-quit`** (trust survives plain quits, ADR-006) then the normal teardown. The lifecycle rules live in one pure, unit-tested state machine (`tray/trayLifecycle.ts`, the `heroView` precedent) — visibility is an explicit intent, never inferred from `isVisible()` (the bug that killed the first attempt). macOS hides the Dock icon while windowless; relaunch attempt/Dock/cast-start are the ways back.
**Accept:** desktop vitest green (21 new tray tests, 279/279) + typecheck + build + smoke run; manual matrix (close-mid-cast aliveness, one-tap Connect against tray-only desktop, every quit path's bye, App Nap on macOS, frameless-toggle-while-hidden regression) — [features/tray.md](../features/tray.md), pending the phone in hand. *(Implemented 2026-11-03.)*

---

---

## Feature 2026-11c — Hotspot pairing mode (cast with no shared Wi-Fi) ✅ implemented — awaiting on-device matrix
*(Not a numbered phase: user-requested via issue #96, shipped off-phase like its siblings; decides [ADR-011](../decisions/ADR-011-hotspot-pairing-mode.md) — the LAN-only interpretation gate: a phone-hosted `LocalOnlyHotspot` shares no internet, so peers stay direct and local; the invariant's intent holds. The "c" leaves room for the parallel tray-lifecycle feature (#94, ADR-010) landing as 2026-11b.)*
**Scope:** the #1 user-facing error (*"Couldn't reach the desktop…"*) gains a way out — **the phone hosts a local-only hotspot, the desktop joins, the guided-manual flow pairs them over the hotspot subnet** (failure-card hint → SSID/password on Home + under the scanner → join on the desktop → scan its fresh QR). **Zero protocol change** (`v` stays 1). Mobile: pure `hotspot/HotspotMachine` (JVM-tested) + the `HotspotControl` platform wrapper (version-split permission NEARBY_WIFI_DEVICES/ACCESS_FINE_LOCATION; the awkwardly-versioned `startLocalOnlyHotspot` — direct call 33+, reflection to the API-26 method below; honest OS-revoked); the hint gate shows the escape **exactly** for `connect-unreachable`. Desktop: QR freshness — `ensureFreshSession` regenerates a *pending* session when the machine's IPv4 set changes (authorized sessions never regenerate for this reason); the payload carries the session's creation-time snapshot. The hotspot is explicit (the cast runs over it; Stop is the only normal exit); OEM variance joins R11's watch list. Rejected alternatives (Wi-Fi Direct, desktop-hosted AP, USB/ADB) recorded in the ADR.
**Accept:** mobile JVM 249/249 (12 new) + `assembleDebug`; desktop vitest 262/262 (4 new) + typecheck + build; on-device matrix (permission path → join → QR pair over the hotspot → full cast incl. both audio tracks → clean teardown; OS-revoked mid-cast degradation; **no mobile data used**) — [features/pairing.md](../features/pairing.md) §Hotspot pairing mode, pending both devices in hand. *(Implemented 2026-11-03.)* *(2026-11-19: the desktop half now lives in the native receiver — a pending session whose IPv4 set changed is regenerated, `SessionStore::needs_regeneration` in `apps/desktop-native/src-tauri/src/pairing.rs`, unit-tested; the on-device matrix is still owed, now against the native receiver and QR `v` 2.)*

## Feature 2026-11d — Low-latency game audio toggle + audio-latency telemetry ✅ implemented — awaiting on-device measurement
*(Not a numbered phase: user-requested — the streamer's ear-path latency; shipped off-phase like its siblings. No ADR: the toggle selects an already-decided format (ADR-012's PCM16, ADR-013's AAC stays the default); the dual-playout/stream-sync work item (candidate ADR-014) is deliberately deferred until the OBS setup actually needs it — see [obs-streaming.md](../features/obs-streaming.md) §Audio routing recipes.)*
**Scope:** mobile — a **"Low-latency game audio"** switch (Advanced card) keeping the game-audio DataChannel on raw PCM16 (ADR-012) instead of negotiating AAC (ADR-013): the codec's ~40–50 ms latency leaves the ear path, paid in wire bitrate (~1.5 vs ~0.2 Mbps — trivial on a LAN). Mechanically the proven forced-PCM state (`selfSupportsAac=false`) plus `sender.start()` skipped; settings codec v5→v6, off default, not preset-owned. Desktop — the ear-path budget becomes fully measured: `decodeQueueDepth` + `ctxBaseLatencyMs`/`ctxOutputLatencyMs` joined into the `gameChannel` stats sample next to `ringDepthMs`. Docs — the OBS anti-doubling routing recipes (game audio reaches OBS through exactly ONE source).
**Accept:** mobile JVM 307/307 (3 new) + `assembleDebug`; desktop vitest 314/314 (3 new) + typecheck; on-device: `gameChannel mode pcm16` at ~1.5 Mbps with the toggle on (vs `adts-aac-192` at ~0.2 off) and the measured PCM-vs-AAC ear-latency delta off the new telemetry — [features/game-audio.md](../features/game-audio.md), pending device. *(Implemented 2026-11-07.)*

## Feature 2026-11e — Audio engine sidecar: the pcm16 ear path goes native (~30–40 ms target) ✅ implemented — awaiting on-device measurement
*(Not a numbered phase: user-requested — the streamer's competitive ear-path latency; shipped off-phase like its siblings. Decides [ADR-014](../decisions/ADR-014-native-low-latency-audio-output.md) — the native-receiver roadmap: Fase A (audio engine, shipped here), Fase B (native video — deferred, gated on T8), Fase C (shell decision — deferred). Tauri/native-receiver/alt-transport assessed and deferred in the ADR.)*
**Scope:** desktop — a Rust sidecar (`apps/desktop/audio-engine/`, cpal) owning the real-time audio output: raw PCM16LE over stdin → SPSC ring (drop-late-never-stall, 20 ms keep / 30 ms shed) → CPAL default output; the worklet gains the same bounded contract (`targetMs`, `EAR_PLAYOUT_TARGET_MS = 20`) as the fallback; Electron main spawns/parses/forwards (IPC `audio-engine:pcm|state|stop`), the renderer routes pcm16 chunks engine-ward with the mixer's gain pre-applied (`scalePcm16`) and stamps keepAlive so the 3 s fallback survives; stats gain `engineDepthMs`/`engineUnderruns`. Mobile unchanged.
**Accept:** desktop vitest **332/332** (18 new: worklet bounded contract ×6 via eval-shims, engine lifecycle ×5 via injected spawn, scalePcm16 ×5, mixer target/keepAlive ×2) + typecheck; Rust `cargo test` **5/5** + release binary + header smoke; on-device: `pcm16` + `engineDepthMs` ≤10–15 ms and measured ear latency ≤45 ms ([features/game-audio.md](../features/game-audio.md), pending device). *(Implemented 2026-11-08.)*

## Feature 2026-11f — Native receiver hardening (review of `apps/desktop-native`) ✅ implemented — on-device verified (TB321FU)
*(Not a numbered phase: a full review of the native receiver built on `feat/desktop-native-tauri`, fixed in five stages with on-device verification after each. Decision record: [ADR-015](../decisions/ADR-015-native-receiver-tauri-libwebrtc.md), which also amends ADR-014. The Electron receiver is obsolete as of this feature.)*
**Scope:** desktop-native only. (1) Security: no secrets/frames in `/tmp`, trust + `desktop-id` 0600 atomic, debug probes and the str0m spike removed. (2) Signaling rewritten into `protocol.rs` / `pairing.rs` / `signaling.rs` behind a `SignalingHost` seam: per-connection tasks, handshake timeout, working heartbeat, rate limit, expiry/busy/unknown-device/bye-forget, sid checks, per-pc answerers (a mic offer no longer kills the cast), ICE parse fix, honest `auth-ok` (proto 1, persistent desktopId). (3) Audio: DataChannel retained for the session, single-producer source ladder, device format conversion, priming, rate-controlled 40 ms playout instead of a 60 ms trim. (4) Video: AppKit on the main thread only, exception-guarded layer calls, `'420v'`, a real pool bound, per-stream `Renderer` on its own thread, closable/reopenable window. (5) Leveled logging, ADR-015, [architecture/desktop-native.md](../architecture/desktop-native.md), setup.
**Accept:** `cargo test --lib` **43/43** (17 loopback signaling tests, pairing, protocol, audio playout/resampling/source ladder, logging), zero compiler warnings; on-device: QR pairing + 0600 trust write, resume, mic on/off without media interruption, 12+ min casts, PUBG 184 s with 1 trim / 0.24 underruns/s. The video abort fix held a 6.4 min run with the window hidden most of it (the aborts' trigger). **Open:** ~0.7 % pool-bound frame drops, mic playback and proto-2 features not ported.

## Feature 2026-11g — Native receiver controls (port from Electron, phase 1 of 6) ✅ implemented — awaiting on-device check
*(Not a numbered phase: the first step of porting the obsolete Electron receiver's features to `apps/desktop-native` — the order (controls → tray → mic playback → audio routing → virtual camera → OBS window polish) is in [architecture/desktop-native.md](../architecture/desktop-native.md) §Known limitations.)*
**Scope:** game volume + mute (persisted, applied as the playout gain), stay-awake while the media pc is connected (IOKit assertion), desktop-side **Disconnect** (`bye forget`, two-step) and **New QR code** via a UI→server command channel; fixes the forget path flipping the UI to "waiting to reconnect"; removes the dev stage keys and diagnostic hint.
**Accept:** `cargo test --lib` 51/51 (desktop forget with the phone online and offline, new QR idle vs live cast, the phone-side forget stage, gain/mute, settings round-trip/fallback, the power assertion); UI logic checked in a browser against a mocked Tauri API; app launch + no assertion while idle. **On-device pending:** volume/mute audible on a cast, `pmset -g assertions` during a cast, Disconnect from the desktop drops the phone to its QR flow.

## Feature 2026-11h — Native receiver tray (port from Electron, phase 2 of 6) ✅ implemented — awaiting on-device check
*(Not a numbered phase: ADR-010's tray lifecycle on `apps/desktop-native`.)*
**Scope:** close → hide (window + Dock icon) while the server keeps listening and casts keep running; tray menu with the Electron status vocabulary, Open window, Forget phone (armed only while trusted), Quit; every quit path sends a plain `bye desktop-quit` (trust kept); a connecting phone or a Dock click reopens the window; the server reports `forgotten` so the tray disarms after a forget from either side. Not ported: Launch at login, the virtual-camera checkbox.
**Accept:** `cargo test --lib` 56/56 (tray status lines + armed state, quit goodbye keeps trust), zero warnings; the app starts with the tray installed. **On-device pending (needs clicks):** close hides and the phone can still connect, the menu items, Quit's bye reaching the phone (it should keep its saved desktop).

## Feature 2026-11i — The deck: a phone-style main window; video and sound behind "Open video" ✅ implemented — awaiting on-device check
*(Not a numbered phase: product-owner direction, 2026-11-09 — "when connected, look like the mobile app, with a button to the video render; sound plays while that window is open".)*
**Scope:** the main window restyled with the Signal Deck tokens — QR hero, then the deck (source, STANDBY/ON AIR/RECONNECTING, timecode + the phone's readout, audio chips, game-audio switch + volume, two-step Disconnect). **Open video / Close video** drives the native window; video and sound play only while it is open (the phone keeps sending; closed = no conversion, gain 0); the window's own close button is detected; with no live stream the video window shows a capture-card-style *NO INPUT* card instead of a frozen frame. The webview JPEG preview is removed (the deck replaces the receiving stage). Phone names now parse like Electron's (`TB321FU`, not `Android 16; TB321FU`).
**Accept:** `cargo test --lib` 57/57; the deck exercised in a browser against a mocked Tauri API (states, timecode, open/close, a user-closed window, reconnecting). **On-device pending:** open/close with a live cast — picture and sound start/stop together.

## Fix 2026-11j — Mobile review, group A: crash and stuck-state fixes ✅ implemented — awaiting on-device check
*(Not a numbered phase: the 2026-11-09 review of `apps/mobile`, group A of A–G.)*
**Scope:** the QR parser rejects session ids/secrets of the wrong decoded size (16/32 bytes) instead of failing later at HMAC time; the bitrate slider's release ignores a cleared drag (`NaN`); the QR camera re-delivers the same code after 2 s and a different code at once (a rejected scan no longer latches the scanner); a hotspot start that lands after a cancel releases its reservation; `CastService.start` refuses a double start and a dead pairing, survives a refused foreground start, and hands the socket back to `ConnectedDesktop` when it refuses; the hard-reset recovery path is removed (audio.md); every full offer is watched by the ICE ladder, so a missing answer can no longer leave the cast in NEGOTIATING forever (webrtc.md). Mic is out of scope (product owner: the mic currently rides the laptop's headset).
**Accept:** `testDebugUnitTest` 333/333, `assembleDebug` clean. **On-device pending:** rescan after a wrong QR, the bitrate slider during a live cast, a normal cast start → CONNECTED.

## Fix 2026-11k — Mobile review, group B: reliability ✅ implemented — awaiting on-device check
*(Not a numbered phase: the 2026-11-09 review of `apps/mobile`, group B of A–G.)*
**Scope:** libwebrtc's callbacks (connection state, set-remote-description results, stats) hop to the media session thread, which owns the candidate queue, the restart ladder and the stats deltas; a failed `setRemoteDescription` concludes the attempt at once; the AAC encoder's input wait is 10 ms, not 10 µs (`dequeueInputBuffer` takes µs); a silent desktop is dropped with an abort (`cancel()`), so reconnect starts at the heartbeat bound, not ~60 s later; a reconnect handshake timeout retries instead of failing `BAD_AUTH`; auto quality's step down never raises any dimension (sharp → balanced); `seq` is assigned under a lock; the send bitrate is never negative after a pc rebuild; saved-desktop timestamps decode as Long (post-2038). Mic FGS (#13 of the review) deferred with the rest of the mic work.
**Accept:** `testDebugUnitTest` 336/336, `assembleDebug` clean. **On-device pending:** a normal cast to CONNECTED and live stats; killing the desktop mid-cast → the phone reconnects in ~15–20 s.

## Perf 2026-11l — Mobile review, group D: battery and performance ✅ implemented — awaiting on-device check
*(Not a numbered phase: the 2026-11-09 review of `apps/mobile`, group D of A–G.)*
**Scope:** the Opus fallback track's `maxaveragebitrate` drops from 192 to 32 kbps (it is mono and plays only after 3 s of channel silence — measured below); the capture-dump setting is read once per capture swap, not on every 10 ms buffer; replaced pcs are `dispose()`d and the game-audio DataChannel frees its native object once its drain thread has stopped; a re-auth keeps a media pc that is still CONNECTED instead of rebuilding it (the desktop keeps its pcs across a socket drop).
**Not shipped — item 18 (pause the Opus fallback track while the channel flows):** tried and disproven on-device, [ADR-016](../decisions/ADR-016-pause-fallback-opus-track.md) (rejected): both pausing (`active = false`) and muting (`setEnabled(false)`) the track stop libwebrtc's ADM recording, which is the channel's own source, and produced a ~0.7 s gap every ~2 s.
**Accept:** `testDebugUnitTest` 336/336, `assembleDebug` clean; on-device (TB321FU, 2026-11-09) a ~2.7 min cast with 0 mid-cast `stopRecording`, the channel steady at 100 chunks/s, and 0 underruns. Same session: the Opus fallback track was measured **dual-mono** despite the stereo fmtp (features/game-audio.md). **On-device pending:** the re-auth keep path (needs a socket-only drop).

## Fix 2026-11m — Mobile review, group C: security and privacy ✅ implemented — verified on-device
*(Not a numbered phase: the 2026-11-09 review of `apps/mobile`, group C of A–G.)*
**Scope:**
- **LAN-only hosts:** the QR's `h`, `auth-ok.hosts` and saved hosts are limited to IPv4 literals in private/link-local ranges or on the phone's own subnet (`LanHosts`; pairing.md). A QR with none fails as `connect-unreachable`. Ports above 65535 are rejected.
- **No `REMOTE_SUBMIX`:** the capture never tries `AUDIO_SOURCE_REMOTE_SUBMIX`, which on a permissive ROM records the whole mix past other apps' opt-outs (audio.md).
- **Backup:** cloud backup and device transfer exclude the install deviceId and the Keystore-sealed saved desktop.

**Accept:** `testDebugUnitTest` 346/346 (`LanHostsTest`, QR parser LAN cases), `assembleDebug` clean. **On-device (product owner):** a reconnect to the saved desktop + cast, and Disconnect + a fresh QR scan.

---

## Refactor 2026-11n — Mobile review, group E: architecture and dead code ✅ implemented — verified on-device
*(Not a numbered phase: the 2026-11-09 review of `apps/mobile`, group E of A–G. No behavior change intended.)*
**Scope:**
- **`CastService` split by concern** (was 1,219 lines — the "CastManager" AGENTS.md rules out): a lifecycle shell plus per-cast helpers `MicController`, `LiveQualityCoordinator`, `DesktopControls`, `CastThermalWatch`, `CastWifiLock`, `CastNotifications`; its public API is unchanged (mobile.md).
- **`HomeScreen` split** (was 1,202 lines) into the screen, `HomeHotspotCard`, `MicDevicePicker`, `HomeStatusRows`, `HomeViewModelFactories`; the share consent ladder, written out three times, is one pure `nextShareStep` + `rememberShareScreenFlow` (`ShareConsent.kt`).
- **Dead code:** the retired capture-flavor sweep and its mask/usage variants, the sweep-only float probe, the duplicated ADM reflection lookups (now `AdmRecorderInternals`), `AppTypography`, 13 unused strings.
- **Deferred:** the `MediaCastSession`/`MicCastSession` shared negotiator (finding #23). It rewrites the live media path's offer/answer/ICE handling and is mic-coupled, so it waits for group G's negotiation tests (answer ordering, candidate queue).

**Accept:** `testDebugUnitTest` 354/354 (new `LiveQualityCoordinatorTest`, `ShareConsentTest`), `assembleDebug` clean. **On-device (product owner):** Share screen (consent ladder) → cast with game audio, a live quality pick, Stop share screen, Disconnect.

---

## Test 2026-11o — Mobile review, group G: test coverage ✅ implemented — verified on-device
*(Not a numbered phase: the 2026-11-09 review of `apps/mobile`, group G of A–G.)*
**Scope:**
- **Negotiation:** the trickle-ICE ordering both pcs shared as copy-pasted fields is one pure `RemoteCandidateGate` (queue before the answer, flush in order, drop on a new offer). Its generation guard closes a real gap: a remote-description success from the offer an ICE restart superseded could open the gate for the new offer.
- **Game audio:** `GameAudioSender` takes its wire and encoder as seams (`PcmEncoder`), so ADR-013's pre-ack PCM, AAC switch, no-ack release, late ack and mid-cast encoder failure are JVM-tested. The encoder's drop-oldest input queue is `DropOldestQueue`.
- **Signaling:** a test for reconnecting a desktop on its second advertised host found a bug — every reconnect retried host 0 only. Attempts now start at the host that last authorized and fall through the others before backing off (webrtc.md).
- **Compose UI on Robolectric:** Home's transport/annunciator per cast state, and the quality dial — including the mid-drag re-key that crashed on NaN (mutation-checked: removing the guard fails the test).
- **Already covered before G:** malformed QR, a hotspot stopped while starting (group A). `CastService` itself stays a manual check — it builds libwebrtc natives; its pure parts (`startRefusal`, `LiveQualityCoordinator`) are tested.

**Accept:** `testDebugUnitTest` 376/376, `assembleDebug` clean. **On-device (product owner):** a cast with game audio (the sender and candidate-gate rewiring) and a reconnect after a Wi-Fi blip.

---

## Refactor 2026-11p — Shared peer negotiator (mobile review finding #23) ✅ implemented — verified on-device
*(Not a numbered phase: the group E item deferred until group G's negotiation tests.)*
**Scope:**
- **`PeerNegotiator` + `PeerPort`:** the offer/answer/candidate/ICE-restart sequencing `MediaCastSession` and `MicCastSession` duplicated (~150 lines each) is one pure, JVM-tested class. `LibWebRtcPeer` adapts libwebrtc, and `SignalingPeerObserver` is the shared observer (local candidates, end-of-candidates, connection state).
- **What the mic pc gains:**
  - SDP callbacks and connection state now run on its own session thread (before, on libwebrtc's).
  - A replaced pc's late callbacks are ignored.
  - The pc is `dispose()`d instead of only `close()`d, the same leak fix group D gave the media pc.
- **Unchanged:** the media SDP munging, the ICE-restart ladder and the mic reconnect ladder stay in their sessions.

**Accept:** `testDebugUnitTest` 384/384 (+`PeerNegotiatorTest` ×8), `assembleDebug` clean. **On-device (product owner):** a cast with game audio; an ICE restart (Wi-Fi blip); mic on/off once.

---

## Fix 2026-11q — Mobile review, group F: UX and accessibility ✅ verified on-device (2026-11-09)
*(Not a numbered phase: the 2026-11-09 review of `apps/mobile`, group F of A–G — the last group.)*
**Scope:**
- **Mic permission:**
  - `NeedsPermission` is shown off, with "Needs microphone access" (it used to count as on).
  - Once Android stops asking (Android 11+: the second denial; there is no "don't ask again" box any more), the switch no longer does nothing: the row says so and offers **Open settings**.
  - **Found on the device check:** that state only existed mid-cast, so a denied mic on the idle Home looked switched on. The row now reads RECORD_AUDIO itself, casting or not; a persisted "has asked" flag (`MicPermission.kt`) tells "never asked" from "Android stopped asking".
  - The grant is re-checked on resume.
- **TalkBack:**
  - Switch rows are one labeled toggle (they were read as "Switch, on").
  - Tabs (`Role.Tab`) and chips (`Role.RadioButton`) announce their selected state.
  - The settings back chevron is "Back" (it read the screen title "Advanced").
- **Size and font:**
  - Text buttons get `heightIn(min = 40.dp)` instead of a fixed `height(40.dp)`, which clipped labels at 200% font: a 24dp label instead of the 37dp it needs.
  - The transport buttons get a minimum height as well, and tabs are now 48dp tall.
  - **Finding corrected:** the 48dp touch-target claim was mostly already met. Compose pads every clickable's touch area to 48dp; 40dp chips and icon buttons are Material-compliant. A test now guards it.
- **Design:** `designs/mobile-app.figcraft` — the whole shipped app (12 screens), exported from the real Compose layout tree as nested auto layout (`tools/design/`, re-checked by `check_auto_layout.py`: 0 of 670 layers off) — plus `designs/mobile-ux-a11y.figcraft`, in the shipped amber tokens (the Signal Deck file is a draft). It has three frames: F1 mic states, F2 TalkBack announcements, F3 touch targets and 200% font. It was validated by opening it in FigCraft (`document.inspect`: 165 nodes).

**Accept:** `testDebugUnitTest` 400 (+`AccessibilityUiTest` ×10, `MicPermissionTest` ×4; Robolectric with native graphics; the font test was mutation-checked against the old fixed height; 2 opt-in design-export tests skipped), `assembleDebug` clean. **On-device (product owner, Lenovo TB321FU, Android 16):** TalkBack on Home and Settings, 200% font, mic denied twice → Open settings → grant → back.

---

## Fix 2026-11r — Receiver frame pacing ✅ verified on-device (2026-11-09)
*(Not a numbered phase: the user reported the video "masih putus-putus" during PUBG.)*
**Scope:**
- **Diagnosis:** the phone sent steadily (0 dropped, RTT 5–9 ms), and the Mac received every frame. With zero playout delay ([ADR-015](../decisions/ADR-015-native-receiver-tauri-libwebrtc.md)), the receiver showed frames on arrival. Wi-Fi delivered them in bursts with 50–160 ms gaps, which was the stutter. The phone's 97 → 30 fps decimation added a coarse cadence, and the Performance preset (60 fps) makes it finer.
- **Fix:** `pacing.rs` schedules each frame one estimated interval after the previous one, never before it arrives, never more than 50 ms after. The display layer runs on a host-clock timebase, so the pts is the display time. libwebrtc's adaptive jitter buffer was tried first: it was smoother, but its delay was felt. Decision: [ADR-017](../decisions/ADR-017-receiver-frame-pacing.md).
- **Diagnostics:** the `video:` line now carries `pacing delay avg/max`, `late` and `capped`.

**Accept:** `cargo test` 69 (+7 `pacing`). **On-device (product owner, Lenovo TB321FU, PUBG, Performance preset):** paced delay avg ~30 ms / max 50 ms, 1–6 late frames/s; verdict "Mulus, delay oke". Not done: the AWDL test (the user declined to change the Mac's Wi-Fi).

---

## Tool 2026-11s — Glass-to-glass latency measurement ✅ measured on-device (2026-11-10)
*(Not a numbered phase: the baseline before low-latency work, after comparing caster with scrcpy, Moonlight, Parsec and Steam Remote Play.)*
**Scope:** a debug-only test pattern on the phone (flips + clicks), a receiver probe behind `CASTER_LATENCY_PROBE=1`, a phone-side click probe in the ADM samples callback (debug builds), and `tools/latency/measure.py`, which aligns the clocks over adb and pairs the marks — [latency-measurement.md](latency-measurement.md).

**Accept:** desktop `cargo test` 73 (+4 probe), mobile `testDebugUnitTest` 400, debug and release builds. **On-device (three casts):**
- video phone screen → Mac screen 63 / 67 / 117 ms (median per cast);
- audio click → Mac playout ~250 ms, of which ~218 ms is inside the phone's playback-capture path (a drain experiment ruled out a start-up backlog).

---

## Fix 2026-11t — Low-latency encoder keys ✅ applied on-device, no measured gain (2026-11-10)
*(Not a numbered phase: the first item from the game-streaming comparison.)*
**Scope:** the hardware encoder is configured with `KEY_LATENCY = 1` and `KEY_PRIORITY = 0`, the keys scrcpy sets. A wrapper replaces the pinned `HardwareVideoEncoder`'s codec-factory field, and libwebrtc is otherwise unchanged — [ADR-018](../decisions/ADR-018-low-latency-encoder-keys.md). The latency test pattern now asks for the display's highest refresh rate (`--ef refresh N` to choose one) and logs the rate in use.

**Accept:** mobile `testDebugUnitTest` 403 (+3: keys reach configure, other calls pass through, and a mirror guard on the pinned field). **On-device:** the codec reports `latency=1, priority=0`. Video latency across five measured passes was 46–113 ms, against 63–117 ms stock, so no gain is demonstrated. Passes differed by up to ~60 ms even within one cast. Follow-up the same day: per-segment probes and SurfaceFlinger's present times traced it to the test app's own 2–4 frame queue on the phone, not the cast. Against the phone's actual screen, video on the Mac is at ~0 ms. The test click trails the phone speaker by ~150 ms, almost all of it in Android's playback capture (a test-track figure: a game's sound and picture were later measured within ±40 ms, 2026-11-12). Experiments on the Mac ring, the capture buffer and the send cap were reverted. A receiver restart leaves game audio on the fallback track (bug, open) — [latency-measurement.md](latency-measurement.md).

---

## Fix 2026-11u — Game audio survives an ICE restart ✅ verified on-device (2026-11-10)
*(Not a numbered phase: found during the latency work.)*
**Scope:** the native receiver built a new pc for every offer, so after an ICE restart the phone's open `game-audio` channel had no peer, and audio fell back to the mono track (~60 ms later) for the rest of the cast. Now a same-session re-offer (same SDP `o=` id) is applied to the receiver's existing pc, with candidates following the current signaling connection and the frame loop restarted on the kept track. An answer from a new receiver session (the desktop restarted) makes the phone rebuild its pc. A debug-only broadcast triggers an ICE restart — [ADR-019](../decisions/ADR-019-ice-restart-keeps-the-receivers-pc.md).

**Accept:** desktop `cargo test` 76 (+3 session id), mobile `testDebugUnitTest` 411 (+5 `SdpSessionTest`). **On-device:**
- ICE restart to the same receiver: pc kept, video resumed 4 ms after the offer, the channel kept flowing;
- receiver restarted mid-cast: the phone rebuilt its pc and the channel was back within ~1 s.

Known limitation: after a ~35 s outage the channel resumes only ~60 s later (SCTP backoff).

---

## Fix 2026-11v — Receiver audio playout: trough margin and a small IO buffer ✅ verified on-device (2026-11-10)
*(Not a numbered phase: the Mac half of the audio-delay work.)*
**Scope:** the ear output asked the device for a 128-frame IO buffer (was the 512-frame default: 8 ms less output delay) and steers the ring's trough to a 15 ms margin instead of its mean depth to 40 ms. A starve decays, resumes on the next chunk and fades in instead of rebuilding the whole cushion — [ADR-020](../decisions/ADR-020-audio-playout-steers-the-trough.md). The Android half was traced to the system's own buffers and cannot be shortened by the app ([latency-measurement.md](latency-measurement.md)).

**Accept:** desktop `cargo test` 81 (+5: bursty-stream simulation, late burst, long gap, trough tracking, IO buffer range). **On-device**, old and new binaries alternated on one cast: arriving audio waits 26–28 ms in the ring (old: 28–30 ms) with as few underruns (2–4 per ~2 min vs 2–3), and short gaps cost 1–4 ms of silence instead of a 40 ms rebuild.

Product owner's listening check in a game: "Bersih" (clean).

**Not done:** the 8 ms from the IO buffer is computed from buffer sizes, not measured acoustically.

## Fix 2026-11w — The receiver no longer pins every decoded frame ✅ verified on-device (2026-11-10)
*(Not a numbered phase: found live — the receiver died after about five minutes with the video window showing.)*
**Scope:** the colour-range fix of 2026-11-09 asked each frame for its pixel format through webrtc-sys' `get_cv_pixel_buffer`, which leaks a reference to the decoded surface per call. Every shown frame stayed pinned in `VTDecoderXPCService` (about 180 MB a second at 1920×1200 and 60 fps) until macOS ran out of memory: 57 GB after 16 517 frames, then the receiver was killed. `RangeTracker` now reads the range once per stream and again when the dimensions change, and remembers it — [desktop-native.md](../architecture/desktop-native.md).

**Accept:** desktop `cargo test` 83 (+2: one read per stream and size, not per frame; software frames need no read). **On-device:** with a cast running and the video window showing, the decoder service grew from 383 MB to 4 GB in 21 s before the fix and stayed at 42 MB for 60 s (~3 300 frames) after it; the range is still detected (`'420f'`, full).

**Not done:** each read still pins one frame (3.5 MB) — one per stream and per size change. The leak itself is in webrtc-sys.

## Fix 2026-11z — No QR on screen while a phone is casting ✅ tested; not yet confirmed on screen in a ten-minute cast (2026-11-10)
*(Not a numbered phase: found live by the product owner — the video window kept playing while the main window showed the QR.)*
**Scope:** a phone that reconnects with its trust key bypasses the QR session, and the receiver stages a spare one. Ten minutes later that spare session expired, the 1 s sweep replaced it, and it announced the new QR to the window, which switched from the deck to the QR hero mid-cast. The sweep still replaces the expired session, but announces it only while no phone is connected. A QR-paired phone was never affected (its own session outlives the TTL).

**Accept:** desktop `cargo test` 84 (+1: an expired spare QR is replaced silently while a phone is connected; the test fails without the fix).

**Not done:** not watched on screen through a full ten-minute cast.

## Feature 2026-11x — Syphon output on the native receiver ✅ verified on-device, including in OBS (2026-11-10)
*(Not a numbered phase: the first Electron-only feature ported for issue #152.)*
**Scope:** "Output to OBS → Syphon" in the receiver's window publishes the cast as a Syphon server from inside the app: the frame's own pixel buffer is converted on the GPU and published at the pacer's due time, only while a client reads it, also with the video window closed; a "No input video" still between casts — [ADR-021](../decisions/ADR-021-native-syphon-output.md). The framework is vendored under `apps/desktop-native/vendor/syphon/`.

**Accept:** desktop `cargo test` 90 (+6: publisher ordering and due times, late frame, full queue, tick, on/read gate, and one end-to-end bridge test through the GPU). **On-device:** an independent Syphon client received a live cast at 59.7 fps (median spacing 16.7 ms, p95 20.5 ms), 1920×1200, exact colours, also with the video window off screen; the product owner confirmed the picture in OBS, the right way up (the first build was upside down there: Syphon's surface is bottom row first).

**Not done:** the conversion's CPU cost is not measured cleanly (the tablet was in use during the comparison); TikTok LIVE Studio through window capture is untried.

## Fix 2026-11y — The video window is listed in the Dock ⏳ built and tested; Dock behaviour not confirmed by the product owner yet (2026-11-10)
*(Not a numbered phase: found live by the product owner — "render video harus independent window".)*
**Scope:** the frameless video window was missing from the Dock: AppKit treats a window that cannot become main as a helper panel. It is now an `NSWindow` subclass that can become main and key (listed in the Dock icon's window list and the Window menu, Cmd+M and Cmd+W work, still no frame drawn). A minimized window counts as open, not as closed by the user. The Dock icon stays while the video window is open, also after the main window is closed to the tray.

**Follow-up, same day** (product owner: "ketika di-click pada dock yang muncul bukan render videonya"): a Dock click always raised the main window. It now goes to the video window while that is open (restored from the Dock if minimized) and to the main window only when the video window is closed; the main window stays reachable from the tray's *Open window*.

**Accept:** desktop `cargo test` 93 (+3: a minimized window is open but shows nothing; the Dock icon follows either window; a Dock click goes to the video window while it is open). Scripted run on the Mac with the reopen Apple event a Dock click sends (not a real click): video open + main hidden → video stays, main stays hidden; video minimized → restored, main stays hidden; video closed → main window shown.

**Not done:** the Dock list, minimize, the kept Dock icon and a real Dock click have not been confirmed on screen by the product owner.

## Fix 2026-11aa — A stalled video encoder is re-created ✅ verified on-device with an injected stall (2026-11-10)
*(Not a numbered phase: found live by the product owner — the picture froze 37 minutes into a cast while the sound carried on.)*
**Scope:** the tablet's hardware encoder stopped emitting frames at thermal status SEVERE. libwebrtc refuses every frame once three wait for output, so the freeze was permanent until the cast was restarted by hand. Each MediaCodec encoder is now wrapped: after 3 s of refused frames with nothing out it is released and initialized again with the same settings and rates, and the next frame is a key frame — [ADR-022](../decisions/ADR-022-video-encoder-stall-recovery.md).

**Accept:** mobile `testDebugUnitTest` 418 (+7: a healthy encoder, a briefly slow one and a quiet screen are left alone; a silent one is re-created as libwebrtc configured it; the first frame after is a key frame; failed and repeated re-creations ask for the software encoder). **On-device (TB321FU):** an injected stall reproduced the incident's log signature; the encoder was re-created 3.0 s later in ~0.1 s and both ends returned to 60 fps, the Mac's picture frozen 3–4 s. Held for 32 s, it kept re-creating every 3 s and recovered within a second of release.

**Not done:** the real stall has not been reproduced, and its cause (heat is the suspect) is not addressed. A codec hung inside the vendor driver, where release may wait out libwebrtc's 5 s timeout, is untested. There is no user-facing notice.

## Feature 2026-11ab — "Keep frame rate" follows the network ⏳ built and measured in one cast; the audio benefit is not shown (2026-11-11)
*(Not a numbered phase: the product owner's priority after the audio investigation — smooth audio and frame rate first, picture quality may drop for a while.)*
**Scope:** game audio starved on the desktop whenever the video sender was backed up, and the 8 Mbps floor of the Sharp window kept libwebrtc from backing the video off ([latency-measurement.md](latency-measurement.md)). Under *Under network pressure → Keep frame rate* the sender's floor is now 1 Mbps and the window's floor is the start bitrate; Balanced and Keep resolution are unchanged — [ADR-023](../decisions/ADR-023-keep-frame-rate-follows-the-network.md). The sender logs its targets, and the stats line carries libwebrtc's current target bitrate. Gap probes for late audio chunks on both ends came with the investigation.

**Accept:** mobile `testDebugUnitTest` 425 (+4 floor and start per strategy, +3 gap probe); desktop `cargo test` 94 (+1 arrival gaps).

**On-device (2026-11-11, TB321FU → MacBook Pro M1 Pro, one 14-minute cast of a streamed video, tablet cool):** the target fell to 2.3 Mbps and the frame to 1280×800 and both came back; 60 fps content held 59–60 fps in the 111 seconds under the old 8 Mbps floor; no frame refused by the encoder. The product owner judged the cast good on screen. The audio still starved 5.7 times a minute, with the video queue empty as often as with it backed up ([latency-measurement.md](latency-measurement.md)).

**Not done:** no comparison against "Keep resolution" on the same content, no real game, no hot tablet. The late audio chunks that remain are not the video backlog's doing and are not addressed. A 4K stream ran at 38–51 fps for a reason not found. *Bitrate mode: VBR* is still a placebo.

## Feature 2026-11ac — Custom profiles; no Advanced page ✅ shipped in v0.2.0; walked on the tablet, the bitrate range seen in casts (`sender targets: 8000–12000 kbps`) (2026-11-11)
*(Not a numbered phase: the product owner's idea after the audio investigation — issue #165.)*
**Scope:** a setup that started as Sharp and was changed to 60 fps showed as "Custom" and still carried Sharp's 8 Mbps floor and "Keep resolution", with nothing on screen saying so. A profile now holds every cast value (picture, behaviour, encoder, game-audio transport); four built-in profiles are fixed and the user adds their own (name, edit, duplicate, delete; up to 12). Home's quality console is one list of profiles; the `Preset | Custom` tabs, the Advanced page, the gear and Bitrate mode are gone; "Encoder in use" moved to STATUS. Stored settings v7, with every v1–v6 document migrating without losing a value — [ADR-024](../decisions/ADR-024-custom-profiles.md), [cast-settings.md](../features/cast-settings.md).

**Design:** [`designs/mobile-app.figcraft`](../../designs/mobile-app.figcraft), page "Mobile design v2 · custom profiles" (the draft, accepted by the product owner); page "Mobile · as shipped" regenerated from the built UI.

**Walked on the tablet (2026-11-11, TB321FU):** the stored v6 settings became "Custom 1" with every value kept; add from Sharp, edit (60 fps, Keep frame rate, Automatic quality off, low-latency audio, rename), duplicate, delete (selected → Balanced; other → no change of selection) all saved as expected; a cast ran on "Custom 1" (1920×1200, Keep frame rate, low-latency audio; STATUS showed the encoder). Found and fixed: the Add sheet opened at half height in landscape, hiding Create.

**Bitrate range (same day, [ADR-023](../decisions/ADR-023-keep-frame-rate-follows-the-network.md) revised):** in a game cast the hidden 1 Mbps floor of "Keep frame rate" let the picture fall to 640×400. The floor is now the profile's own least, set with a two-thumb slider (1–20 Mbps).

**Accept:** mobile `testDebugUnitTest` 442 (0 failures, 2 skipped).

**Not done:** the fixed Add sheet and the bitrate range are not installed on the tablet yet; picking a profile during a cast was not tried. "Under network pressure" and "Automatic quality" stay two settings: the design's single field needs a new automatic-quality rule (lower on symptoms, not on the temperature alone), which is its own decision and measurement. The list during a cast only steers the picture; a profile's behaviour and encoder values wait for the next cast.

## Feature 2026-11ae — Automatic quality acts on a thermal emergency only ⏳ shipped in v0.2.0, unit-tested; the emergency has never occurred on the device (2026-11-11)
*(Not a numbered phase: follows the game casts of 2026-11-11.)*
**Scope:** Automatic quality used to step on a temperature reading (MODERATE for minutes), down to the lowest preset, without coming back. It now acts only at thermal CRITICAL: one step down, a second if the emergency lasts a minute, in the order of the profile's pressure strategy, and back up 30 s after it ends; STATUS says so, with "Restore now". "Under network pressure" stays libwebrtc's, inside the profile's bitrate range. Dropped frames and encoder utilization are no longer inputs: 14,000 s of recorded casts disprove both — [ADR-025](../decisions/ADR-025-automatic-quality-acts-on-a-thermal-emergency.md).

**Tried first, the same day:** one merged field ("When the cast struggles") with the app stepping the picture on four symptoms and libwebrtc's adaptation off. In one game cast it bounded the fall (1920 → 1280 → 960 px, 60 fps restored) and never came back, because the encoder symptom reads "on" at a healthy 60 fps. Split again by the product owner (ADR-025, History). Stored settings v8 from that day map back into v9.

**Accept:** mobile `testDebugUnitTest` 437 (0 failures, 2 skipped).

**Not done:** CRITICAL has never been reached on the tablet, so the rule has not run in a cast. Nothing reacts to an overloaded encoder short of the stall recovery (ADR-022).

## Fix 2026-11ad — The receiver's readout shows the picture that arrives ⏳ shipped in v0.2.0 and running; the two lines not yet confirmed on screen by the product owner (2026-11-11)
*(Not a numbered phase: reported by the product owner during a cast.)*
**Scope:** the deck showed the phone's announced size and frame rate in both places. Under "Keep frame rate" the sender scales the frame inside the encoder, so 640×400 arrived under `1920×1200 · 60 fps`. The product owner's split: the **pill** (`Casting · …`) and the tray keep the cast's settings; the **readout** beside the timecode shows the size and frame rate that arrive, measured once a second — [desktop-native.md](../architecture/desktop-native.md).

**Accept:** desktop `cargo test` 94 (unchanged: the change is the frame loop's event and the window's script, which have no unit tests).

**Not done:** not looked at on the Mac in this form. A first version (the measured picture in both places) ran during a game cast and followed the picture down to 640×400. The measured frame rate is not smoothed and can read 61–63.

## Definition of Done (every phase)

```text
Implementation + Tests + Documentation + Manual verification (where appropriate)
+ Clear report (what/files/tests/decisions/limitations/next) + User review
```

## Documentation produced along the way

- Phase 1/2: `development/mobile.md`, `development/desktop.md`
- Phase 3+: `features/pairing.md`, `features/signaling.md`, `features/screen-capture.md`, `features/game-audio.md`, `features/microphone.md`, `features/cast-session.md`, `features/audio-mixer.md`, `features/cast-settings.md`, `features/thermal.md`, `features/adaptive-quality.md`, `features/obs-streaming.md`
- Any architecture change → update `architecture/*` and add/supersede an ADR in the same phase.

## Chore 2026-11af — One product version; the release process for the native receiver ✅ used to cut v0.2.0 (2026-11-11)

**Why:** preparing the second release showed every version string still at `0.1.0` (Android `versionCode` 1, so an update would be refused), four hand-kept copies, and a release guide for the obsolete Electron receiver ([ADR-026](../decisions/ADR-026-one-product-version.md)).

**What:** `VERSION` at the root (0.2.0) is the product's version; the Android build reads it and derives `versionCode` (200); the receiver's Cargo copies are written by `tools/versioning/set_version.sh` and checked in CI by `check_version.sh`. The receiver gained bundle settings (Syphon framework embedded, ad-hoc signature over the whole bundle) and [release.md](release.md) is rewritten: two assets, the APK and an Apple Silicon `.dmg`.

**Checked (2026-11-11, build machine):** debug and unsigned release APKs build, `aapt2` reports `versionCode='200' versionName='0.2.0'`; receiver `cargo test` 94 passed, 1 ignored; `tauri build` produced the `.app` and a 10 MB `.dmg`, `codesign --verify --deep --strict` reads "valid on disk" and `Info.plist` reports 0.2.0. **Corrected the same day:** the signed bundle did not start (the hardened runtime refused the bundled Syphon framework; the instance seen running was the earlier unsigned build). With `hardenedRuntime: false` the signed app starts and logs `listening on port`.

**Checked at the release (2026-11-11):** the packaged app receives a cast from the 0.2.0 phone build; the release APK is signed with the release key and carries the same certificate as v0.1.0's APK (SHA-256 `347b6c0d…`).

**Not checked:** the `.dmg` on another Mac (Gatekeeper); updating over an installed v0.1.0.

## Chore 2026-11ag — The product is called Caster, with one icon ⏳ shipped in v0.2.0 and running on the tablet and the Mac; the launcher icon and the menu-bar image not confirmed on screen (2026-11-11)

**Why:** three names on screen (an older name on the phone, "Caster" on the Mac), a placeholder launcher icon and an empty Mac icon, with the second release next ([ADR-027](../decisions/ADR-027-the-product-is-called-caster.md)).

**What:** every name a person reads is "Caster" on both apps; ids, the signing key and the receiver's data folder are unchanged. One icon, the receiver's mark on an orange tile, drawn in `designs/app-icon.figcraft` and used for the Mac app, the menu-bar template and the phone's adaptive icon. Drawn first in the design file ("The name and the icon", with the other candidates in orange and blue).

## Fix 2026-11ah — A covered video window keeps rendering ✅ merged (PR #179), released in v0.2.1 (2026-11-11)

**Why:** the receiver's picture froze while its window was behind another one, which is when OBS Window Capture records it (issue #178; the Electron receiver had the same defect, fixed in #48 with `backgroundThrottling: false`). The native gate dropped every frame while `occlusionState` was not Visible.

**What:** `window_state` renders a window that is open, not closed by the user and on screen; minimized and app-hidden windows still render nothing. The occlusion bit only feeds a `covered` / `uncovered` log line. [ADR-028](../decisions/ADR-028-a-covered-window-keeps-rendering.md).

**Checked:** `cargo test` 94 passed, 1 ignored. On the device: ~7.5 minutes with the window covered (21 600 frames shown in the run), 0 hidden drops, receiver memory flat at ~150 MB. **Not checked:** a capture of the covered window, minimize and restore, runs over ~8 minutes.

## Feature 2026-11ai — Caster Audio and Caster Mic, installed from "Plays on" ✅ implemented and verified on the Mac (2026-11-14); merged (PR #186)

*(Not a numbered phase: the follow-up [ADR-029](../decisions/ADR-029-sound-follows-syphon-and-a-chosen-output.md) names. Decision record: [ADR-030](../decisions/ADR-030-caster-audio-devices-installed-from-plays-on.md).)*

**Scope:** Caster's own HAL plug-in `CasterAudio.driver` (devices "Caster Audio" and "Caster Mic"; source and build in `apps/desktop-native/caster-audio/`), carried in the receiver's bundle and installed from the Caster half of each track's **Plays on** choice with macOS's password dialog (frames 08–09 of `designs/desktop-signal-deck.figcraft`). The install removes the Electron receiver's the ADR-008 plug-in; the native receiver no longer falls back to the ADR-008 devices. An output that stops calling back (a `coreaudiod` restart) reopens by itself. The plug-in's ring no longer replays old audio when a capture starts.

**Checked:** `cargo test --lib` 103 passed, 2 ignored. On the device: install from scratch from the deck, both devices carrying the live cast, each track digitally silent on the other's device, sound back within ~1.5 s of a `coreaudiod` restart mid-cast, no old audio on a new capture — numbers in ADR-030 *Verified*. **Not checked:** OBS capturing the devices; the failed path; keyboard focus and VoiceOver on the tooltip; an Intel Mac.

## Feature 2026-11aj — USB cast: video, game audio and the mic over the cable ✅ implemented, verified on the device with a real game, and walked by the product owner on the tablet (2026-11-17)

*(Not a numbered phase. Decision record: [ADR-034](../decisions/ADR-034-usb-cast-over-aoa.md), which changes product principles 3 and 4. Protocol: [usb-link.md](../architecture/usb-link.md). Evidence and spike: [proposals/usb-cast.md](../proposals/usb-cast.md).)*

**Scope:**
- An optional USB link over Android Open Accessory. The receiver switches the phone and checks it with the Wi-Fi pairing's trust key, both ways.
- Video: MediaCodec H.264 on the phone, VideoToolbox on the Mac, into the existing pacer, layer and Syphon.
- Game audio: PCM16 into the existing engine.
- The mic: its own track (ADR-003/004).
- Home and Scan show the cable's state ("Mobile design v3 · USB cast").
- The deck: connected or casting by cable, Cable unplugged, and offline with a saved phone instead of the QR (desktop frames 10–14).
- The video window remembers its last state across restarts.
- Profiles (design v4): Capture built in as the cable's default, 120 fps, 40 Mbps, WI-FI ONLY tags, and encoder, H.264 profile and fps limit honored over the cable.
- The `ready` restart of the handshake.

Windows/Linux receivers, a cable-specific pacer, and automatic quality and live profile changes over the cable are later.

**Checked:**
- `cargo test --lib` 111 passed, including HMAC vectors pinned in both apps.
- Mobile suite 452/452, including `UsbFrameTest`, `UsbHandshakeTest`, `UsbAudioFormatTest` and `CableProfileTest`.
- On the TB321FU:
  - switch, mutual auth, cast, and a real game at a median 60 fps and 5.4 Mbit/s with no errors (the product owner's "stable");
  - a receiver restart recovered without unplugging;
  - a 13-minute cast with 0 dropped frames;
  - the mic switched on mid-cast and reached the Mac.

  Numbers in [features/usb-cast.md](../features/usb-cast.md).

**Not checked:**
- glass-to-glass latency on this path;
- sessions longer than ~15 minutes;
- OBS;
- other phones;
- the unplug and offline-launch states in a log (the product owner confirmed the flow).

## Release v0.2.1 — a covered video window keeps rendering ✅ published (2026-11-11)

A patch release for [#178](https://github.com/silogos/caster/issues/178) ([ADR-028](../decisions/ADR-028-a-covered-window-keeps-rendering.md)): tag `v0.2.1` on `main` (the merge of PR #181, CI green), `Caster-v0.2.1.apk` (versionCode 201, same release key and certificate as v0.1.0 and v0.2.0) and `Caster_0.2.1_aarch64.dmg`. The phone has no code change; its APK is rebuilt so both apps carry one number.

**Checked at the release:** `Caster.app` verifies (`codesign`), reports 0.2.1 and starts; `aapt2` reports 0.2.1 / 201 and `apksigner` verifies (v3); `/Applications/Caster.app` is the same binary as the release build (by hash).

**Not checked:** the covered window in an OBS capture; the `.dmg` on a second Mac (Gatekeeper); minimize and restore on this build; runs over ~8 minutes with the window covered.

## Release v0.2.0 — Caster ✅ published (2026-11-11)

The second release, and the first under one product version ([release.md](release.md), ADR-026): tag `v0.2.0` on `main` (the merge of PR #173, CI green), two assets — `Caster-v0.2.0.apk` (signed with the release key) and `Caster_0.2.0_aarch64.dmg` (the native Mac receiver, ad-hoc signed, not notarized). It closes #165, #170, #171 and #172.

**Not in it:** an Intel Mac, Windows or Linux receiver. **Not checked:** the `.dmg` on a second Mac; the APK as an update over v0.1.0; the thermal-emergency rule on a device.

## Feature 2026-11ak — Caster inside: identifiers, protocol tags and the Electron receiver ✅ implemented, unit-tested, and running on the device (2026-11-18)

*(Not a numbered phase. Decision record: [ADR-035](../decisions/ADR-035-machine-identifiers-carry-caster.md), superseding ADR-027 decision 2.)*

**Why:** the product owner wants no old name left anywhere, machine identifiers included.

**Scope:**
- Android application id and package `io.github.silogos.caster`; Mac bundle id `io.github.silogos.caster.receiver`; the receiver's data folder `~/Library/Application Support/Caster`.
- QR payload `v` 2 with `t = "caster"`, signaling path `/caster/v1`, client string `Caster/…`, trust label `caster-trust-v1`; the phone's preferences, Keystore alias, track ids and the developer switches (`CASTER_LOG`, `CASTER_LATENCY_PROBE`, `CASTER_VIDEO_COPY`, `caster_capture_dump`).
- The Electron receiver (`apps/desktop`) and its CI job removed.
- The HKDF and HMAC vectors pinned on both sides (the receiver had no copy of them once the Electron tests were gone).
- Design files and documents.

**Not in scope:** the signing key's certificate name (outside the repository); pairing over the cable (next).

**Checked on the device:** not as a walk of its own, but the renamed builds ran every on-device check after it. The rename (PR #201) is in the build that ADR-036 was verified with on the TB321FU → M1 Pro (2026-11-18): a fresh QR pairing (QR `v` 2, `/caster/v1`) cast over Wi-Fi and resumed its persistent session, and a cable cast. The receiver's data folder `~/Library/Application Support/Caster` exists on that Mac. **Not checked:** a phone carrying the old application id moving to the new one (it cannot update in place: the id differs, so it is a fresh install and a fresh pairing).

## Feature 2026-11al — A cast survives a five-minute drop, over the cable and Wi-Fi ✅ verified on the device (2026-11-18), merged (PR #205)

*(Not a numbered phase. Decision record: [ADR-036](../decisions/ADR-036-a-cast-survives-a-five-minute-drop.md), amending ADR-009 and ADR-034.)*

**Scope:** a dropped link (cable out, Wi-Fi gone) no longer ends the cast. For up to five minutes the foreground service and the projection stay, the phone shows RECONNECTING with a countdown and Stop, and a link that comes back resumes the cast with no new Share and no consent dialog. Wi-Fi: the ICE ladder lasts the window instead of 3 restarts / 60 s. Cable: the service owns the one VirtualDisplay and resumes only to the same desktop.

**Checked:** 438 mobile unit tests. On the TB321FU → M1 Pro: cable out 6 s and back with no consent; Stop while waiting; Wi-Fi off ~44 s on a fresh QR pairing, picture back 1 s after the network. **Not checked:** a full five-minute wait ending in the timeout on the device; recovery while the app is in the background (R12).

## Feature 2026-11am — The link is chosen first: Wireless or Cable, only that link runs ✅ verified on the device (2026-11-19), merged (PR #207)

*(Not a numbered phase. Decision record: [ADR-037](../decisions/ADR-037-the-link-is-chosen-first.md); protocol: USB link v2 in [usb-link.md](../architecture/usb-link.md). Tracking: issue #206.)*

**Scope:** both apps open on a Wireless / Cable choice and only the chosen link runs — over the cable WebRTC never starts, over Wi-Fi the USB thread never starts, with nothing paired nothing runs. The QR is Wi-Fi only; the cable pairs once with an Allow on the computer (ECDH cable key) and is remembered. One pairing per side, tagged with its link. Home on both apps opens on one connection card; switching link takes Terminate.

**Checked:** mobile JVM 452, desktop `cargo test --lib` 128, `window_state.test.mjs` 14. On the TB321FU → M1 Pro: each mode runs only its link; cable enrol → Allow → cast at 1920×1200 @ 120 fps with game audio; unplug/replug mid-cast carries on (~49 min run); Terminate from either side; a v1 peer refused. **Not checked on the device:** Don't Allow; the Mac in Wireless mode with the phone plugged in. Open: the Windows driver step of the cable guide; the libwebrtc factory stays loaded (idle) after a Wireless → Cable switch.


## Feature 2026-11ao — Caster on the Mac's cameras, through OBS Virtual Camera ✅ V1 accepted on the device (2026-11-22)

*(Not a numbered phase. Decision record: [ADR-039](../decisions/ADR-039-feeding-the-obs-virtual-camera.md), accepted 2026-11-22 after a spike verified end to end on the M1 Pro: a probe fed OBS Virtual Camera with OBS closed, 7200/7200 frames taken, and the product owner saw them in a camera app. macOS only: ADR-038 keeps the virtual camera out of the Windows scope.)*

**Why:** Syphon (ADR-021) reaches OBS and VJ apps only. Call apps, browsers and TikTok LIVE Studio see cameras, and Caster's own camera would need Apple's entitlement. OBS's signed extension, once the user has approved it, gives that reach without one.

Each step is reviewed by the product owner before the next starts. It goes on its own branch from `main`, not on `feat/windows-s0`.

**V0 — the design.** The receiver's output control drawn in `designs/desktop-signal-deck.figcraft` before any code (the design leads the code). It covers:
- A new, separate "OBS Virtual Camera" switch next to "Output to OBS → Syphon", which stays as it is. Either or both can be on (product owner, 2026-11-22: Syphon is not replaced).
- Its states: *ready*; *OBS not installed*; *OBS's camera not set up yet* ("Open OBS and click Start Virtual Camera once"); *in use by OBS*.
- The deck's status line while the camera is fed.

**Accept:** the product owner picks the frame.

*2026-11-22, drawn:* frames 25–26 (`tools/design/build_desktop_obs_camera.py`; renders `designs/preview/desktop-25-obs-virtual-camera.png`, `desktop-26-obs-camera-states.png`). Decided by the product owner the same day: the camera counts for sound, like Syphon (ADR-039 §7). Still open: state 6 depends on V1 being able to detect OBS taking the camera.

**V1 — the output.**
- Shared publisher: `syphon::Scheduler` moves to a shared module, with no behaviour change for Syphon.
- `obs_camera.rs` + `native/obs_camera_bridge.m`. The bridge finds OBS by bundle id, the device by the UID in OBS's extension bundle, and the sink by direction. It starts and stops the sink and enqueues the frame's own NV12 `CVPixelBuffer` at its due time.
- Status: *not installed* / *not set up* / *ready* / *feeding*, plus a failure that switches the output off with a simple message. The output never crashes the receiver when OBS changes.
- `kCMIODevicePropertyDeviceIsRunningSomewhere` is checked as the "is anyone reading" signal (ADR-039 §5). Whatever is found goes into the ADR.
- Between casts the sink stops, so the camera shows OBS's placeholder.
- The control from V0 and `settings.rs` persistence (off by default).
- Sound follows the camera too (ADR-039 §7): the tracks play while the window is open, Syphon is on, or the camera is on.
- `camera` log scope: found/not found and why, sink started/stopped, frames fed/dropped, average enqueue time.
- Tests:
  - Unit: the bundle/UID lookup against fixture plists; the status machine.
  - End to end through the bridge: frames enqueued and drained by the real extension, which needs OBS installed and is skipped with a stated reason when it isn't.
  - The Syphon tests still pass, and Syphon with the camera both on feeds both.
- Docs: `desktop-native.md` describes the module; `features/virtual-camera.md` gains the native macOS section.

*2026-11-22, code done on `feat/obs-virtual-camera`:*
- `publisher.rs` now holds the due-time scheduler (from `syphon.rs`).
- `obs_camera.rs` + `native/obs_camera_bridge.m`.
- The switch in the window, with `obs_camera_status` re-checked on focus.
- The sound rule; `obsCameraOutput` in `native-receiver.json`; the sink stops on quit.

Found while building:
- "Is anyone reading" cannot be known (ADR-039 §5).
- OBS taking the camera is not detectable, so state 6 is not built.
- OBS before 30 gets its own line ("Needs OBS Studio 30 or newer"), which frame 26 doesn't draw.

**Checked:** `cargo test --lib` 133 passed, including the bridge feeding OBS's real extension; `window_state.test.mjs` 20 passed; the window clicked through in a browser stand-in. **Not checked yet:** everything on the device, the list below (also in [features/virtual-camera.md](../features/virtual-camera.md)).

**Accept**, on the TB321FU → M1 Pro with OBS closed:
- A live cast shows in Photo Booth or QuickTime, a browser, Zoom or Meet, and TikTok LIVE Studio.
- 1920×1200 and a portrait cast are shown whole, not cropped to 1920×1080.
- 60 and 120 fps; the receiver's CPU is set against Syphon at the same settings.
- The placeholder returns between casts.
- OBS started with its own virtual camera mid-cast: what happens is recorded.
- With OBS uninstalled or the extension not approved, the control shows the right state.
- 30+ min session.

**Needs from the product owner:** OBS installed (32.x is on the Mac today); the call apps and TikTok LIVE Studio signed in on the Mac.

*2026-11-22, accepted on the device:* the product owner ran it live for 2 h 31 min over the cable at 1920×1200 ~60 fps, with OBS closed: 499,732 frames to the camera, 0 dropped, send time flat at ~0.38 ms. The camera stopped and restarted across four casts. The product owner reported "All checks passed". They judged that the rest wasn't needed for V1 and accepted it without those checks: 120 fps, a portrait cast, a quit mid-cast, OBS's own Start Virtual Camera, and the not-installed/not-set-up states on a real Mac. Details: [features/virtual-camera.md](../features/virtual-camera.md).

## Release v0.3.0 — cable cast, link chosen first, OBS Virtual Camera ✅ published (2026-11-22)

Not written down here when it shipped; recorded on 2026-12-06 from the release. Tag `v0.3.0` on `main` (the merge of PR #215; issue #214), `Caster-v0.3.0.apk` (versionCode 300) and `Caster_0.3.0_aarch64.dmg`, signed with the release key (certificate `347b6c0d…`). What shipped, what was checked on the device and what was not are in the [release notes](https://github.com/silogos/caster/releases/tag/v0.3.0).

## Feature 2026-12a — Audio-only cast: sound without a picture ✅ verified on the device on both links and accepted (2026-12-06), merged (PR #217), released in v0.4.0

*(Not a numbered phase. Decision record: [ADR-040](../decisions/ADR-040-a-cast-can-send-sound-without-a-picture.md), accepted 2026-12-06; amends ADR-029 and extends ADR-024. Tracking: issue #216, PR #217. Behavior and record: [features/audio-only-cast.md](../features/audio-only-cast.md).)*

**Why:** the product owner asked for a DAC version (2026-12-05: "buatkan versi dac, jadi mobile hanya mengirim suara saja"): the phone sends only its sound, and the desktop is its sound card. They chose a mode inside the one app, on both links, on the capture path that exists.

**Design:** page "Mobile design v9 · Audio only" of `designs/mobile-app.figcraft` (screens A1–C5, the phone ↔ Mac flow, decisions and open questions) and desktop frames 27–28, with previews under `designs/preview/`. **Drawn after the code**, against the order every page before it was drawn in; the product owner reminded for it on 2026-12-05. The page is what the code is checked against from now on, and what the review changes in it, the code follows.

**Scope:** `audioOnly` is a profile value, and **Audio only** a sixth built-in profile. The cast is the ordinary one minus the picture: over Wi-Fi the phone creates the projection with no VirtualDisplay and negotiates the media pc with its audio track alone; over the cable `cast-start` says `video: false`. RECORD_AUDIO is required. The receiver reads the kind of cast from the offer or the `cast-start` — never from `session-info` — puts the deck ON AIR with **Audio only**, plays the sound without the video window (ADR-040 amending ADR-029), hides the window while the cast runs and disables **Open video**. The protocols gain optional fields only; no version changes.

**Checked:** mobile JVM 475 (452 before), desktop `cargo test --lib` 136 (133 before), `window_state.test.mjs` 26 (20 before); `assembleDebug` and `cargo build --release` green. **On the device (2026-12-05), four casts run by the product owner, read from `adb` and the receiver's log — and reported fine on both links (08:14: "sudah aman di keduanya"):** over the cable, the check that decides the design — a projection with no VirtualDisplay stayed up for 37 minutes, until the phone stopped it, while its audio stream ran to the receiver, which took it for an audio-only cast and logged its end. No fallback display is needed. Over Wi-Fi, the offer with no video section was taken for an audio-only cast that ran 2 h 49 min: 74 minutes of sound reaching the engine and 88 silent minutes in a stretch, ended by the receiver as decided when the connection dropped. A screen cast over the cable afterwards ran 1920×1200 at 60 fps for 75 minutes with Syphon, carried on through an unplug and replug, and ran 64 minutes more. **Not checked:** the phone's display during a Wi-Fi cast (the cable was out); a replug during an audio-only cable cast; a refused RECORD_AUDIO; a revoked projection; an ICE restart. The list is ADR-040's *Open checks*; the evidence is in [features/audio-only-cast.md](../features/audio-only-cast.md).

**Seen in the same log, from older code and not changed here:** a cable replug logs `media before authentication dropped` once per packet — 792 lines in 6 s. After a Wi-Fi cast's connection drops, the receiver logs an ICE attempt every five minutes and stages a fresh pairing session every ten until Terminate is pressed — for two hours on 2026-12-05.

## Release v0.4.0 — audio-only cast: sound with no picture ✅ published (2026-12-06)

A minor release for [#216](https://github.com/silogos/caster/issues/216) ([ADR-040](../decisions/ADR-040-a-cast-can-send-sound-without-a-picture.md), Feature 2026-12a above): tag `v0.4.0` on `main` (the merge of PR #219, CI green), `Caster-v0.4.0.apk` (versionCode 400, the same release key and certificate as v0.3.0) and `Caster_0.4.0_aarch64.dmg`. Release issue: [#218](https://github.com/silogos/caster/issues/218).

**Checked at the release:** the `Caster.app` in the `.dmg` verifies (`codesign`), reports 0.4.0, and its binary is the build's, by hash; `aapt2` reports 0.4.0 / 400 and `apksigner` verifies (v3, certificate `347b6c0d…`). `cargo test --lib` 136 passed; `window_state.test.mjs` 26 passed. `/Applications/Caster.app` is the same binary as the release build (by hash): the product owner installed it from the build output and started it before the tag, and an audio-only cable cast ran from it.

**Not checked:** the release APK on a phone — the phone carries a debug build of the same code, which cannot update to it; the `.dmg` on a second Mac (Gatekeeper); the four device checks ADR-040 still lists.
