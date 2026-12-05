# Native Desktop Receiver Architecture (`apps/desktop-native`)

Status: the desktop receiver going forward ([ADR-015](../decisions/ADR-015-native-receiver-tauri-libwebrtc.md)); the Electron receiver ([desktop.md](desktop.md)) is obsolete. macOS only. First hardening pass 2026-11-09.

The role is unchanged — **a receiver**: pair, receive, render, play. No cast settings live here (*mobile controls, desktop receives*).

## Modules

Small modules with one concern each (AGENTS.md); `lib.rs` only wires them.

| Module | Concern | Talks to |
|---|---|---|
| `protocol.rs` | Message shapes: envelope / hello / offer / ICE / session-info validation, `proto` negotiation, error codes. Pure — no I/O. | — |
| `pairing.rs` | QR session store (pending → authorized → closed, expiry, `busy`, host-change regeneration), trust store, persistent `desktopId`, HMAC/HKDF. No sockets. | filesystem |
| `signaling.rs` | The WebSocket server: handshake, heartbeat, rate limit, routing by `pc`. Media lives behind the `SignalingHost` trait. | `protocol`, `pairing`, host |
| `webrtc.rs` | One `MediaAnswerer` **per pc** (`media`, `mic`): answer, ICE both ways, the `game-audio` DataChannel, the fallback track, the video frame loop. | `audio`, `video` |
| `audio.rs` | The ear paths, one engine per track (game audio, mic): source selection, ring, CPAL playout, the output device — reopened by itself when its callback stops (a `coreaudiod` restart, ADR-030). The sound rule, `sound_plays` (ADR-029, ADR-040). | CoreAudio |
| `virtual_audio.rs` | Installs the bundled `CasterAudio.driver` ("Caster Audio", "Caster Mic") with macOS's administrator password dialog: installed / declined / failed ([ADR-030](../decisions/ADR-030-caster-audio-devices-installed-from-plays-on.md)). Plug-in source and build: `apps/desktop-native/caster-audio/`. | `osascript`, `audio` |
| `video.rs` | The native video window and the per-stream `Renderer`; the cast's on-air announcements (`announce_input`, `announce_audio_only`). | AppKit, CoreVideo, AVFoundation |
| `syphon.rs` + `native/syphon_bridge.m` | The Syphon output for OBS: frames released at their due time by `publisher.rs`, and the Objective-C bridge that converts the frame's pixel buffer on the GPU and publishes it (ADR-021). | `video`, Metal, Core Image, `Syphon.framework` |
| `obs_camera.rs` + `native/obs_camera_bridge.m` | The OBS Virtual Camera output: the frame's own NV12 buffer, released at its due time by `publisher.rs`, enqueued into the sink stream of OBS Studio's camera extension through CoreMediaIO, so camera apps see the cast with OBS closed (ADR-039). | `video`, `publisher`, CoreMediaIO, OBS's installed extension |
| `publisher.rs` | Releases frames to an output at the pacer's due time, on the output's own thread (ADR-017); shared by Syphon and the OBS camera. | — |
| `pacing.rs` | When each frame shows: a schedule with a bounded 50 ms delay that evens out Wi-Fi delivery jitter (ADR-017). Pure — no I/O. | — |
| `latency_probe.rs` | Measurement only, off unless `CASTER_LATENCY_PROBE=1`: marks when the latency test pattern's flips are decoded and its clicks arrive ([latency-measurement.md](../development/latency-measurement.md)). | — |
| `logging.rs` | `HH:MM:SS.mmm LEVEL [scope] message`; `CASTER_LOG=debug` for more. | stderr |
| `settings.rs` | The receiver's own persisted controls (per track: volume, mute, Plays on; the Syphon output; the OBS camera output) — `native-receiver.json` beside the trust store. | filesystem |
| `tray.rs` | The menu-bar tray (ADR-010): close → hide, status line, Open window / Forget phone / Quit; pure `TrayModel` for the text and armed state. | Tauri tray |
| `power.rs` | Stay-awake: one IOKit `PreventUserIdleDisplaySleep` assertion held while the media pc is connected. | IOKit |

`lib.rs`'s `TauriHost` implements `SignalingHost` (answerers + UI events); that seam is why the protocol is tested without WebRTC (`src/signaling/tests.rs` — a real WebSocket client against the real server).

## Threads

| Thread | Runs | Why |
|---|---|---|
| main | Tauri, the webview, **every AppKit call** (window create / show / occlusion read) | AppKit is main-thread-only — calling window getters elsewhere aborted the app four times |
| `signaling` | current-thread tokio runtime + `LocalSet`: accept loop, one task per connection, the 1 s session sweep | one connection can never block another; no `Send` bounds on the host |
| `video-frames` (per stream) | frame loop: I420 copy, enqueue to the display layer | per-frame work never stalls signaling or audio |
| libwebrtc internal | DataChannel messages → `audio::feed_dc_pcm16`; candidates → signaling via channel | |
| Tauri async runtime | the fallback audio track → `audio::feed_track_pcm16` | |
| CoreAudio callback | `audio::render` — no locks, no allocation | real-time |

## Signaling behavior (pairing.md / webrtc.md)

- 10 s handshake window (upgrade → `auth-ok`); ping every 5 s once authorized, a peer silent > 15 s is closed.
- Failed auth rate-limits the address: 1 s, doubling, capped at 30 s.
- One authorized connection at a time (QR or resume) — another gets `busy`.
- Expiry enforced; an authorized session with its socket attached outlives the TTL (a live cast); a pending QR regenerates when the machine's IPv4 set changes.
- Resume (`hello.resume`, sid = deviceId) verifies against the stored trustKey and invalidates the bypassed QR; `unknown-device` when the phone is not trusted.
- The spare QR session a resume leaves behind expires after its TTL like any pending session. The sweep replaces it, but **never puts a QR on screen while a phone is connected** (fix 2026-11-10: ten minutes into a resumed phone's cast the window flipped from the deck to the QR while the video kept playing).
- `bye forget` deletes the trust; any `bye` closes both PeerConnections and stages a fresh QR (shown only when no trusted phone remains).
- After `hello`, every envelope's `sid` must match. Envelopes > 256 KiB close the socket.
- `auth-ok {name, proto: 1, desktopId, hosts}` — proto 1 because `vc-*`/`audio-routing-*` are not implemented (they are answered `bad-message`).
- `sdp-answer` is always sent **before** the candidates gathered while answering (a candidate before the remote description cannot be applied).

## Game audio

Two sources, never both: the `game-audio` DataChannel's raw PCM16 (true stereo, primary — opened by the phone only when its profile asks for Low latency, [ADR-033](../decisions/ADR-033-low-latency-chooses-pcm-or-opus.md)) and the Opus track, stereo since the receiver's answer asks for it ([ADR-032](../decisions/ADR-032-stereo-opus-needs-the-receivers-answer.md); its side level is logged once a second as `opus track:`), which plays only before the DataChannel's first chunk or after 3 s of its silence. A source switch flushes the ring.

Playout (the CoreAudio callback owns it):

- starts from a **40 ms** cushion, then steers the buffer's **trough** (the least audio left after a callback) to a **15 ms margin** by playing **up to ±1 %** faster/slower (linear resampling) — never by discarding audio; only a backlog over **200 ms** (an outage) is cut back, counted as a `shed` ([ADR-020](../decisions/ADR-020-audio-playout-steers-the-trough.md));
- a starve is a short gap: the last frame decays over 2 ms, playback resumes once 5 ms is back and fades in; only a gap over 50 ms rebuilds the start cushion (an underrun is counted, and so is the silence it played);
- asks the device for a **128-frame IO buffer** (2.7 ms; the default 512 frames added 8 ms), falling back to the device default;
- adapts to the device: 48 kHz stereo when supported, else channel mapping (mono mixdown; extra channels silent) and resampling (44.1 kHz, 16/24 kHz HFP).

Why the trough and not the mean depth: the phone delivers audio in bursts (one capture period, ~21 ms, often two or three together), so the depth is a sawtooth. The mean says nothing about how close the low point comes to empty. With the old 40 ms mean, arriving audio waited ~28–30 ms; the 15 ms margin gives the same wait and as few gaps, and means the same on a phone with a different burst size.

Why rate control: a 60 ms trim (the first version) discarded the cushion that absorbs SCTP's next delivery stall — 244 trims and 195 underruns in a 274 s PUBG session. With rate control: 1 trim, ~0.24 underruns/s, median playout ~70 ms (the product owner chose fewer dropouts over draining faster to 40 ms).

The 1 Hz `dc:` log line carries `underruns` (with the ms of silence played while starved), `sheds`, `depth`, `trough`, `out` (callback frames / IO buffer ms), `gap` (the longest pause between two arriving chunks in that second / how many pauses reached 30 ms — a starve with a long pause came from the network or the phone, not from the playout) and `side` (side-vs-mid dB of the PCM: ≈ −∞ means the wire carries L = R — a phone-side capture fold, audio.md — not a receiver bug).

## Video

`NativeVideoStream` → the decoder's own NV12 `'420v'`/`'420f'` CVPixelBuffer, zero-copy → `CMSampleBuffer` (pts = the pacer's due time on the host clock) → `AVSampleBufferDisplayLayer` (`resizeAspect`, on a host-clock timebase) in its own NSWindow.

**OBS Virtual Camera output (2026-11-22, [ADR-039](../decisions/ADR-039-feeding-the-obs-virtual-camera.md)).** A second switch under Syphon, "OBS Virtual Camera", independent of it. With it on, the frame thread hands the same NV12 buffer it gives the window and Syphon to `obs_camera.rs` with the pacer's due time; at that time the bridge wraps the buffer in a `CMSampleBuffer` and enqueues it into the sink of OBS Studio's camera extension. There is no conversion and no copy, and the extension passes the frame on at its own size. OBS is found by its bundle id, the camera by the UID in OBS's extension bundle, and the sink by direction. The sink starts with the first frame of a cast and stops when the cast ends, so between casts camera apps show OBS's own picture. Nobody can tell whether a camera app is reading: CMIO reports the device as running as soon as our sink alone is. So frames go in whenever the switch is on, and the frame thread prepares them even with the window closed. The window asks `obs_camera_status` (`ready` / `no-obs` / `old-obs` / `not-set-up`) at start and whenever it comes to the front; the switch is greyed out unless OBS's camera is ready. A sink that cannot start switches the output off and the window says "Couldn't start OBS Virtual Camera. Try again." Quit stops the sink. The `camera` log scope reports found/not found, sink started/stopped, frames sent and dropped, and the average send time.

**Zero-copy (2026-11-17, [ADR-031](../decisions/ADR-031-zero-copy-decoded-frames.md)).** A VideoToolbox-decoded frame is shown from the buffer the decoder wrote; the layer and the Syphon output share it. Every `get_cv_pixel_buffer` call runs inside an autorelease pool the frame thread drains: webrtc-sys' non-ARC bridge gets the `RTCCVPixelBuffer` back autoreleased from libwebrtc's ARC code, and without a pool each call pinned the frame until the thread ended (the leak below; livekit/rust-sdks#1672). A frame that is not 8-bit NV12 of its own size (software decoder, 10-bit, padded) still goes `to_i420()` → CPU copy into a pooled NV12 buffer; the log says which path frames take and why. `CASTER_VIDEO_COPY` forces the copy for A/B measurement. Measured at 1920×1200: 430 µs per frame on the frame thread instead of 1.34 ms, receiver CPU 18.5 % instead of 27 %.

**Syphon output (2026-11-10, [ADR-021](../decisions/ADR-021-native-syphon-output.md)).** With "Output to OBS → Syphon" on, the cast is also a Syphon server named "Caster". The frame thread hands the NV12 buffer it shows in the window (the decoder's, or the copy) to `syphon.rs` together with the pacer's due time; a publisher thread releases it then, and the bridge converts it to a BGRA texture on the GPU, bottom row first (Syphon's order; OBS shows it upside down otherwise). Frames are taken only while a client is connected, and then also while the video window is closed or covered. Between casts the server shows a "No input video" still. The `syphon` log scope reports clients coming and going, frames published and dropped, and the average publish time.

**Frame pacing (2026-11-09, [ADR-017](../decisions/ADR-017-receiver-frame-pacing.md)).** libwebrtc runs with zero playout delay (ADR-015), so frames leave the decoder as unevenly as Wi-Fi delivered them. During PUBG at 60 fps that meant bursts 2–5 ms apart, then 50–160 ms gaps, while the phone sent evenly. Shown on arrival, that was the stutter. `pacing.rs` gives each frame a slot one estimated frame interval after the previous one: never before the frame arrives, never more than 50 ms after it. The schedule drains 0.5 % faster than the stream, so it returns to the live edge when Wi-Fi is calm. The layer's timebase is the host clock, so the pts is the moment of display. libwebrtc's own jitter buffer was smoother, but its delay was felt; our cap keeps the delay at ~30 ms on average. Gaps longer than 50 ms still show. The `video:` log line reports `pacing delay avg/max`, `late` and `capped`.

**Colour range, per stream (2026-11-09).** The display layer takes the YCbCr range from the pool's pixel format, and a wrong guess is visible. Full-range data read as video range crushes dark tones to black and clips highlights: the phone app's `#161b22` background showed as near black, with a measured luma of 27 where video range would be 39. Video-range data read as full range turns blacks grey. Neither range can be assumed:
- VideoToolbox's H.264 decoder writes its own CVPixelBuffer format. On the TB321FU stream that format is full range.
- libwebrtc's software decoders emit the stream's nominal video range.

So the decoder buffer's pixel format states the range: a zero-copy frame is shown with its own format; on the copy path it is read before the I420 copy (`'420f'` and the other full-range formats → full), and the pool and format description are keyed by range.

**That read was rationed (fix 2026-11-10; the cause found and fixed 2026-11-17, ADR-031).** `read_range_of_frame` goes through webrtc-sys' `get_cv_pixel_buffer`, which, called without a drained autorelease pool, left a reference on the decoded surface on every call. Called per frame, as the first version did, it pinned every decoded frame: 3.5 MB each at 1920×1200, about 180 MB a second in `VTDecoderXPCService`, until macOS ran out of memory after ~16 500 shown frames (57 GB) and killed the receiver. `RangeTracker` reads the range once per stream and once more when the dimensions change (a new encoder session), and remembers it; a software-decoded frame is answered without a read. Measured after the fix: the decoder service stays at 42 MB over a minute of shown frames. Limitation: a software-decoded frame carries no range the Rust API exposes, so it is taken as video range.

- **Why the copy was there until ADR-031:** `get_cv_pixel_buffer` without a drained pool pinned an ObjC wrapper and its surface per call (9 GB in 2 min).
- **Bounded memory:** on the copy path the pool allocation threshold (10 buffers — paced samples wait in the layer) drops a frame rather than grow; zero-copy frames come from the decoder's own pool (measured flat over 10 730 frames); a layer not ready drops at the live edge (enqueueing anyway reached 20 GB); a window that is minimized or app-hidden (not composited — each queued sample pins a surface, 8.8 GB in 7 min) drops frames and flushes. A window another window merely **covers** is rendered (2026-11-11, [ADR-028](../decisions/ADR-028-a-covered-window-keeps-rendering.md)).
- **Visibility** is read on the main thread every 250 ms and published through an atomic: *rendered* means open, not closed by the user, and on screen (`isVisible`). `occlusionState` is read only to log covered/uncovered — a covered window keeps rendering, because OBS Window Capture records it while it is covered and dropping its frames froze the picture (issue #178). A window that has never shown a frame is raised once.
- Every layer call runs inside one `objc2::exception::catch`: an exception drops a frame, never the process.
- **Frameless** (the Electron receiver's frameless spec): no title bar, no traffic lights, square corners — a pure video surface for OBS. Drag the video to move it, drag an edge to resize; it is closed from the deck's *Close video* or with Cmd+W.
- **Still an ordinary window of the app** (fix 2026-11-10): a window without a title bar refuses to become main or key by default, and AppKit then leaves it out of the Dock icon's window list and the Window menu and will not minimize it. The video window is a small `NSWindow` subclass (`ZFVideoWindow`) that accepts both, so it is listed in the Dock and the Window menu, takes Cmd+M (minimize to the Dock) and Cmd+W, and still draws no frame. Minimized counts as open: the sound keeps playing and nothing is composited (a window merely covered by another one is different: it keeps rendering).
- The window opens on **Open video** (never by itself); *Close video* hides it, and its state survives casts.
- **No input = a card, like a capture card with nothing plugged in:** whenever no stream is live (before the cast, the phone reconnecting, the cast stopped) the window shows a *NO INPUT* card (Signal Deck graphite, grey lamp, "Start casting from your phone") — a Core Animation sublayer over the display layer, toggled on stream start/end on the main thread, and the last frame is dropped (`flushAndRemoveImage`). OBS therefore records the card, never a frozen frame.

## The link: chosen first, only that one runs (ADR-037)

`link_mode.rs` (`LinkOwner`) is the one place that starts and stops each link's machinery:

| Mode | Runs | Never runs |
|---|---|---|
| **Wireless** | the libwebrtc factory (created on the first Wireless start, on the main thread), the QR session and its sweep, the signaling server on port 52341 | the USB thread |
| **Cable** | the USB thread (`usb_link.rs`) | port 52341, the QR, WebRTC |
| **Nothing** (the choice) | neither | — |

At launch `pairing::saved_pairing` picks the mode: `trust.json` → Wireless, `cable-trust.json` → Cable, neither → the choice screen and nothing runs. One pairing at a time: `pairing::store_pairing` writes one link's file and removes the other's. Leaving a mode stops its machinery first: `ServerCommand::Shutdown` closes the port (after 300 ms for a queued `bye forget`), the USB thread's `stop` flag ends it after a plain `bye`. Mode changes reach the window as `link:mode`. The choice is a receiver control (where the receiver listens), not a cast setting: the phone still owns every cast setting.

Commands: `link_state`, `choose_link`, `back_to_choice` (only while nothing is paired), `terminate`, `cable_answer` (the cable guide's Allow / Don't Allow), `regenerate_pairing` (Wireless only). The phone's `bye forget` on either link, like the deck's Terminate, ends the pairing and returns the window to the choice (`on_mobile_state` → `LinkOwner::stop`).

Verified on this Mac (2026-11-18, a scratch data folder): with nothing paired the receiver listens on nothing and logs no `usb`; with a cable pairing it runs the USB thread only (no listening socket); with a Wi-Fi pairing it starts signaling only.

## The main window: the choice → QR or cable guide → the deck

The main window looks like the phone app (the *Signal Deck* tokens, `designs/preview/05-tokens.png`). While nothing is paired it opens on the choice, **Wireless or Cable** (design frame 15); Wireless shows the QR hero with Back (16), Cable the cable guide (17): four steps that tick as the USB thread reports them over `cable:state` (`waiting` → `found` with the phone's USB name → `asking`, with **Allow / Don't Allow** inline at step 3 → `connected`; `denied`, `busy` and `old-phone` say what went wrong). Once paired it opens on **the deck** (19–24): one connection card — the phone's name, the link's glyph, `Wireless · Connected` / `Cable · Not connected` / `Cable · Reconnecting…`, a sub line, ADR-036's countdown on a drop, and a footer with a hint and a red **Terminate** (hidden while a cast runs or waits) — then a STANDBY / ON AIR / RECONNECTING / OFFLINE annunciator, the cast's status (timecode, the phone's own `session-info` readout, game-audio/mic chips) and **Open video**. The window's state changes in one pure reducer and is shown through one pure view, the desktop's counterpart of the phone's `linkUi()`: `ui/window_state.js` — `reduce(state, event)` for every event from the Rust core (and a once-a-second tick), `view(state, now)` for everything drawn (the screen, the guide, the deck's annunciator, card, video button, STATUS, the sound and Syphon lines); `main.js` only dispatches events and draws `view()` (`node --test apps/desktop-native/ui/window_state.test.mjs`). The cable thread's `disconnected` carries `casting`, because its "no picture" reaches the window just before it: without it a cable pulled mid-cast read OFFLINE instead of RECONNECTING. Only receiver/environment controls live here (*mobile controls, desktop receives*):

- **Open video / Close video** — the native video window. **Video plays only while it is open** (product choice, 2026-11-09); **sound plays while it is open, the Syphon output is on, the OBS camera is on, or the cast has sound and no picture** ([ADR-029](../decisions/ADR-029-sound-follows-syphon-and-a-chosen-output.md), 2026-11-13 — before that sound followed the window alone, so Syphon with the window closed was silent; the camera since ADR-039 §7, 2026-11-22, because a call app takes its sound from Caster Audio / Caster Mic; the audio-only cast since [ADR-040](../decisions/ADR-040-a-cast-can-send-sound-without-a-picture.md), 2026-12-05). The phone keeps sending, the decoder stays warm, so opening is instant; while closed no frame is converted or rendered for the window, and with Syphon and the camera off too the ear output's gain is 0 (the ring keeps draining — opening never replays a backlog). Closing the window with its own button is noticed on the main thread and flips the UI and the sound the same way. The window stays open across casts until the user closes it. Cost, accepted for now: the phone encodes and the Mac decodes the full stream while nobody watches — an "idle mode" (ask the phone to pause/lower video while the window is closed) needs a protocol bump and is a candidate follow-up.
- **A cast with sound and no picture** ([ADR-040](../decisions/ADR-040-a-cast-can-send-sound-without-a-picture.md)) is on air from the moment its link is up, because no frame will arrive to say so. The receiver reads the kind of cast from what arrives, never from `session-info`: over Wi-Fi the media pc connects with no `m=video` line in the answered offer (`webrtc::offer_has_video`); over the cable `cast-start` says `video: false` (`usb_protocol::cast_is_audio_only`). Either way `video::announce_audio_only` sets the sound rule's audio-only input and sends `cast:state {live: true, audioOnly: true}`. The deck reads ON AIR with **Audio only** where the size would be, the game-audio and mic chips light from `session-info`, the sound line says it plays, and **Open video** is disabled with "This cast has no picture." (`open_video` refuses too). The video window is hidden while the cast is on air and shown again when it ends or waits for its link, as it was: `set_video_window(open, save)` hides and shows without saving, so the user's choice and its saved state are not touched. The picture's own state is not this cast's to change — `LIVE`, the NO INPUT card, Syphon and the camera stay as between casts, so camera apps keep OBS's picture. Behavior and the verification record: [features/audio-only-cast.md](../features/audio-only-cast.md).
- **Audio** and **Mic** — two tracks, each with on/off, volume and **Plays on: Speaker | Caster Audio** (or **Caster Mic**) ([ADR-029](../decisions/ADR-029-sound-follows-syphon-and-a-chosen-output.md)). Each track has its own engine (ring, playout, output) and is never mixed with the other (ADR-003). The mic starts muted (an upgrade from a receiver that never played it must not start unasked, and on the speaker the phone hears itself — an echo); the audio starts on. *Caster* is the track's own virtual device for OBS: `Caster Audio`/`Caster Mic` from Caster's own plug-in, which the receiver carries and installs ([ADR-030](../decisions/ADR-030-caster-audio-devices-installed-from-plays-on.md)); never a shared cable. While a track's device is missing its Caster half shows ⓘ (tooltip on hover and focus, the button's `aria-describedby`); a click asks macOS for the password, installs both devices, removes the Electron receiver's the ADR-008 plug-in, and moves that track to Caster. Cancelled: back to rest, no message; failed: "Couldn't install Caster Audio. Try again." The Electron receiver's ADR-008 devices never stand in; a saved Caster choice without its device shows and plays Speaker, and "Caster" is looked up each time the output opens, so it moves to the device once installed. A build without the plug-in in its resources keeps the choice disabled. A change stops the stream and flushes the ring; the next chunk opens the new device. One output per track: Caster means nothing of that track on the speakers. The install restarts `coreaudiod`, which stops every output without an error; an engine whose callback has been quiet for a second while audio arrives reopens its output (retried each second, never falling back to the speakers while a chosen Caster device comes back).
- **Terminate** (was *Disconnect*; it always forgot the phone) — the desktop's `bye forget` on the running link (pairing.md §bye forget, usb-link.md §Cable trust): a two-step link (*Terminate → Forget this phone?*) because it revokes the pairing; works with the phone offline too. The window returns to the choice and the link stops (ADR-037 §4).
- **New QR code** (QR hero) — regenerates the pending session; ignored while a phone is connected.

UI → server requests travel a `ServerCommand` channel into the signaling thread; a connection that ends with a `bye` (either side) records it, so a forget leaves the QR on screen instead of flipping to "waiting to reconnect".

**The phone's settings in the card, the live picture in the readout (2026-11-11; the pill became the connection card's line with the deck, ADR-037).** The deck shows the cast twice, on purpose. The card's line while a cast runs (`1920×1200 · 60 fps`) and the tray's status line are the cast as the phone set it: its `session-info`. The readout beside the timecode (`640×400 · 59 fps`) is the picture that is arriving, measured once a second in the frame loop (`webrtc.rs` → `cast:picture`). The two differ whenever the sender scales the frame down or drops frames under pressure: 640×400 arrived under a status that read 1920×1200 · 60 fps. Until the first measured second the readout shows the settings. A measured second can read 61–63 fps: frames do not arrive evenly, the average is the sender's. A cast with sound and no picture has no measured second: the card, the readout and the tray say *audio only* until it ends (ADR-040). Display only: the receiver still sets nothing about the cast.

**Tray (ADR-010, the Electron lifecycle):** closing the main window **hides** it — and the Dock icon (activation policy *Accessory*), unless the video window is open: the Dock icon stays while either window is open — while the signaling server keeps listening and a live cast keeps running; a phone connecting or the tray's *Open window* bring it back, and so does a Dock click while the video window is closed. While the video window is open, a Dock click goes to the video window instead (out of the Dock if it was minimized, and to the front): the picture is what the user is after, and raising the main window over a playing cast was the wrong answer (found live 2026-11-10). The tray menu: a status line in the Electron vocabulary (`Waiting…` / `Connected to <phone> — <cast summary>` / `Waiting for <phone> to reconnect…`), *Open window*, *Forget phone* (armed only while a phone is trusted — `bye forget`, same path as Terminate), *Quit*. Quit is the only exit — tray, Cmd+Q and the app menu all send a plain `bye desktop-quit` first (the trust survives a quit, ADR-006), wait 300 ms for it to leave the socket, then exit. Not ported: *Launch at login* (needs a login-item plugin) and the virtual-camera checkbox (the OBS camera switch lives in the window, ADR-039).

**Stay-awake:** while the media pc is connected an IOKit assertion prevents display sleep (Electron's `powerSaveBlocker('prevent-display-sleep')`, Phase 14) — check with `pmset -g assertions` during a cast.

## USB link (ADR-034)

`usb_link.rs` runs on its own thread, in Cable mode only (ADR-037; `link_mode.rs` starts and stops it):
- It polls USB, switches Android phones to accessory mode, and claims Caster's accessory.
- It authenticates the phone with the cable pairing (`cable-trust.json`), or enrols it: the pure handshake in `usb_protocol.rs` (ECDH P-256 with the `p256` crate, HKDF, [usb-link.md](usb-link.md) v2) makes the cable key, the window asks the user (`cable:state asking`, 60 s), and `cable_answer` brings the answer back over a channel the session polls between reads.
- While a cable cast runs, it decodes inline with VideoToolbox (`h264.rs`, `native/h264_decoder.m`) and hands each NV12 pixel buffer to `Renderer::render_decoded`, zero-copy (ADR-031): the Wi-Fi path's pacer, layer and Syphon.
- Game audio goes to `audio::feed_dc_pcm16`, and the mic (48 kHz mono on the link) to the mic engine, on both channels.
- The deck opens on the paired phone offline (`link_state`) rather than the choice, and the video window's open/closed state is kept in the receiver settings (`videoOpen`).
- The deck and tray get `pairing:mobile-state` as for a Wi-Fi phone.
- A new cable stream retires a Wi-Fi frame loop through `video::begin_stream`, and the reverse is also true.
- A `cast-start` with `video: false` starts an audio-only cast: no decoder, no renderer and no frame loop — the audio engines run as in any cable cast, and the cast is on air at once (`announce_audio_only`). When the link or the cast ends, that announcement is taken back first, then the link reports whether it went mid-cast.
- `session-info` from either link may say `video: false` and state no size (`parse_session_info`); the deck, the readout and the tray's status line then say *audio only* ([ADR-040](../decisions/ADR-040-a-cast-can-send-sound-without-a-picture.md)).

libusb is built into the app (`rusb` with `vendored`). Logs use the `usb` scope. Behavior and measurements: [features/usb-cast.md](../features/usb-cast.md).

## Logging

Leveled (`logging.rs`), local time, app scopes `signaling` / `webrtc` / `audio` / `video` / `pairing` / `usb` / `link` (and the others in `APP_SCOPES`); dependencies only at WARN+. Never logged: the session secret, trustKey, cable key, MACs, audio samples, frames. The webrtc state lines carry `pc=media|mic`.

## Known limitations

- macOS only (the video module).
- Not yet ported from Electron: audio routing from the phone (proto 2; the receiver's own **Plays on** choices cover it, ADR-029), speakers and a virtual device at once (ADR-029 keeps one output), launch at login, frameless window / session-info window.
- The virtual camera is Syphon only (OBS on the same Mac) and is switched on the receiver; the phone's proto-2 `vc-*` messages are not answered ([ADR-021](../decisions/ADR-021-native-syphon-output.md)).
- ~0.7 % of video frames dropped at the pool bound (open).
- The video abort fix held a 6.4-minute run with the window hidden most of the time (the aborts' trigger); longer sessions are still worth watching.
- A mic pc the phone tears down is noticed only by its ICE failing; it is closed when the next mic offer arrives.
