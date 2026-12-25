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


def clutch_side():
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (2, 13) and 2 <= x <= 13:
                px[y][x] = BRASS_DARK
            elif x in (7, 8) and 4 <= y <= 11:
                px[y][x] = IRON_DARK
    return px


def clutch_front():
    px = clutch_side()
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            if dx * dx + dy * dy <= 12:
                px[y][x] = IRON if (x + y) % 3 else IRON_DARK
            if dx * dx + dy * dy <= 3:
                px[y][x] = HUB
    return px


def gearshift_side():
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
            elif x in (2, 13) and 2 <= y <= 13:
                px[y][x] = BRASS
            elif y in (7, 8) and 3 <= x <= 12:
                px[y][x] = BRASS_DARK
    return px


def gearshift_front():
    return cog_face()


def gearbox_side():
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif x in (3, 12) and y in (3, 12):
                px[y][x] = BRASS
            elif x in (7, 8) or y in (7, 8):
                px[y][x] = IRON_DARK
    px[7][7] = px[7][8] = px[8][7] = px[8][8] = HUB
    return px


def hub_cube_model(side_tex, front_tex):
    return {
        "textures": {"side": side_tex, "front": front_tex},
        "elements": [box([0, 0, 0], [16, 16, 16], {
            "down": {"texture": "side"}, "up": {"texture": "side"},
            "north": {"texture": "side"}, "south": {"texture": "front"},
            "west": {"texture": "side"}, "east": {"texture": "side"},
        })],
    }


def belt_side():
    px = blank((52, 48, 52, 255))
    for y in range(16):
        for x in range(16):
            if x in (0, 15):
                px[y][x] = BRASS_DARK
            elif y % 4 == 0:
                px[y][x] = (70, 64, 68, 255)
            elif x in (7, 8):
                px[y][x] = (38, 35, 40, 255)
    return px


def belt_model():
    return {
        "textures": {"side": "create_reborn:block/belt_side"},
        "elements": [box([4, 0, 6], [12, 16, 10], all_faces("side"))],
    }


WOOD = (168, 132, 80, 255)
WOOD_DARK = (122, 92, 52, 255)
WOOD_LIGHT = (196, 162, 106, 255)


def wheel_face():
    px = [[(0, 0, 0, 0)] * 16 for _ in range(16)]
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            dist = (dx * dx + dy * dy) ** 0.5
            spoke = abs(dx) < 1.2 or abs(dy) < 1.2 or abs(abs(dx) - abs(dy)) < 1.2
            if 5.8 <= dist <= 7.6:
                px[y][x] = WOOD_DARK if (x + y) % 3 else WOOD
            elif dist < 2.6:
                px[y][x] = WOOD_LIGHT
            elif spoke and dist <= 6.0:
                px[y][x] = WOOD if (x + y) % 2 else WOOD_LIGHT
    return px


def wheel_rim():
    px = blank(WOOD_DARK)
    for y in range(16):
        for x in range(16):
            if y in (0, 15):
                px[y][x] = WOOD
            elif x % 4 == 0:
                px[y][x] = WOOD_LIGHT
    return px


def water_wheel_model():
    import math

    elements = [box([6, 6, 6], [10, 10, 10], all_faces("hub"))]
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
            all_faces("face"),
        ))
    return {
        "textures": {
            "face": "create_reborn:block/wheel_face",
            "rim": "create_reborn:block/wheel_rim",
            "hub": "create_reborn:block/shaft_end",
        },
        "elements": elements,
    }


def large_water_wheel_model():
    import math

    elements = [box([5, 5, 5], [11, 11, 11], all_faces("hub"))]
    for i in range(8):
        a = math.radians(i * 45)
        cx, cz = 8 + 6.4 * math.cos(a), 8 + 6.4 * math.sin(a)
        elements.append(box(
            [round(cx - 1.9), 5, round(cz - 1.9)],
            [round(cx + 1.9), 11, round(cz + 1.9)],
            all_faces("rim"),
        ))
        tx, tz = 8 + 7.7 * math.cos(a), 8 + 7.7 * math.sin(a)
        elements.append(box(
            [round(tx - 1.2), 5, round(tz - 1.2)],
            [round(tx + 1.2), 11, round(tz + 1.2)],
            all_faces("face"),
        ))
    return {
        "textures": {
            "face": "create_reborn:block/wheel_face",
            "rim": "create_reborn:block/wheel_rim",
            "hub": "create_reborn:block/shaft_end",
        },
        "elements": elements,
    }


def water_wheel_structure_model():
    # Upstream's frame filler is an invisible block whose item is air.
    return {
        "textures": {"particle": "create_reborn:block/wheel_rim"},
        "elements": [],
    }


def large_cogwheel_model():
    import math

    def clamp(v):
        return max(0, min(16, v))

    elements = [box([5, 5, 5], [11, 11, 11], all_faces("hub"))]
    for i in range(8):
        a = math.radians(i * 45)
        cx, cz = 8 + 6.0 * math.cos(a), 8 + 6.0 * math.sin(a)
        elements.append(box(
            [clamp(round(cx - 2.2)), 5, clamp(round(cz - 2.2))],
            [clamp(round(cx + 2.2)), 11, clamp(round(cz + 2.2))],
            all_faces("rim"),
        ))
        tx, tz = 8 + 7.6 * math.cos(a), 8 + 7.6 * math.sin(a)
        elements.append(box(
            [clamp(round(tx - 1.4)), 5, clamp(round(tz - 1.4))],
            [clamp(round(tx + 1.4)), 11, clamp(round(tz + 1.4))],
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


def crank_wood():
    px = blank(WOOD)
    for y in range(16):
        for x in range(16):
            if y in (0, 15) or x in (0, 15):
                px[y][x] = WOOD_DARK
            elif (x + y) % 5 == 0:
                px[y][x] = WOOD_LIGHT
    return px


def hand_crank_model():
    """A hub on the mounting side, a cross arm and a grip on the handle side.

    Authored in the blockstate's unrotated orientation (facing=south): the
    axis stub is at -z (the side the crank is mounted on, like the upstream
    model's face-opposite attachment) and the handle reaches +z.
    """
    return {
        "textures": {
            "axis": "create_reborn:block/shaft_side",
            "hub": "create_reborn:block/shaft_end",
            "wood": "create_reborn:block/crank_wood",
        },
        "elements": [
            box([6, 6, 0], [10, 10, 5], all_faces("axis")),
            box([5, 5, 5], [11, 11, 9], all_faces("hub")),
            box([1, 6, 9], [15, 10, 12], all_faces("wood")),
            box([13, 6, 12], [15, 10, 15], all_faces("wood")),
        ],
    }


def casing_side():
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif x in (2, 13) and y in (2, 13):
                px[y][x] = IRON_DARK
            elif x in (7, 8) and y in (7, 8):
                px[y][x] = ANDESITE_DARK
    return px


def alloy_item():
    px = blank((0, 0, 0, 0))
    for y in range(16):
        for x in range(16):
            if 3 <= y <= 12 and 4 - (y - 3) // 3 <= x <= 11 + (y - 3) // 3:
                px[y][x] = (150, 152, 160, 255) if (x + y) % 3 else (110, 112, 122, 255)
            if y in (4, 5) and 6 <= x <= 9:
                px[y][x] = (196, 198, 206, 255)
    return px


def electron_tube_item():
    """A small glass valve: translucent tube, iron caps, warm filament."""
    px = blank((0, 0, 0, 0))
    tube = (150, 214, 230, 190)
    edge = (86, 140, 160, 230)
    glow = (246, 190, 88, 255)
    cap = (170, 172, 180, 255)
    cap_dark = (110, 112, 122, 255)
    for y in range(4, 12):
        for x in range(6, 10):
            px[y][x] = tube
        px[y][6] = edge
        px[y][9] = edge
    for y in range(6, 10):
        px[y][7] = glow
        px[y][8] = glow
    for x in range(5, 11):
        px[3][x] = cap
        px[12][x] = cap
    for x in range(6, 10):
        px[2][x] = cap_dark
        px[13][x] = cap_dark
    return px


def whisk_item():
    """The whisk item: wire loops over a short handle, authored pixel by pixel."""
    px = blank((0, 0, 0, 0))
    wire = IRON_LIGHT
    wire_dark = IRON
    wood = (150, 106, 62, 255)
    wood_dark = (104, 71, 40, 255)
    # The wire bulb: an outline ellipse with a spine down its middle.
    for y in range(1, 10):
        for x in range(3, 13):
            dx, dy = x - 7.5, y - 5.0
            d = (dx / 4.0) ** 2 + (dy / 4.6) ** 2
            if 0.72 <= d <= 1.0:
                px[y][x] = wire if (x + y) % 3 else wire_dark
    for y in range(2, 9):
        px[y][7] = wire_dark
        px[y][8] = wire_dark
    # The collar and the handle.
    for x in range(6, 10):
        px[9][x] = IRON_DARK
        px[10][x] = IRON
    for y in range(11, 15):
        px[y][7] = wood
        px[y][8] = wood_dark
    return px


def vertical_gearbox_item():
    """The vertical gearbox item: the shaped recipe's cross in miniature.

    An andesite casing plate, a brass hub, and four corner cogs (the recipe's
    four C positions around one B). Authored here pixel by pixel; nothing is
    sampled from the jar.
    """
    px = blank((0, 0, 0, 0))
    for y in range(3, 13):
        for x in range(3, 13):
            px[y][x] = ANDESITE
    for i in range(3, 13):
        px[3][i] = px[12][i] = ANDESITE_DARK
        px[i][3] = px[i][12] = ANDESITE_DARK
    for y in range(6, 10):
        for x in range(6, 10):
            px[y][x] = BRASS if (x + y) % 2 else BRASS_DARK
    px[7][7] = px[7][8] = px[8][7] = px[8][8] = HUB
    for cx, cy in ((1, 1), (12, 1), (1, 12), (12, 12)):
        for dy in range(3):
            for dx in range(3):
                px[cy + dy][cx + dx] = BRASS if (dx + dy) % 2 else BRASS_DARK
    return px


def wrench_item():
    """The wrench item: an open jaw on a diagonal handle.

    Authored here pixel by pixel; nothing is sampled from the jar.
    """
    px = blank((0, 0, 0, 0))
    steel = (178, 180, 190, 255)
    shade = (108, 110, 122, 255)
    # Diagonal handle from the bottom left toward the middle.
    for i in range(8):
        x, y = 3 + i, 13 - i
        px[y][x] = steel
        px[y][x + 1] = shade
    # Open jaw: a C-shaped head around a gap at the top right.
    for x, y in (
        (10, 6), (10, 5), (11, 4), (12, 3), (12, 2), (11, 1),
        (10, 1), (9, 2), (9, 3), (10, 3), (11, 2), (13, 3),
    ):
        px[y][x] = steel
    px[2][12] = shade
    return px


def casing_model():
    return {
        "textures": {"side": "create_reborn:block/casing_side"},
        "elements": [box([0, 0, 0], [16, 16, 16], all_faces("side"))],
    }


def encased_shaft_model():
    return {
        "textures": {
            "side": "create_reborn:block/casing_side",
            "shaft": "create_reborn:block/shaft_side",
            "end": "create_reborn:block/shaft_end",
        },
        "elements": [
            box([6, 0, 6], [10, 16, 10], {
                "down": {"texture": "end"}, "up": {"texture": "end"},
                "north": {"texture": "shaft"}, "south": {"texture": "shaft"},
                "west": {"texture": "shaft"}, "east": {"texture": "shaft"},
            }),
            box([3, 3, 3], [13, 13, 13], all_faces("side")),
        ],
    }


def brass_side():
    px = blank(BRASS)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = BRASS_DARK
            elif x in (2, 13) and y in (2, 13):
                px[y][x] = (120, 88, 40, 255)
            elif x in (7, 8) and y in (7, 8):
                px[y][x] = BRASS_DARK
    return px


def brass_encased_model():
    return {
        "textures": {
            "side": "create_reborn:block/brass_side",
            "shaft": "create_reborn:block/shaft_side",
            "end": "create_reborn:block/shaft_end",
        },
        "elements": [
            box([6, 0, 6], [10, 16, 10], {
                "down": {"texture": "end"}, "up": {"texture": "end"},
                "north": {"texture": "shaft"}, "south": {"texture": "shaft"},
                "west": {"texture": "shaft"}, "east": {"texture": "shaft"},
            }),
            box([3, 3, 3], [13, 13, 13], all_faces("side")),
        ],
    }


def encased_large_cogwheel_model(casing_tex):
    model = large_cogwheel_model()
    model["textures"]["casing"] = casing_tex
    model["elements"] = model["elements"] + [
        box([3, 3, 3], [13, 13, 13], all_faces("casing"))
    ]
    return model


def encased_cogwheel_model(casing_tex):
    model = cogwheel_model()
    model["textures"]["casing"] = casing_tex
    model["elements"].append(box([3, 3, 3], [13, 13, 13], all_faces("casing")))
    return model


def girder_tex():
    """Metal girder lattice: iron frame with a riveted cross-brace, no jar bytes."""
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
            elif x in (3, 12) or y in (3, 12):
                px[y][x] = IRON_LIGHT
            elif (x + y) % 7 == 0:
                px[y][x] = IRON_DARK
    return px


def millstone_side():
    """Millstone housing: andesite frame with iron bands, no jar bytes."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (5, 10) and 2 <= x <= 13:
                px[y][x] = ANDESITE_DARK
            elif x in (4, 11) and 2 <= y <= 13:
                px[y][x] = IRON_DARK
    return px


def millstone_top():
    """The grinding face: concentric rings around a brass hub, no jar bytes."""
    px = blank(ANDESITE_DARK)
    ring = (110, 108, 112, 255)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= 7.0:
                px[y][x] = ANDESITE
            if dist <= 7.0 and int(dist) % 2 == 0:
                px[y][x] = ring
            if dist <= 1.5:
                px[y][x] = BRASS_DARK
    return px


def millstone_model():
    """A squat housing with the raised grinding disc and its hub."""
    return {
        "textures": {
            "side": "create_reborn:block/millstone_side",
            "top": "create_reborn:block/millstone_top",
        },
        "elements": [
            box([0, 0, 0], [16, 10, 16], all_faces("side")),
            box([2, 10, 2], [14, 13, 14], {
                "down": {"texture": "side"}, "up": {"texture": "top"},
                "north": {"texture": "side"}, "south": {"texture": "side"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            }),
            box([6, 13, 6], [10, 15, 10], all_faces("side")),
        ],
    }


def press_side():
    """Press housing: andesite frame with an iron band, no jar bytes."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (6, 7) and 2 <= x <= 13:
                px[y][x] = IRON_DARK
            elif x in (4, 11) and 2 <= y <= 13:
                px[y][x] = IRON
    return px


def press_top():
    """The press's anvil top: iron plate around a brass shaft hub, no jar bytes."""
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
            elif (x + y) % 5 == 0:
                px[y][x] = IRON_LIGHT
    for y in range(6, 10):
        for x in range(6, 10):
            px[y][x] = BRASS if (x + y) % 3 else BRASS_DARK
    return px


def press_head():
    """The pressing head: a dark iron face with a bright rim, no jar bytes."""
    px = blank(IRON_DARK)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= 6.5:
                px[y][x] = IRON
            if dist <= 2.0:
                px[y][x] = HUB
    return px


def press_model():
    """A housing cube with the pressing head hanging under it."""
    return {
        "textures": {
            "side": "create_reborn:block/press_side",
            "top": "create_reborn:block/press_top",
            "head": "create_reborn:block/press_head",
        },
        "elements": [
            box([0, 6, 0], [16, 16, 16], {
                "down": {"texture": "side"}, "up": {"texture": "top"},
                "north": {"texture": "side"}, "south": {"texture": "side"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            }),
            box([4, 0, 4], [12, 6, 12], all_faces("head")),
        ],
    }


def mixer_side():
    """Mixer housing: andesite frame with brass bands, no jar bytes."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (3, 4, 11, 12):
                px[y][x] = BRASS_DARK
            elif x in (7, 8) and 5 <= y <= 10:
                px[y][x] = BRASS
    return px


def mixer_top():
    """The mixer's drive top: iron plate around a brass hub, no jar bytes."""
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
            elif (x + y) % 4 == 0:
                px[y][x] = IRON_LIGHT
    for y in range(6, 10):
        for x in range(6, 10):
            px[y][x] = BRASS if (x + y) % 3 else BRASS_DARK
    return px


def mixer_head():
    """The mixing head: a dark iron disc with bright arms, no jar bytes."""
    px = blank(IRON_DARK)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= 6.5:
                px[y][x] = IRON
            if dist <= 5.0 and (x + y) % 5 == 0:
                px[y][x] = BRASS
            if dist <= 2.0:
                px[y][x] = HUB
    return px


def mixer_head_elements(turning):
    """The whisk head: a centre post and two crossed wire planes, the jar's
    head shape regenerated from its observed geometry with this port's own
    texture. A turning mixer shows the wires rotated 45 degrees about the
    head's axis (the jar animates the head continuously; a block state can
    only select the static pose)."""
    rotation = {"origin": [8, 1, 8], "axis": "y", "angle": 45}
    wire_x = box([2.5, 1, 7.75], [13.5, 7, 8.25], {
        "north": {"texture": "head"}, "south": {"texture": "head"},
    })
    wire_z = box([7.75, 1, 2.5], [8.25, 7, 13.5], {
        "east": {"texture": "head"}, "west": {"texture": "head"},
    })
    if turning:
        wire_x["rotation"] = rotation
        wire_z["rotation"] = rotation
    return [
        box([7, 1, 7], [9, 8, 9], all_faces("head")),
        wire_x,
        wire_z,
    ]


def mixer_model(turning=False):
    """A housing cube above the whisk head, hanging over the basin."""
    return {
        "textures": {
            "side": "create_reborn:block/mixer_side",
            "top": "create_reborn:block/mixer_top",
            "head": "create_reborn:block/mixer_head",
        },
        "elements": [
            box([0, 8, 0], [16, 16, 16], {
                "down": {"texture": "side"}, "up": {"texture": "top"},
                "north": {"texture": "side"}, "south": {"texture": "side"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            }),
            *mixer_head_elements(turning),
        ],
    }


def crushing_side():
    """Crushing wheel rim: iron plating with a dark tooth band, no jar bytes."""
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
            elif y in (7, 8):
                px[y][x] = ANDESITE_DARK
            elif x % 4 == 0:
                px[y][x] = IRON_LIGHT
    return px


def crushing_top():
    """The crushing face: concentric iron rings with andesite teeth."""
    px = blank(IRON_DARK)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            d2 = dx * dx + dy * dy
            if d2 <= 36:
                px[y][x] = IRON
            if d2 <= 25 and (x + y) % 3 == 0:
                px[y][x] = ANDESITE
            if d2 <= 9:
                px[y][x] = HUB
    return px


def crushing_model():
    """A housing cube with a toothed plate on both axis faces."""
    return {
        "textures": {
            "side": "create_reborn:block/crushing_wheel_side",
            "top": "create_reborn:block/crushing_wheel_top",
        },
        "elements": [
            box([1, 1, 1], [15, 15, 15], {
                "down": {"texture": "top"}, "up": {"texture": "top"},
                "north": {"texture": "side"}, "south": {"texture": "side"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            }),
            box([3, 0, 3], [13, 1, 13], all_faces("top")),
            box([3, 15, 3], [13, 16, 13], all_faces("top")),
        ],
    }


def fan_side():
    """Fan housing: andesite frame with iron bands, no jar bytes."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif x in (3, 12) and 3 <= y <= 12:
                px[y][x] = IRON_DARK
            elif y in (7, 8) and 3 <= x <= 12:
                px[y][x] = IRON
    return px


def fan_blades():
    """Propeller face: brass blades around a dark hub, no jar bytes."""
    import math
    px = blank(HUB)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= 6.5:
                sector = int((math.atan2(dy, dx) + math.pi) / (math.pi / 2)) % 4
                px[y][x] = BRASS if sector % 2 == 0 else BRASS_DARK
            if dist <= 2.6:
                px[y][x] = BRASS_DARK
            if dist <= 1.6:
                px[y][x] = IRON
    return px


def basin_side():
    """Basin wall: andesite frame with an iron band, no jar bytes."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (10, 11):
                px[y][x] = IRON_DARK
            elif x in (3, 12) and 3 <= y <= 12:
                px[y][x] = IRON
    return px


def basin_top():
    """The basin's open top: a dark rim around a recessed bowl, no jar bytes."""
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if x in (0, 1) or y in (0, 1) or x in (14, 15) or y in (14, 15):
                px[y][x] = ANDESITE_DARK
            elif 3 <= x <= 12 and 3 <= y <= 12:
                px[y][x] = HUB
    return px


def basin_model():
    """An open basin: a floor and four walls, no top face."""
    side = {"texture": "side"}
    bowl = {"texture": "top"}
    return {
        "textures": {
            "side": "create_reborn:block/basin_side",
            "top": "create_reborn:block/basin_top",
        },
        "elements": [
            box([0, 0, 0], [16, 2, 16], {
                "down": side, "up": bowl, "north": side, "south": side,
                "west": side, "east": side,
            }),
            box([0, 2, 0], [16, 16, 2], {
                "down": side, "up": side, "north": side, "south": bowl,
                "west": side, "east": side,
            }),
            box([0, 2, 14], [16, 16, 16], {
                "down": side, "up": side, "north": bowl, "south": side,
                "west": side, "east": side,
            }),
            box([0, 2, 2], [2, 16, 14], {
                "down": side, "up": side, "north": bowl, "south": bowl,
                "west": side, "east": bowl,
            }),
            box([14, 2, 2], [16, 16, 14], {
                "down": side, "up": side, "north": bowl, "south": bowl,
                "west": bowl, "east": side,
            }),
        ],
    }


def burner_side():
    """Blaze burner cage: an iron frame around a fire window, no jar bytes."""
    px = blank(IRON_DARK)
    for y in range(16):
        for x in range(16):
            if x in (0, 1, 14, 15) or y in (0, 1, 14, 15):
                px[y][x] = IRON
            elif 3 <= x <= 12 and 3 <= y <= 12:
                px[y][x] = (232, 140, 40, 255) if (x + y) % 3 else (250, 200, 70, 255)
    return px


def burner_fire():
    """The burner's blaze: orange rods around a hot core, no jar bytes."""
    px = blank(HUB)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            if dx * dx + dy * dy <= 20:
                px[y][x] = (232, 140, 40, 255) if (x * 3 + y) % 5 else (250, 210, 90, 255)
            if dx * dx + dy * dy <= 5:
                px[y][x] = (255, 240, 180, 255)
    return px


def blaze_cake_item():
    """A blaze cake: a warm cake square with icing, no jar bytes."""
    px = blank((0, 0, 0, 0))
    for y in range(5, 14):
        for x in range(3, 13):
            px[y][x] = (196, 120, 40, 255) if (x + y) % 4 else (150, 84, 30, 255)
    for x in range(3, 13):
        px[5][x] = (250, 210, 90, 255)
        px[6][x] = (232, 170, 60, 255)
    px[5][7] = px[5][8] = (255, 240, 180, 255)
    return px


def burner_model():
    """A burner cage: a base plate, four corner posts and a central blaze."""
    return {
        "textures": {
            "side": "create_reborn:block/burner_side",
            "fire": "create_reborn:block/burner_fire",
        },
        "elements": [
            box([0, 0, 0], [16, 4, 16], all_faces("side")),
            box([1, 4, 1], [3, 16, 3], all_faces("side")),
            box([13, 4, 1], [15, 16, 3], all_faces("side")),
            box([1, 4, 13], [3, 16, 15], all_faces("side")),
            box([13, 4, 13], [15, 16, 15], all_faces("side")),
            box([5, 4, 5], [11, 15, 11], all_faces("fire")),
        ],
    }


def fan_model():
    """Housing cube with the propeller plate on the front and a shaft nub."""
    return {
        "textures": {
            "side": "create_reborn:block/fan_side",
            "blades": "create_reborn:block/fan_blades",
        },
        "elements": [
            box([0, 0, 0], [16, 16, 16], all_faces("side")),
            # The propeller plate on the front (south by default) face and
            # its hub; the shaft nub on the back face.
            box([2, 2, 15], [14, 14, 16], {
                "south": {"texture": "blades"},
                "north": {"texture": "blades"},
            }),
            box([7, 7, 14], [9, 9, 16], all_faces("blades")),
            box([6, 6, 0], [10, 10, 1], all_faces("side")),
        ],
    }


def saw_blade():
    """Saw blade face: a toothed steel disc around a dark hub, no jar bytes."""
    import math
    px = blank((0, 0, 0, 0))
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= 6.0:
                px[y][x] = IRON_LIGHT if (x + y) % 4 else IRON
            if 5.0 <= dist <= 7.2 and math.degrees(math.atan2(dy, dx)) % 20 < 10:
                px[y][x] = IRON
            if dist <= 1.8:
                px[y][x] = HUB
    return px


def saw_housing():
    """Saw housing: andesite frame with a brass guard band, no jar bytes."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (2, 13) and 2 <= x <= 13:
                px[y][x] = BRASS_DARK
            elif x in (5, 10) and 3 <= y <= 12:
                px[y][x] = ANDESITE_DARK
    return px


def saw_model():
    """Housing cube with the blade standing on top and a shaft nub at the back."""
    return {
        "textures": {
            "housing": "create_reborn:block/saw_housing",
            "blade": "create_reborn:block/saw_blade",
        },
        "elements": [
            box([0, 0, 0], [16, 12, 16], all_faces("housing")),
            box([2, 12, 5], [14, 16, 11], all_faces("blade")),
            box([6, 6, 0], [10, 10, 1], all_faces("housing")),
        ],
    }


def drill_side():
    """Drill housing: andesite body with a dark collar, no jar bytes."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (5, 10) and 2 <= x <= 13:
                px[y][x] = BRASS_DARK
    return px


def drill_bit():
    """The pointed bit: a steel spiral band."""
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if (x + y) % 4 == 0:
                px[y][x] = IRON_DARK
    return px


def drill_model():
    """Housing cube with the pointed bit on the front and a shaft nub behind."""
    return {
        "textures": {
            "side": "create_reborn:block/drill_side",
            "bit": "create_reborn:block/drill_bit",
        },
        "elements": [
            box([0, 0, 0], [16, 16, 16], all_faces("side")),
            # The bit on the front (south by default) face, tapering inward.
            box([5, 5, 12], [11, 11, 16], all_faces("bit")),
            box([6, 6, 14], [10, 10, 16], all_faces("bit")),
            box([7, 7, 15], [9, 9, 16], all_faces("bit")),
            # The shaft nub on the back face.
            box([6, 6, 0], [10, 10, 1], all_faces("side")),
        ],
    }


def depot_side():
    """Depot tray wall: andesite body with a dark rim, no jar bytes."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if y in (0, 15) or x in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (12, 13):
                px[y][x] = BRASS_DARK
    return px


def depot_top():
    """Depot tray surface: a recessed dark basin inside an andesite rim."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif 2 <= x <= 13 and 2 <= y <= 13:
                px[y][x] = HUB if 4 <= x <= 11 and 4 <= y <= 11 else IRON_DARK
    return px


def depot_model():
    """Low tray: a shallow base with raised rim posts, no jar bytes."""
    return {
        "textures": {
            "side": "create_reborn:block/depot_side",
            "top": "create_reborn:block/depot_top",
        },
        "elements": [
            box([0, 0, 0], [16, 4, 16], {
                "up": {"texture": "top"}, "down": {"texture": "side"},
                "north": {"texture": "side"}, "south": {"texture": "side"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            }),
            box([0, 4, 0], [16, 5, 2], all_faces("side")),
            box([0, 4, 14], [16, 5, 16], all_faces("side")),
            box([0, 4, 2], [2, 5, 14], all_faces("side")),
            box([14, 4, 2], [16, 5, 14], all_faces("side")),
        ],
    }


def weighted_ejector_casing():
    """Ejector casing: brass-andesite bands around a dark iron housing, no jar bytes."""
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if y in (0, 15) or x in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (2, 13):
                px[y][x] = BRASS_DARK
            elif 5 <= y <= 10 and 5 <= x <= 10:
                px[y][x] = HUB
    return px


def weighted_ejector_top():
    """Ejector top plate: a brass launch chute pointing south, no jar bytes."""
    px = blank(BRASS_DARK)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif 4 <= x <= 11 and 1 <= y <= 11:
                px[y][x] = ANDESITE if y < 11 else BRASS
            elif 6 <= x <= 9 and 12 <= y <= 15:
                px[y][x] = IRON_LIGHT
    return px


def weighted_ejector_inner():
    """Ejector inner bed: dark iron with a brass weight ridge, no jar bytes."""
    px = blank(HUB)
    for y in range(16):
        for x in range(16):
            if x in (6, 7, 8, 9) and 3 <= y <= 12:
                px[y][x] = BRASS
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
    return px


def weighted_ejector_model():
    """Andesite base, brass launch chute on top and a small weighted lever."""
    return {
        "textures": {
            "side": "create_reborn:block/weighted_ejector_casing",
            "top": "create_reborn:block/weighted_ejector_top",
            "inner": "create_reborn:block/weighted_ejector_inner",
        },
        "elements": [
            box([0, 0, 0], [16, 3, 16], {
                "up": {"texture": "inner"}, "down": {"texture": "side"},
                "north": {"texture": "side"}, "south": {"texture": "side"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            }),
            box([0, 3, 0], [16, 12, 3], all_faces("side")),
            box([0, 3, 13], [16, 12, 16], all_faces("side")),
            box([0, 3, 3], [3, 12, 13], all_faces("side")),
            box([13, 3, 3], [16, 12, 13], all_faces("side")),
            box([2, 12, 2], [14, 13, 14], {
                "up": {"texture": "top"}, "down": {"texture": "inner"},
                "north": {"texture": "side"}, "south": {"texture": "top"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            }),
            box([6, 13, 2], [10, 14, 6], all_faces("inner")),
        ],
    }


def deployer_side():
    """Deployer housing: iron frame with a brass arm rail, no jar bytes."""
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
            elif x in (4, 11) and 3 <= y <= 12:
                px[y][x] = BRASS_DARK
            elif y in (7, 8):
                px[y][x] = HUB
    return px


def deployer_hand():
    """Deployer face: a brass palm around a dark wrist hub, no jar bytes."""
    px = blank(BRASS_DARK)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= 6.0:
                px[y][x] = BRASS if (x + y) % 3 else IRON
            if dist <= 2.0:
                px[y][x] = HUB
    return px


def deployer_model():
    """Housing cube with the arm reaching out the front (south) face."""
    return {
        "textures": {
            "side": "create_reborn:block/deployer_side",
            "hand": "create_reborn:block/deployer_hand",
        },
        "elements": [
            box([0, 0, 0], [16, 16, 16], {
                "down": {"texture": "side"}, "up": {"texture": "side"},
                "north": {"texture": "side"}, "south": {"texture": "hand"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            }),
            box([5, 5, 16], [11, 11, 19], all_faces("hand")),
        ],
    }


def girder_model():
    """A post with x and z arms; the blockstate flags select the state, the
    single model draws the crossed lattice (recorded visual simplification)."""
    return {
        "textures": {"girder": "create_reborn:block/girder"},
        "elements": [
            box([6, 0, 6], [10, 16, 10], all_faces("girder")),
            box([0, 4, 6], [16, 12, 10], all_faces("girder")),
            box([6, 4, 0], [10, 12, 16], all_faces("girder")),
        ],
    }


def girder_encased_shaft_model():
    """A shaft through a girder shell (the shell is generated, not jar art)."""
    model = shaft_model()
    model["textures"]["girder"] = "create_reborn:block/girder"
    model["elements"] = model["elements"] + [
        box([4, 4, 4], [12, 12, 12], all_faces("girder")),
    ]
    return model


def chain_side():
    px = blank((64, 62, 66, 255))
    for y in range(16):
        for x in range(16):
            if x % 4 == 0:
                px[y][x] = (96, 94, 100, 255)
            elif x % 4 == 2:
                px[y][x] = (40, 38, 42, 255)
    return px


def chain_model(accent_tex=None):
    textures = {"chain": "create_reborn:block/chain_side", "casing": "create_reborn:block/casing_side"}
    elements = [
        box([4, 0, 6], [12, 16, 10], all_faces("chain")),
        box([3, 3, 3], [13, 13, 13], all_faces("casing")),
    ]
    if accent_tex:
        textures["accent"] = accent_tex
        elements.append(box([6, 6, 6], [10, 10, 10], all_faces("accent")))
    return {"textures": textures, "elements": elements}


def sequenced_gearshift_model():
    model = hub_cube_model(
        "create_reborn:block/gearshift_side", "create_reborn:block/gearshift_front")
    model["textures"]["brass"] = "create_reborn:block/brass_side"
    model["elements"].append(box([5, 5, 5], [11, 11, 11], all_faces("brass")))
    return model


def gauge_side():
    """Gauge housing: andesite frame with a brass rim, no jar bytes."""
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif x in (2, 13) or y in (2, 13):
                px[y][x] = BRASS
    return px


def gauge_face(needle):
    """Dial face: dark disc inside a brass ring, one red needle.

    `needle` is the unit direction the needle points in texture space
    (speedometer right, stressometer up-right), so the two gauges read
    differently without copying anything upstream.
    """
    px = blank(ANDESITE_DARK)
    dial = (34, 32, 38, 255)
    red = (214, 70, 58, 255)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= 6.2:
                px[y][x] = dial
            elif dist <= 7.4:
                px[y][x] = BRASS
            if dist <= 1.2:
                px[y][x] = BRASS_DARK
    nx, ny = needle
    for t in range(2, 6):
        x = round(7.5 + nx * t)
        y = round(7.5 + ny * t)
        if 0 <= x < 16 and 0 <= y < 16:
            px[y][x] = red
    return px


def gauge_model(face_tex):
    """A wall dial: thick base plate behind, small dial head on the front."""
    return {
        "textures": {"side": "create_reborn:block/gauge_side", "face": face_tex},
        "elements": [
            box([0, 0, 0], [16, 16, 4], all_faces("side")),
            box([2, 2, 4], [14, 14, 6], {
                "down": {"texture": "side"}, "up": {"texture": "side"},
                "north": {"texture": "side"}, "south": {"texture": "face"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            }),
        ],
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
    put("textures/block/clutch_side.png", png_rgba(16, 16, clutch_side()))
    put("textures/block/clutch_front.png", png_rgba(16, 16, clutch_front()))
    put("textures/block/gearshift_side.png", png_rgba(16, 16, gearshift_side()))
    put("textures/block/gearshift_front.png", png_rgba(16, 16, gearshift_front()))
    put("textures/block/gearbox_side.png", png_rgba(16, 16, gearbox_side()))

    put("models/block/shaft.json", shaft_model())
    put("models/block/cogwheel.json", cogwheel_model())
    put("models/block/creative_motor.json", motor_model())
    put("models/block/clutch.json", hub_cube_model(
        "create_reborn:block/clutch_side", "create_reborn:block/clutch_front"))
    put("models/block/gearshift.json", hub_cube_model(
        "create_reborn:block/gearshift_side", "create_reborn:block/gearshift_front"))
    put("models/block/gearbox.json", hub_cube_model(
        "create_reborn:block/gearbox_side", "create_reborn:block/gearbox_side"))

    for block_id in ("shaft", "cogwheel"):
        combos = [(("axis", a), ("speed", s)) for a in ("x", "y", "z") for s in SPEEDS]
        put(f"blockstates/{block_id}.json",
            blockstates(block_id, combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
        put(f"items/{block_id}.json", {"model": {"type": "minecraft:model", "model": f"create_reborn:block/{block_id}"}})

    combos = [(("facing", f), ("speed", s)) for f in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/creative_motor.json",
        blockstates("creative_motor", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/creative_motor.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/creative_motor"}})

    for block_id in ("clutch", "gearshift"):
        combos = [(("axis", a), ("powered", p), ("speed", s))
                  for a in ("x", "y", "z") for p in ("false", "true") for s in SPEEDS]
        put(f"blockstates/{block_id}.json",
            blockstates(block_id, combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
        put(f"items/{block_id}.json", {"model": {"type": "minecraft:model", "model": f"create_reborn:block/{block_id}"}})

    combos = [(("axis", a), ("speed", s)) for a in ("x", "y", "z") for s in SPEEDS]
    put("blockstates/gearbox.json",
        blockstates("gearbox", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
    put("items/gearbox.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/gearbox"}})

    put("textures/block/belt_side.png", png_rgba(16, 16, belt_side()))
    put("models/block/belt.json", belt_model())
    combos = [(("axis", a), ("speed", s)) for a in ("x", "y", "z") for s in SPEEDS]
    put("blockstates/belt.json",
        blockstates("belt", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
    put("items/belt.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/belt"}})

    put("textures/block/wheel_face.png", png_rgba(16, 16, wheel_face()))
    put("textures/block/wheel_rim.png", png_rgba(16, 16, wheel_rim()))
    put("models/block/water_wheel.json", water_wheel_model())
    combos = [(("facing", f), ("speed", s)) for f in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/water_wheel.json",
        blockstates("water_wheel", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/water_wheel.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/water_wheel"}})

    put("models/block/large_water_wheel.json", large_water_wheel_model())
    combos = [(("axis", a), ("extension", e), ("speed", s))
              for a in ("x", "y", "z") for e in ("false", "true") for s in SPEEDS]
    put("blockstates/large_water_wheel.json",
        blockstates("large_water_wheel", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
    put("items/large_water_wheel.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/large_water_wheel"}})
    put("models/block/water_wheel_structure.json", water_wheel_structure_model())
    put("blockstates/water_wheel_structure.json", {
        "variants": {"": {"model": "create_reborn:block/water_wheel_structure"}}
    })

    put("models/block/large_cogwheel.json", large_cogwheel_model())
    combos = [(("axis", a), ("speed", s)) for a in ("x", "y", "z") for s in SPEEDS]
    put("blockstates/large_cogwheel.json",
        blockstates("large_cogwheel", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
    put("items/large_cogwheel.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/large_cogwheel"}})

    put("textures/block/casing_side.png", png_rgba(16, 16, casing_side()))
    put("textures/item/andesite_alloy.png", png_rgba(16, 16, alloy_item()))
    put("textures/item/electron_tube.png", png_rgba(16, 16, electron_tube_item()))
    put("textures/item/whisk.png", png_rgba(16, 16, whisk_item()))
    put("textures/item/vertical_gearbox.png", png_rgba(16, 16, vertical_gearbox_item()))
    put("textures/item/wrench.png", png_rgba(16, 16, wrench_item()))
    put("models/block/andesite_casing.json", casing_model())
    put("models/block/andesite_encased_shaft.json", encased_shaft_model())
    put("models/item/andesite_alloy.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": "create_reborn:item/andesite_alloy"},
    })
    put("models/item/electron_tube.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": "create_reborn:item/electron_tube"},
    })
    put("models/item/whisk.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": "create_reborn:item/whisk"},
    })
    put("models/item/vertical_gearbox.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": "create_reborn:item/vertical_gearbox"},
    })
    put("models/item/wrench.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": "create_reborn:item/wrench"},
    })
    put("blockstates/andesite_casing.json", {
        "variants": {"": {"model": "create_reborn:block/andesite_casing"}}
    })
    combos = [(("axis", a), ("speed", s)) for a in ("x", "y", "z") for s in SPEEDS]
    put("blockstates/andesite_encased_shaft.json",
        blockstates("andesite_encased_shaft", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
    put("items/andesite_casing.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/andesite_casing"}})
    put("items/andesite_encased_shaft.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/andesite_encased_shaft"}})
    put("items/andesite_alloy.json", {"model": {"type": "minecraft:model", "model": "create_reborn:item/andesite_alloy"}})
    put("items/electron_tube.json", {"model": {"type": "minecraft:model", "model": "create_reborn:item/electron_tube"}})
    put("items/whisk.json", {"model": {"type": "minecraft:model", "model": "create_reborn:item/whisk"}})
    put("items/vertical_gearbox.json", {"model": {"type": "minecraft:model", "model": "create_reborn:item/vertical_gearbox"}})
    put("items/wrench.json", {"model": {"type": "minecraft:model", "model": "create_reborn:item/wrench"}})

    put("textures/block/brass_side.png", png_rgba(16, 16, brass_side()))
    put("models/block/brass_casing.json", {
        "textures": {"side": "create_reborn:block/brass_side"},
        "elements": [box([0, 0, 0], [16, 16, 16], all_faces("side"))],
    })
    put("models/block/brass_encased_shaft.json", brass_encased_model())
    put("blockstates/brass_casing.json", {
        "variants": {"": {"model": "create_reborn:block/brass_casing"}}
    })
    combos = [(("axis", a), ("speed", s)) for a in ("x", "y", "z") for s in SPEEDS]
    put("blockstates/brass_encased_shaft.json",
        blockstates("brass_encased_shaft", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
    put("items/brass_casing.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/brass_casing"}})
    put("items/brass_encased_shaft.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/brass_encased_shaft"}})

    for encased_id, casing_tex in (
        ("andesite_encased_large_cogwheel", "create_reborn:block/casing_side"),
        ("brass_encased_large_cogwheel", "create_reborn:block/brass_side"),
    ):
        put(f"models/block/{encased_id}.json", encased_large_cogwheel_model(casing_tex))
        combos = [(("axis", a), ("bottom_shaft", b), ("speed", s), ("top_shaft", t))
                  for a in ("x", "y", "z") for b in ("false", "true")
                  for s in SPEEDS for t in ("false", "true")]
        put(f"blockstates/{encased_id}.json",
            blockstates(encased_id, combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
        put(f"items/{encased_id}.json", {"model": {"type": "minecraft:model", "model": f"create_reborn:block/{encased_id}"}})

    for encased_id, casing_tex in (
        ("andesite_encased_cogwheel", "create_reborn:block/casing_side"),
        ("brass_encased_cogwheel", "create_reborn:block/brass_side"),
    ):
        put(f"models/block/{encased_id}.json", encased_cogwheel_model(casing_tex))
        combos = [(("axis", a), ("bottom_shaft", b), ("speed", s), ("top_shaft", t))
                  for a in ("x", "y", "z") for b in ("false", "true")
                  for s in SPEEDS for t in ("false", "true")]
        put(f"blockstates/{encased_id}.json",
            blockstates(encased_id, combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
        put(f"items/{encased_id}.json", {"model": {"type": "minecraft:model", "model": f"create_reborn:block/{encased_id}"}})

    put("textures/block/girder.png", png_rgba(16, 16, girder_tex()))
    put("models/block/metal_girder.json", girder_model())
    combos = [(("bottom", b), ("top", t), ("x", xx), ("z", zz))
              for b in ("false", "true") for t in ("false", "true")
              for xx in ("false", "true") for zz in ("false", "true")]
    put("blockstates/metal_girder.json", blockstates("metal_girder", combos, lambda c: {}))
    put("items/metal_girder.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/metal_girder"}})
    put("models/block/metal_girder_encased_shaft.json", girder_encased_shaft_model())
    combos = [(("axis", a), ("bottom", b), ("speed", s), ("top", t))
              for a in ("x", "y", "z") for b in ("false", "true")
              for s in SPEEDS for t in ("false", "true")]
    put("blockstates/metal_girder_encased_shaft.json",
        blockstates("metal_girder_encased_shaft", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))

    put("textures/block/chain_side.png", png_rgba(16, 16, chain_side()))
    put("models/block/encased_chain_drive.json", chain_model())
    put("models/block/adjustable_chain_gearshift.json", chain_model("create_reborn:block/brass_side"))
    combos = [(("axis", a), ("axis_along_first", f), ("part", p), ("speed", s))
              for a in ("x", "y", "z") for f in ("false", "true")
              for p in ("start", "middle", "end", "none") for s in SPEEDS]
    put("blockstates/encased_chain_drive.json",
        blockstates("encased_chain_drive", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
    put("items/encased_chain_drive.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/encased_chain_drive"}})
    combos = [(("axis", a), ("axis_along_first", f), ("part", p), ("powered", pw), ("speed", s))
              for a in ("x", "y", "z") for f in ("false", "true")
              for p in ("start", "middle", "end", "none") for pw in ("false", "true") for s in SPEEDS]
    put("blockstates/adjustable_chain_gearshift.json",
        blockstates("adjustable_chain_gearshift", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
    put("items/adjustable_chain_gearshift.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/adjustable_chain_gearshift"}})

    put("models/block/sequenced_gearshift.json", sequenced_gearshift_model())
    seq_rot = {"x": {"x": 90, "y": 90}, "z": {"x": 90, "y": 180}}
    combos = [(("axis", a), ("speed", s), ("state", st), ("vertical", v))
              for a in ("x", "z") for s in SPEEDS for st in ("0", "1", "2", "3", "4", "5")
              for v in ("false", "true")]
    put("blockstates/sequenced_gearshift.json",
        blockstates("sequenced_gearshift", combos, lambda c: seq_rot[dict(c)["axis"]]))
    put("items/sequenced_gearshift.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/sequenced_gearshift"}})

    put("textures/block/gauge_side.png", png_rgba(16, 16, gauge_side()))
    put("textures/block/gauge_face_speed.png", png_rgba(16, 16, gauge_face((1.0, 0.0))))
    put("textures/block/gauge_face_stress.png", png_rgba(16, 16, gauge_face((0.7, -0.7))))
    for gauge_id, face in (
        ("speedometer", "create_reborn:block/gauge_face_speed"),
        ("stressometer", "create_reborn:block/gauge_face_stress"),
    ):
        put(f"models/block/{gauge_id}.json", gauge_model(face))
        combos = [(("axis_along_first", f), ("facing", d), ("speed", s))
                  for f in ("false", "true")
                  for d in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
        put(f"blockstates/{gauge_id}.json",
            blockstates(gauge_id, combos, lambda c: FACING_ROT[dict(c)["facing"]]))
        put(f"items/{gauge_id}.json", {"model": {"type": "minecraft:model", "model": f"create_reborn:block/{gauge_id}"}})

    put("textures/block/crank_wood.png", png_rgba(16, 16, crank_wood()))
    put("models/block/hand_crank.json", hand_crank_model())
    combos = [(("facing", f), ("speed", s))
              for f in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/hand_crank.json",
        blockstates("hand_crank", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/hand_crank.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/hand_crank"}})

    put("textures/block/millstone_side.png", png_rgba(16, 16, millstone_side()))
    put("textures/block/millstone_top.png", png_rgba(16, 16, millstone_top()))
    put("models/block/millstone.json", millstone_model())
    combos = [(("speed", s),) for s in SPEEDS]
    put("blockstates/millstone.json", blockstates("millstone", combos, lambda c: {}))
    put("items/millstone.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/millstone"}})

    put("textures/block/press_side.png", png_rgba(16, 16, press_side()))
    put("textures/block/press_top.png", png_rgba(16, 16, press_top()))
    put("textures/block/press_head.png", png_rgba(16, 16, press_head()))
    put("models/block/mechanical_press.json", press_model())
    combos = [(("facing", f), ("speed", s))
              for f in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/mechanical_press.json",
        blockstates("mechanical_press", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/mechanical_press.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/mechanical_press"}})

    put("textures/block/crushing_wheel_side.png", png_rgba(16, 16, crushing_side()))
    put("textures/block/crushing_wheel_top.png", png_rgba(16, 16, crushing_top()))
    put("models/block/crushing_wheel.json", crushing_model())
    combos = [(("axis", a), ("speed", s)) for a in ("x", "y", "z") for s in SPEEDS]
    put("blockstates/crushing_wheel.json",
        blockstates("crushing_wheel", combos, lambda c: AXIS_ROT[dict(c)["axis"]]))
    put("items/crushing_wheel.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/crushing_wheel"}})

    put("textures/block/basin_side.png", png_rgba(16, 16, basin_side()))
    put("textures/block/basin_top.png", png_rgba(16, 16, basin_top()))
    put("models/block/basin.json", basin_model())
    combos = [(("facing", f), ("speed", s))
              for f in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/basin.json",
        blockstates("basin", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/basin.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/basin"}})

    put("textures/block/mixer_side.png", png_rgba(16, 16, mixer_side()))
    put("textures/block/mixer_top.png", png_rgba(16, 16, mixer_top()))
    put("textures/block/mixer_head.png", png_rgba(16, 16, mixer_head()))
    put("models/block/mechanical_mixer.json", mixer_model())
    put("models/block/mechanical_mixer_turning.json", mixer_model(turning=True))
    combos = [(("axis", a), ("speed", s), ("head", h))
              for a in ("x", "y", "z") for s in SPEEDS for h in ("idle", "turning")]

    def mixer_rot(combo):
        props = dict(combo)
        entry = dict(AXIS_ROT[props["axis"]])
        if props["head"] == "turning":
            entry["model"] = "create_reborn:block/mechanical_mixer_turning"
        return entry

    put("blockstates/mechanical_mixer.json",
        blockstates("mechanical_mixer", combos, mixer_rot))
    put("items/mechanical_mixer.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/mechanical_mixer"}})

    put("textures/block/burner_side.png", png_rgba(16, 16, burner_side()))
    put("textures/block/burner_fire.png", png_rgba(16, 16, burner_fire()))
    put("models/block/blaze_burner.json", burner_model())
    put("blockstates/blaze_burner.json", {
        "variants": {"": {"model": "create_reborn:block/blaze_burner"}}
    })
    put("items/blaze_burner.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/blaze_burner"}})

    put("textures/item/blaze_cake.png", png_rgba(16, 16, blaze_cake_item()))
    put("models/item/blaze_cake.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": "create_reborn:item/blaze_cake"},
    })
    put("items/blaze_cake.json", {"model": {"type": "minecraft:model", "model": "create_reborn:item/blaze_cake"}})

    put("textures/block/fan_side.png", png_rgba(16, 16, fan_side()))
    put("textures/block/fan_blades.png", png_rgba(16, 16, fan_blades()))
    put("models/block/encased_fan.json", fan_model())
    combos = [(("facing", f), ("speed", s))
              for f in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/encased_fan.json",
        blockstates("encased_fan", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/encased_fan.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/encased_fan"}})

    put("textures/block/saw_housing.png", png_rgba(16, 16, saw_housing()))
    put("textures/block/saw_blade.png", png_rgba(16, 16, saw_blade()))
    put("models/block/mechanical_saw.json", saw_model())
    combos = [(("axis_along_first", f), ("facing", d), ("flipped", fl), ("speed", s))
              for f in ("false", "true")
              for d in ("down", "up", "north", "south", "west", "east")
              for fl in ("false", "true") for s in SPEEDS]

    def saw_rot(c):
        props = dict(c)
        rot = dict(FACING_ROT[props["facing"]])
        extra = (90 if props["axis_along_first"] == "true" else 0) \
            + (180 if props["flipped"] == "true" else 0)
        if extra:
            rot["y"] = (rot.get("y", 0) + extra) % 360
        return rot

    put("blockstates/mechanical_saw.json", blockstates("mechanical_saw", combos, saw_rot))
    put("items/mechanical_saw.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/mechanical_saw"}})

    put("textures/block/drill_side.png", png_rgba(16, 16, drill_side()))
    put("textures/block/drill_bit.png", png_rgba(16, 16, drill_bit()))
    put("models/block/mechanical_drill.json", drill_model())
    combos = [(("facing", f), ("speed", s))
              for f in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/mechanical_drill.json",
        blockstates("mechanical_drill", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/mechanical_drill.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/mechanical_drill"}})

    put("textures/block/depot_side.png", png_rgba(16, 16, depot_side()))
    put("textures/block/depot_top.png", png_rgba(16, 16, depot_top()))
    put("models/block/depot.json", depot_model())
    put("blockstates/depot.json", {
        "variants": {"": {"model": "create_reborn:block/depot"}}
    })
    put("items/depot.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/depot"}})

    put("textures/block/weighted_ejector_casing.png", png_rgba(16, 16, weighted_ejector_casing()))
    put("textures/block/weighted_ejector_top.png", png_rgba(16, 16, weighted_ejector_top()))
    put("textures/block/weighted_ejector_inner.png", png_rgba(16, 16, weighted_ejector_inner()))
    put("models/block/weighted_ejector.json", weighted_ejector_model())
    combos = [(("facing", f), ("speed", s))
              for f in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/weighted_ejector.json",
        blockstates("weighted_ejector", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/weighted_ejector.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/weighted_ejector"}})

    put("textures/block/deployer_side.png", png_rgba(16, 16, deployer_side()))
    put("textures/block/deployer_hand.png", png_rgba(16, 16, deployer_hand()))
    put("models/block/deployer.json", deployer_model())
    combos = [(("axis_along_first", f), ("facing", d), ("speed", s))
              for f in ("false", "true")
              for d in ("down", "up", "north", "south", "west", "east") for s in SPEEDS]
    put("blockstates/deployer.json",
        blockstates("deployer", combos, lambda c: FACING_ROT[dict(c)["facing"]]))
    put("items/deployer.json", {"model": {"type": "minecraft:model", "model": "create_reborn:block/deployer"}})

    put("lang/en_us.json", {
        "block.create_reborn.shaft": "Shaft",
        "block.create_reborn.cogwheel": "Cogwheel",
        "block.create_reborn.creative_motor": "Creative Motor",
        "block.create_reborn.clutch": "Clutch",
        "block.create_reborn.gearshift": "Gearshift",
        "block.create_reborn.gearbox": "Gearbox",
        "block.create_reborn.belt": "Belt",
        "block.create_reborn.water_wheel": "Water Wheel",
        "block.create_reborn.large_water_wheel": "Large Water Wheel",
        "block.create_reborn.water_wheel_structure": "Large Water Wheel",
        "block.create_reborn.large_cogwheel": "Large Cogwheel",
        "block.create_reborn.andesite_casing": "Andesite Casing",
        "block.create_reborn.andesite_encased_shaft": "Andesite Encased Shaft",
        "item.create_reborn.andesite_alloy": "Andesite Alloy",
        "item.create_reborn.electron_tube": "Electron Tube",
        "item.create_reborn.whisk": "Whisk",
        "item.create_reborn.vertical_gearbox": "Vertical Gearbox",
        "item.create_reborn.wrench": "Wrench",
        "block.create_reborn.brass_casing": "Brass Casing",
        "block.create_reborn.brass_encased_shaft": "Brass Encased Shaft",
        "block.create_reborn.andesite_encased_large_cogwheel": "Andesite Encased Large Cogwheel",
        "block.create_reborn.brass_encased_large_cogwheel": "Brass Encased Large Cogwheel",
        "block.create_reborn.andesite_encased_cogwheel": "Andesite Encased Cogwheel",
        "block.create_reborn.brass_encased_cogwheel": "Brass Encased Cogwheel",
        "block.create_reborn.metal_girder": "Metal Girder",
        "block.create_reborn.metal_girder_encased_shaft": "Metal Girder Encased Shaft",
        "block.create_reborn.encased_chain_drive": "Encased Chain Drive",
        "block.create_reborn.adjustable_chain_gearshift": "Adjustable Chain Gearshift",
        "block.create_reborn.sequenced_gearshift": "Sequenced Gearshift",
        "block.create_reborn.speedometer": "Speedometer",
        "block.create_reborn.stressometer": "Stressometer",
        "block.create_reborn.hand_crank": "Hand Crank",
        "block.create_reborn.millstone": "Millstone",
        "block.create_reborn.mechanical_press": "Mechanical Press",
        "block.create_reborn.crushing_wheel": "Crushing Wheel",
        "block.create_reborn.basin": "Basin",
        "block.create_reborn.mechanical_mixer": "Mechanical Mixer",
        "block.create_reborn.blaze_burner": "Blaze Burner",
        "item.create_reborn.blaze_cake": "Blaze Cake",
        "block.create_reborn.encased_fan": "Encased Fan",
        "block.create_reborn.mechanical_saw": "Mechanical Saw",
        "block.create_reborn.mechanical_drill": "Mechanical Drill",
        "block.create_reborn.deployer": "Deployer",
        "block.create_reborn.depot": "Depot",
        "block.create_reborn.weighted_ejector": "Weighted Ejector",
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
