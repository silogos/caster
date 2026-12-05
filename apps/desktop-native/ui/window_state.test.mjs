// node --test apps/desktop-native/ui/window_state.test.mjs
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { initialState, reduce, view, settingsLine, DROP_WINDOW_MS, CAMERA_FAILED } from './window_state.js'

/** Runs events through the reducer: [type, payload, now?]. */
const run = (events, state = initialState) =>
  events.reduce((s, [type, payload, now = 0]) => reduce(s, { type, payload, now }), state)

const cablePaired = [['link:mode', { mode: 'cable', name: 'Lenovo TB321FU' }]]
const connected = [...cablePaired, ['pairing:mobile-state', { state: 'connected', name: 'Lenovo TB321FU', link: 'usb' }]]
const onAir = [...connected,
  ['pairing:mobile-state', { state: 'session-info', info: { width: 1920, height: 1200, fps: 120, gameAudio: true, mic: false } }],
  ['cast:state', { live: true }, 1000]]

test('the screen follows the mode and the pairing', () => {
  assert.equal(view(initialState).stage, 'choice')
  assert.equal(view(run([['link:mode', { mode: 'wireless', name: null }]])).stage, 'qr')
  assert.equal(view(run([['link:mode', { mode: 'cable', name: null }]])).stage, 'guide')
  assert.equal(view(run(cablePaired)).stage, 'deck')
})

test('frame 23: paired, not connected — the card says what to do; offline, nothing to open', () => {
  const v = view(run(cablePaired)).deck
  assert.deepEqual([v.card.link, v.card.status, v.card.sub], ['Cable', 'Not connected', 'Plug the phone in. It reconnects by itself.'])
  assert.equal(v.card.footer.hint, 'To switch to Wireless, Terminate')
  assert.equal(v.annunciator.word, 'OFFLINE')
  assert.equal(v.video.disabled, true)
  assert.equal(v.video.hint, null)
  assert.deepEqual([v.status.timecode, v.status.readout], ['00:00:00', 'Waiting for the cast'])
})

test('frame 20: connected, idle — Terminate in the footer, STANDBY', () => {
  const v = view(run(connected)).deck
  assert.deepEqual([v.card.status, v.card.tone, v.card.footer.hint], ['Connected', 'ok', 'Unplug the phone to disconnect'])
  assert.equal(v.annunciator.word, 'STANDBY')
  assert.equal(v.video.disabled, false)
})

test('frame 21: on air — the clock runs, the measured picture replaces the settings, no Terminate', () => {
  let s = run(onAir)
  let v = view(s, 61_000).deck
  assert.equal(v.annunciator.word, 'ON AIR')
  assert.equal(v.card.footer, null)
  assert.equal(v.status.timecode, '00:01:00')
  assert.equal(v.status.readout, '1920×1200 · 120 fps · USB')
  assert.deepEqual([v.status.game, v.status.mic], [true, false])
  s = reduce(s, { type: 'cast:picture', payload: { width: 1280, height: 800, fps: 59 }, now: 62_000 })
  assert.equal(view(s, 62_000).deck.status.readout, '1280×800 · 59 fps · USB')
})

test('frame 22: unplugged mid-cast — Reconnecting, the countdown, and the clock keeps running', () => {
  // The receiver's order on an unplug: the picture stops, then the link reports it went mid-cast.
  const s = run([...onAir, ['cast:state', { live: false }, 9000], ['pairing:mobile-state', { state: 'disconnected', link: 'usb', casting: true }, 9000]])
  const v = view(s, 17_000).deck
  assert.deepEqual([v.card.status, v.card.countdown, v.card.footer], ['Reconnecting…', '4:52', null])
  assert.equal(v.annunciator.word, 'RECONNECTING')
  assert.equal(v.status.timecode, '00:00:16', 'the cast is still the one that started at 1 s')
  assert.equal(v.status.readout, 'Waiting for the link')
})

test('back within the window, the same cast carries on with its clock', () => {
  const s = run([...onAir, ['pairing:mobile-state', { state: 'disconnected' }, 9000],
    ['pairing:mobile-state', { state: 'connected', name: 'Lenovo TB321FU' }, 20_000], ['cast:state', { live: true }, 20_500]])
  assert.equal(s.dropDeadline, null)
  assert.equal(view(s, 31_000).deck.status.timecode, '00:00:30')
})

test('the five minutes run out: offline, the clock stops', () => {
  const dropped = run([...onAir, ['pairing:mobile-state', { state: 'disconnected' }, 9000]])
  const s = reduce(dropped, { type: 'tick', now: 9000 + DROP_WINDOW_MS })
  assert.equal(s.link, 'offline')
  assert.equal(view(s).deck.status.timecode, '00:00:00')
})

test('an idle phone that leaves is offline, not reconnecting', () => {
  const s = run([...connected, ['pairing:mobile-state', { state: 'disconnected' }]])
  assert.equal(s.link, 'offline')
  assert.equal(s.dropDeadline, null)
})

test('Wireless words: Connect is on the phone, the cable is the other link', () => {
  const s = run([['link:mode', { mode: 'wireless', name: 'P' }]])
  assert.deepEqual([view(s).deck.card.sub, view(s).deck.card.footer.hint], ['Tap Connect on the phone.', 'To switch to the cable, Terminate'])
})

test('forgotten clears the phone and the video window', () => {
  const s = run([...connected, ['video:window', { open: true }], ['pairing:mobile-state', { state: 'forgotten' }]])
  assert.deepEqual([s.phone, s.videoOpen], [null, false])
})

test('another link starts clean', () => {
  const s = run([...onAir, ['link:mode', { mode: 'wireless', name: null }]])
  assert.deepEqual([s.live, s.link, s.info, s.cable.state], [false, 'offline', null, 'waiting'])
})

test('the cable guide ticks: plug in → open Caster → Allow', () => {
  const steps = (cable) => view({ ...initialState, mode: 'cable', cable }).guide
  assert.deepEqual(steps({ state: 'waiting' }).steps.map((s) => s.state), ['now', 'later', 'later', 'later'])
  assert.deepEqual(steps({ state: 'found', name: 'Lenovo TB321FU' }).steps.map((s) => s.state), ['done', 'now', 'later', 'later'])
  const asking = steps({ state: 'asking', name: 'Lenovo TB321FU' })
  assert.deepEqual(asking.steps.map((s) => s.ask), [false, false, true, false])
  assert.equal(asking.steps[2].title, 'Allow Lenovo TB321FU to cast over the cable?')
  assert.equal(asking.steps[0].sub, 'Lenovo TB321FU found on USB.')
})

test('the cable guide says what went wrong', () => {
  const g = (state) => view({ ...initialState, mode: 'cable', cable: { state, name: 'Lenovo TB321FU' } }).guide
  assert.match(g('denied').note, /wasn't allowed/)
  assert.equal(g('denied').steps[2].ask, false, 'no buttons once refused')
  assert.equal(g('old-phone').note, 'Update Caster on the phone to cast over the cable.')
})

test('the sound line and Syphon follow the receiver controls', () => {
  assert.equal(view(initialState).gameSub, 'Plays while the video window, Syphon or the camera is on.')
  const s = reduce(initialState, { type: 'syphon', payload: true })
  assert.equal(view(s).gameSub, 'Playing on this computer.')
  assert.match(view(s).syphon.sub, /^On\./)
})

// ---- the OBS Virtual Camera row (ADR-039, design frame 26) -------------------

const camera = (state, ...events) => view(events.reduce((s, [type, payload]) => reduce(s, { type, payload }), state)).camera

test('the camera is off and clickable by default, and says what it does', () => {
  const c = camera(initialState)
  assert.deepEqual([c.on, c.enabled, c.message], [false, true, ''])
  assert.match(c.sub, /^Off\. Turn on .*"OBS Virtual Camera"/)
})

test('on, the camera says to pick it while casting, and that OBS shows its picture between casts', () => {
  assert.match(camera(initialState, ['camera', true]).sub, /OBS's own picture until the cast starts/)
  assert.match(camera(initialState, ['camera', true], ['cast:state', { live: true }]).sub, /pick the camera "OBS Virtual Camera"\. OBS doesn't need to be open/)
  assert.match(camera(initialState, ['camera', true], ['cast:state', { live: true }], ['cast:state', { live: false }]).sub, /until the cast starts/)
})

test('the camera alone makes the sound play (ADR-039 §7)', () => {
  assert.equal(view(reduce(initialState, { type: 'camera', payload: true })).gameSub, 'Playing on this computer.')
})

test('without OBS, or before its camera is set up, the switch is greyed out and says what to do', () => {
  const none = camera(initialState, ['camera:availability', 'no-obs'])
  assert.deepEqual([none.on, none.enabled], [false, false])
  assert.match(none.sub, /Needs OBS Studio/)
  assert.match(camera(initialState, ['camera:availability', 'old-obs']).sub, /30 or newer/)
  const setUp = camera(initialState, ['camera:availability', 'not-set-up'])
  assert.equal(setUp.enabled, false)
  assert.match(setUp.sub, /click Start Virtual Camera and allow it in macOS/)
  assert.equal(camera(initialState, ['camera:availability', 'not-set-up'], ['camera:availability', 'ready']).enabled, true, 'set up meanwhile: clickable again')
})

test('a camera that switched itself off says so plainly, until the next try', () => {
  const failed = camera(initialState, ['camera', true], ['obs-camera:failed'])
  assert.deepEqual([failed.on, failed.enabled, failed.sub, failed.message], [false, true, 'Off.', CAMERA_FAILED])
  assert.equal(camera(initialState, ['camera', true], ['obs-camera:failed'], ['camera', true]).message, '', 'turned on again: the message goes')
})

test('the camera and Syphon are independent switches', () => {
  const both = [['syphon', true], ['camera', true]].reduce((s, [type, payload]) => reduce(s, { type, payload }), initialState)
  assert.equal(view(both).syphon.on, true)
  assert.equal(view(both).camera.on, true)
  assert.equal(view(reduce(both, { type: 'syphon', payload: false })).camera.on, true, 'Syphon off leaves the camera on')
})

// ---- sound with no picture (ADR-040, design frame 27) -------------------------

const AUDIO_ONLY_INFO = { profile: 'audio-only', video: false, gameAudio: true, mic: true }

test('an audio-only cast on Wi-Fi: on air before its session-info, readout "Audio only", Open video disabled, sound playing', () => {
  // The receiver reads the kind of cast from the offer: on air when the pc connects, before the phone's session-info.
  const s = run([['link:mode', { mode: 'wireless', name: 'P' }], ['pairing:mobile-state', { state: 'connected', name: 'P' }],
    ['cast:state', { live: true, audioOnly: true }, 1000]])
  let v = view(s, 2000).deck
  assert.deepEqual([v.annunciator.word, v.card.sub, v.card.footer, v.status.readout], ['ON AIR', 'Audio only', null, 'Audio only'])
  assert.deepEqual([v.video.label, v.video.primary, v.video.disabled, v.video.hint], ['Open video', false, true, 'This cast has no picture.'])
  assert.equal(view(s).gameSub, 'Playing on this computer.', 'with no window, Syphon or camera showing the cast')
  assert.equal(s.picture, null)

  const info = reduce(s, { type: 'pairing:mobile-state', payload: { state: 'session-info', info: AUDIO_ONLY_INFO }, now: 2500 })
  v = view(info, 61_000).deck
  assert.deepEqual([v.status.timecode, v.status.readout, v.card.sub, v.status.game, v.status.mic], ['00:01:00', 'Audio only', 'Audio only', true, true])
  assert.equal(settingsLine(info.info), 'Audio only', 'no size is stated for it')
})

test('an audio-only cast on the cable: on air after its session-info, "· USB", and the button comes back when it ends', () => {
  // The cable thread's order: the phone's session-info, then on air.
  const s = run([...connected, ['pairing:mobile-state', { state: 'session-info', info: AUDIO_ONLY_INFO }],
    ['cast:state', { live: true, audioOnly: true }, 1000]])
  const v = view(s, 2000).deck
  assert.deepEqual([v.annunciator.word, v.status.readout, v.video.hint], ['ON AIR', 'Audio only · USB', 'This cast has no picture.'])
  assert.equal(v.card.footer, null, 'no Terminate while on air')
  assert.equal(view(s).gameSub, 'Playing on this computer.')

  const ended = view(reduce(s, { type: 'cast:state', payload: { live: false, audioOnly: false }, now: 3000 })).deck
  assert.deepEqual([ended.annunciator.word, ended.status.readout], ['STANDBY', 'Waiting for the cast'])
  assert.equal(ended.video.disabled, false)
})

test('the cast after an audio-only one is a picture cast again', () => {
  const next = run([...connected, ['cast:state', { live: true, audioOnly: true }, 1000], ['cast:state', { live: false }, 3000],
    ['cast:state', { live: true }, 4000]])
  assert.deepEqual([next.audioOnly, next.liveSince], [false, 4000])
  assert.deepEqual([view(next).deck.status.readout, view(next).deck.video.disabled], ['Live · USB', false])
})

test('an audio-only cast unplugged mid-cast waits for the link like any cast, and carries on', () => {
  // The cable thread's order on an unplug: the cast stops, then the link reports it went mid-cast.
  const s = run([...connected, ['cast:state', { live: true, audioOnly: true }, 1000], ['cast:state', { live: false, audioOnly: false }, 9000],
    ['pairing:mobile-state', { state: 'disconnected', link: 'usb', casting: true }, 9000]])
  assert.deepEqual([s.link, s.live, s.audioOnly], ['reconnecting', false, false])
  const v = view(s, 17_000).deck
  assert.deepEqual([v.card.status, v.status.readout, v.status.timecode], ['Reconnecting…', 'Waiting for the link', '00:00:16'])
  // Back within the window: the phone's cast-start says again what kind of cast it is.
  const back = reduce(s, { type: 'cast:state', payload: { live: true, audioOnly: true }, now: 20_500 })
  assert.equal(view(back, 31_000).deck.status.timecode, '00:00:30', 'the same cast that started at 1 s')
  assert.equal(view(back).deck.video.hint, 'This cast has no picture.')
})

test('no audio-only cast outlives its cast, phone or link', () => {
  const on = [...connected, ['cast:state', { live: true, audioOnly: true }]]
  assert.equal(run([...on, ['cast:state', { live: false }]]).audioOnly, false)
  assert.equal(run([...on, ['pairing:mobile-state', { state: 'forgotten' }]]).audioOnly, false)
  assert.equal(run([...on, ['link:mode', { mode: 'wireless', name: null }]]).audioOnly, false)
  assert.equal(view(run([...on, ['cast:state', { live: false }]])).gameSub, 'Plays while the video window, Syphon or the camera is on.')
})

test("the camera shows OBS's own picture during an audio-only cast: there is no picture to feed", () => {
  const base = reduce(initialState, { type: 'camera', payload: true })
  assert.match(view(reduce(base, { type: 'cast:state', payload: { live: true } })).camera.sub, /pick the camera/)
  const audioOnly = view(reduce(base, { type: 'cast:state', payload: { live: true, audioOnly: true } }))
  assert.match(audioOnly.camera.sub, /OBS's own picture/)
  assert.equal(audioOnly.camera.on, true)
})
