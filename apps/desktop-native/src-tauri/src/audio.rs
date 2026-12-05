//! The ear outputs — ADR-014 Fase A's engine, embedded in the native
//! receiver. There is one engine per track, never mixed (ADR-003): the
//! game audio and the phone's mic each have their own ring, playout and
//! output device ([`Track`], ADR-029). The mic's only source is its own
//! pc's Opus track. Two sources can feed the game-audio engine, never both
//! at once:
//!
//! - the `game-audio` DataChannel's raw PCM16LE (10 ms stereo @48 kHz) —
//!   the true-stereo primary (ADR-012);
//! - the dual-mono Opus track — the fallback, only while the DataChannel
//!   has been quiet ≥ 3 s (webrtc.md's ladder; both at once comb-filtered,
//!   found live).
//!
//! A lock-free ring sits between them and the CPAL real-time callback:
//! writers are serialized by a producer lock (so it is single-producer by
//! construction), the callback is the only consumer and owns the playout
//! (ADR-020): it starts from a 40 ms cushion, then steers the buffer's
//! *trough* — the least audio left after a callback — to a 15 ms margin by
//! playing up to 1 % faster or slower, never by throwing audio away. The
//! phone delivers audio in bursts (one per capture period), so the depth is
//! a sawtooth; steering its low point instead of its mean keeps exactly the
//! cushion the arrival pattern needs and no more. Starving decays to
//! silence and resumes on the next chunk; only a long gap rebuilds the full
//! cushion. (The first version trimmed any backlog over 60 ms; a 274 s PUBG
//! session showed that trim destroying the very cushion that absorbs SCTP's
//! next delivery stall: 244 trims → 195 underruns.) Only a backlog over
//! 200 ms — a real outage — is still cut.
//! The callback adapts to the device: 48 kHz stereo when it supports it,
//! otherwise channel mapping + linear resampling (44.1 kHz DACs, 16/24 kHz
//! Bluetooth HFP). Never logs samples (AGENTS.md) — counters and dB only.

use std::sync::atomic::{AtomicBool, AtomicI16, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The wire format of both sources.
const SOURCE_RATE_HZ: u32 = 48_000;
const SOURCE_CHANNELS: usize = 2;
const BYTES_PER_FRAME: usize = SOURCE_CHANNELS * 2;
/// 250 ms of source audio — room above the emergency threshold.
pub const RING_CAPACITY_FRAMES: usize = 12_000;
/// The start cushion (40 ms): playback starts, or restarts after a long
/// gap, once this much is buffered. Rate control then trims it down.
const PRIME_FRAMES: usize = 1_920;
/// The safety margin (15 ms) rate control keeps under the trough: how late
/// a burst may arrive, beyond the regular arrival pattern, without a gap.
/// Measured 2026-11-10 (latency-measurement.md): 15 ms gaps as rarely as
/// the fixed 40 ms target it replaces; 10 ms saves ~8 ms for 2–3× the gaps.
const MARGIN_FRAMES: usize = 720;
/// After a short starve, playback resumes once this much (5 ms) is back.
/// The gap itself has already moved the timeline later by the lateness.
const RESUME_FRAMES: usize = 240;
/// A starve longer than this (50 ms of output) is an outage, not jitter:
/// the arrival phase is unknown again, so the full start cushion is rebuilt.
const LONG_GAP_FRAMES: usize = 2_400;
/// How fast the tracked trough may rise, in source frames per output frame
/// (10 ms per second). It follows a lower trough at once, so draining
/// never overshoots; the slow rise keeps the cushion a while after a stall.
const FLOOR_RISE_PER_FRAME: f64 = 0.01;
/// Output frames over which a starve decays to silence and a resume fades
/// in (2 ms) — a step in the waveform would click.
const FADE_FRAMES: usize = 96;
/// The device IO buffer asked for (2.7 ms at 48 kHz). The system default
/// (often 512 frames) adds its length to the output delay and makes each
/// callback need that much audio at once.
const OUTPUT_BUFFER_FRAMES: u32 = 128;
/// Only a backlog this deep (200 ms — an outage, not jitter) is cut back
/// to the start cushion; every cut skips audio audibly and is counted.
const EMERGENCY_SHED_FRAMES: usize = 9_600;
/// Rate control: a trough one margin above (or below) the margin asks for
/// 1 % speed…
const RATE_GAIN: f64 = 0.01;
/// …capped at ±1 % (≈ 17 cents — inaudible as it moves gradually).
const MAX_RATE_CORRECTION: f64 = 0.01;
/// The documented fallback window: DataChannel quiet this long hands the
/// ear output to the dual-mono track.
const FALLBACK_AFTER_DC_QUIET: Duration = Duration::from_secs(3);
/// A running output whose callback has not run for this long, while audio
/// keeps arriving, is dead and gets reopened: restarting `coreaudiod` (as
/// installing the Caster devices does) stops every stream without an error.
/// A failed reopen is retried after the same time.
const OUTPUT_STALL_MS: u64 = 1_000;
/// Reopen attempts in a row that are logged one by one; later ones only
/// every [`REOPEN_LOG_EVERY`]th, so an outage does not flood the log.
const REOPEN_LOG_FIRST: u32 = 3;
const REOPEN_LOG_EVERY: u32 = 10;

/// The ring: the producer (under [`Producer`]'s lock) owns `head`, the
/// callback owns `tail`. Per-slot atomics — safe Rust, no allocation on the
/// real-time path.
struct Ring {
    buf: Box<[AtomicI16]>,
    head: AtomicUsize,
    tail: AtomicUsize,
    /// A producer-requested flush (source switch / new session): the
    /// consumer jumps `tail` here and re-primes. `usize::MAX` = none.
    flush_to: AtomicUsize,
    underruns: AtomicU64,
    /// Backlog trims — each one skips audio (an audible jump).
    sheds: AtomicU64,
    frames_played: AtomicU64,
    /// Diagnostics from the callback: the tracked trough (frames), the
    /// callback size (output frames) and the device's output delay (µs).
    floor_frames: AtomicUsize,
    /// Output frames of silence played because the ring starved.
    starved_frames: AtomicU64,
    callback_frames: AtomicUsize,
    device_delay_us: AtomicU64,
    /// When the device last called back ([`clock_ms`]; 0 = never).
    last_callback_ms: AtomicU64,
}

const NO_FLUSH: usize = usize::MAX;

impl Ring {
    fn new() -> Self {
        Self {
            buf: (0..RING_CAPACITY_FRAMES * SOURCE_CHANNELS).map(|_| AtomicI16::new(0)).collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            flush_to: AtomicUsize::new(NO_FLUSH),
            underruns: AtomicU64::new(0),
            sheds: AtomicU64::new(0),
            frames_played: AtomicU64::new(0),
            floor_frames: AtomicUsize::new(0),
            starved_frames: AtomicU64::new(0),
            callback_frames: AtomicUsize::new(0),
            device_delay_us: AtomicU64::new(0),
            last_callback_ms: AtomicU64::new(0),
        }
    }

    /// Appends whole stereo frames; drops the newest when full (never
    /// blocks a network thread). Caller holds the producer lock.
    fn push(&self, bytes: &[u8]) {
        let mut head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        for frame in bytes.chunks_exact(BYTES_PER_FRAME) {
            if head - tail >= RING_CAPACITY_FRAMES {
                break;
            }
            let base = (head % RING_CAPACITY_FRAMES) * SOURCE_CHANNELS;
            self.buf[base].store(i16::from_le_bytes([frame[0], frame[1]]), Ordering::Relaxed);
            self.buf[base + 1].store(i16::from_le_bytes([frame[2], frame[3]]), Ordering::Relaxed);
            head += 1;
        }
        self.head.store(head, Ordering::Release);
    }

    /// Asks the consumer to drop everything buffered so far.
    fn request_flush(&self) {
        self.flush_to.store(self.head.load(Ordering::Relaxed), Ordering::Release);
    }

    fn frame(&self, index: usize) -> (i16, i16) {
        let base = (index % RING_CAPACITY_FRAMES) * SOURCE_CHANNELS;
        (self.buf[base].load(Ordering::Relaxed), self.buf[base + 1].load(Ordering::Relaxed))
    }
}

/// Which source currently owns the ring.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    DataChannel,
    Track,
}

/// Producer-side state; its lock serializes the two writers.
struct Producer {
    active: Option<Source>,
    last_dc: Option<Instant>,
}

/// The consumer's playout position — owned by the real-time callback.
struct Playout {
    primed: bool,
    /// Fractional source position between `tail` and `tail + 1` (resampling).
    phase: f64,
    /// The tracked trough in source frames (the rate controller's input):
    /// the least audio left after a callback, recently.
    floor: f64,
    /// Output frames of silence since playback starved (saturating).
    dry_frames: usize,
    /// The last frame played, decayed to silence when the ring starves.
    last: (f32, f32),
    decay_left: usize,
    fade_in_left: usize,
}

impl Playout {
    fn new() -> Self {
        Self {
            primed: false,
            phase: 0.0,
            floor: MARGIN_FRAMES as f64,
            dry_frames: usize::MAX,
            last: (0.0, 0.0),
            decay_left: 0,
            fade_in_left: 0,
        }
    }

    /// Back to the start state: the next audio waits for the full cushion.
    fn restart(&mut self) {
        self.primed = false;
        self.phase = 0.0;
        self.floor = MARGIN_FRAMES as f64;
        self.dry_frames = usize::MAX;
    }

    /// How much must be buffered before playback (re)starts.
    fn start_threshold(&self) -> usize {
        if self.dry_frames > LONG_GAP_FRAMES { PRIME_FRAMES } else { RESUME_FRAMES }
    }

    /// Tracks the trough: down at once, up slowly.
    fn note_trough(&mut self, remaining: usize, out_frames: usize) {
        self.floor = (remaining as f64).min(self.floor + FLOOR_RISE_PER_FRAME * out_frames as f64);
    }
}

/// The two tracks the receiver plays — separate end to end (ADR-003).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Track {
    Game,
    Mic,
}

impl Track {
    fn label(self) -> &'static str {
        match self {
            Track::Game => "audio",
            Track::Mic => "mic",
        }
    }
}

struct Engine {
    track: Track,
    ring: Arc<Ring>,
    producer: Mutex<Producer>,
    /// Side/mid energy (i16²·frames) of the DataChannel PCM for the 1 Hz
    /// stereo meter: side ≈ −∞ while the wire carries L = R.
    stereo_energy: Mutex<(f64, f64)>,
    /// The receiver's level for this track (0.0–1.0, mute = 0) as f32 bits —
    /// a receiver/environment control, never a cast setting (AGENTS.md).
    gain_bits: AtomicU32,
    /// The output stream and the device it should play on; replaced when
    /// the user picks another device.
    output: Mutex<OutputSlot>,
    /// Set when the output must be (re)opened by the next fed chunk.
    output_stale: AtomicBool,
    /// When the output was last opened or tried ([`clock_ms`]; 0 = never).
    output_opened_ms: AtomicU64,
}

/// Where a track should play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    /// The system default output.
    SystemDefault,
    /// The track's Caster device, looked up each time the output opens: it
    /// appears under a running cast when the user installs it (ADR-030).
    Caster,
    /// One output device by name.
    #[allow(dead_code)] // the device-switch test; the UI offers only the two above
    Named(String),
}

/// The playing stream and the device asked for.
struct OutputSlot {
    wanted: Destination,
    stream: Option<Output>,
    /// Reopens in a row since the last user choice or working open.
    reopens: u32,
}

impl Engine {
    fn new(track: Track) -> Self {
        Self {
            track,
            ring: Arc::new(Ring::new()),
            producer: Mutex::new(Producer { active: None, last_dc: None }),
            stereo_energy: Mutex::new((0.0, 0.0)),
            gain_bits: AtomicU32::new(1.0f32.to_bits()),
            output: Mutex::new(OutputSlot { wanted: Destination::SystemDefault, stream: None, reopens: 0 }),
            output_stale: AtomicBool::new(true),
            output_opened_ms: AtomicU64::new(0),
        }
    }

    /// The gain the callback applies now.
    fn current_gain(&self) -> f32 {
        let showing = sound_plays(
            WINDOW_OPEN.load(Ordering::Relaxed),
            SYPHON_ON.load(Ordering::Relaxed),
            CAMERA_ON.load(Ordering::Relaxed),
            AUDIO_ONLY.load(Ordering::Relaxed),
        );
        output_gain(f32::from_bits(self.gain_bits.load(Ordering::Relaxed)), showing)
    }
}

fn engine(track: Track) -> &'static Engine {
    static GAME: OnceLock<Engine> = OnceLock::new();
    static MIC: OnceLock<Engine> = OnceLock::new();
    match track {
        Track::Game => GAME.get_or_init(|| Engine::new(Track::Game)),
        Track::Mic => MIC.get_or_init(|| Engine::new(Track::Mic)),
    }
}

/// Sound plays while the video window is open or the Syphon output is on —
/// something on this Mac is showing the cast (ADR-029); both tracks follow.
/// The rings keep draining either way, so turning either on is instant and
/// never replays a backlog.
static WINDOW_OPEN: AtomicBool = AtomicBool::new(false);
static SYPHON_ON: AtomicBool = AtomicBool::new(false);
static CAMERA_ON: AtomicBool = AtomicBool::new(false);
/// A cast with sound and no picture is on air (ADR-040).
static AUDIO_ONLY: AtomicBool = AtomicBool::new(false);

/// Sets a track's output level (clamped to 0.0–1.0); takes effect on the
/// next callback. Mute is a gain of 0 — the stats keep counting.
pub fn set_gain(track: Track, gain: f32) {
    let gain = if gain.is_finite() { gain.clamp(0.0, 1.0) } else { 1.0 };
    engine(track).gain_bits.store(gain.to_bits(), Ordering::Relaxed);
}

/// The video window opened (`true`) or closed.
pub fn set_window_open(open: bool) {
    WINDOW_OPEN.store(open, Ordering::Relaxed);
}

/// The Syphon output turned on (`true`) or off.
pub fn set_syphon_on(on: bool) {
    SYPHON_ON.store(on, Ordering::Relaxed);
}

/// The OBS Virtual Camera output turned on (`true`) or off.
pub fn set_camera_on(on: bool) {
    CAMERA_ON.store(on, Ordering::Relaxed);
}

/// A cast that sends sound and no picture went on air (`true`) or ended
/// (ADR-040). It has no picture for the window, Syphon or the camera to
/// show, so its sound plays whatever their state.
pub fn set_audio_only(on: bool) {
    AUDIO_ONLY.store(on, Ordering::Relaxed);
}

/// Whether an audio-only cast is on air.
pub fn audio_only() -> bool {
    AUDIO_ONLY.load(Ordering::Relaxed)
}

/// Sound goes with the picture: it plays while the video window, the
/// Syphon output or the OBS camera shows the cast. A call app takes the
/// picture from the camera and the sound from Caster Audio / Caster Mic,
/// so the camera counts too (ADR-039 §7). An audio-only cast has no picture
/// to follow, so it plays by itself (ADR-040, amending ADR-029).
fn sound_plays(window_open: bool, syphon_on: bool, camera_on: bool, audio_only: bool) -> bool {
    audio_only || window_open || syphon_on || camera_on
}

/// The gain the callback applies: the user's level, or silence while
/// nothing shows the cast.
fn output_gain(level: f32, plays: bool) -> f32 {
    if plays { level } else { 0.0 }
}

/// Plays a track on `device`. The running stream stops now; the next chunk
/// opens the new one from a flushed ring, so the switch never replays a
/// backlog.
pub fn set_output_device(track: Track, device: Destination) {
    let e = engine(track);
    let mut slot = e.output.lock().expect("audio output");
    if slot.wanted == device && slot.stream.is_some() {
        return;
    }
    slot.stream = None;
    slot.wanted = device;
    e.ring.request_flush();
    e.output_stale.store(true, Ordering::Release);
}

/// Each track's own virtual device for OBS, from Caster's plug-in (ADR-030).
/// Never one shared device — the two tracks stay apart (ADR-003) — and no
/// other driver's devices stand in for them.
pub const CASTER_AUDIO_DEVICE: &str = "Caster Audio";
pub const CASTER_MIC_DEVICE: &str = "Caster Mic";

/// A track's Caster device, whether or not it is installed.
pub fn caster_device_name(track: Track) -> &'static str {
    match track {
        Track::Game => CASTER_AUDIO_DEVICE,
        Track::Mic => CASTER_MIC_DEVICE,
    }
}

/// The track's Caster device, if installed.
pub fn caster_device(track: Track) -> Option<String> {
    let names = output_device_names();
    pick_caster_device(track, &names)
}

pub fn pick_caster_device(track: Track, installed: &[String]) -> Option<String> {
    let wanted = caster_device_name(track);
    installed.iter().any(|n| n == wanted).then(|| wanted.to_string())
}

/// The names of this Mac's output devices, for the receiver's picker.
pub fn output_device_names() -> Vec<String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    cpal::default_host()
        .output_devices()
        .map(|devices| devices.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_else(|e| {
            log::warn!(target: "audio", "cannot list output devices: {e}");
            Vec::new()
        })
}

/// A new session for a track: drop the previous session's audio and its
/// source choice, so the next cast starts from a clean, primed ring.
pub fn reset_session(track: Track) {
    let e = engine(track);
    let mut p = e.producer.lock().expect("audio producer");
    *p = Producer { active: None, last_dc: None };
    e.ring.request_flush();
    e.ring.underruns.store(0, Ordering::Relaxed);
    e.ring.sheds.store(0, Ordering::Relaxed);
    e.ring.starved_frames.store(0, Ordering::Relaxed);
    e.ring.frames_played.store(0, Ordering::Relaxed);
    *e.stereo_energy.lock().expect("stereo energy") = (0.0, 0.0);
}

/// One DataChannel PCM16LE chunk (the game audio's stereo primary).
pub fn feed_dc_pcm16(chunk: &[u8]) {
    meter_stereo(chunk);
    feed(Track::Game, Source::DataChannel, chunk);
}

/// One chunk of a track's decoded PCM16 (48 kHz stereo): the game audio's
/// fallback track, or the mic.
pub fn feed_track_pcm16(track: Track, chunk: &[u8]) {
    feed(track, Source::Track, chunk);
}

/// What the producer does with one chunk.
#[derive(Debug, PartialEq, Eq)]
enum Admit {
    /// The DataChannel is live — the fallback track stays silent.
    Drop,
    /// Push it; `switched` = a different source owned the ring (flush first).
    Push { switched: bool },
}

/// The source ladder (webrtc.md): DataChannel PCM always wins; the track
/// plays only before any DataChannel audio or after ≥ 3 s of its silence.
fn admit(p: &mut Producer, source: Source, now: Instant) -> Admit {
    if source == Source::DataChannel {
        p.last_dc = Some(now);
    } else if p.last_dc.is_some_and(|t| now.duration_since(t) < FALLBACK_AFTER_DC_QUIET) {
        return Admit::Drop;
    }
    let switched = p.active.is_some_and(|a| a != source);
    p.active = Some(source);
    Admit::Push { switched }
}

fn feed(track: Track, source: Source, chunk: &[u8]) {
    let e = engine(track);
    if track == Track::Game && crate::latency_probe::enabled() {
        probe_onset(chunk);
    }
    {
        let mut p = e.producer.lock().expect("audio producer");
        match admit(&mut p, source, Instant::now()) {
            Admit::Drop => return,
            Admit::Push { switched } => {
                if switched {
                    log::info!(target: "audio", "{}: source switch → {source:?} — flushing the ring", track.label());
                    e.ring.request_flush();
                }
                e.ring.push(chunk);
            }
        }
    }
    ensure_output(e);
}

/// Latency probe: logs a test beep's arrival with the ring depth ahead of it
/// (that much plays before the beep does).
fn probe_onset(chunk: &[u8]) {
    static MARKER: Mutex<crate::latency_probe::OnsetMarker> = Mutex::new(crate::latency_probe::OnsetMarker::new());
    let now = crate::latency_probe::wall_ms();
    let onset = MARKER.lock().map(|mut m| m.observe(crate::latency_probe::peak_pcm16(chunk), now / 1000.0)).unwrap_or(false);
    if onset {
        log::info!(target: "latency", "audio beep arrived_ms={now:.1} ring_ms={}", stats(Track::Game).depth_ms);
    }
}

fn meter_stereo(chunk: &[u8]) {
    let (mut side, mut mid) = (0.0f64, 0.0f64);
    for f in chunk.chunks_exact(BYTES_PER_FRAME) {
        let l = i16::from_le_bytes([f[0], f[1]]) as f64;
        let r = i16::from_le_bytes([f[2], f[3]]) as f64;
        side += (l - r) * (l - r);
        mid += ((l + r) * 0.5) * ((l + r) * 0.5);
    }
    let mut e = engine(Track::Game).stereo_energy.lock().expect("stereo energy");
    e.0 += side;
    e.1 += mid;
}

/// Side-vs-mid level of the DataChannel PCM since the last call, in dB
/// (≈ −∞ for L = R; +6 dB for one dead channel).
pub fn take_side_db() -> f64 {
    let (side, mid) = std::mem::take(&mut *engine(Track::Game).stereo_energy.lock().expect("stereo energy"));
    10.0 * (side + 1.0).log10() - 10.0 * (mid + 1.0).log10()
}

/// Session stats for the ~1 Hz log line.
pub struct Stats {
    pub underruns: u64,
    pub sheds: u64,
    pub frames_played: u64,
    /// Buffered audio right now, in ms.
    pub depth_ms: u64,
    /// The tracked trough (least audio left after a callback), in ms.
    pub floor_ms: u64,
    /// Silence played inside a running stream because the ring starved, in ms.
    pub starved_ms: u64,
    /// Output frames per device callback.
    pub callback_frames: u64,
    /// The device's reported output delay (callback → speaker), in ms.
    pub device_delay_ms: f64,
}

pub fn stats(track: Track) -> Stats {
    let ring = &engine(track).ring;
    let depth = ring.head.load(Ordering::Relaxed).saturating_sub(ring.tail.load(Ordering::Relaxed));
    Stats {
        underruns: ring.underruns.load(Ordering::Relaxed),
        sheds: ring.sheds.load(Ordering::Relaxed),
        frames_played: ring.frames_played.load(Ordering::Relaxed),
        depth_ms: depth as u64 * 1_000 / u64::from(SOURCE_RATE_HZ),
        floor_ms: ring.floor_frames.load(Ordering::Relaxed) as u64 * 1_000 / u64::from(SOURCE_RATE_HZ),
        starved_ms: ring.starved_frames.load(Ordering::Relaxed) * 1_000 / u64::from(SOURCE_RATE_HZ),
        callback_frames: ring.callback_frames.load(Ordering::Relaxed) as u64,
        device_delay_ms: ring.device_delay_us.load(Ordering::Relaxed) as f64 / 1_000.0,
    }
}

// ---- output ---------------------------------------------------------------

/// cpal::Stream is not `Send` by marker, but it is an Arc'd handle
/// internally — we only keep it alive for the process.
struct Output(#[allow(dead_code)] cpal::Stream);
unsafe impl Send for Output {}
unsafe impl Sync for Output {}

/// Dropping a cpal 0.15 CoreAudio stream does not stop it: its
/// device-disconnect listener keeps a strong clone of the stream, so the
/// audio unit outlives the handle and its callback keeps draining the ring.
/// Found live (2026-11-13): after a few output switches every old stream
/// was still pulling from the ring — ~200 underruns a second, garbled
/// sound. Pausing stops the callback; the leaked unit then idles.
impl Drop for Output {
    fn drop(&mut self) {
        use cpal::traits::StreamTrait;
        if let Err(e) = self.0.pause() {
            log::warn!(target: "audio", "old output did not stop: {e}");
        }
    }
}

/// Milliseconds on a monotonic clock that starts with the first call (so
/// 0 can mean "never").
fn clock_ms() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// Whether the output must be reopened although nobody changed it: it was
/// opened (or tried) at `opened_ms`, and neither then nor since has the
/// device called back for [`OUTPUT_STALL_MS`]. Never-opened outputs are the
/// first chunk's job, not this one's.
fn output_stalled(opened_ms: u64, last_callback_ms: u64, now_ms: u64) -> bool {
    opened_ms != 0 && now_ms.saturating_sub(opened_ms.max(last_callback_ms)) >= OUTPUT_STALL_MS
}

/// Opens the output on the first fed chunk and after the user changed it,
/// and reopens it when its callback has stopped (a `coreaudiod` restart) or
/// a reopen failed — at most once per [`OUTPUT_STALL_MS`], never on every
/// chunk.
fn ensure_output(e: &'static Engine) {
    let stalled = || {
        output_stalled(e.output_opened_ms.load(Ordering::Acquire), e.ring.last_callback_ms.load(Ordering::Relaxed), clock_ms())
    };
    if !e.output_stale.load(Ordering::Acquire) && !stalled() {
        return;
    }
    let Ok(mut slot) = e.output.try_lock() else { return };
    let chosen = e.output_stale.swap(false, Ordering::AcqRel);
    if !chosen && !stalled() {
        return;
    }
    let wanted = slot.wanted.clone();
    let track = e.track.label();
    if chosen {
        slot.reopens = 0;
    } else {
        slot.reopens += 1;
        if slot.reopens <= REOPEN_LOG_FIRST || slot.reopens % REOPEN_LOG_EVERY == 0 {
            log::warn!(target: "audio", "{track}: output stopped calling back — reopening (attempt {})", slot.reopens);
        }
    }
    // The dead stream goes first: never two streams pulling from the ring.
    slot.stream = None;
    // A reopen never trades a missing chosen device for the speakers: right
    // after a coreaudiod restart the virtual devices take a moment to come
    // back, and the track must not leak into the room meanwhile.
    slot.stream = open_output(e, &wanted, chosen);
    if slot.stream.is_some() && !chosen {
        log::info!(target: "audio", "{track}: output reopened after {} attempt(s)", slot.reopens);
        slot.reopens = 0;
    }
    e.output_opened_ms.store(clock_ms(), Ordering::Release);
}

/// The device named `wanted`, or the system default when it is `None` —
/// or, with `fall_back`, when it is no longer present (a virtual device
/// uninstalled, a USB DAC unplugged).
fn find_output_device(wanted: Option<&str>, fall_back: bool) -> Option<cpal::Device> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    if let Some(name) = wanted {
        let found = host
            .output_devices()
            .ok()
            .and_then(|mut devices| devices.find(|d| d.name().is_ok_and(|n| n == name)));
        if found.is_some() || !fall_back {
            return found;
        }
        log::warn!(target: "audio", "output \"{name}\" not found — playing on the system default");
    }
    host.default_output_device()
}

fn open_output(e: &'static Engine, wanted: &Destination, fall_back: bool) -> Option<Output> {
    use cpal::traits::{DeviceTrait, StreamTrait};
    let track = e.track.label();
    let named = match wanted {
        Destination::SystemDefault => None,
        Destination::Named(name) => Some(name.clone()),
        Destination::Caster => match caster_device(e.track) {
            Some(name) => Some(name),
            None if fall_back => {
                log::warn!(target: "audio", "{track}: no Caster device installed — playing on the system default");
                None
            }
            None => {
                log::debug!(target: "audio", "{track}: no Caster device yet");
                return None;
            }
        },
    };
    let device = find_output_device(named.as_deref(), fall_back).or_else(|| {
        if fall_back {
            log::error!(target: "audio", "{track}: no output device — not played");
        } else {
            // A reopen waiting for its device; ensure_output logs the attempts.
            log::debug!(target: "audio", "{track}: \"{}\" not there yet", named.as_deref().unwrap_or("system default"));
        }
        None
    })?;
    let name = device.name().unwrap_or_default();
    let config = choose_config(&device)?;
    let out_channels = usize::from(config.channels.max(1));
    let step = f64::from(SOURCE_RATE_HZ) / f64::from(config.sample_rate.0);
    log::info!(
        target: "audio", "{track} output: {} ({} Hz, {} ch){}",
        name,
        config.sample_rate.0,
        out_channels,
        if (step - 1.0).abs() > f64::EPSILON || out_channels != SOURCE_CHANNELS { " — converting" } else { "" }
    );
    let build = |config: &cpal::StreamConfig| {
        let ring = Arc::clone(&e.ring);
        let mut state = Playout::new();
        device.build_output_stream(
            config,
            move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                ring.last_callback_ms.store(clock_ms(), Ordering::Relaxed);
                let stamp = info.timestamp();
                if let Some(delay) = stamp.playback.duration_since(&stamp.callback) {
                    ring.device_delay_us.store(delay.as_micros() as u64, Ordering::Relaxed);
                }
                render(&ring, &mut state, data, out_channels, step, e.current_gain());
            },
            move |error| log::warn!(target: "audio", "{track} output stream error: {error}"),
            None,
        )
    };
    // The small IO buffer first; a device that refuses it gets its default.
    let stream = build(&config)
        .or_else(|error| {
            log::warn!(target: "audio", "output buffer {:?} refused ({error}) — using the device default", config.buffer_size);
            build(&cpal::StreamConfig { buffer_size: cpal::BufferSize::Default, ..config.clone() })
        })
        .map_err(|e| log::error!(target: "audio", "output stream: {e}"))
        .ok()?;
    stream.play().map_err(|e| log::error!(target: "audio", "output start: {e}")).ok()?;
    Some(Output(stream))
}

/// [`OUTPUT_BUFFER_FRAMES`] within what the device allows; the device
/// default when it does not say.
fn small_buffer(supported: &cpal::SupportedBufferSize) -> cpal::BufferSize {
    match supported {
        cpal::SupportedBufferSize::Range { min, max } => cpal::BufferSize::Fixed(OUTPUT_BUFFER_FRAMES.clamp(*min, *max)),
        cpal::SupportedBufferSize::Unknown => cpal::BufferSize::Default,
    }
}

/// 48 kHz with the fewest conversions: prefer stereo f32 at 48 kHz, then
/// any channel count at 48 kHz, then the device default (resampled).
fn choose_config(device: &cpal::Device) -> Option<cpal::StreamConfig> {
    use cpal::traits::DeviceTrait;
    let rate = cpal::SampleRate(SOURCE_RATE_HZ);
    let at_48k: Vec<_> = device
        .supported_output_configs()
        .map(|configs| {
            configs
                .filter(|c| c.sample_format() == cpal::SampleFormat::F32)
                .filter(|c| c.min_sample_rate() <= rate && rate <= c.max_sample_rate())
                .collect()
        })
        .unwrap_or_default();
    let best = at_48k
        .iter()
        .find(|c| usize::from(c.channels()) == SOURCE_CHANNELS)
        .or_else(|| at_48k.first());
    match best {
        Some(range) => Some(cpal::StreamConfig { channels: range.channels(), sample_rate: rate, buffer_size: small_buffer(range.buffer_size()) }),
        None => {
            let default = device
                .default_output_config()
                .map_err(|e| log::error!(target: "audio", "no usable output config: {e}"))
                .ok()?;
            if default.sample_format() != cpal::SampleFormat::F32 {
                log::error!(target: "audio", "output needs {:?}, only f32 is supported", default.sample_format());
                return None;
            }
            Some(default.config())
        }
    }
}

/// The real-time callback body: flush requests, priming, shedding, then
/// channel mapping + linear resampling into `data`. No locks, no allocation.
fn render(ring: &Ring, state: &mut Playout, data: &mut [f32], out_channels: usize, step: f64, gain: f32) {
    let out_frames = data.len() / out_channels;
    let mut tail = ring.tail.load(Ordering::Relaxed);
    let flush = ring.flush_to.swap(NO_FLUSH, Ordering::Acquire);
    if flush != NO_FLUSH && flush > tail {
        tail = flush;
        state.restart();
    }
    let head = ring.head.load(Ordering::Acquire);
    let mut depth = head - tail;
    if depth > EMERGENCY_SHED_FRAMES {
        tail = head - PRIME_FRAMES;
        depth = PRIME_FRAMES;
        state.floor = MARGIN_FRAMES as f64;
        ring.sheds.fetch_add(1, Ordering::Relaxed);
    }
    if !state.primed && depth >= state.start_threshold() {
        state.primed = true;
        state.dry_frames = 0;
        state.fade_in_left = FADE_FRAMES;
    }

    let mut written = 0;
    if state.primed {
        let step = step * (1.0 + rate_correction(state.floor));
        let (consumed, frames) = convert(|i| ring.frame(tail + i), depth, &mut data[..], out_channels, step, &mut state.phase);
        tail += consumed;
        written = frames;
        ring.frames_played.fetch_add(consumed as u64, Ordering::Relaxed);
        fade_in(&mut data[..written * out_channels], out_channels, &mut state.fade_in_left);
        if written > 0 {
            let at = (written - 1) * out_channels;
            state.last = (data[at], if out_channels > 1 { data[at + 1] } else { 0.0 });
        }
        if frames < out_frames {
            // Starved: count it, decay to silence, resume on the next chunk.
            ring.underruns.fetch_add(1, Ordering::Relaxed);
            state.primed = false;
            state.floor = 0.0;
            state.decay_left = FADE_FRAMES;
        } else {
            state.note_trough(depth - consumed, out_frames);
        }
    }
    let silent = &mut data[written * out_channels..];
    silent.fill(0.0);
    decay(silent, out_channels, state);
    if !state.primed {
        // Only gaps inside a running stream count as starved — not the
        // wait for the first audio or after an outage.
        if state.dry_frames <= LONG_GAP_FRAMES {
            ring.starved_frames.fetch_add((out_frames - written) as u64, Ordering::Relaxed);
        }
        state.dry_frames = state.dry_frames.saturating_add(out_frames - written);
    }
    if gain < 1.0 {
        for sample in data.iter_mut() {
            *sample *= gain;
        }
    }
    ring.tail.store(tail, Ordering::Release);
    ring.floor_frames.store(state.floor.max(0.0) as usize, Ordering::Relaxed);
    ring.callback_frames.store(out_frames, Ordering::Relaxed);
}

/// Ramps resumed audio up from silence over [`FADE_FRAMES`].
fn fade_in(played: &mut [f32], out_channels: usize, left: &mut usize) {
    for frame in played.chunks_exact_mut(out_channels) {
        if *left == 0 {
            return;
        }
        let level = 1.0 - *left as f32 / FADE_FRAMES as f32;
        frame.iter_mut().for_each(|sample| *sample *= level);
        *left -= 1;
    }
}

/// Lets the last played frame die away over [`FADE_FRAMES`] at the start of
/// a starve, instead of stepping to zero.
fn decay(silent: &mut [f32], out_channels: usize, state: &mut Playout) {
    for frame in silent.chunks_exact_mut(out_channels) {
        if state.decay_left == 0 {
            return;
        }
        state.decay_left -= 1;
        let level = state.decay_left as f32 / FADE_FRAMES as f32;
        frame[0] = state.last.0 * level;
        if out_channels > 1 {
            frame[1] = state.last.1 * level;
        }
    }
}

/// Playback speed offset for a tracked trough: positive (faster) above the
/// margin, negative (slower) below, proportional and capped.
fn rate_correction(floor: f64) -> f64 {
    let margin = MARGIN_FRAMES as f64;
    ((floor - margin) / margin * RATE_GAIN).clamp(-MAX_RATE_CORRECTION, MAX_RATE_CORRECTION)
}

/// Renders up to `out.len() / out_channels` frames from `available` source
/// frames read through `frame`. `step` = source frames per output frame
/// (1.0 = no resampling); `phase` carries the fractional position across
/// calls. Returns (source frames consumed, output frames written).
fn convert(
    frame: impl Fn(usize) -> (i16, i16),
    available: usize,
    out: &mut [f32],
    out_channels: usize,
    step: f64,
    phase: &mut f64,
) -> (usize, usize) {
    const SCALE: f32 = 1.0 / 32_768.0;
    let out_frames = out.len() / out_channels;
    let mut pos = *phase;
    let mut written = 0;
    while written < out_frames {
        let index = pos as usize;
        // Linear interpolation needs the next frame too (except exactly on it).
        let needs_next = pos.fract() > 0.0;
        if index + usize::from(needs_next) >= available {
            break;
        }
        let (l0, r0) = frame(index);
        let (l, r) = if needs_next {
            let (l1, r1) = frame(index + 1);
            let t = pos.fract() as f32;
            (l0 as f32 + (l1 as f32 - l0 as f32) * t, r0 as f32 + (r1 as f32 - r0 as f32) * t)
        } else {
            (l0 as f32, r0 as f32)
        };
        let slot = &mut out[written * out_channels..(written + 1) * out_channels];
        match out_channels {
            1 => slot[0] = (l + r) * 0.5 * SCALE,
            _ => {
                slot[0] = l * SCALE;
                slot[1] = r * SCALE;
                slot[2..].fill(0.0); // centre/surround stay silent
            }
        }
        written += 1;
        pos += step;
    }
    let consumed = pos as usize;
    *phase = pos - consumed as f64;
    (consumed, written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm(frames: &[(i16, i16)]) -> Vec<u8> {
        frames.iter().flat_map(|(l, r)| [l.to_le_bytes(), r.to_le_bytes()].concat()).collect()
    }

    fn filled(n: usize) -> Ring {
        let ring = Ring::new();
        let frames: Vec<(i16, i16)> = (0..n).map(|i| (i as i16, -(i as i16))).collect();
        ring.push(&pcm(&frames));
        ring
    }

    #[test]
    fn push_keeps_order_and_drops_partial_frames() {
        let ring = Ring::new();
        let mut bytes = pcm(&[(100, -200), (1, 2)]);
        bytes.extend_from_slice(&[9, 9, 9]); // trailing junk
        ring.push(&bytes);
        assert_eq!(ring.head.load(Ordering::Relaxed), 2);
        assert_eq!(ring.frame(0), (100, -200));
    }

    #[test]
    fn a_full_ring_drops_the_newest() {
        let ring = filled(RING_CAPACITY_FRAMES + 10);
        assert_eq!(ring.head.load(Ordering::Relaxed), RING_CAPACITY_FRAMES);
    }

    #[test]
    fn playback_waits_for_the_start_cushion() {
        let ring = filled(PRIME_FRAMES - 1);
        let mut state = Playout::new();
        let mut out = vec![1.0f32; 2 * 256];
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        assert!(out.iter().all(|s| *s == 0.0), "silence until the start cushion is buffered");
        assert_eq!(ring.tail.load(Ordering::Relaxed), 0, "nothing consumed");
        ring.push(&pcm(&[(5, 5)]));
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        assert_eq!(ring.tail.load(Ordering::Relaxed), 256, "primed: plays at 1x");
        assert_eq!(out[0], 0.0, "and fades in from silence");
    }

    #[test]
    fn starving_decays_to_silence_and_resumes_on_the_next_chunk() {
        let ring = filled(PRIME_FRAMES);
        let mut state = Playout::new();
        let mut out = vec![0.0f32; 2 * (PRIME_FRAMES + 200)];
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        assert_eq!(ring.underruns.load(Ordering::Relaxed), 1);
        let last_played = out[2 * (PRIME_FRAMES - 1)];
        let gap = &out[2 * PRIME_FRAMES..];
        assert!(gap[0] != 0.0 && gap[0].abs() < last_played.abs(), "the last frame dies away — no step to zero");
        assert!(gap[2 * FADE_FRAMES..].iter().all(|s| *s == 0.0), "then silence, not garbage");

        // The next chunk plays at once: the gap already moved the timeline.
        ring.push(&pcm(&vec![(8_000, 8_000); RESUME_FRAMES]));
        let mut out = vec![1.0f32; 2 * 64];
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        let resumed = ring.tail.load(Ordering::Relaxed) - PRIME_FRAMES;
        assert!((63..=64).contains(&resumed), "resumed without rebuilding the cushion, a touch slower: {resumed}");
        assert_eq!(ring.underruns.load(Ordering::Relaxed), 1, "one gap is counted once");
        assert!(out[0] == 0.0 && out[2 * 63] > out[2], "and fades back in");
    }

    #[test]
    fn a_long_gap_rebuilds_the_start_cushion() {
        let ring = filled(PRIME_FRAMES);
        let mut state = Playout::new();
        let mut out = vec![0.0f32; 2 * (PRIME_FRAMES + LONG_GAP_FRAMES + 10)];
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        ring.push(&pcm(&vec![(8_000, 8_000); RESUME_FRAMES]));
        let mut out = vec![1.0f32; 2 * 64];
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        assert_eq!(ring.tail.load(Ordering::Relaxed), PRIME_FRAMES, "an outage waits for the full cushion again");
        assert!(out.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn a_jitter_burst_is_kept_not_thrown_away() {
        // 100 ms buffered after an SCTP burst: the old 60 ms trim would skip
        // audio here; now it is all kept to ride out the next stall.
        let ring = filled(4_800);
        let mut state = Playout::new();
        let mut out = vec![0.0f32; 2 * 480];
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        assert_eq!(ring.sheds.load(Ordering::Relaxed), 0);
        let consumed = ring.tail.load(Ordering::Relaxed);
        assert!((480..=490).contains(&consumed), "played ~1x, no skip: {consumed}");
    }

    #[test]
    fn a_sustained_backlog_drains_by_playing_slightly_faster() {
        let ring = filled(4_800);
        let mut state = Playout::new();
        state.primed = true;
        state.floor = 4_000.0; // the trough has stayed this high
        let mut out = vec![0.0f32; 2 * 1_000];
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        let consumed = ring.tail.load(Ordering::Relaxed);
        assert!(consumed > 1_000 && consumed <= 1_011, "≤1 % faster, never a jump: {consumed}");
    }

    #[test]
    fn rate_correction_is_proportional_and_capped() {
        assert_eq!(rate_correction(MARGIN_FRAMES as f64), 0.0);
        assert!(rate_correction(MARGIN_FRAMES as f64 * 1.5) > 0.0);
        assert!(rate_correction(MARGIN_FRAMES as f64 * 0.5) < 0.0);
        assert_eq!(rate_correction(1e9), MAX_RATE_CORRECTION);
        assert_eq!(rate_correction(0.0), -MAX_RATE_CORRECTION);
    }

    #[test]
    fn the_trough_is_followed_down_at_once_and_up_slowly() {
        let mut state = Playout::new();
        state.note_trough(100, 128);
        assert_eq!(state.floor, 100.0, "a lower trough counts immediately");
        state.note_trough(5_000, 128);
        assert!((state.floor - 101.28).abs() < 1e-9, "a higher one only at 10 ms per second: {}", state.floor);
    }

    /// Plays a stream that arrives one capture period (1 024 frames) at a
    /// time through 128-frame callbacks; `late` delays single bursts.
    /// Returns (underruns, least audio left after a callback in the last second).
    fn play_bursty(seconds: usize, late: impl Fn(usize) -> usize) -> (u64, usize) {
        const BURST: usize = 1_024;
        const CALLBACK: usize = 128;
        let ring = Ring::new();
        let mut state = Playout::new();
        let burst = pcm(&vec![(1_000, 1_000); BURST]);
        let mut out = vec![0.0f32; 2 * CALLBACK];
        let total = 48_000 * seconds;
        let (mut clock, mut sent, mut trough) = (0, 0, usize::MAX);
        while clock < total {
            while clock >= sent * BURST + late(sent) {
                ring.push(&burst);
                sent += 1;
            }
            render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
            clock += CALLBACK;
            if clock > total - 48_000 {
                trough = trough.min(ring.head.load(Ordering::Relaxed) - ring.tail.load(Ordering::Relaxed));
            }
        }
        (ring.underruns.load(Ordering::Relaxed), trough)
    }

    #[test]
    fn a_bursty_stream_settles_at_the_margin_without_gaps() {
        let (underruns, trough) = play_bursty(30, |_| 0);
        assert_eq!(underruns, 0);
        assert!((MARGIN_FRAMES - 60..=MARGIN_FRAMES + 120).contains(&trough), "trough steered to the margin: {trough}");
    }

    #[test]
    fn one_late_burst_costs_one_gap_and_widens_the_cushion() {
        // After settling, one burst arrives 25 ms late — more than the margin.
        let (underruns, trough) = play_bursty(30, |burst| if burst == 1_000 { 1_200 } else { 0 });
        assert_eq!(underruns, 1, "the late burst itself, and nothing after it");
        assert!(trough >= MARGIN_FRAMES - 60, "the cushion is back at the margin or above: {trough}");
    }

    #[test]
    fn only_an_outage_sized_backlog_is_cut() {
        let ring = filled(EMERGENCY_SHED_FRAMES + 500);
        let mut state = Playout::new();
        let mut out = vec![0.0f32; 2 * 10];
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        let head = ring.head.load(Ordering::Relaxed);
        assert_eq!(head - ring.tail.load(Ordering::Relaxed), PRIME_FRAMES - 10);
        assert_eq!(ring.sheds.load(Ordering::Relaxed), 1, "every skip is counted");
    }

    #[test]
    fn a_flush_drops_buffered_audio_and_re_primes() {
        let ring = filled(PRIME_FRAMES * 2);
        let mut state = Playout::new();
        state.primed = true;
        ring.request_flush();
        let mut out = vec![1.0f32; 2 * 64];
        render(&ring, &mut state, &mut out, 2, 1.0, 1.0);
        assert_eq!(ring.tail.load(Ordering::Relaxed), PRIME_FRAMES * 2, "old source's audio dropped");
        assert!(out.iter().all(|s| *s == 0.0));
        assert!(!state.primed);
    }

    #[test]
    fn the_small_io_buffer_respects_the_device_range() {
        let fixed = |min, max| small_buffer(&cpal::SupportedBufferSize::Range { min, max });
        assert_eq!(fixed(14, 4_096), cpal::BufferSize::Fixed(OUTPUT_BUFFER_FRAMES));
        assert_eq!(fixed(256, 4_096), cpal::BufferSize::Fixed(256), "a device with a larger minimum gets its minimum");
        assert_eq!(small_buffer(&cpal::SupportedBufferSize::Unknown), cpal::BufferSize::Default);
    }

    #[test]
    fn mono_devices_get_a_mixdown_and_multichannel_keeps_l_r() {
        let frame = |_| (16_384i16, -16_384i16 / 2);
        let mut phase = 0.0;
        let mut mono = vec![9.0f32; 4];
        assert_eq!(convert(frame, 10, &mut mono, 1, 1.0, &mut phase), (4, 4));
        assert!(mono.iter().all(|s| (*s - 0.125).abs() < 1e-6), "(0.5 + -0.25) / 2");

        let mut six = vec![9.0f32; 6 * 2];
        convert(frame, 10, &mut six, 6, 1.0, &mut 0.0);
        assert_eq!(&six[..6], &[0.5, -0.25, 0.0, 0.0, 0.0, 0.0], "L, R, then silence — never sample-shifted");
    }

    #[test]
    fn resampling_consumes_source_at_the_rate_ratio() {
        let ramp = |i: usize| (i as i16, i as i16);
        // 48 kHz → 44.1 kHz: 441 output frames consume ~480 source frames.
        let mut phase = 0.0;
        let mut out = vec![0.0f32; 2 * 441];
        let (consumed, written) = convert(ramp, 1_000, &mut out, 2, 48_000.0 / 44_100.0, &mut phase);
        assert_eq!(written, 441);
        assert!((479..=481).contains(&consumed), "{consumed}");
        // Interpolated values stay on the ramp (monotonic, no garbage).
        assert!(out.chunks(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).all(|w| w[1] > w[0]));
        // 48 kHz → 16 kHz (HFP): 3 source frames per output frame.
        let (consumed, written) = convert(ramp, 1_000, &mut vec![0.0f32; 2 * 100], 2, 3.0, &mut 0.0);
        assert_eq!((consumed, written), (300, 100));
    }

    #[test]
    fn resampling_stops_before_reading_past_the_buffer() {
        let mut out = vec![0.0f32; 2 * 100];
        let (consumed, written) = convert(|i| (i as i16, 0), 10, &mut out, 2, 0.5, &mut 0.25);
        assert!(consumed <= 10 && written < 100);
    }

    #[test]
    fn the_source_ladder_never_plays_both() {
        let t0 = Instant::now();
        let mut p = Producer { active: None, last_dc: None };
        // Before any DataChannel audio the fallback track plays.
        assert_eq!(admit(&mut p, Source::Track, t0), Admit::Push { switched: false });
        // DataChannel arrives: it takes over, flushing the track's audio.
        assert_eq!(admit(&mut p, Source::DataChannel, t0), Admit::Push { switched: true });
        // While it is live, track chunks are dropped (no comb filtering).
        assert_eq!(admit(&mut p, Source::Track, t0 + Duration::from_millis(2_900)), Admit::Drop);
        // After 3 s of DataChannel silence the fallback takes over again.
        assert_eq!(admit(&mut p, Source::Track, t0 + FALLBACK_AFTER_DC_QUIET), Admit::Push { switched: true });
        assert_eq!(admit(&mut p, Source::DataChannel, t0 + Duration::from_secs(4)), Admit::Push { switched: true });
    }

    #[test]
    fn the_game_level_scales_output_and_mute_is_silence() {
        let ring = filled(PRIME_FRAMES * 2);
        let mut state = Playout::new();
        state.primed = true;
        let mut full = vec![0.0f32; 2 * 64];
        render(&ring, &mut state, &mut full, 2, 1.0, 1.0);
        let ring = filled(PRIME_FRAMES * 2);
        let mut state = Playout::new();
        state.primed = true;
        let mut half = vec![0.0f32; 2 * 64];
        render(&ring, &mut state, &mut half, 2, 1.0, 0.5);
        for (h, f) in half.iter().zip(&full) {
            assert!((h - f * 0.5).abs() < 1e-6);
        }
        let ring = filled(PRIME_FRAMES * 2);
        let mut state = Playout::new();
        state.primed = true;
        let mut muted = vec![1.0f32; 2 * 64];
        render(&ring, &mut state, &mut muted, 2, 1.0, 0.0);
        assert!(muted.iter().all(|s| *s == 0.0));
        assert_eq!(ring.tail.load(Ordering::Relaxed), 64, "muted audio still advances — no backlog builds up");
    }

    #[test]
    fn sound_is_silent_until_the_video_window_opens() {
        assert_eq!(output_gain(0.8, false), 0.0);
        assert_eq!(output_gain(0.8, true), 0.8);
        assert_eq!(output_gain(0.0, true), 0.0, "mute stays mute with the window open");
    }

    /// Needs two output devices other than the system default (muted:
    /// nothing is heard) — a stream opened on a device by name is the kind
    /// cpal leaks. Feeds audio at the wire's pace and switches between them:
    /// a stream that kept running after its switch drains the ring alongside
    /// the new one and starves it (without the pause on drop: 400 underruns
    /// in 2 s; with it: 0).
    /// `cargo test --lib audio::tests::switching_outputs_leaves_one_stream -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn switching_outputs_leaves_one_stream() {
        use cpal::traits::{DeviceTrait, HostTrait};
        let default = cpal::default_host().default_output_device().and_then(|d| d.name().ok());
        let named: Vec<String> = output_device_names().into_iter().filter(|n| Some(n) != default.as_ref()).collect();
        let [a, b, ..] = named.as_slice() else {
            println!("needs two non-default output devices, found {named:?} — skipped");
            return;
        };
        set_gain(Track::Game, 0.0);
        let chunk = pcm(&vec![(1_000, -1_000); 480]); // 10 ms
        let feed_for = |ms: u64| {
            let start = Instant::now();
            for i in 0..ms / 10 {
                feed_dc_pcm16(&chunk);
                let due = start + Duration::from_millis((i + 1) * 10);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
            }
        };
        feed_for(500);
        for _ in 0..4 {
            set_output_device(Track::Game, Destination::Named(a.clone()));
            feed_for(250);
            set_output_device(Track::Game, Destination::Named(b.clone()));
            feed_for(250);
        }
        let before = engine(Track::Game).ring.underruns.load(Ordering::Relaxed);
        let starved_before = engine(Track::Game).ring.starved_frames.load(Ordering::Relaxed);
        feed_for(2_000);
        let underruns = engine(Track::Game).ring.underruns.load(Ordering::Relaxed) - before;
        let starved_ms = (engine(Track::Game).ring.starved_frames.load(Ordering::Relaxed) - starved_before) / 48;
        println!("8 switches between {a:?} and {b:?}, then 2 s of audio: {underruns} underruns, {starved_ms} ms starved");
        assert!(underruns <= 2, "one consumer: a steady feed does not starve ({underruns} underruns, {starved_ms} ms)");
    }

    #[test]
    fn each_track_gets_its_own_caster_device() {
        let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let installed = names(&["MacBook Pro Speakers", "Caster Audio", "Caster Mic"]);
        assert_eq!(pick_caster_device(Track::Game, &installed).as_deref(), Some("Caster Audio"));
        assert_eq!(pick_caster_device(Track::Mic, &installed).as_deref(), Some("Caster Mic"));
        let shared_only = names(&["MacBook Pro Speakers", "BlackHole 2ch"]);
        assert_eq!(pick_caster_device(Track::Game, &shared_only), None, "never a shared cable: the tracks would mix");
        assert_eq!(pick_caster_device(Track::Mic, &shared_only), None);
    }

    #[test]
    fn an_output_that_stops_calling_back_is_reopened_once_a_second() {
        let opened = 10_000;
        assert!(!output_stalled(0, 0, 99_000), "never opened: the first chunk opens it");
        assert!(!output_stalled(opened, opened + 500, opened + 1_400), "calling back");
        assert!(output_stalled(opened, opened + 500, opened + 1_500), "quiet for a second (coreaudiod restarted)");
        assert!(!output_stalled(opened, 0, opened + 999), "just opened: give its first callback a moment");
        assert!(output_stalled(opened, 0, opened + 1_000), "never called back: retry");
        // A callback from the stream before the reopen does not count
        // against the new one's first second.
        assert!(!output_stalled(opened, opened - 5_000, opened + 200));
    }

    #[test]
    fn sound_plays_while_the_window_syphon_or_the_camera_shows_the_cast() {
        assert!(!sound_plays(false, false, false, false), "nothing shows the cast: silent");
        assert!(sound_plays(true, false, false, false), "the video window");
        assert!(sound_plays(false, true, false, false), "Syphon with the window closed — OBS still gets the sound");
        assert!(sound_plays(false, false, true, false), "only the camera on — a call app still gets the sound (ADR-039 §7)");
        assert!(sound_plays(true, true, true, false));
    }

    #[test]
    fn an_audio_only_cast_plays_with_nothing_showing_the_cast() {
        assert!(sound_plays(false, false, false, true), "no window, Syphon or camera: the sound is all the cast has (ADR-040)");
        assert!(sound_plays(true, false, false, true));
    }
}
