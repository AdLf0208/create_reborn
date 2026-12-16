#!/usr/bin/env python3
"""Regenerate every Create Reborn asset from code constants — no jar reads.

Run:  python3 tools/gen_assets.py          # write assets/ + icon.png
      python3 tools/gen_assets.py --check  # exit 1 if files differ from generated

The upstream assets are All Rights Reserved, so every texture pixel, model
box and lang string here is authored in this file. The generator never opens
the upstream jar; the slice evidence records the sha256 comparison (0 matches).
"""
import json
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets" / "create_reborn"


def png_rgba(width, height, pixels):
    """pixels: list of rows, each a list of (r, g, b, a). Minimal PNG encoder."""

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    raw = b"".join(b"\x00" + b"".join(struct.pack("4B", *px) for px in row) for row in pixels)
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


IRON = (138, 141, 145, 255)
IRON_DARK = (96, 99, 104, 255)
IRON_LIGHT = (176, 179, 184, 255)
BRASS = (196, 154, 74, 255)
BRASS_DARK = (150, 114, 48, 255)
ANDESITE = (122, 120, 122, 255)
ANDESITE_DARK = (88, 86, 90, 255)
HUB = (64, 62, 66, 255)


def blank(color):
    return [[color] * 16 for _ in range(16)]


def shaft_side():
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
            elif x in (4, 11) and 2 <= y <= 13:
                px[y][x] = IRON_LIGHT
            elif y in (3, 12) and 4 <= x <= 11:
                px[y][x] = IRON_DARK
    px[7][7] = px[7][8] = px[8][7] = px[8][8] = HUB
    return px


def shaft_end():
    px = blank(IRON_LIGHT)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
    for y in range(5, 11):
        for x in range(5, 11):
            px[y][x] = IRON
    px[7][7] = px[7][8] = px[8][7] = px[8][8] = HUB
    return px


def cog_face():
    px = blank((0, 0, 0, 0))
    # Eight teeth around a disc, drawn in texture space.
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            dist = (dx * dx + dy * dy) ** 0.5
            angle = (x + y) % 4 == 0
            if dist <= 5.5 or (dist <= 7.5 and abs(dx) < 1.5 or dist <= 7.5 and abs(dy) < 1.5
                              or (dist <= 7.3 and 4.5 < abs(dx) < 6.5 and 4.5 < abs(dy) < 6.5)):
                px[y][x] = BRASS if angle else BRASS_DARK
            if dist <= 2.5:
                px[y][x] = HUB
    return px


def cog_rim():
    px = blank(BRASS_DARK)
    for y in range(16):
        for x in range(16):
            if x % 4 == 0:
                px[y][x] = BRASS
            if y in (0, 15):
                px[y][x] = HUB
    return px


def motor_side():
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (3, 4, 11, 12):
                px[y][x] = IRON_DARK
            elif x in (7, 8) and 5 <= y <= 10:
                px[y][x] = BRASS
    return px


def motor_front():
    px = motor_side()
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            if dx * dx + dy * dy <= 16:
                px[y][x] = BRASS if (x + y) % 3 else BRASS_DARK
            if dx * dx + dy * dy <= 4:
                px[y][x] = HUB
    return px


def icon_pixels(size=64):
    px = [[(0, 0, 0, 0)] * size for _ in range(size)]
    c = size / 2 - 0.5
    for y in range(size):
        for x in range(size):
            dx, dy = x - c, y - c
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= size * 0.18:
                px[y][x] = HUB
            elif dist <= size * 0.36:
                px[y][x] = BRASS if (x + y) % 6 else BRASS_DARK
            elif dist <= size * 0.46 and (abs(dx) < size * 0.07 or abs(dy) < size * 0.07
                                          or (abs(abs(dx) - abs(dy)) < size * 0.06)):
                px[y][x] = BRASS_DARK
    return px


def box(frm, to, faces):
    return {"from": frm, "to": to, "faces": faces}


def all_faces(tex):
    return {k: {"texture": tex} for k in ("down", "up", "north", "south", "west", "east")}


def shaft_model():
    return {
        "textures": {"side": "create_reborn:block/shaft_side", "end": "create_reborn:block/shaft_end"},
        "elements": [box([6, 0, 6], [10, 16, 10], {
            "down": {"texture": "end"}, "up": {"texture": "end"},
            "north": {"texture": "side"}, "south": {"texture": "side"},
            "west": {"texture": "side"}, "east": {"texture": "side"},
        })],
    }


def cogwheel_model():
    elements = [
        box([6, 6, 6], [10, 10, 10], all_faces("hub")),
    ]
    # Rim segments and teeth in the XZ plane, hub spinning about Y.
    import math
    for i in range(8):
        a = math.radians(i * 45)
        cx, cz = 8 + 5.2 * math.cos(a), 8 + 5.2 * math.sin(a)
        elements.append(box(
            [round(cx - 1.6), 6, round(cz - 1.6)],
            [round(cx + 1.6), 10, round(cz + 1.6)],
            all_faces("rim"),
        ))
        tx, tz = 8 + 7.0 * math.cos(a), 8 + 7.0 * math.sin(a)
        elements.append(box(
            [round(tx - 1.1), 6, round(tz - 1.1)],
            [round(tx + 1.1), 10, round(tz + 1.1)],
            all_faces("rim"),
        ))
    return {
        "textures": {
            "face": "create_reborn:block/cogwheel_face",
            "rim": "create_reborn:block/cogwheel_rim",
            "hub": "create_reborn:block/shaft_end",
        },
        "elements": elements,
    }


def motor_model():
    return {
        "textures": {
            "side": "create_reborn:block/motor_side",
            "front": "create_reborn:block/motor_front",
        },
        "elements": [box([0, 0, 0], [16, 16, 16], {
            "down": {"texture": "side"}, "up": {"texture": "side"},
            "north": {"texture": "side"}, "south": {"texture": "front"},
            "west": {"texture": "side"}, "east": {"texture": "side"},
        })],
    }


SPEEDS = ["rev", "stop", "fwd"]
AXIS_ROT = {"x": {"x": 90, "y": 90}, "y": {}, "z": {"x": 90, "y": 180}}
FACING_ROT = {
    "south": {}, "west": {"y": 90}, "north": {"y": 180}, "east": {"y": 270},
    "up": {"x": 270}, "down": {"x": 90},
}


def blockstates(block_id, keys_values, rot):
    variants = {}
    for combo in keys_values:
        key = ",".join(f"{k}={v}" for k, v in combo)
        entry = {"model": f"create_reborn:block/{block_id}"}
        entry.update(rot(combo))
        variants[key] = entry
    variants[""] = {"model": f"create_reborn:block/{block_id}"}
    return {"variants": variants}


def generated_files():
    files = {}

    def put(rel, data):
        files[rel] = data if isinstance(data, bytes) else (json.dumps(data, indent=2) + "\n").encode()

    put("textures/block/shaft_side.png", png_rgba(16, 16, shaft_side()))
    put("textures/block/shaft_end.png", png_rgba(16, 16, shaft_end()))
    put("textures/block/cogwheel_face.png", png_rgba(16, 16, cog_face()))
    put("textures/block/cogwheel_rim.png", png_rgba(16, 16, cog_rim()))
    put("textures/block/motor_side.png", png_rgba(16, 16, motor_side()))
    put("textures/block/motor_front.png", png_rgba(16, 16, motor_front()))

    put("models/block/shaft.json", shaft_model())
    put("models/block/cogwheel.json", cogwheel_model())
    put("models/block/creative_motor.json", motor_model())

    for block_id in ("shaft", "cogwheel"):
        combos = [(("axis", a), ("speed", s)) for a in ("x", "y", "z") for s in SPEEDS]
        put(f"blockstates/{block_id}.json",
            blockstates(block_id, combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
        put(f"items/{block_id}.json", {"model": {"type": "minecraft:model", "model": f"create_reborn:block/{block_id}"}})

    combos = [(("facing", f), ("speed", s)) for f in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/creative_motor.json",
        blockstates("creative_motor", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/creative_motor.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/creative_motor"}})

    put("lang/en_us.json", {
        "block.create_reborn.shaft": "Shaft",
        "block.create_reborn.cogwheel": "Cogwheel",
        "block.create_reborn.creative_motor": "Creative Motor",
        "itemGroup.create_reborn.main": "Create Reborn",
    })
    return files


def main():
    check = "--check" in sys.argv[1:]
    files = generated_files()
    files["../icon.png"] = png_rgba(64, 64, icon_pixels())

    bad = []
    for rel, data in sorted(files.items()):
        path = (ASSETS / rel).resolve() if not rel.startswith("../") else (ASSETS.parent.parent / rel).resolve()
        # icon.png lives at the port root, one level above assets/<id>/.
        if rel == "../icon.png":
            path = ROOT / "icon.png"
        else:
            path = ASSETS / rel
        if check:
            if not path.exists() or path.read_bytes() != data:
                bad.append(str(path.relative_to(ROOT)))
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            print(f"wrote {path.relative_to(ROOT)} ({len(data)} B)")

    if check:
        if bad:
            print("STALE (regenerate with tools/gen_assets.py):")
            for path in bad:
                print(f"  {path}")
            return 1
        print(f"assets up to date ({len(files)} files, all generated by this script)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
