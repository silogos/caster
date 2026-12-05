"""Builds the "Mobile design v9 · Audio only — sound with no picture (ADR-040)"
page: what the phone shows for a cast that sends its sound and no picture, on
both links, and what the Mac does with it.

  A  Wi-Fi: Audio only picked, Share audio, Android asks twice, ON AIR
  B  The cable: the same Home with the CABLE tag on Audio only, on air, and the
     Mac's deck in line
  C  When it cannot start or carry on: audio access refused, the cast stopped,
     a drop, the notification's words; and the profile editor's switch
  FLOW  what happens on each side, step by step
  DECISIONS and OPEN questions

A design in the shipped amber tokens (spec_dsl.py), all auto layout placed by
autolayout.solve(). The Mac's whole deck is desktop frames 27-28
(designs/desktop-signal-deck.figcraft).

Usage:
  python3 -I tools/design/build_audio_only_spec.py OUT.figcraft
  python3 -I tools/design/build_audio_only_spec.py OUT.figcraft --into designs/mobile-app.figcraft
--into also writes the page into that file, replacing an earlier copy of it.
"""
import json
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import autolayout  # noqa: E402

from spec_dsl import *  # noqa: E402,F401,F403

PAGE_NAME = "Mobile design v9 · Audio only — sound with no picture (ADR-040)"
CARD_INNER_W = CONTENT_W - 32
GAP = 170
COLUMN = PHONE_W + GAP
NOTES_GAP = 24
ROW_GAP = 150
MONO_ADVANCE = 0.6
PC = "MacBook Pro"
PHONE_NAME = "Lenovo TB321FU"
TEAL, MAC_BG, MAC_SHEET = "#2FD1B6", "#0C1013", "#1E242B"
DIALOG_BG = "#2B2F36"
TALLY = "#F26B4C"
AUDIO_ONLY_SPEC = "sound only · low latency"
AUDIO_ONLY_INTENT = ("This phone's sound and no picture. Android still asks to share your screen: "
                     "that is what allows the audio.")
WARNING_PATH = "M12,4L2.8,19a1.8,1.8 0,0 0 1.5,2.7h15.4A1.8,1.8 0,0 0 21.2,19L12,4z"


def mono(parent, chars, size, color=VARIANT, style="Regular", spacing=0.3, line=None):
    """A single monospace line, sized from the font's real advance."""
    t = text(parent, chars, size, color, style, family=MONO, spacing=spacing, line=line or round(size * 1.3))
    nodes[t]["width"] = float(round(len(chars) * (size * MONO_ADVANCE + spacing)))
    return t


def tag(parent, label, tone="muted"):
    p = pill(parent, label, tone)
    nodes[nodes[p]["children"][0]]["width"] = float(round(len(label) * (10 * MONO_ADVANCE + 0.8)))
    return p


def hairline(parent, width):
    return rect(parent, "hairline", width, 1, OUTLINE)


def place(f, x, y):
    nodes[f]["transform"][4], nodes[f]["transform"][5] = float(x), float(y)
    nodes[f]["child_layout"]["absolute"] = False
    return f


def bar(parent, annunciator, tone="muted"):
    """Home's app bar: the brand mark and the state word."""
    b = hstack(parent, "app bar", gap=10, cross="center", h="fill", v="fixed", height=40)
    brand = hstack(b, "brand", gap=8, cross="center", h="fill")
    rect(brand, "brand-mark", 24, 24, PRIMARY if tone == "amber" else ON,
         opacity=0.6 if tone == "amber" else 0.08, radius=8)
    mono(brand, "Caster", 13, ON, "Medium", spacing=1.4, line=16)
    fg = {"muted": VARIANT, "amber": PRIMARY, "bad": BAD}[tone]
    ann = hstack(b, "annunciator", pad=(5, 14, 5, 14), cross="center", fill=fg, opacity=0.12, radius=13)
    mono(ann, annunciator, 11, fg, "Bold", spacing=1.0, line=16)


def usb_glyph(parent, color=ON):
    w = vstack(parent, "well-usb", gap=1, main="center", cross="center", h="fixed", v="fixed", width=38, height=38,
               fill=color, opacity=0.10, radius=12)
    pins = hstack(w, "pins", gap=4, main="center")
    rect(pins, "pin", 2, 4, color)
    rect(pins, "pin", 2, 4, color)
    rect(w, "plug", 12, 10, radius=2, stroke=color, stroke_weight=1.6)
    rect(w, "cord", 2, 6, color)
    return w


def wifi_glyph(parent, color=ON):
    """Three arcs drawn as stacked bars, the console's other wells' weight."""
    w = vstack(parent, "well-wifi", gap=3, main="center", cross="center", h="fixed", v="fixed", width=38, height=38,
               fill=color, opacity=0.10, radius=12)
    for width in (18, 12, 6):
        rect(w, "arc", width, 2, color, radius=1)
    rect(w, "dot", 3, 3, color, radius=1.5)
    return w


def go_button(parent, label):
    b = hstack(parent, f"button · {label}", main="center", cross="center", h="fill", v="fixed", height=56,
               fill=PRIMARY, radius=16)
    text(b, label, 15, ON_PRIMARY, "Bold", line=20)


def stop_button(parent, label):
    b = hstack(parent, f"button · {label}", main="center", cross="center", h="fill", v="fixed", height=56,
               radius=16, stroke=ON)
    nodes[b]["strokes"] = [solid(ON, 0.30)]
    text(b, label, 15, ON, "Medium", line=20)


def disabled_button(parent, label):
    b = hstack(parent, f"button · {label} (disabled)", main="center", cross="center", h="fill", v="fixed", height=56,
               fill=ON, opacity=0.06, radius=16)
    text(b, label, 15, VARIANT, "Bold", line=20)


def radio(parent, selected):
    r = hstack(parent, "radio-on" if selected else "radio-off", main="center", cross="center", h="fixed", v="fixed",
               width=20, height=20, radius=10, stroke=PRIMARY, stroke_weight=2.0)
    if selected:
        ellipse(r, "dot", 10, PRIMARY)
    else:
        nodes[r]["strokes"] = [solid(ON, 0.30)]


def profile_row(parent, name, spec, tags=(), intent=None, selected=False):
    """QualityConsoleCard's row, as shipped (design v4 H1)."""
    row = hstack(parent, f"profile · {name}", gap=14, pad=(12, 16, 12, 16), cross="center", h="fill",
                 fill=PRIMARY if selected else None, opacity=0.07)
    radio(row, selected)
    texts = vstack(row, "texts", gap=3, h="fill")
    title = hstack(texts, "title", gap=8, cross="center")
    text(title, name, 15, ON, "Medium", line=20)
    for label, tone in tags:
        tag(title, label, tone)
    if intent:
        text(texts, intent, 13, VARIANT, width=CARD_INNER_W - 20 - 14, line=19)
    mono(texts, spec, 11)
    return row


def zone(parent, label):
    z = hstack(parent, f"zone · {label}", pad=(14, 16, 8, 16), h="fill")
    mono(z, label, 11, VARIANT, "Medium", spacing=1.1, line=14)


def add_row(parent):
    row = hstack(parent, "row · Add profile", gap=14, pad=(10, 16, 10, 16), cross="center", h="fill")
    plus = hstack(row, "plus", main="center", cross="center", h="fixed", v="fixed", width=20, height=20)
    text(plus, "+", 20, PRIMARY, line=24)
    text(row, "Add profile", 15, PRIMARY, "Medium", line=20)


def foot(parent, chars):
    z = hstack(parent, "foot", pad=(14, 16, 14, 16), h="fill")
    text(z, chars, 13, VARIANT, width=CARD_INNER_W, line=19)


def status_zone(parent, timecode, readout="audio only"):
    """The console's STATUS zone for an audio-only cast: the clock and what the cast sends, nothing measured."""
    z = hstack(parent, "zone · STATUS", pad=(14, 16, 6, 16), main="spaceBetween", cross="center", h="fill")
    mono(z, "STATUS", 11, VARIANT, "Medium", spacing=1.1, line=14)
    r = hstack(z, "readout", gap=10, cross="center")
    mono(r, timecode, 13, PRIMARY, "Medium", spacing=0.6, line=18)
    mono(r, readout, 13, ON, "Medium", spacing=0.6, line=18)


def lamp_row(parent, chars, tone=PRIMARY):
    """A LED row (thermal): the lamp in a dim well, then its line."""
    row = hstack(parent, "row · lamp", gap=14, pad=(13, 16, 13, 16), cross="center", h="fill")
    w = hstack(row, "lamp-well", main="center", cross="center", h="fixed", v="fixed", width=30, height=30,
               fill=tone, opacity=0.14, radius=15)
    ellipse(w, "lamp", 12, tone)
    text(row, chars, 15, ON, line=20)


def console(parent, link, live=None):
    """Home's quality console (ADR-024, design v4 H1) with Audio only picked for this link (ADR-040).
    live: "on air" or "waiting" (ADR-036's wait) while an audio-only cast runs, else None. Its foot names the
    running cast in both; the STATUS zone only while on air."""
    cable = link == "Cable"
    c = card(parent, "card · profiles")
    nodes[c]["clip"] = True
    zone(c, "BUILT-IN")
    for name, spec, pressure in (("Cool", "960 px · 30 fps · 2–3 Mbps", "BALANCED"),
                                 ("Balanced", "1280 px · 30 fps · 4–6 Mbps", "BALANCED"),
                                 ("Performance", "1280 px · 60 fps · 6–10 Mbps", "KEEP FRAME RATE"),
                                 ("Sharp", "1920 px · 30 fps · 8–12 Mbps", "KEEP RESOLUTION")):
        profile_row(c, name, spec, [(pressure, "muted")])
        hairline(c, CONTENT_W)
    # With Audio only picked on the cable, the CABLE tag sits on Audio only, not on Capture.
    profile_row(c, "Capture", "1920 px · 120 fps · 20–30 Mbps", [("BEST OVER USB", "amber")],
                intent="Capture-card quality over the USB cable.")
    hairline(c, CONTENT_W)
    # No pressure tag: an audio-only cast has no picture to give up for.
    profile_row(c, "Audio only", AUDIO_ONLY_SPEC, [("CABLE", "muted")] if cable else [], intent=AUDIO_ONLY_INTENT,
                selected=True)
    hairline(c, CONTENT_W)
    add_row(c)
    hairline(c, CONTENT_W)
    if live:
        foot(c, "For the next cast. This cast sends audio only.")
    else:
        foot(c, "For the next cast over the cable. The profile you tap here is the cable's; Wi-Fi keeps its own pick."
             if cable else "For the next cast. A profile carries all of its own settings.")
    if live == "on air":
        hairline(c, CONTENT_W)
        status_zone(c, "12:41")
        hairline(c, CONTENT_W)
        lamp_row(c, "Phone is getting warm.")
    return c


def audio(parent, casting=False, paused=False):
    """Home's Audio card. The mic is off unless the user turned it on; its own track, live (ADR-040 leaves it alone)."""
    mono(parent, "AUDIO", 11, VARIANT, "Medium", spacing=1.1, line=14)
    a = card(parent, "card · audio")
    switch_row(a, "Audio", "Paused until the link is back." if paused else
               "Off silences the audio, but its track stays part of the cast.", True, glyph="gamepad")
    hairline(a, CONTENT_W)
    if casting:
        switch_row(a, "Microphone", "Not recording until the link is back." if paused else
                   "Recording from the built-in mic — its own track.", True)
    else:
        switch_row(a, "Microphone",
                   "Off removes the microphone from the cast and frees it for the game's own voice chat.", False)


def connection_card(parent, link, status, sub=None, countdown=None, actions=()):
    """Home's top card (ADR-037): which computer, over which link, and its state, in one place."""
    tone = {"Connected": GOOD, "Reconnecting…": PRIMARY, "Not connected": VARIANT}[status]
    c = card(parent, f"card · connection · {link}")
    row = hstack(c, "row", gap=14, pad=(16, 16, 16, 16), cross="center", h="fill")
    (usb_glyph if link == "Cable" else wifi_glyph)(row, ON if status == "Not connected" else tone)
    texts = vstack(row, "texts", gap=4, h="fill")
    text(texts, PC, 20, ON, "SemiBold", line=26)
    st = hstack(texts, "status", gap=8, cross="center")
    rect(st, "dot", 8, 8, tone, radius=4)
    text(st, f"{link} · {status}", 13, ON if status == "Not connected" else tone, "Medium", line=18)
    if sub:
        text(texts, sub, 13, VARIANT, width=CARD_INNER_W - 52, line=19)
    if countdown:
        hairline(c, CONTENT_W)
        z = hstack(c, "countdown", gap=10, pad=(12, 16, 14, 16), main="spaceBetween", cross="center", h="fill")
        mono(z, "STOPS IN", 11, VARIANT, "Medium", spacing=1.1, line=14)
        mono(z, countdown, 15, PRIMARY, "Bold", spacing=0.6, line=20)
    if actions:
        hairline(c, CONTENT_W)
        f = hstack(c, "actions", pad=(2, 4, 2, 4), main="spaceBetween", cross="center", h="fill")
        left = hstack(f, "left", cross="center")
        for label in actions:
            if label != "Terminate":
                text_button(left, label, ON)
        if link == "Cable" and status == "Connected":  # the cable has no Disconnect: unplugging is the disconnect
            ln = hstack(left, "hint", pad=(10, 12, 10, 12), cross="center")
            text(ln, "Unplug to disconnect", 13, VARIANT, line=20)
        if "Terminate" in actions:
            text_button(f, "Terminate", BAD)
    return c


def warning_card(parent, title, sub=None, action=None):
    """The card a stopped share leaves on Home: an IconListRow with err = true."""
    c = card(parent, "card · warning")
    row = hstack(c, "row", gap=14, pad=(13, 16, 13, 16), cross="center", h="fill")
    w = hstack(row, "well-warning", main="center", cross="center", h="fixed", v="fixed", width=38, height=38,
               fill=BAD, opacity=0.10, radius=12)
    glyph(w, "ic-warning", WARNING_PATH, 20, 24, stroke=BAD, stroke_weight=1.7, absolute_at=(9, 9))
    texts = vstack(row, "texts", gap=2, h="fill")
    text(texts, title, 15, BAD, "Medium", width=CARD_INNER_W - 38 - 14, line=20)
    if sub:
        text(texts, sub, 13, VARIANT, width=CARD_INNER_W - 38 - 14, line=19)
    if action:
        text_button(texts, action)
    return c


def home(f, link, status, audio_cast=False, countdown=None, warning=None, sub=None, fault=False):
    """Home with Audio only picked (ADR-040). audio_cast: an audio-only cast is on air. countdown: it waits for its
    link. warning: (title, sub, action), the card a share that never started leaves above the connection card."""
    bar(f, "RECONNECTING" if countdown else ("FAULT" if fault else ("ON AIR" if audio_cast else "STANDBY")),
        tone="bad" if fault else ("amber" if (audio_cast or countdown) else "muted"))
    if warning:
        warning_card(f, *warning)
    casting = audio_cast or bool(countdown)
    actions = () if casting else (("Disconnect", "Terminate") if (link == "Wireless" and status == "Connected")
                                  else ("Terminate",))
    connection_card(f, link, status, sub, countdown, actions)
    # The big button is always the next step (ADR-037); its words follow the profile (ADR-040).
    if casting:
        stop_button(f, "Stop sharing audio")
    elif status == "Connected":
        go_button(f, "Share audio")
    elif link == "Wireless":
        go_button(f, "Connect")
    else:
        disabled_button(f, "Share audio")
    console(f, link, live="on air" if audio_cast else ("waiting" if countdown else None))
    audio(f, casting=casting, paused=bool(countdown))


def system_dialog(f, title, body, options, buttons):
    """Android's own dialog, drawn only to place it in the flow."""
    dim = vstack(f, "dimmed app", main="center", cross="center", h="fill", v="fixed", height=780)
    d = vstack(dim, "dialog", gap=14, pad=(22, 22, 14, 22), h="fixed", width=330, fill=DIALOG_BG, radius=26)
    text(d, title, 17, ON, "Medium", width=286, line=23)
    if body:
        text(d, body, 13.5, VARIANT, width=286, line=19)
    for label, on in options:
        row = hstack(d, f"option · {label}", gap=10, cross="center", h="fill")
        hstack(row, "check", main="center", cross="center", h="fixed", v="fixed", width=18, height=18, radius=4,
               stroke=PRIMARY if on else VARIANT, fill=PRIMARY if on else None)
        text(row, label, 13.5, ON, width=250, line=18)
    acts = hstack(d, "buttons", gap=6, main="max", h="fill")
    for label in buttons:
        text_button(acts, label)


def chip(parent, label, selected=False):
    c = hstack(parent, f"chip · {label}", pad=(10, 14, 10, 14), cross="center", fill=PRIMARY if selected else None,
               opacity=0.15, radius=20, stroke=PRIMARY if selected else OUTLINE)
    text(c, label, 14, PRIMARY if selected else ON, "Medium" if selected else "Regular", line=20)


def edit_screen(f):
    """Profile, Edit, with Audio only switched on (ADR-040): the Audio card, and nothing after it."""
    b = hstack(f, "app bar", gap=12, cross="center", h="fill", v="fixed", height=48)
    back = hstack(b, "back", main="center", cross="center", h="fixed", v="fixed", width=44, height=44, radius=14,
                  stroke=OUTLINE)
    text(back, "‹", 22, ON, line=26)
    text(b, "Edit profile", 20, ON, "SemiBold", line=26)
    text(f, "Saved as you change it. Takes effect on the next cast.", 14, VARIANT, width=CONTENT_W, line=20)
    field = vstack(f, "field · Name", gap=4, pad=(14, 16, 12, 16), h="fill", fill=BG, radius=16, stroke=OUTLINE)
    text(field, "Name", 13, VARIANT, line=18)
    text(field, "Custom 1", 20, ON, line=26)
    counter = hstack(f, "counter", main="max", h="fill")
    mono(counter, "9 / 20", 12, VARIANT, spacing=0.6, line=16)
    mono(f, "AUDIO", 11, VARIANT, "Medium", spacing=1.1, line=14)
    c = card(f, "card · audio")
    z = vstack(c, "audio", gap=12, pad=(16, 16, 16, 16), h="fill")
    text(z, "Audio only", 14, VARIANT, line=20)
    on_off = hstack(z, "chips", gap=8, h="fill")
    chip(on_off, "On", True)
    chip(on_off, "Off")
    text(z, "Sends sound and no picture. The picture settings are kept for when you switch this off again.", 13,
         VARIANT, width=CARD_INNER_W, line=19)
    lab = hstack(z, "label · low latency", gap=8, cross="center")
    text(lab, "Low-latency audio", 14, ON, line=20)
    tag(lab, "WI-FI ONLY")
    low = hstack(z, "chips", gap=8, h="fill")
    chip(low, "Low latency")
    chip(low, "Standard", True)
    text(z, "Low latency sends raw sound: the smallest delay for headphones, at a higher Wi-Fi bitrate. Standard "
            "sends compressed stereo: less Wi-Fi, a little more delay.", 13, VARIANT, width=CARD_INNER_W, line=19)
    text(z, "Over the cable the audio is always raw sound — the lowest delay, whatever this says.", 12, VARIANT,
         width=CARD_INNER_W, line=17)
    acts = hstack(f, "actions", main="spaceBetween", pad=(12, 4, 0, 4), h="fill")
    text_button(acts, "Duplicate")
    text_button(acts, "Delete profile", BAD)


def notification(parent, title, body, action="Stop"):
    n = vstack(parent, f"notification · {title}", gap=6, pad=(14, 16, 10, 16), h="fill", fill="#22272F", radius=22)
    head = hstack(n, "app", gap=8, cross="center")
    rect(head, "small icon", 16, 16, PRIMARY, radius=4)
    mono(head, "Caster · now", 11, VARIANT, spacing=0.4, line=14)
    text(n, title, 15, ON, "Medium", line=20)
    text(n, body, 13.5, VARIANT, width=CONTENT_W - 32, line=19)
    acts = hstack(n, "actions", gap=6, h="fill")
    text_button(acts, action)


def shade(f):
    """The notification shade over Home while an audio-only cast runs or waits."""
    bar(f, "ON AIR", "amber")
    s = vstack(f, "shade", gap=12, h="fill")
    notification(s, f"Casting to {PC}", "Your audio is being shared with the desktop.")
    notification(s, f"Reconnecting to {PC} — 4:12 left",
                 "Your audio share stays on. The cast carries on when the Wi-Fi connection is back.")
    notification(s, "Waiting for the cable — 4:12 left",
                 "Your audio share stays on. Plug the cable back in and the cast carries on.")


def mac_deck(page, x, y):
    """The Mac's deck while an audio-only cast runs, in line: the whole of it is desktop frames 27-28."""
    m = place(vstack(page, "mac · audio only, on air", gap=14, pad=(20, 20, 22, 20), h="fixed", width=PHONE_W,
                     fill=MAC_BG, radius=14, stroke="#2A313A"), x, y)
    mono(m, "ON THE MAC · CABLE", 11, TEAL, "Bold", spacing=1.2, line=14)
    s = vstack(m, "sheet", gap=12, pad=(18, 18, 18, 18), h="fill", fill=MAC_SHEET, radius=14, stroke="#2A313A")
    top = hstack(s, "app bar", main="spaceBetween", cross="center", h="fill")
    rect(top, "brand-mark", 24, 24, TALLY, opacity=0.9, radius=7)
    ann = hstack(top, "annunciator", gap=6, pad=(4, 12, 4, 12), cross="center", fill=TALLY, opacity=0.14, radius=13)
    ellipse(ann, "dot", 7, TALLY)
    mono(ann, "ON AIR", 11, TALLY, "Bold", spacing=1.0, line=16)
    connection = vstack(s, "card · connection", gap=12, pad=(16, 16, 16, 16), h="fill", fill=MAC_BG, radius=16,
                        stroke="#2A313A")
    name = hstack(connection, "row", gap=12, cross="center", h="fill")
    usb_glyph(name, TEAL)
    texts = vstack(name, "texts", gap=2)
    text(texts, PHONE_NAME, 18, ON, "SemiBold", line=24)
    text(texts, "Cable · Connected", 12, TEAL, "Medium", line=16)
    text(texts, "Audio only", 12, VARIANT, line=16)
    b = hstack(s, "button · Open video (disabled)", main="center", cross="center", h="fill", v="fixed", height=44,
               fill=ON, opacity=0.045, radius=14, stroke="#2A313A")
    text(b, "Open video", 14, VARIANT, "SemiBold", line=18)
    text(s, "This cast has no picture.", 11.5, VARIANT, width=PHONE_W - 76, line=15, align="center")
    status = vstack(s, "status", gap=8, pad=(14, 16, 12, 16), h="fill", fill=MAC_BG, radius=16, stroke="#2A313A")
    mono(status, "STATUS", 10, VARIANT, "Medium", spacing=1.1, line=13)
    z = hstack(status, "well", gap=10, pad=(10, 12, 10, 12), main="spaceBetween", cross="center", h="fill",
               fill=MAC_SHEET, radius=12)
    mono(z, "00:08:05", 20, TALLY, "Bold", spacing=0.8, line=26)
    mono(z, "Audio only · USB", 11, ON, spacing=0.4, line=15)
    chip_row = hstack(status, "chips", gap=6)
    on = hstack(chip_row, "chip · AUDIO", gap=6, pad=(3, 10, 3, 10), cross="center", fill=ON, opacity=0.07,
                radius=10)
    ellipse(on, "dot", 6, "#4EC98C")
    mono(on, "AUDIO", 10, ON, "Bold", spacing=0.8, line=13)
    off = hstack(chip_row, "chip · MIC", gap=6, pad=(3, 10, 3, 10), cross="center", fill=ON, opacity=0.07,
                 radius=10)
    ellipse(off, "dot", 6, "#5C6672")
    mono(off, "MIC", 10, VARIANT, "Bold", spacing=0.8, line=13)
    sound = vstack(s, "sound", gap=4, pad=(14, 16, 12, 16), h="fill", fill=MAC_BG, radius=16, stroke="#2A313A")
    mono(sound, "SOUND ON THIS COMPUTER", 10, VARIANT, "Medium", spacing=1.1, line=13)
    text(sound, "Audio", 14, ON, "Medium", line=18)
    text(sound, "Playing on this computer.", 11.5, VARIANT, line=15)
    return m


def notes(page, title, lines, x, y, width=PHONE_W, header="NOTES"):
    n = place(vstack(page, f"notes · {title}", gap=8, h="fixed", width=width), x, y)
    mono(n, header, 11, PRIMARY, "Bold", spacing=1.2, line=14)
    for line in lines:
        text(n, "• " + line, 12.5, VARIANT, width=width, line=18)
    return n


def arrow(page, x, y, label):
    a = place(vstack(page, f"arrow · {label}", gap=6, h="fixed", width=GAP - 24), x, y)
    text(a, label, 13, PRIMARY, "Medium", width=GAP - 24, line=18)
    line = hstack(a, "line", cross="center", h="fill")
    rect(line, "shaft", GAP - 34, 2, PRIMARY)
    text(line, "▶", 10, PRIMARY, line=12)
    autolayout.solve(nodes, a, text_height)


PAGE = nid()
nodes[PAGE] = {"id": PAGE, "name": PAGE_NAME, "type": "page", "background": hexc(PAGE_BG), "flows": [],
               "prototype": {"device": "None", "background": hexc("#1E1E1E"), "rotation": "portrait"},
               "children": [], "width": 0.0, "height": 0.0}
page_caption(PAGE, "ADR-040 · AUDIO ONLY — SOUND WITH NO PICTURE · WI-FI AND CABLE · A PROFILE VALUE, NOT A SECOND "
                   "APP · THE MAC IS THE PHONE'S SOUND CARD", 40, 30, 15, "Bold", ON)


def flow_row(top, title, steps):
    """steps: (caption, kind, draw-or-mac-args, arrow label to the next step or None, notes)."""
    page_caption(PAGE, title, 40, top - 74, 14, "Bold", PRIMARY)
    bottom = top
    for i, (cap, kind, what, go, lines) in enumerate(steps):
        x = 40 + i * COLUMN
        page_caption(PAGE, cap, x, top - 34)
        if kind == "mac":
            f = what(PAGE, x, top)
        else:
            f = phone(PAGE, cap, x, top, grow=True)
            what(f)
        autolayout.solve(nodes, f, text_height)
        if go:
            arrow(PAGE, x + PHONE_W + 12, top + 300, go)
        if lines:
            n = notes(PAGE, cap[:2], lines, x, top + nodes[f]["height"] + NOTES_GAP)
            autolayout.solve(nodes, n, text_height)
            bottom = max(bottom, nodes[n]["transform"][5] + nodes[n]["height"])
        bottom = max(bottom, top + nodes[f]["height"])
    return bottom


y = flow_row(190, "A · WI-FI — AUDIO ONLY PICKED, SHARE AUDIO, ANDROID ASKS TWICE, ON AIR", [
    ("A1 · HOME — AUDIO ONLY PICKED", "phone", lambda f: home(f, "Wireless", "Connected"), "Share audio",
     ["The built-in profile, last in the list; or a profile of the user's with the switch on (C5).",
      "Its intent line says Android will still ask to share the screen: there is no audio-only consent.",
      "No pressure tag: there is no picture to give up for. The spec reads sound only · low latency.",
      "What a cast carries is a next-cast value: picking it during a screen cast changes nothing until then."]),
    ("A2 · ANDROID — MICROPHONE", "phone",
     lambda f: system_dialog(f, "Allow Caster to record audio?", None,
                             [("Only this time", False), ("While using the app", True)], ["Don't allow", "Allow"]),
     "Allow",
     ["RECORD_AUDIO is required: an audio-only cast has nothing else to send. Asked once, before the consent.",
      "Refused: C1. No cast, and a card on Home says why."]),
    ("A3 · ANDROID — SCREEN-SHARING CONSENT", "phone",
     lambda f: system_dialog(f, "Start recording or casting with Caster?",
                             "Caster will have access to everything shown on your screen or played from your device "
                             "while recording or casting.", [("Share entire screen", True)], ["Cancel", "Start"]),
     "Start",
     ["The same dialog as for a screen cast: it is what lets the phone capture its audio.",
      "Nothing of the screen is captured: there is no virtual display, no encoder."]),
    ("A4 · HOME — ON AIR, AUDIO ONLY", "phone",
     lambda f: home(f, "Wireless", "Connected", audio_cast=True), None,
     ["Stop sharing audio. The STATUS readout says audio only: there is no picture to measure.",
      "No encoder row and no adaptive row under it: neither exists in this cast. The thermal lamp stays.",
      "The list means the next cast, and its foot says so. The Audio and Microphone switches work live."]),
])

y = flow_row(y + ROW_GAP + 74, "B · THE CABLE — THE SAME, WITH THE CABLE TAG ON AUDIO ONLY; THE MAC'S DECK IN LINE", [
    ("B1 · HOME — CABLE, AUDIO ONLY PICKED", "phone", lambda f: home(f, "Cable", "Connected"), "Share audio",
     ["Audio only picked as the cable's profile: the CABLE tag moves off Capture.",
      "The same two dialogs as on Wi-Fi (A2, A3)."]),
    ("B2 · HOME — ON AIR BY CABLE, AUDIO ONLY", "phone",
     lambda f: home(f, "Cable", "Connected", audio_cast=True), "Meanwhile, on the Mac",
     ["No encoder and no virtual display here either: cast-start says video: false.",
      "Unplug: C3. The cast waits five minutes, as any cast (ADR-036)."]),
    ("B3 · MAC — ON AIR, AUDIO ONLY", "mac", mac_deck, None,
     ["ON AIR with Audio only where the size would be. The sound plays with no video window, Syphon or camera "
      "(ADR-040 amending ADR-029).",
      "Open video is disabled: “This cast has no picture.” The video window is hidden while the cast runs and comes "
      "back after it.",
      "The receiver reads the kind of cast from the offer (no m=video) or the cast-start, never from session-info. "
      "The whole deck: desktop frames 27–28."]),
])

y = flow_row(y + ROW_GAP + 74, "C · WHEN IT CANNOT START OR CARRY ON — AND THE PROFILE EDITOR'S SWITCH", [
    ("C1 · HOME — AUDIO ACCESS REFUSED", "phone",
     lambda f: home(f, "Wireless", "Connected",
                    warning=("Caster needs audio access to share audio. Allow it, then share again.",
                             "Microphone access is off for this app. Turn it on in Android settings.", "Open settings")),
     None,
     ["A2 answered Don't allow: no cast started, Home is as before, with the card above the connection card.",
      "Once Android stops asking, the card adds the settings line and Open settings (drawn here)."]),
    ("C2 · HOME — THE AUDIO CAST WAS STOPPED", "phone",
     lambda f: home(f, "Wireless", "Connected", fault=True, warning=("The audio cast was stopped.", None, None)),
     None,
     ["The status chip's Stop, or the phone locking: the projection was revoked. FAULT, as any cast.",
      "Share audio starts a new cast: Android asks again."]),
    ("C3 · HOME — THE LINK IS GONE, THE CAST WAITS", "phone",
     lambda f: home(f, "Wireless", "Reconnecting…", countdown="4:12", sub="Waiting for Wi-Fi to come back."), None,
     ["ADR-036's five-minute wait in the connection card: RECONNECTING, STOPS IN, Stop sharing audio.",
      "Over the cable the same, with “Plug it back in to carry on.”"]),
    ("C4 · NOTIFICATION — THE AUDIO WORDS", "phone", shade, None,
     ["On air, waiting for Wi-Fi, waiting for the cable. Stop stays the one action.",
      "The system's own screen-sharing indicator stays on: the consent is the screen one."]),
    ("C5 · PROFILE — EDIT, AUDIO ONLY ON", "phone", edit_screen, None,
     ["The Audio card starts with Audio only (On / Off). With it on, the Picture, Behaviour and Encoder cards are "
      "hidden; their values stay saved.",
      "OPEN: a profile of the user's keeps its own Low-latency choice (Standard here). Switch it to Low latency?",
      "The built-in Audio only profile cannot be edited: it is Low latency."]),
])

# ---- The flow: phone and Mac side by side, step by step ----
FLOW_W = 5 * COLUMN - GAP
LANE_W = (FLOW_W - 2 * 24 - 60 - 2 * 16) // 2
FLOW = [
    ("0", "Pick Audio only in the list, or switch it on in a profile of your own (C5). Next cast only.", "A1 / B1",
     "The deck as for any idle phone: Connected, STANDBY.", "19 / 20"),
    ("1", "Tap Share audio. Without RECORD_AUDIO, Android asks for it first (A2). Refused: no cast, a card (C1).",
     "A1 → A2", "—", "—"),
    ("2", "Android's screen-sharing consent, the same as for a screen cast. Share entire screen, then Start (A3).",
     "A3", "—", "—"),
    ("3", "Wi-Fi: the media offer carries the audio track (and the game-audio channel) and no video section. "
          "No screen pixel is captured.", "A4",
     "No m=video in the offer: the cast is on air when the pc connects. Deck: ON AIR, Audio only; the sound plays; "
     "Open video disabled; the video window hidden.", "28"),
    ("4", "Cable: cast-start with video: false. No encoder, no virtual display.", "B2",
     "cast-start says video: false: on air at once, no decoder. Same deck, Audio only · USB.", "27"),
    ("5", "ON AIR. Stop sharing audio. The Microphone switch works live; its own track.", "A4 / B2",
     "The sound plays with no video window, Syphon or camera (ADR-040). Each track's on/off, volume and Plays on "
     "still apply.", "27 / 28"),
    ("6", "Stop sharing audio, or the notification's Stop: back to step 0.", "A1 / B1",
     "Off air. The video window comes back as it was; the saved choice is not touched.", "19 / 20"),
    ("7", "Wi-Fi lost or cable out: the cast waits five minutes (ADR-036).", "C3 / C4",
     "RECONNECTING, the clock keeps running.", "22"),
    ("8", "The status chip's Stop, or the phone locking: “The audio cast was stopped.”", "C2", "Off air.", "19"),
]
FLOW_Y = y + ROW_GAP
page_caption(PAGE, "FLOW — WHAT HAPPENS ON EACH SIDE, STEP BY STEP (DESKTOP FRAMES: designs/desktop-signal-deck.figcraft "
                   "19–22, 27–28)", 40, FLOW_Y - 34)
flow = place(vstack(PAGE, "FLOW · Audio only, phone ↔ Mac", gap=0, pad=(20, 24, 24, 24), h="fixed", width=FLOW_W,
                    fill=SURFACE, radius=18, stroke=OUTLINE), 40, FLOW_Y)
head = hstack(flow, "head", gap=16, pad=(0, 0, 12, 0), h="fill")
mono(head, "STEP", 11, VARIANT, "Bold", spacing=1.2, line=14)
for label in ("PHONE (CASTER APP)  ·  SCREEN", "MAC (RECEIVER)  ·  DESKTOP FRAME"):
    lane = hstack(head, "lane", h="fixed", width=LANE_W + 60)
    mono(lane, label, 11, PRIMARY, "Bold", spacing=1.2, line=14)
for step, phone_text, phone_ref, mac_text, mac_ref in FLOW:
    hairline(flow, FLOW_W - 48)
    row = hstack(flow, f"step {step}", gap=16, pad=(12, 0, 12, 0), cross="min", h="fill")
    mono(row, step, 13, ON, "Bold", line=18)
    lane = hstack(row, "phone", gap=10, h="fixed", width=LANE_W + 60)
    text(lane, phone_text, 13.5, ON, width=LANE_W, line=19)
    ref = hstack(lane, "ref", pad=(2, 8, 2, 8), fill=PRIMARY, opacity=0.14, radius=8)
    mono(ref, phone_ref, 10, PRIMARY, "Bold", line=14)
    lane2 = hstack(row, "mac", gap=10, h="fixed", width=LANE_W + 60)
    text(lane2, mac_text, 13.5, VARIANT, width=LANE_W, line=19)
    ref2 = hstack(lane2, "ref", pad=(2, 8, 2, 8), fill=ON, opacity=0.08, radius=8)
    mono(ref2, mac_ref, 10, VARIANT, "Bold", line=14)
autolayout.solve(nodes, flow, text_height)

NOTES_W = 660
NOTES_Y = FLOW_Y + nodes[flow]["height"] + ROW_GAP
for i, (title, lines) in enumerate((
    ("DECISIONS", [
        "Audio only is a value of a profile (ADR-024): the built-in profile, last in the list, or a profile of the "
        "user's with the switch on in its Audio card. One app: a second DAC app was rejected (product owner, "
        "2026-12-05).",
        "The cast is the ordinary one minus the picture: the media pc, the game-audio channel and the mic's own pc. "
        "No video track, encoder, virtual display, auto quality, live quality or virtual camera.",
        "What a cast carries is a next-cast value. Picking a profile during an audio-only cast changes nothing until "
        "the next cast.",
        "RECORD_AUDIO is required: an audio-only cast has nothing else to send. A refusal starts no cast; a card on "
        "Home says why.",
        "The consent is Android's screen-sharing one, and its sharing indicator stays on. No screen pixel is captured.",
        "On the Mac the sound always plays (ADR-029 amended); the video window is hidden while the cast runs and "
        "comes back after; Open video is disabled. The receiver reads the kind of cast from what arrives, never from "
        "session-info.",
        "The built-in profile uses Low latency (raw sound). Over the cable the audio is always raw.",
    ]),
    ("OPEN", [
        "DEVICE CHECK, not yet run: that a projection with no VirtualDisplay stays up and captures audio on the "
        "TB321FU. If it does not, the fallback is a minimal display (ADR-040 decision 3).",
        "Apps that opt out of audio capture are silent (Spotify, YouTube, Netflix, most games). The Home card keeps "
        "its line. Should the profile's row say so too?",
        "Latency is the game audio's: 254 ms with Low latency, 321 ms with Standard (ADR-033). A sound card would be "
        "expected to be quicker; most of it is inside Android's capture.",
        "A profile of the user's keeps its own Low-latency choice when Audio only is switched on. Switch it to Low "
        "latency for an audio-only profile? (C5)",
        "Over Wi-Fi the Mac's display stays awake during the cast, as in any cast. Keep that for a cast with no "
        "picture?",
        "Locking the phone ends the cast, as any cast on this device (reliability.md, case L2).",
    ]),
)):
    n = notes(PAGE, title, lines, 40 + i * (NOTES_W + 60), NOTES_Y, width=NOTES_W, header=title)
    autolayout.solve(nodes, n, text_height)


def write(path, doc_nodes, pages, name):
    doc = {"format": "figcraft", "version": 1, "imageIndex": [], "name": name, "pages": pages,
           "nodes": {str(k): v for k, v in doc_nodes.items()}, "next_id": max(doc_nodes) + 1, "styles": [],
           "variables": {"collections": [], "variables": []}, "current_page": pages[0], "document_colors": [],
           "comments": []}
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("document.json", json.dumps(doc))
        z.writestr("versions/index.json", json.dumps({"versions": []}))


write(sys.argv[1], nodes, [PAGE], "mobile-audio-only")
frames = [n for n in nodes.values() if n["type"] == "frame"]
print(sys.argv[1], len(nodes), "nodes,", len(frames), "frames")

if "--into" in sys.argv:
    target = sys.argv[sys.argv.index("--into") + 1]
    doc = json.loads(zipfile.ZipFile(target).read("document.json"))
    all_nodes = {int(k): v for k, v in doc["nodes"].items()}
    # Drop an earlier copy of this page and everything under it.
    for p in [p for p in doc["pages"] if all_nodes[p]["name"] == PAGE_NAME]:
        stack = [p]
        while stack:
            i = stack.pop()
            stack += all_nodes[i].get("children", [])
            del all_nodes[i]
        doc["pages"].remove(p)
    offset = max(all_nodes) + 1
    for k, n in nodes.items():
        m = dict(n)
        m["id"] = k + offset
        if "parent" in m:
            m["parent"] += offset
        if "children" in m:
            m["children"] = [c + offset for c in m["children"]]
        all_nodes[m["id"]] = m
    pages = doc["pages"] + [PAGE + offset]
    doc.update({"nodes": {str(k): v for k, v in all_nodes.items()}, "next_id": max(all_nodes) + 1, "pages": pages})
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("document.json", json.dumps(doc))
        z.writestr("versions/index.json", json.dumps({"versions": []}))
    print("wrote page into", target, "pages:", len(pages))
