"""Draws the receiver's deck for a cast with sound and no picture (ADR-040):
frames 27–28 of designs/desktop-signal-deck.figcraft. Each is copied from
frame 21 (Cable, on air) and changed only where the cast has no picture:

  - the connection card's line says Audio only instead of a size,
  - the STATUS readout says Audio only (· USB on the cable),
  - Open video is disabled (45 %, the deck's .btn:disabled) and its hint says why,
  - the sound line says the cast plays: the window rule does not hold it.

Everything else is the deck as shipped: ON AIR, the clock, the AUDIO chip.
The video window is not drawn: the receiver hides it while such a cast runs.

  27  Home · Audio only, on air (cable)
  28  Home · Audio only, on air (wireless)

Re-running replaces frames 27–28; the others are untouched.

    python3 -I tools/design/build_desktop_audio_only.py designs/desktop-signal-deck.figcraft
"""

import copy
import json
import sys
import zipfile

FIRST_X = 26040.0
STEP_X = 1000.0
FRAME_Y = 112.0
CAPTION_SOURCE = 280
BASE = "21 "  # Home · Cable, on air
DISABLED = 0.45  # the deck's .btn:disabled
MONO_13_CHAR = 7.8  # px: Liberation Mono at 13, the readout's font
READOUT_RIGHT = 708.0  # where the readout's text ends inside its well
USB_ICON = ("pin", "pin", "plug", "cord")  # the card's link icon, by layer name

INK = {"r": 0.933, "g": 0.945, "b": 0.957, "a": 1.0}
GOOD = {"r": 0.184, "g": 0.82, "b": 0.714, "a": 1.0}  # the deck's signal teal

# (name, caption, link, readout)
FRAMES = [
    ("27 Home · Audio only, on air (cable)",
     "DESKTOP — 27 · HOME / CABLE · AUDIO ONLY — ON AIR, THE SOUND PLAYS, OPEN VIDEO DISABLED (ADR-040)",
     "Cable", "Audio only · USB"),
    ("28 Home · Audio only, on air (wireless)",
     "DESKTOP — 28 · HOME / WIRELESS · AUDIO ONLY — THE VIDEO WINDOW IS HIDDEN WHILE THE CAST RUNS (ADR-040)",
     "Wireless", "Audio only"),
]


def solid(color, opacity=1.0):
    return [{"type": "solid", "color": dict(color), "opacity": opacity, "visible": True, "blend": "normal"}]


def main(path):
    with zipfile.ZipFile(path) as z:
        doc = json.loads(z.read("document.json"))
        versions = z.read("versions/index.json")
    nodes = doc["nodes"]
    page = nodes["1"]
    names = {f[0] for f in FRAMES} | {f[1] for f in FRAMES}

    def drop(nid):
        for child in nodes[str(nid)].get("children", []):
            drop(child)
        nodes.pop(str(nid), None)

    for nid in list(page["children"]):
        if nodes[str(nid)]["name"] in names:
            drop(nid)
            page["children"].remove(nid)

    src = next(nodes[str(c)] for c in page["children"]
               if nodes[str(c)]["type"] == "frame" and nodes[str(c)]["name"].startswith(BASE))
    next_id = [doc["next_id"]]

    def new_id():
        next_id[0] += 1
        return next_id[0] - 1

    def add(frame, node):
        node.update(id=new_id(), parent=frame["id"])
        nodes[str(node["id"])] = node
        frame["children"].append(node["id"])
        return node

    def caption(chars, x):
        node = copy.deepcopy(nodes[str(CAPTION_SOURCE)])
        node.update(id=new_id(), name=chars, characters=chars, width=900.0)
        node["transform"] = [1.0, 0.0, 0.0, 1.0, x, 78.0]
        node["parent"] = 1
        nodes[str(node["id"])] = node
        page["children"].append(node["id"])

    def rect(frame, name, x, y, w, h, fill, radius=0.0):
        return add(frame, {"type": "rectangle", "name": name, "blend": "normal",
                           "transform": [1.0, 0.0, 0.0, 1.0, x, y], "width": w, "height": h,
                           "fills": solid(fill), "corners": {"radii": [radius] * 4, "smoothing": 0.0}})

    for i, (name, cap, link, readout) in enumerate(FRAMES):
        caption(cap, FIRST_X + i * STEP_X)
        frame = copy.deepcopy(src)
        frame.update(id=new_id(), name=name, children=[])
        frame["transform"] = [1.0, 0.0, 0.0, 1.0, FIRST_X + i * STEP_X, FRAME_Y]
        nodes[str(frame["id"])] = frame
        page["children"].append(frame["id"])
        for cid in src["children"]:
            c = copy.deepcopy(nodes[str(cid)])
            chars = c.get("characters", "")
            if link == "Wireless" and c["name"] in USB_ICON:
                continue  # the card's icon is redrawn below
            if chars == "Close video":
                # Secondary and disabled: the label sits where Open video does (frame 19).
                c.update(name="Open video", characters="Open video", width=100.0, opacity=DISABLED)
                c["transform"][4] = 436.5
            elif c["name"] == "video-toggle":
                c["opacity"] = DISABLED
            elif chars == "Video plays while the video window is open.":
                c.update(name="This cast has no picture.", characters="This cast has no picture.")
            elif chars == "1920×1200 · 60 fps · USB":
                c.update(name=readout, characters=readout, width=250.0)
                c["transform"][4] = READOUT_RIGHT - len(readout) * MONO_13_CHAR
            elif chars == "1920×1200 · 60 fps":
                c.update(name="Audio only", characters="Audio only")
            elif chars == "Cable · Connected":
                c.update(name=f"{link} · Connected", characters=f"{link} · Connected")
            elif chars == "Plays while the video window is open or Syphon is on.":
                c.update(name="Playing on this computer.", characters="Playing on this computer.", width=200.0)
            add(frame, c)
        if link == "Wireless":
            cx, cy = 250.0, 120.0  # the card's icon well, 44×44 at (228, 98)
            for j, w in enumerate((22.0, 15.0, 8.0)):
                rect(frame, "arc", cx - w / 2, cy - 10 + j * 5, w, 2.5, GOOD, radius=1.25)
            rect(frame, "dot", cx - 2, cy + 6, 4.0, 4.0, GOOD, radius=2.0)

    doc["next_id"] = next_id[0]
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("document.json", json.dumps(doc))
        z.writestr("versions/index.json", versions)
    print(path, "frames 27–28 written")


if __name__ == "__main__":
    main(sys.argv[1])
